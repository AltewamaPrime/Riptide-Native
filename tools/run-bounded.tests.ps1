<#
.SYNOPSIS
  Offline self-test for tools/run-bounded.ps1. Never builds or launches the title.

.DESCRIPTION
  Exercises the refusal paths with -ValidateOnly, so the test needs no Rust build
  and no game files: cache inside the repository exits 8, a missing lock directory
  exits 5 with LOCK DIR MISSING, a held lock exits 5 with LOCK HELD and the lock
  path, a relative -LockPath resolves against the repository root, the default
  lock path holds in a repos-nested maintainer layout, a cache parent that is a
  file is refused, and a complete validation exits 0 without creating the cache
  or leaving the lock behind.

.EXAMPLE
  pwsh -NoProfile -File tools/run-bounded.tests.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$script = Join-Path $PSScriptRoot 'run-bounded.ps1'
$hostExe = (Get-Process -Id $PID).Path
$repo = Split-Path -Parent $PSScriptRoot
$root = Join-Path ([System.IO.Path]::GetTempPath()) ('run-bounded-selftest-' + [guid]::NewGuid().ToString('N'))
$repoRelativeLock = Join-Path $repo ('tools\run-bounded-selftest-' + [guid]::NewGuid().ToString('N') + '.lock')

function Invoke-RunBounded {
    param(
        [string[]]$Arguments,
        [string]$ScriptPath = $script,
        [string]$WorkingDirectory = $root
    )

    Push-Location -LiteralPath $WorkingDirectory
    try {
        $output = & $hostExe -NoProfile -ExecutionPolicy Bypass -File $ScriptPath @Arguments 2>&1 | Out-String
    } finally {
        Pop-Location
    }
    [pscustomobject]@{
        ExitCode = $LASTEXITCODE
        Output = $output.Trim()
    }
}

function Assert-RunBounded {
    param(
        [pscustomobject]$Result,
        [int]$Code,
        [string]$Message,
        [string[]]$Absent = @()
    )

    if ($Result.ExitCode -ne $Code) {
        throw "Expected exit $Code, got $($Result.ExitCode): $($Result.Output)"
    }
    if (-not $Result.Output.Contains($Message)) {
        throw "Expected '$Message' in output: $($Result.Output)"
    }
    foreach ($text in $Absent) {
        if ($Result.Output.Contains($text)) {
            throw "Unexpected '$text' in output: $($Result.Output)"
        }
    }
}

