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

  A real-device run refuses to start unless `RIPTIDE_NATIVE_PACK` names an
  existing shader pack file, because a run without the pack makes zero draws;
  the value is forwarded to the runner.

.EXAMPLE
  powershell -File tools\run-bounded.ps1 `
    -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
    -Cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-5

.EXAMPLE
  powershell -File tools\run-bounded.ps1 `
    -Exe C:\path\to\game_scarlett_master.exe `
    -Cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-5 `
    -LockPath ..\..\public-v082\tools\game.lock -ValidateOnly
#>
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Cache,
    [int]$TimeoutSeconds = 120,
    # Lock file. Default: <repo>\..\..\public-v082\tools\game.lock. A relative
    # path is resolved against the repository root.
    [string]$LockPath = '',
    # Validate the executable, cache path and lock path, and take and release
    # the lock, without building or launching anything.
    [switch]$ValidateOnly,
    # Run the real host device/queue path (`RIPTIDE_D3D12_REAL=1`). The boot
    # instrument stays the default so runs remain comparable. Requires
    # RIPTIDE_NATIVE_PACK to name an existing pack file; the value is forwarded
    # to the runner.
    [switch]$RealDevice,
    # Keep the breakpad minidump for offline analysis. Default: delete it after
    # the run; the crash handler writes ~21.8 MB per fatal throw and uploads it.
    [switch]$KeepDump
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$repoFull = [IO.Path]::GetFullPath($repo)
$runner = Join-Path $repo 'target\release\examples\run.exe'
# The measurement lock lives outside the checkout. Keep the documented
# public-v082 location while making it repo-relative and overridable.
if ([string]::IsNullOrWhiteSpace($LockPath)) {
    $lockPath = [IO.Path]::GetFullPath((Join-Path $repoFull '..\..\public-v082\tools\game.lock'))
} elseif ([IO.Path]::IsPathRooted($LockPath)) {
    $lockPath = [IO.Path]::GetFullPath($LockPath)
} else {
    $lockPath = [IO.Path]::GetFullPath((Join-Path $repoFull $LockPath))
}
$cacheFull = [IO.Path]::GetFullPath($Cache)

if ($cacheFull.StartsWith($repoFull, [StringComparison]::OrdinalIgnoreCase)) {
    Write-Output 'CACHE INSIDE REPO: refusing to write derived data there'
    exit 8
}

# The shader dump holds game-derived containers. Refuse a path inside the
# checkout before the lock so a later `git add -A` cannot capture the dump.
if (-not [string]::IsNullOrWhiteSpace($env:RIPTIDE_SHADER_DUMP)) {
    if ([IO.Path]::IsPathRooted($env:RIPTIDE_SHADER_DUMP)) {
        $dumpFull = [IO.Path]::GetFullPath($env:RIPTIDE_SHADER_DUMP)
    } else {
        $dumpFull = [IO.Path]::GetFullPath((Join-Path $repoFull $env:RIPTIDE_SHADER_DUMP))
    }
    $repoPrefix = $repoFull.TrimEnd([char[]]@([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)) + [IO.Path]::DirectorySeparatorChar
    if ($dumpFull.Equals($repoFull, [StringComparison]::OrdinalIgnoreCase) -or
        $dumpFull.StartsWith($repoPrefix, [StringComparison]::OrdinalIgnoreCase)) {
        Write-Output "RIPTIDE_SHADER_DUMP INSIDE REPO: choose a path outside $repoFull; dumped containers are game-derived"
        exit 8
    }
}

# The caller supplies the shader pack. A real-device run without it, or with a
# path that does not exist, starts the title with no pack, creates zero graphics
# PSOs and makes zero draws while the presents and dispatches still look healthy.
# Refuse before the lock; never invent a default path.
if ($RealDevice -and [string]::IsNullOrWhiteSpace($env:RIPTIDE_NATIVE_PACK)) {
    Write-Output 'RIPTIDE_NATIVE_PACK MISSING: -RealDevice requires RIPTIDE_NATIVE_PACK; a run without it starts the title with no shader pack and makes zero draws'
    exit 9
}
if ($RealDevice -and -not (Test-Path -LiteralPath $env:RIPTIDE_NATIVE_PACK -PathType Leaf)) {
    Write-Output "RIPTIDE_NATIVE_PACK not found: $($env:RIPTIDE_NATIVE_PACK)"
    exit 9
}
$nativePack = $env:RIPTIDE_NATIVE_PACK

function New-RunBoundedLock {
    param([string]$Path)

    $directory = Split-Path -Parent $Path
    if (-not (Test-Path -LiteralPath $directory -PathType Container)) {
        Write-Output "LOCK DIR MISSING: $directory"
        exit 5
    }
    try {
        return [IO.File]::Open($Path, 'CreateNew', 'Write', 'None')
    } catch [System.IO.DirectoryNotFoundException] {
        # The directory can disappear between the check and the open.
        Write-Output "LOCK DIR MISSING: $directory"
        exit 5
    } catch [System.IO.IOException] {
        Write-Output "LOCK HELD: $Path"
        exit 5
    } catch {
        Write-Output "LOCK ERROR: $($_.Exception.Message)"
        exit 5
    }
}

function Test-RunBoundedCachePath {
    param([string]$Path)

    $parent = Split-Path -Parent $Path
    if (-not $parent) {
        Write-Output "CACHE PARENT NOT A DIRECTORY: $Path"
        exit 2
    }
    while ($parent -and -not (Test-Path -LiteralPath $parent)) {
        $parent = Split-Path -Parent $parent
    }
    if (-not $parent -or -not (Test-Path -LiteralPath $parent -PathType Container)) {
        Write-Output "CACHE PARENT NOT A DIRECTORY: $parent"
        exit 2
    }
}

if ($ValidateOnly) {
    if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) {
        Write-Output "EXE MISSING: $Exe"
        exit 2
    }
    Test-RunBoundedCachePath -Path $cacheFull
    $validateLock = $null
    try {
        $validateLock = New-RunBoundedLock -Path $lockPath
    } finally {
        if ($null -ne $validateLock) {
            try {
                $validateLock.Dispose()
            } finally {
                Remove-Item -LiteralPath $lockPath -Force -ErrorAction SilentlyContinue
            }
        }
    }
    Write-Output "VALIDATE OK: exe=$Exe cache=$cacheFull lock=$lockPath"
    exit 0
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

$lockStream = New-RunBoundedLock -Path $lockPath

try {
    $atLaunch = (Get-FileHash -LiteralPath $runner -Algorithm SHA256).Hash
    if ($atLaunch -ne $built) {
        throw 'HASH MISMATCH AT LAUNCH: refusing to start the stale runner'
    }

    $realWas = $env:RIPTIDE_D3D12_REAL
    if ($RealDevice) {
        $env:RIPTIDE_D3D12_REAL = '1'
        # Start-Process inherits this process's environment. Re-assert the pack
        # captured before the build so an env tweak cannot drop it from the child.
        $env:RIPTIDE_NATIVE_PACK = $nativePack
    } else {
        Remove-Item Env:RIPTIDE_D3D12_REAL -ErrorAction SilentlyContinue
    }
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
