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
  or leaving the lock behind. A -RealDevice validation without
  RIPTIDE_NATIVE_PACK, or with a path that does not exist, is refused before
  the lock because a run without a pack makes zero draws; with an existing pack
  file, the same validation passes. A RIPTIDE_NATIVE_PACK path inside the
  repository is refused before the lock, while an outside path keeps the
  existing behavior. A RIPTIDE_SHADER_DUMP path inside the repository is
  refused before the lock, while an outside path and an unset variable keep the
  existing behavior. A relative dump or pack path is resolved against the
  repository root and forwarded as an absolute path, so a run from a
  subdirectory cannot make the runner resolve the same path inside the tree.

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
$repoPackArtifacts = @()
$outsideRoots = @()
$repoJunction = $null
$outsideJunction = $null
$substDrive = $null
$mappedDrive = $null

function Invoke-RunBounded {
    param(
        [string[]]$Arguments,
        [string]$ScriptPath = $script,
        [string]$WorkingDirectory = $root,
        [hashtable]$Environment = @{}
    )

    $saved = @{}
    foreach ($name in $Environment.Keys) {
        $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $Environment[$name], 'Process')
    }

    Push-Location -LiteralPath $WorkingDirectory
    try {
        $output = & $hostExe -NoProfile -ExecutionPolicy Bypass -File $ScriptPath @Arguments 2>&1 | Out-String
    } finally {
        Pop-Location
        foreach ($name in $saved.Keys) {
            [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process')
        }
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

    # Alias handles for the guard cases below. A junction and a subst drive both
    # name the checkout by another path; the guards must resolve them before
    # comparing. Remove the junction with Directory.Delete, not Remove-Item
    # -Recurse, so cleanup cannot walk into the repository.
    $repoDrive = $repo.Substring(0, 2)
    $repoTail = $repo.Substring(2)
    $machineName = [Environment]::MachineName
    $repoJunction = Join-Path $root 'repo-junction'
    New-Item -ItemType Junction -Path $repoJunction -Target $repo | Out-Null
    foreach ($letter in @('R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Q', 'P')) {
        if (Test-Path -LiteralPath "${letter}:\") { continue }
        & cmd.exe /c subst "${letter}:" "$repo" 2>$null | Out-Null
        if ($LASTEXITCODE -eq 0) {
            $substDrive = "${letter}:"
            break
        }
    }
    if ($null -eq $substDrive) {
        throw 'Could not create a subst drive for the alias self-test.'
    }

    # A local interface address other than localhost still names the same admin
    # share, and a drive mapped to \\localhost\C$ hides the UNC spelling behind
    # a drive letter. Both must be refused like the plain path.
    $localIp = $null
    foreach ($nic in [System.Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
        foreach ($address in $nic.GetIPProperties().UnicastAddresses) {
            if ($address.Address.AddressFamily -eq [System.Net.Sockets.AddressFamily]::InterNetwork -and
                -not [System.Net.IPAddress]::IsLoopback($address.Address)) {
                $localIp = $address.Address.IPAddressToString
                break
            }
        }
        if ($null -ne $localIp) { break }
    }
    if ($null -eq $localIp) {
        throw 'Could not find a local IPv4 address for the alias self-test.'
    }
    $adminShare = '\\localhost\' + $repoDrive.TrimEnd(':') + '$'
    foreach ($letter in @('N', 'M', 'L', 'K', 'J')) {
        if (Test-Path -LiteralPath "${letter}:\") { continue }
        & cmd.exe /c net use "${letter}:" $adminShare /persistent:no 2>$null | Out-Null
        if ($LASTEXITCODE -eq 0) {
            $mappedDrive = "${letter}:"
            break
        }
    }
    if ($null -eq $mappedDrive) {
        throw 'Could not map a drive to the local admin share for the alias self-test.'
    }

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

    # 9. A -RealDevice validation without RIPTIDE_NATIVE_PACK is refused before
    #    the lock: the title would run with no shader pack and make zero draws.
    $packDir = Join-Path $root 'pack'
    New-Item -ItemType Directory -Path $packDir -Force | Out-Null
    $packMissingLock = Join-Path $packDir 'missing-pack.lock'
    $packMissingCache = Join-Path $root 'cache-f'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', $packMissingCache, '-LockPath', $packMissingLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = $null }
    Assert-RunBounded $result 9 'RIPTIDE_NATIVE_PACK MISSING' @('VALIDATE OK', 'RIPTIDE_NATIVE_PACK INSIDE REPO')
    if (-not $result.Output.Contains('-RealDevice requires RIPTIDE_NATIVE_PACK')) {
        throw "Missing-pack refusal did not name the required variable: $($result.Output)"
    }
    if (-not $result.Output.Contains('zero draws')) {
        throw "Missing-pack refusal did not name the zero-draw outcome: $($result.Output)"
    }
    if (Test-Path -LiteralPath $packMissingLock) {
        throw 'Missing-pack refusal created the lock.'
    }
    if (Test-Path -LiteralPath $packMissingCache) {
        throw 'Missing-pack refusal created the cache.'
    }

    # 10. A set -RealDevice pack path that is not a file is refused before the
    #     lock: a moved or mistyped pack would otherwise repeat the zero-draw run.
    $packGoneLock = Join-Path $packDir 'gone-pack.lock'
    $packGoneCache = Join-Path $root 'cache-g'
    $packGonePath = Join-Path $root 'missing-pack.hsh'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', $packGoneCache, '-LockPath', $packGoneLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = $packGonePath }
    Assert-RunBounded $result 9 'RIPTIDE_NATIVE_PACK not found' @('VALIDATE OK', 'RIPTIDE_NATIVE_PACK INSIDE REPO')
    if (-not $result.Output.Contains($packGonePath)) {
        throw "Missing-pack-file refusal did not name the path: $($result.Output)"
    }
    if (Test-Path -LiteralPath $packGoneLock) {
        throw 'Missing-pack-file refusal created the lock.'
    }
    if (Test-Path -LiteralPath $packGoneCache) {
        throw 'Missing-pack-file refusal created the cache.'
    }

    # 11. With an existing RIPTIDE_NATIVE_PACK, -RealDevice validation passes
    #     and releases the lock.
    $packSetLock = Join-Path $packDir 'set-pack.lock'
    $packSetCache = Join-Path $root 'cache-h'
    $packPath = Join-Path $root 'test-pack.hsh'
    Set-Content -LiteralPath $packPath -Value 'synthetic pack placeholder' -Encoding ascii
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', $packSetCache, '-LockPath', $packSetLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = $packPath }
    Assert-RunBounded $result 0 'VALIDATE OK' @('RIPTIDE_NATIVE_PACK MISSING', 'RIPTIDE_NATIVE_PACK not found', 'RIPTIDE_NATIVE_PACK INSIDE REPO')
    if (Test-Path -LiteralPath $packSetLock) {
        throw 'Real-device validation left the lock behind.'
    }
    if (Test-Path -LiteralPath $packSetCache) {
        throw 'Real-device validation created the cache.'
    }

    # 12. -ValidateOnly without -RealDevice keeps its current behavior when the
    #     pack is unset: it validates the paths and lock and launches nothing.
    $plainLock = Join-Path $packDir 'plain.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-i'), '-LockPath', $plainLock, '-ValidateOnly') -Environment @{ RIPTIDE_NATIVE_PACK = $null }
    Assert-RunBounded $result 0 'VALIDATE OK' @('RIPTIDE_NATIVE_PACK MISSING', 'RIPTIDE_NATIVE_PACK not found', 'RIPTIDE_NATIVE_PACK INSIDE REPO')
    if (Test-Path -LiteralPath $plainLock) {
        throw 'Plain ValidateOnly left the lock behind.'
    }

    # 13. A relative shader-dump path inside the repository resolves against the
    #     repository root and is refused by name before the lock: the dumped
    #     containers are game-derived and must not land in the tree.
    $dumpLockDir = Join-Path $root 'dump-lock'
    New-Item -ItemType Directory -Path $dumpLockDir -Force | Out-Null
    $insideDumpRelative = 'target\run-bounded-dump-' + [guid]::NewGuid().ToString('N')
    $insideDumpFull = Join-Path $repo $insideDumpRelative
    $insideLock = Join-Path $dumpLockDir 'inside.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-j'), '-LockPath', $insideLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = $insideDumpRelative }
    Assert-RunBounded $result 8 'RIPTIDE_SHADER_DUMP INSIDE REPO' @('VALIDATE OK')
    if (-not $result.Output.Contains($repo)) {
        throw "Inside-repo dump refusal did not name the repository: $($result.Output)"
    }
    if (-not $result.Output.Contains('game-derived')) {
        throw "Inside-repo dump refusal did not say why: $($result.Output)"
    }
    if (Test-Path -LiteralPath $insideLock) {
        throw 'Inside-repo dump refusal took the lock.'
    }
    if (Test-Path -LiteralPath $insideDumpFull) {
        throw 'Inside-repo dump refusal created the dump directory.'
    }

    # 14. An absolute shader-dump path inside the repository is refused the
    #     same way, before the lock.
    $insideAbsolute = Join-Path $repo ('target\run-bounded-dump-' + [guid]::NewGuid().ToString('N'))
    $insideAbsoluteLock = Join-Path $dumpLockDir 'inside-absolute.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-k'), '-LockPath', $insideAbsoluteLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = $insideAbsolute }
    Assert-RunBounded $result 8 'RIPTIDE_SHADER_DUMP INSIDE REPO' @('VALIDATE OK')
    if (Test-Path -LiteralPath $insideAbsoluteLock) {
        throw 'Absolute inside-repo dump refusal took the lock.'
    }
    if (Test-Path -LiteralPath $insideAbsolute) {
        throw 'Absolute inside-repo dump refusal created the dump directory.'
    }

    # 15. A shader-dump path outside the repository is accepted without a
    #     refusal. The path shares the repository's prefix but is a sibling,
    #     so a plain prefix check must not refuse it.
    $outsideDump = $repo + '-dump-' + [guid]::NewGuid().ToString('N')
    $outsideLock = Join-Path $dumpLockDir 'outside.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-l'), '-LockPath', $outsideLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = $outsideDump }
    Assert-RunBounded $result 0 'VALIDATE OK' @('RIPTIDE_SHADER_DUMP INSIDE REPO')
    if (Test-Path -LiteralPath $outsideLock) {
        throw 'Outside dump validation left the lock behind.'
    }
    if (Test-Path -LiteralPath $outsideDump) {
        throw 'Outside dump validation created the dump directory.'
    }

    # 16. With RIPTIDE_SHADER_DUMP unset, validation is unchanged.
    $unsetLock = Join-Path $dumpLockDir 'unset.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-m'), '-LockPath', $unsetLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = $null }
    Assert-RunBounded $result 0 'VALIDATE OK' @('RIPTIDE_SHADER_DUMP INSIDE REPO')
    if (Test-Path -LiteralPath $unsetLock) {
        throw 'Unset dump validation left the lock behind.'
    }

    # 17. A relative native-pack path inside the repository resolves against
    #     the repository root and is refused by name before the lock: the pack
    #     holds game-derived bytes and must not land in the tree.
    $insidePackRelative = 'target\run-bounded-pack-' + [guid]::NewGuid().ToString('N') + '.hsh'
    $insidePackFull = Join-Path $repo $insidePackRelative
    $repoPackArtifacts += $insidePackFull
    New-Item -ItemType Directory -Path (Split-Path -Parent $insidePackFull) -Force | Out-Null
    Set-Content -LiteralPath $insidePackFull -Value 'synthetic pack placeholder' -Encoding ascii
    $insidePackLock = Join-Path $packDir 'inside-pack.lock'
    $insidePackCache = Join-Path $root 'cache-n'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', $insidePackCache, '-LockPath', $insidePackLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = $insidePackRelative }
    Assert-RunBounded $result 8 'RIPTIDE_NATIVE_PACK INSIDE REPO' @('VALIDATE OK')
    if (-not $result.Output.Contains($repo)) {
        throw "Inside-repo pack refusal did not name the repository: $($result.Output)"
    }
    if (-not $result.Output.Contains('game-derived')) {
        throw "Inside-repo pack refusal did not say why: $($result.Output)"
    }
    if (Test-Path -LiteralPath $insidePackLock) {
        throw 'Inside-repo pack refusal took the lock.'
    }
    if (Test-Path -LiteralPath $insidePackCache) {
        throw 'Inside-repo pack refusal created the cache.'
    }

    # 18. An absolute native-pack path inside the repository is refused the
    #     same way, before the lock.
    $insidePackAbsolute = Join-Path $repo ('target\run-bounded-pack-' + [guid]::NewGuid().ToString('N') + '.hsh')
    $repoPackArtifacts += $insidePackAbsolute
    Set-Content -LiteralPath $insidePackAbsolute -Value 'synthetic pack placeholder' -Encoding ascii
    $insidePackAbsoluteLock = Join-Path $packDir 'inside-pack-absolute.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-o'), '-LockPath', $insidePackAbsoluteLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = $insidePackAbsolute }
    Assert-RunBounded $result 8 'RIPTIDE_NATIVE_PACK INSIDE REPO' @('VALIDATE OK')
    if (Test-Path -LiteralPath $insidePackAbsoluteLock) {
        throw 'Absolute inside-repo pack refusal took the lock.'
    }

    # 19. The repository root itself is refused as a pack path before the lock.
    $packRootLock = Join-Path $packDir 'pack-root.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-p'), '-LockPath', $packRootLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = $repo }
    Assert-RunBounded $result 8 'RIPTIDE_NATIVE_PACK INSIDE REPO' @('VALIDATE OK')
    if (-not $result.Output.Contains($repo)) {
        throw "Repository-root pack refusal did not name the repository: $($result.Output)"
    }
    if (Test-Path -LiteralPath $packRootLock) {
        throw 'Repository-root pack refusal took the lock.'
    }

    # 19b. An extended-length \\?\ path to the same in-repo pack is refused.
    $extendedPackLock = Join-Path $packDir 'extended-pack.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-p2'), '-LockPath', $extendedPackLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = ('\\?\' + $insidePackAbsolute) }
    Assert-RunBounded $result 8 'RIPTIDE_NATIVE_PACK INSIDE REPO' @('VALIDATE OK')
    if (Test-Path -LiteralPath $extendedPackLock) {
        throw 'Extended-length inside-repo pack refusal took the lock.'
    }

    # 20. A relative pack path is resolved from the repository root and
    #     forwarded as that absolute path: from <repo>\tools the same relative
    #     path would otherwise resolve inside the checkout at launch.
    $outsideRoot = Join-Path (Split-Path -Parent $repo) ('run-bounded-outside-' + [guid]::NewGuid().ToString('N'))
    $outsideRoots += $outsideRoot
    New-Item -ItemType Directory -Path $outsideRoot -Force | Out-Null
    $outsidePack = Join-Path $outsideRoot 'pack.hsh'
    Set-Content -LiteralPath $outsidePack -Value 'synthetic pack placeholder' -Encoding ascii
    $outsidePackFull = [IO.Path]::GetFullPath($outsidePack)
    $outsidePackRelative = '..\' + (Split-Path -Leaf $outsideRoot) + '\pack.hsh'
    $launchBaseLock = Join-Path $packDir 'launch-base-pack.lock'
    $result = Invoke-RunBounded -WorkingDirectory (Join-Path $repo 'tools') -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-q'), '-LockPath', $launchBaseLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = $outsidePackRelative }
    Assert-RunBounded $result 0 'VALIDATE OK'
    if (-not $result.Output.Contains("pack=$outsidePackFull")) {
        throw "Launch-base pack check did not forward the resolved path: $($result.Output)"
    }
    if (Test-Path -LiteralPath $launchBaseLock) {
        throw 'Launch-base pack validation left the lock behind.'
    }

    # 21. The shader dump uses the same base: a relative path that is outside
    #     from the repository root is forwarded absolute, so it stays outside
    #     when launched from <repo>\tools.
    $outsideDump = Join-Path $outsideRoot 'dump'
    $outsideDumpFull = [IO.Path]::GetFullPath($outsideDump)
    $outsideDumpRelative = '..\' + (Split-Path -Leaf $outsideRoot) + '\dump'
    $launchBaseDumpLock = Join-Path $packDir 'launch-base-dump.lock'
    $result = Invoke-RunBounded -WorkingDirectory (Join-Path $repo 'tools') -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-r'), '-LockPath', $launchBaseDumpLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = $outsideDumpRelative }
    Assert-RunBounded $result 0 'VALIDATE OK'
    if (-not $result.Output.Contains("dump=$outsideDumpFull")) {
        throw "Launch-base dump check did not forward the resolved path: $($result.Output)"
    }
    if (Test-Path -LiteralPath $launchBaseDumpLock) {
        throw 'Launch-base dump validation left the lock behind.'
    }

    # 22. From <repo>\tools, a relative pack path that is in the checkout is
    #     still refused before the lock.
    $toolsPackName = 'run-bounded-pack-' + [guid]::NewGuid().ToString('N') + '.hsh'
    $toolsPack = Join-Path $repo ('tools\' + $toolsPackName)
    $repoPackArtifacts += $toolsPack
    Set-Content -LiteralPath $toolsPack -Value 'synthetic pack placeholder' -Encoding ascii
    $toolsPackLock = Join-Path $packDir 'tools-pack.lock'
    $result = Invoke-RunBounded -WorkingDirectory (Join-Path $repo 'tools') -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-s'), '-LockPath', $toolsPackLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = ('tools\' + $toolsPackName) }
    Assert-RunBounded $result 8 'RIPTIDE_NATIVE_PACK INSIDE REPO' @('VALIDATE OK')
    if (Test-Path -LiteralPath $toolsPackLock) {
        throw 'Tools-side inside-repo pack refusal took the lock.'
    }

    # 23. A cache sibling that shares the repository's prefix is outside the
    #     checkout and must be accepted; the cache check is separator-aware.
    $siblingCache = $repo + '-cache'
    if (Test-Path -LiteralPath $siblingCache) {
        throw "Cache sibling already exists: $siblingCache"
    }
    $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', $siblingCache, '-LockPath', $validLock, '-ValidateOnly')
    Assert-RunBounded $result 0 'VALIDATE OK' @('CACHE INSIDE REPO')
    if (Test-Path -LiteralPath $siblingCache) {
        throw 'Sibling cache validation created the cache.'
    }

    # 23b. The direct child <repo>\cache stays refused; the trailing separator
    #      only accepts siblings.
    $directChildCache = Join-Path $repo 'cache'
    $directChildExisted = Test-Path -LiteralPath $directChildCache
    $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', $directChildCache, '-LockPath', $missingLock, '-ValidateOnly')
    Assert-RunBounded $result 8 'CACHE INSIDE REPO'
    if (-not $directChildExisted -and (Test-Path -LiteralPath $directChildCache)) {
        throw 'Direct-child cache refusal created the cache.'
    }

    # 24. Cache aliases that resolve into the checkout are refused before the
    #     lock: extended-length, UNC/localhost, junction and subst forms.
    $cacheAliasPaths = @(
        @{ Name = 'extended-length'; Path = '\\?\' + $repo + '\target\cache' },
        @{ Name = 'extended UNC localhost'; Path = '\\?\UNC\localhost\' + $repoDrive.TrimEnd(':') + '$' + $repoTail + '\target\cache' },
        @{ Name = 'forward-slash extended UNC localhost'; Path = '//?/UNC/localhost/' + $repoDrive.TrimEnd(':') + '$' + $repoTail.Replace('\', '/') + '/target/cache' },
        @{ Name = 'UNC localhost'; Path = '\\localhost\' + $repoDrive.TrimEnd(':') + '$' + $repoTail + '\target\cache' },
        @{ Name = 'local machine UNC'; Path = '\\' + $machineName + '\' + $repoDrive.TrimEnd(':') + '$' + $repoTail + '\target\cache' },
        @{ Name = 'local interface UNC'; Path = '\\' + $localIp + '\' + $repoDrive.TrimEnd(':') + '$' + $repoTail + '\target\cache' },
        @{ Name = 'mapped local admin share'; Path = $mappedDrive + '\' + $repoTail.TrimStart('\') + '\target\cache' },
        @{ Name = 'junction'; Path = Join-Path $repoJunction 'target\cache' },
        @{ Name = 'subst'; Path = $substDrive + '\target\cache' }
    )
    foreach ($alias in $cacheAliasPaths) {
        $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', $alias.Path, '-LockPath', $missingLock, '-ValidateOnly')
        try {
            Assert-RunBounded $result 8 'CACHE INSIDE REPO' @('VALIDATE OK')
        } catch {
            throw "$($alias.Name) cache alias: $($_.Exception.Message)"
        }
        if (Test-Path -LiteralPath $alias.Path) {
            throw "$($alias.Name) cache alias created the cache."
        }
    }

    # 25. An extended-length outside cache is accepted and forwarded without
    #     the prefix.
    $outsideAliasCache = Join-Path $root 'cache-extended-alias'
    $result = Invoke-RunBounded @('-Exe', $exe, '-Cache', ('\\?\' + $outsideAliasCache), '-LockPath', $validLock, '-ValidateOnly')
    Assert-RunBounded $result 0 'VALIDATE OK' @('CACHE INSIDE REPO')
    if ($result.Output.Contains('cache=\\?\')) {
        throw "Extended-length outside cache kept the prefix: $($result.Output)"
    }
    if (-not $result.Output.Contains('cache-extended-alias')) {
        throw "Extended-length outside cache was not named: $($result.Output)"
    }

    # 26. Shader-dump aliases that resolve into the checkout are refused before
    #     the lock: extended-length, UNC/localhost, junction and subst forms.
    $aliasDumpName = 'target\run-bounded-dump-' + [guid]::NewGuid().ToString('N')
    $aliasDumpLocal = Join-Path $repo $aliasDumpName
    $driveLetter = $repoDrive.TrimEnd(':')
    $dumpAliasPaths = @(
        @{ Name = 'extended-length'; Path = '\\?\' + $aliasDumpLocal },
        @{ Name = 'extended UNC localhost'; Path = '\\?\UNC\localhost\' + $driveLetter + '$' + $repoTail + '\' + $aliasDumpName },
        @{ Name = 'forward-slash extended UNC localhost'; Path = '//?/UNC/localhost/' + $driveLetter + '$' + $repoTail.Replace('\', '/') + '/' + $aliasDumpName.Replace('\', '/') },
        @{ Name = 'UNC localhost'; Path = '\\localhost\' + $driveLetter + '$' + $repoTail + '\' + $aliasDumpName },
        @{ Name = 'local machine UNC'; Path = '\\' + $machineName + '\' + $driveLetter + '$' + $repoTail + '\' + $aliasDumpName },
        @{ Name = 'local interface UNC'; Path = '\\' + $localIp + '\' + $driveLetter + '$' + $repoTail + '\' + $aliasDumpName },
        @{ Name = 'mapped local admin share'; Path = $mappedDrive + '\' + $repoTail.TrimStart('\') + '\' + $aliasDumpName },
        @{ Name = 'junction'; Path = Join-Path $repoJunction $aliasDumpName },
        @{ Name = 'subst'; Path = $substDrive + '\' + $aliasDumpName }
    )
    foreach ($alias in $dumpAliasPaths) {
        $aliasLock = Join-Path $dumpLockDir ('alias-' + [guid]::NewGuid().ToString('N') + '.lock')
        $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-alias-dump'), '-LockPath', $aliasLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = $alias.Path }
        try {
            Assert-RunBounded $result 8 'RIPTIDE_SHADER_DUMP INSIDE REPO' @('VALIDATE OK')
        } catch {
            throw "$($alias.Name) dump alias: $($_.Exception.Message)"
        }
        if (Test-Path -LiteralPath $aliasLock) {
            throw "$($alias.Name) dump alias took the lock."
        }
    }
    if (Test-Path -LiteralPath $aliasDumpLocal) {
        throw 'Dump alias refusal created the dump directory.'
    }

    # 27. A drive-relative dump path resolves against the process's directory
    #     on that drive; from the repository it names the same in-repo path.
    $driveRelativeDump = $repoDrive + $aliasDumpName
    $driveRelativeLock = Join-Path $dumpLockDir 'drive-relative.lock'
    $result = Invoke-RunBounded -WorkingDirectory $repo -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-drive-relative'), '-LockPath', $driveRelativeLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = $driveRelativeDump }
    Assert-RunBounded $result 8 'RIPTIDE_SHADER_DUMP INSIDE REPO' @('VALIDATE OK')
    if (Test-Path -LiteralPath $driveRelativeLock) {
        throw 'Drive-relative dump refusal took the lock.'
    }

    # 28. Outside dump aliases behave like outside paths and are forwarded as
    #     canonical paths: extended-length, junction and UNC localhost.
    $outsideAliasDump = Join-Path $outsideRoot 'dump-extended-alias'
    $extendedOutsideLock = Join-Path $dumpLockDir 'outside-extended.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-t'), '-LockPath', $extendedOutsideLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = ('\\?\' + $outsideAliasDump) }
    Assert-RunBounded $result 0 'VALIDATE OK' @('RIPTIDE_SHADER_DUMP INSIDE REPO')
    if (-not $result.Output.Contains("dump=$outsideAliasDump")) {
        throw "Extended-length outside dump was not canonicalized: $($result.Output)"
    }
    $outsideJunction = Join-Path $root 'outside-junction'
    New-Item -ItemType Junction -Path $outsideJunction -Target $outsideRoot | Out-Null
    $junctionOutsideDump = Join-Path $outsideRoot 'dump-junction-alias'
    $junctionOutsideLock = Join-Path $dumpLockDir 'outside-junction.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-u'), '-LockPath', $junctionOutsideLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = (Join-Path $outsideJunction 'dump-junction-alias') }
    Assert-RunBounded $result 0 'VALIDATE OK' @('RIPTIDE_SHADER_DUMP INSIDE REPO')
    if (-not $result.Output.Contains("dump=$junctionOutsideDump")) {
        throw "Junction outside dump was not canonicalized: $($result.Output)"
    }
    $uncOutsideDump = '\\localhost\' + $driveLetter + '$' + $outsideAliasDump.Substring(2)
    $uncOutsideLock = Join-Path $dumpLockDir 'outside-unc.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-v'), '-LockPath', $uncOutsideLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = $uncOutsideDump }
    Assert-RunBounded $result 0 'VALIDATE OK' @('RIPTIDE_SHADER_DUMP INSIDE REPO')
    if (-not $result.Output.Contains("dump=$outsideAliasDump")) {
        throw "UNC localhost outside dump was not canonicalized: $($result.Output)"
    }

    # 28b. A remote UNC share is outside the checkout and passes through
    #      without the guard opening the network path.
    $remoteUncDump = '\\server.invalid\share\dump'
    $remoteUncLock = Join-Path $dumpLockDir 'outside-remote-unc.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-v2'), '-LockPath', $remoteUncLock, '-ValidateOnly') -Environment @{ RIPTIDE_SHADER_DUMP = $remoteUncDump }
    Assert-RunBounded $result 0 'VALIDATE OK' @('RIPTIDE_SHADER_DUMP INSIDE REPO')
    if (-not $result.Output.Contains("dump=$remoteUncDump")) {
        throw "Remote UNC outside dump was rewritten: $($result.Output)"
    }

    # 29. Native-pack aliases that resolve into the checkout are refused before
    #     the lock.
    $aliasPackName = 'target\run-bounded-pack-' + [guid]::NewGuid().ToString('N') + '.hsh'
    $aliasPackLocal = Join-Path $repo $aliasPackName
    $repoPackArtifacts += $aliasPackLocal
    $packAliasPaths = @(
        @{ Name = 'extended UNC localhost'; Path = '\\?\UNC\localhost\' + $driveLetter + '$' + $repoTail + '\' + $aliasPackName },
        @{ Name = 'UNC localhost'; Path = '\\localhost\' + $driveLetter + '$' + $repoTail + '\' + $aliasPackName },
        @{ Name = 'local interface UNC'; Path = '\\' + $localIp + '\' + $driveLetter + '$' + $repoTail + '\' + $aliasPackName },
        @{ Name = 'mapped local admin share'; Path = $mappedDrive + '\' + $repoTail.TrimStart('\') + '\' + $aliasPackName },
        @{ Name = 'junction'; Path = Join-Path $repoJunction $aliasPackName },
        @{ Name = 'subst'; Path = $substDrive + '\' + $aliasPackName }
    )
    foreach ($alias in $packAliasPaths) {
        $aliasPackLock = Join-Path $packDir ('alias-' + [guid]::NewGuid().ToString('N') + '.lock')
        $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-alias-pack'), '-LockPath', $aliasPackLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = $alias.Path }
        try {
            Assert-RunBounded $result 8 'RIPTIDE_NATIVE_PACK INSIDE REPO' @('VALIDATE OK')
        } catch {
            throw "$($alias.Name) pack alias: $($_.Exception.Message)"
        }
        if (Test-Path -LiteralPath $aliasPackLock) {
            throw "$($alias.Name) pack alias took the lock."
        }
    }
    if (Test-Path -LiteralPath $aliasPackLocal) {
        throw 'Pack alias refusal created the pack file.'
    }

    # 30. An extended-length outside pack is accepted and forwarded without the
    #     prefix.
    $outsideAliasPack = Join-Path $outsideRoot 'pack-extended-alias.hsh'
    Set-Content -LiteralPath $outsideAliasPack -Value 'synthetic pack placeholder' -Encoding ascii
    $outsideAliasPackFull = [IO.Path]::GetFullPath($outsideAliasPack)
    $outsideAliasPackLock = Join-Path $packDir 'outside-extended-pack.lock'
    $result = Invoke-RunBounded -Arguments @('-Exe', $exe, '-Cache', (Join-Path $root 'cache-w'), '-LockPath', $outsideAliasPackLock, '-ValidateOnly', '-RealDevice') -Environment @{ RIPTIDE_NATIVE_PACK = ('\\?\' + $outsideAliasPack) }
    Assert-RunBounded $result 0 'VALIDATE OK' @('RIPTIDE_NATIVE_PACK INSIDE REPO')
    if (-not $result.Output.Contains("pack=$outsideAliasPackFull")) {
        throw "Extended-length outside pack was not canonicalized: $($result.Output)"
    }

    Write-Output 'PASS run-bounded self-test'
    exit 0
} finally {
    if ($null -ne $mappedDrive) {
        & cmd.exe /c net use $mappedDrive /delete /y 2>$null | Out-Null
    }
    if ($null -ne $substDrive) {
        & cmd.exe /c subst $substDrive /D 2>$null | Out-Null
    }
    foreach ($junction in @($repoJunction, $outsideJunction)) {
        if ($null -ne $junction -and (Test-Path -LiteralPath $junction)) {
            try {
                [IO.Directory]::Delete($junction)
            } catch {
                & cmd.exe /c rmdir "$junction" 2>$null | Out-Null
            }
        }
    }
    if (Test-Path -LiteralPath $root) {
        Remove-Item -LiteralPath $root -Recurse -Force
    }
    if (Test-Path -LiteralPath $repoRelativeLock) {
        Remove-Item -LiteralPath $repoRelativeLock -Force
    }
    foreach ($artifact in $repoPackArtifacts) {
        if (Test-Path -LiteralPath $artifact) {
            Remove-Item -LiteralPath $artifact -Force
        }
    }
    foreach ($outside in $outsideRoots) {
        if (Test-Path -LiteralPath $outside) {
            Remove-Item -LiteralPath $outside -Recurse -Force
        }
    }
}