try {
    $exe = Join-Path $root 'synthetic-title.exe'
    New-Item -ItemType Directory -Path $root -Force | Out-Null
    [System.IO.File]::WriteAllBytes($exe, [byte[]](0x4d, 0x5a))

    # 1. A cache inside the repository is refused before any lock or build.
    $repoCache = Join-Path $repo ('target\run-bounded-selftest-' + [guid]::NewGuid().ToString('N'))
    $missingLock = Join-Path $root 'missing-dir\game.lock'
    $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', $repoCache, '-LockPath', $missingLock, '-ValidateOnly')
    Assert-RunBounded $result 8 'CACHE INSIDE REPO'
    if (Test-Path -LiteralPath $repoCache) {
        throw 'Cache-inside-repo refusal created the cache.'
    }
    if (Test-Path -LiteralPath (Split-Path -Parent $missingLock)) {
        throw 'Cache-inside-repo refusal reached the lock path.'
    }

    # 2. A missing lock directory is named as such, not reported as a held lock.
    $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-a'), '-LockPath', $missingLock, '-ValidateOnly')
    Assert-RunBounded $result 5 'LOCK DIR MISSING' @('LOCK HELD')
    if (-not $result.Output.Contains((Split-Path -Parent $missingLock))) {
        throw "LOCK DIR MISSING did not name the directory: $($result.Output)"
    }
    if (Test-Path -LiteralPath (Split-Path -Parent $missingLock)) {
        throw 'Missing-lock-directory check created the directory.'
    }

    # 3. A held lock still reports LOCK HELD and the lock path.
    $heldDir = Join-Path $root 'held'
    New-Item -ItemType Directory -Path $heldDir -Force | Out-Null
    $heldLock = Join-Path $heldDir 'game.lock'
    $heldStream = [System.IO.File]::Open($heldLock, 'CreateNew', 'ReadWrite', 'None')
    try {
        $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-b'), '-LockPath', $heldLock, '-ValidateOnly')
    } finally {
        $heldStream.Dispose()
    }
    Assert-RunBounded $result 5 'LOCK HELD' @('LOCK DIR MISSING')
    if (-not $result.Output.Contains($heldLock)) {
        throw "LOCK HELD did not name the lock path: $($result.Output)"
    }

    # 4. ValidateOnly checks the paths and lock, then exits 0 without a build,
    #    a cache, a lock, or a launched title.
    $validDir = Join-Path $root 'valid'
    New-Item -ItemType Directory -Path $validDir -Force | Out-Null
    $validLock = Join-Path $validDir 'game.lock'
    $validCache = Join-Path $root 'cache-c'
    $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', $validCache, '-LockPath', $validLock, '-ValidateOnly')
    Assert-RunBounded $result 0 'VALIDATE OK' @('cargo build', 'runner sha256', 'BUILD FAILED')
    if (-not $result.Output.Contains($validLock)) {
        throw "VALIDATE OK did not name the lock path: $($result.Output)"
    }
    if (Test-Path -LiteralPath $validCache) {
        throw 'ValidateOnly created the cache.'
    }
    if (Test-Path -LiteralPath $validLock) {
        throw 'ValidateOnly left the lock behind.'
    }

    # 5. A relative lock path resolves against the repository root, not the
    #    caller's current directory (Invoke-RunBounded runs from $root).
    $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-d'), '-LockPath', $repoRelativeLock.Substring($repo.Length + 1), '-ValidateOnly')
    Assert-RunBounded $result 0 'VALIDATE OK'
    if (-not $result.Output.Contains($repoRelativeLock)) {
        throw "Relative lock path did not resolve to the repository: $($result.Output)"
    }

    # 6. With no -LockPath, the default resolves to the documented location two
    #    levels above a checkout nested under repos\.
    $layout = Join-Path $root 'maintainer'
    $fakeRepo = Join-Path $layout 'repos\riptide-native'
    $fakeTools = Join-Path $fakeRepo 'tools'
    $fakeLockDir = Join-Path $layout 'public-v082\tools'
    New-Item -ItemType Directory -Path $fakeTools, $fakeLockDir -Force | Out-Null
    $fakeScript = Join-Path $fakeTools 'run-bounded.ps1'
    Copy-Item -LiteralPath $script -Destination $fakeScript
    $defaultLock = Join-Path $fakeLockDir 'game.lock'
    $result = Invoke-RunBounded -ScriptPath $fakeScript -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-default'), '-ValidateOnly')
    Assert-RunBounded $result 0 'VALIDATE OK'
    if (-not $result.Output.Contains($defaultLock)) {
        throw "Default lock did not resolve to public-v082: $($result.Output)"
    }
    if (Test-Path -LiteralPath $defaultLock) {
        throw 'Default-path validation left the lock behind.'
    }

    # 7. A cache path whose nearest existing parent is a file is refused.
    $blocker = Join-Path $root 'blocker'
    [System.IO.File]::WriteAllText($blocker, 'not a directory')
    $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', (Join-Path $blocker 'cache'), '-LockPath', $validLock, '-ValidateOnly')
    Assert-RunBounded $result 2 'CACHE PARENT NOT A DIRECTORY'
    if (Test-Path -LiteralPath $validLock) {
        throw 'Cache-parent check took the lock.'
    }

    # 8. ValidateOnly rejects a missing title executable before any lock is taken.
    $absentExe = Join-Path $root 'absent.exe'
    $result = Invoke-RunBounded @('-Exe', $absentExe, '-Cache', (Join-Path $root 'cache-e'), '-LockPath', $validLock, '-ValidateOnly')
    Assert-RunBounded $result 2 'EXE MISSING'
    if (Test-Path -LiteralPath $validLock) {
        throw 'Missing-executable check took the lock.'
    }

    Write-Output 'PASS run-bounded self-test'
    exit 0
} finally {
    if (Test-Path -LiteralPath $root) {
        Remove-Item -LiteralPath $root -Recurse -Force
    }
    if (Test-Path -LiteralPath $repoRelativeLock) {
        Remove-Item -LiteralPath $repoRelativeLock -Force
    }
}
