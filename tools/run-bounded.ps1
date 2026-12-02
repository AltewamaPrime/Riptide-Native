<#
.SYNOPSIS
  Build, hash and launch one bounded title instance.

.DESCRIPTION
  The canonical launcher. It always rebuilds the release runner, records the
  runner's SHA-256, refuses to take the lock if the file changed after the build,
  re-checks the hash immediately before launch, passes the hash into the report,
  and releases the lock in `finally` even on failure.

  A stale `run.exe` cannot masquerade as a result: the build is part of the launch,
  and the hash of the exact file launched is written beside the logs.

.EXAMPLE
  powershell -File tools\run-bounded.ps1 `
    -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
    -Cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-5
#>
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Cache,
    [int]$TimeoutSeconds = 120,
    # Run the real host device/queue path (`RIPTIDE_D3D12_REAL=1`). The boot
    # instrument stays the default so runs remain comparable.
    [switch]$RealDevice,
    # Keep the breakpad minidump for offline analysis. Default: delete it after
    # the run; the crash handler writes ~21.8 MB per fatal throw and uploads it.
    [switch]$KeepDump
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$runner = Join-Path $repo 'target\release\examples\run.exe'
$lockPath = 'C:\Users\Nix\Desktop\VIctory-research\public-v082\tools\game.lock'
$cacheFull = [IO.Path]::GetFullPath($Cache)

if ($cacheFull.StartsWith([IO.Path]::GetFullPath($repo), [StringComparison]::OrdinalIgnoreCase)) {
    Write-Output 'CACHE INSIDE REPO: refusing to write derived data there'
    exit 8
}

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Push-Location $repo
try {
    # Cargo writes progress to stderr. Treating native stderr as terminating would
    # abort the launcher before the exit-code check, so relax it for the build.
    $ErrorActionPreference = 'Continue'
    cargo build --release -p riptide-loader --example run
    $buildExit = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($buildExit -ne 0) {
        Write-Output 'BUILD FAILED'
        exit 6
    }
} finally {
    Pop-Location
}

if (-not (Test-Path -LiteralPath $runner)) {
    Write-Output 'RUNNER MISSING AFTER BUILD'
    exit 6
}

$built = (Get-FileHash -LiteralPath $runner -Algorithm SHA256).Hash
$beforeLock = (Get-FileHash -LiteralPath $runner -Algorithm SHA256).Hash
if ($beforeLock -ne $built) {
    Write-Output 'HASH MISMATCH BEFORE LOCK: refusing to launch'
    exit 7
}
Write-Output "runner sha256=$built"

if (Test-Path -LiteralPath $cacheFull) {
    Remove-Item -Recurse -Force $cacheFull
}
New-Item -ItemType Directory -Force $cacheFull | Out-Null
Set-Content -LiteralPath (Join-Path $cacheFull 'runner-sha256.txt') -Value $built -Encoding ascii
# Preserve the exact runner and PDB with the dump: a later build overwrites them,
# and then the dump's frames cannot be symbolized.
$runnerPdb = Join-Path (Split-Path -Parent $runner) 'run.pdb'
Copy-Item -LiteralPath $runner -Destination (Join-Path $cacheFull 'runner.exe') -Force
if (Test-Path -LiteralPath $runnerPdb) {
    Copy-Item -LiteralPath $runnerPdb -Destination (Join-Path $cacheFull 'runner.pdb') -Force
    $pdbHash = (Get-FileHash -LiteralPath $runnerPdb -Algorithm SHA256).Hash
    Set-Content -LiteralPath (Join-Path $cacheFull 'runner-pdb-sha256.txt') -Value $pdbHash -Encoding ascii
}

try {
    $lockStream = [IO.File]::Open($lockPath, 'CreateNew', 'Write', 'None')
} catch {
    Write-Output "LOCK HELD: $lockPath"
    exit 5
}

try {
    $atLaunch = (Get-FileHash -LiteralPath $runner -Algorithm SHA256).Hash
    if ($atLaunch -ne $built) {
        throw 'HASH MISMATCH AT LAUNCH: refusing to start the stale runner'
    }

    $realWas = $env:RIPTIDE_D3D12_REAL
    if ($RealDevice) { $env:RIPTIDE_D3D12_REAL = '1' } else { Remove-Item Env:RIPTIDE_D3D12_REAL -ErrorAction SilentlyContinue }
    Write-Output "real-device=$([bool]$RealDevice)"

    $process = Start-Process -FilePath $runner -ArgumentList @(
        '--exe', $Exe,
        '--cache', $cacheFull,
        '--runner-hash', $built
    ) -NoNewWindow -PassThru `
        -RedirectStandardOutput (Join-Path $cacheFull 'stdout.log') `
        -RedirectStandardError (Join-Path $cacheFull 'stderr.log')

    $timedOut = -not $process.WaitForExit($TimeoutSeconds * 1000)
    if ($timedOut) {
        try { $process.Kill() } catch { }
    }
    Write-Output "timeout=$timedOut"

    Write-Output '--- MISSING-* and BREAKPOINT in order ---'
    Select-String -Path (Join-Path $cacheFull 'stderr.log') `
        -Pattern 'MISSING-CALL|MISSING-EXPORT|MISSING-QAPI|MISSING-GAMEINPUT|MISSING-DSTORAGE|MISSING-D3D12|RESOURCE-|DESC-|D3D12-|EXCEPTION|BEHAVIOR|BREAKPOINT|TITLE-PATH|NET-REFUSE|DUMPS|CPP-THROW|DEBUG-STRING|ROOT-SIG' `
        -ErrorAction SilentlyContinue |
        ForEach-Object { $_.Line }

    Write-Output '--- ENTRY FAULT ---'
    Select-String -Path (Join-Path $cacheFull 'stderr.log') `
        -Pattern 'ENTRY FAULT' -ErrorAction SilentlyContinue |
        ForEach-Object { $_.Line }

    Write-Output '--- loader-report.txt ---'
    Get-Content -LiteralPath (Join-Path $cacheFull 'loader-report.txt') -ErrorAction SilentlyContinue
} finally {
    $lockStream.Dispose()
    Remove-Item -LiteralPath $lockPath -Force -ErrorAction SilentlyContinue
    if ($null -eq $realWas) {
        Remove-Item Env:RIPTIDE_D3D12_REAL -ErrorAction SilentlyContinue
    } else {
        $env:RIPTIDE_D3D12_REAL = $realWas
    }
    # The title can call ExitProcess, so the runner's drop guard may not run. Remove
    # the fixed DOS devices the loader owns. Flags 3 = REMOVE_DEFINITION | RAW_TARGET_PATH.
    try {
        Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public class RiptideDosDevice{[DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]public static extern bool DefineDosDevice(uint flags,string name,string target);}' -ErrorAction SilentlyContinue
        foreach ($drive in @('G:', 'T:')) {
            [RiptideDosDevice]::DefineDosDevice(3, $drive, $null) | Out-Null
        }
    } catch {
        Write-Output "mount cleanup failed: $($_.Exception.Message)"
    }
    # The crash handler writes a ~21.8 MB minidump per fatal throw into the T:
    # cache and uploads it. Do not retain it by default; -KeepDump is for a
    # deliberate offline analysis.
    $tempDir = Join-Path $cacheFull 'temp'
    $dumps = @(Get-ChildItem -LiteralPath $tempDir -Filter *.dmp -File -ErrorAction SilentlyContinue)
    $crashLogs = @(Get-ChildItem -LiteralPath $tempDir -Filter *.crash.log -File -ErrorAction SilentlyContinue)
    $dumpBytes = 0
    if ($dumps.Count -gt 0) {
        $dumpBytes = [int64]($dumps | Measure-Object Length -Sum).Sum
    }
    if ($KeepDump) {
        Write-Output "DUMPS kept=$($dumps.Count) bytes=$dumpBytes dir=$tempDir"
    } else {
        foreach ($file in @($dumps) + @($crashLogs)) {
            Remove-Item -LiteralPath $file.FullName -Force -ErrorAction SilentlyContinue
        }
        Write-Output "DUMPS removed=$($dumps.Count) bytes=$dumpBytes crash_logs=$($crashLogs.Count) dir=$tempDir"
    }
}
