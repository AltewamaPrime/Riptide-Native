<#
.SYNOPSIS
Checks docs/evidence markdown files for the required evidence fields.

.DESCRIPTION
Default (compatibility) mode accepts the forms this repository already uses:

  date    : YYYY-MM-DD in the path, the first heading, or a Date: line;
  command : a Command: line, a non-empty fenced block, or inline code with a command;
  result  : a Result: line, a Result heading, or an explicit success token.

-Strict enforces the contract in docs/evidence/README.md instead:

  date    : YYYY-MM-DD in the path or the first heading; when both carry a
            date they must agree;
  host    : a Host: line;
  command : a Command: line and a non-empty fenced block;
  result  : a Result: line or a Result heading.

In strict mode, an existing header-allowlist.txt next to the entries
grandfathers files that predate the contract and are still missing at least one
field. A listed file passes while it remains incomplete. It fails as a stale
entry once it has all four fields, so the list can only shrink. An unlisted file
that is missing a field always fails. A date mismatch is never grandfathered.
-WriteAllowlist regenerates the list from the current tree.

The allowlist is UTF-8 without BOM with LF line endings. It holds one
repo-relative path per line, using forward slashes, sorted ordinal
(case-sensitive), and ends with a newline. It has no comments and no header.

README.md and the generated root INDEX.md are skipped: they are not evidence entries.

.PARAMETER Path
Directory to scan. Defaults to ../docs/evidence relative to this script.

.PARAMETER Strict
Use the strict README contract instead of the compatibility checks.

.PARAMETER Changed
Only check evidence files added or modified since this git revision. The evidence
path must be inside a git repository; unchanged legacy notes are left alone.

.PARAMETER Check
Run the check. This is the default behavior; the switch is accepted so a
workflow can spell out the mode, like tools/evidence-index.ps1 -Check.

.PARAMETER WriteAllowlist
Write header-allowlist.txt from the current tree and exit. The evidence
directory must be inside a git repository so the entries can be repo-relative.
Cannot be combined with -Changed.

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed origin/master -Strict

.EXAMPLE
pwsh -NoProfile -File tools/evidence-check.ps1 -WriteAllowlist
#>
[CmdletBinding()]
param(
    [string]$Path = '',
    [switch]$Strict,
    [string]$Changed = '',
    [switch]$Check,
    [switch]$WriteAllowlist
)

$ErrorActionPreference = 'Stop'

# Windows PowerShell 5.1 raises a terminating NativeCommandError when native stderr is
# redirected while the preference is Stop. Capture it to a temp file under a local
# Continue preference so the caller can still read $LASTEXITCODE and name the failure.
function Invoke-GitCapture {
    param(
        [string]$Repository,
        [string[]]$Arguments
    )

    $stderrPath = [System.IO.Path]::GetTempFileName()
    $previousPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $stdout = @(& git -C $Repository @Arguments 2> $stderrPath)
        $exitCode = $LASTEXITCODE
        [pscustomobject]@{
            Output = $stdout
            Error = [System.IO.File]::ReadAllText($stderrPath)
            ExitCode = $exitCode
        }
    } finally {
        $ErrorActionPreference = $previousPreference
        Remove-Item -LiteralPath $stderrPath -Force -ErrorAction SilentlyContinue
    }
}

function Get-RepoRoot {
    param([string]$Repository)

    $resolved = Invoke-GitCapture -Repository $Repository -Arguments @('rev-parse', '--show-toplevel')
    if ($resolved.ExitCode -eq 0 -and $resolved.Output) {
        return ($resolved.Output | Select-Object -First 1).Trim()
    }
    return ''
}

if ([string]::IsNullOrWhiteSpace($Path)) {
    $Path = Join-Path (Split-Path -Parent $PSScriptRoot) 'docs/evidence'
}

if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
    Write-Output ("error: not a directory: {0}" -f $Path)
    exit 2
}

if ($WriteAllowlist -and $Changed) {
    Write-Output 'error: -WriteAllowlist cannot be combined with -Changed'
    exit 2
}

$root = (Resolve-Path -LiteralPath $Path).ProviderPath
$index = Join-Path $root 'INDEX.md'
$allowlistPath = Join-Path $root 'header-allowlist.txt'
$files = @(
    Get-ChildItem -LiteralPath $root -Recurse -Filter '*.md' -File -ErrorAction Stop |
        Where-Object { $_.Name -ine 'README.md' -and $_.FullName -ine $index } |
        Sort-Object FullName
)

$datePattern = '\d{4}-\d{2}-\d{2}'
$dateHeaderPattern = '(?im)^\s*(?:[-*]\s*)?date\s*:'
$hostHeaderPattern = '(?im)^\s*(?:[-*]\s*)?host\s*:'
$commandHeaderPattern = '(?im)^\s*(?:[-*]\s*)?command\s*:'
$resultHeaderPattern = '(?im)^\s*(?:[-*]\s*)?result\s*:'
$resultHeadingPattern = '(?im)^\s*#{1,6}\s*(?:result|first failure|conclusion)\b'
$resultValuePattern = '(?im)^\s*(?:[-*]\s*)?result\s*(?::|->|=)'
$fencePattern = '(?ms)^```[^\r\n]*\r?\n(?<body>.*?)^```'
$inlineCommandPattern = '(?i)`[^`\r\n]*(?:cargo|python3?|pwsh|powershell|bash|gh\s|git\s|objdump|rabin2|dumpbin|nix\s)[^`\r\n]*`'
$successPattern = '(?i)\b(?:pass(?:ed|es)?|success(?:ful(?:ly)?)?|succeeded|ok|S_OK|exit\s*0|0\s+failed|accepted|works|conclusion|verified|confirmed|clean)\b'

function Get-RelativePath {
    param(
        [string]$Root,
        [string]$Full
    )

    $separator = [System.IO.Path]::DirectorySeparatorChar
    $rootFull = [System.IO.Path]::GetFullPath($Root).TrimEnd($separator, [System.IO.Path]::AltDirectorySeparatorChar)
    $fileFull = [System.IO.Path]::GetFullPath($Full)
    if ($fileFull.StartsWith($rootFull + $separator, [System.StringComparison]::OrdinalIgnoreCase)) {
        return $fileFull.Substring($rootFull.Length + 1).Replace('\', '/')
    }
    return $fileFull.Replace('\', '/')
}

function Get-RepoRelativePath {
    param(
        [string]$RepoRoot,
        [string]$Full
    )

    $separator = [System.IO.Path]::DirectorySeparatorChar
    $repoFull = [System.IO.Path]::GetFullPath($RepoRoot).TrimEnd($separator, [System.IO.Path]::AltDirectorySeparatorChar)
    $fileFull = [System.IO.Path]::GetFullPath($Full)
    if ($fileFull.StartsWith($repoFull + $separator, [System.StringComparison]::OrdinalIgnoreCase)) {
        return $fileFull.Substring($repoFull.Length + 1).Replace('\', '/')
    }
    return ''
}

function Get-EvidenceState {
    param(
        [string]$Text,
        [string]$Relative,
        [switch]$Strict
    )

    $lines = $Text -split "\r?\n"
    $heading = $lines | Where-Object { $_ -match '^\s*#' } | Select-Object -First 1

    $pathDate = [regex]::Match($Relative, $datePattern).Value
    $headingDate = ''
    if ($heading) {
        $headingDate = [regex]::Match($heading, $datePattern).Value
    }
    $hasDate = [bool]($pathDate -or $headingDate)
    if (-not $Strict -and -not $hasDate) {
        foreach ($line in $lines) {
            if ($line -match $dateHeaderPattern -and $line -match $datePattern) {
                $hasDate = $true
                break
            }
        }
    }

    $dateMismatch = ''
    if ($Strict -and $pathDate -and $headingDate -and $pathDate -ne $headingDate) {
        $dateMismatch = "path $pathDate, heading $headingDate"
    }

    $hasCommandHeader = $Text -match $commandHeaderPattern
    $hasHost = $Text -match $hostHeaderPattern
    $hasFence = $false
    foreach ($match in [regex]::Matches($Text, $fencePattern)) {
        if ($match.Groups['body'].Value.Trim().Length -gt 0) {
            $hasFence = $true
            break
        }
    }
    $hasInlineCommand = $Text -match $inlineCommandPattern

    if ($Strict) {
        $hasCommand = $hasCommandHeader -and $hasFence
        $hasResult = ($Text -match $resultHeaderPattern) -or ($Text -match $resultHeadingPattern)
    } else {
        $hasCommand = $hasCommandHeader -or $hasFence -or $hasInlineCommand
        $hasResult = ($Text -match $resultHeaderPattern) -or
            ($Text -match $resultHeadingPattern) -or
            ($Text -match $resultValuePattern) -or
            ($Text -match $successPattern)
    }

    $missing = New-Object System.Collections.Generic.List[string]
    if (-not $hasDate) { $missing.Add('missing date') }
    if ($Strict -and -not $hasHost) { $missing.Add('missing host') }
    if (-not $hasCommand) { $missing.Add('missing command') }
    if (-not $hasResult) { $missing.Add('missing result') }

    [pscustomobject]@{
        Missing = $missing
        DateMismatch = $dateMismatch
    }
}

if ($WriteAllowlist) {
    $repoRoot = Get-RepoRoot -Repository $root
    if (-not $repoRoot) {
        Write-Output ("error: -WriteAllowlist needs {0} inside a git repository" -f $root)
        exit 2
    }

    $entrySet = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::Ordinal)
    foreach ($file in $files) {
        $text = [System.IO.File]::ReadAllText($file.FullName)
        $relative = Get-RelativePath -Root $root -Full $file.FullName
        $state = Get-EvidenceState -Text $text -Relative $relative -Strict
        if ($state.Missing.Count -eq 0) { continue }
        $entry = Get-RepoRelativePath -RepoRoot $repoRoot -Full $file.FullName
        if ($entry) { [void]$entrySet.Add($entry) }
    }

    [string[]]$entries = @($entrySet)
    [Array]::Sort($entries, [System.StringComparer]::Ordinal)
    $content = ''
    if ($entries.Count -gt 0) {
        $content = ($entries -join "`n") + "`n"
    }
    [System.IO.File]::WriteAllBytes($allowlistPath, ([System.Text.UTF8Encoding]::new($false)).GetBytes($content))
    $display = Get-RepoRelativePath -RepoRoot $repoRoot -Full $allowlistPath
    if (-not $display) { $display = $allowlistPath }
    Write-Output ("wrote {0} ({1} entries)" -f $display, $entries.Count)
    exit 0
}

$repoRoot = ''
$allowlistEntries = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
$allowlistActive = $false
if ($Strict -and (Test-Path -LiteralPath $allowlistPath -PathType Leaf)) {
    $repoRoot = Get-RepoRoot -Repository $root
    if (-not $repoRoot) {
        Write-Output ("error: {0} needs to be inside a git repository" -f $allowlistPath)
        exit 2
    }
    foreach ($line in [System.IO.File]::ReadAllLines($allowlistPath)) {
        $entry = $line.Trim()
        if (-not $entry) { continue }
        $entry = $entry.Replace('\', '/')
        while ($entry.StartsWith('./')) { $entry = $entry.Substring(2) }
        [void]$allowlistEntries.Add($entry)
    }
    $allowlistActive = $true
}

if ($Changed) {
    if (-not $repoRoot) {
        $repoRoot = Get-RepoRoot -Repository $root
    }
    if (-not $repoRoot) {
        Write-Output ("error: -Changed needs {0} inside a git repository" -f $root)
        exit 2
    }
    $diff = Invoke-GitCapture -Repository $repoRoot -Arguments @('diff', '--name-only', '--diff-filter=AMR', ("{0}...HEAD" -f $Changed))
    $changedPaths = @($diff.Output)
    if ($diff.ExitCode -ne 0) {
        Write-Output ("error: git diff against {0} failed" -f $Changed)
        exit 2
    }
    $changedFiles = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($relativePath in $changedPaths) {
        if ([string]::IsNullOrWhiteSpace($relativePath)) { continue }
        [void]$changedFiles.Add([System.IO.Path]::GetFullPath((Join-Path $repoRoot $relativePath)))
    }
    $files = @($files | Where-Object { $changedFiles.Contains($_.FullName) })
}

$missingFiles = 0
$staleEntries = 0
$matchedEntries = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
foreach ($file in $files) {
    $text = [System.IO.File]::ReadAllText($file.FullName)
    if ($text.Length -gt 0 -and $text[0] -eq [char]0xFEFF) {
        $text = $text.Substring(1)
    }

    $relative = Get-RelativePath -Root $root -Full $file.FullName
    $state = Get-EvidenceState -Text $text -Relative $relative -Strict:$Strict

    $entry = $relative
    $listed = $false
    if ($allowlistActive) {
        $entry = Get-RepoRelativePath -RepoRoot $repoRoot -Full $file.FullName
        if ($entry) {
            $listed = $allowlistEntries.Contains($entry)
        } else {
            $entry = $relative
        }
        if ($listed) { [void]$matchedEntries.Add($entry) }
    }

    $problems = New-Object System.Collections.Generic.List[string]
    if ($state.Missing.Count -gt 0 -and -not $listed) {
        foreach ($missing in $state.Missing) { $problems.Add($missing) }
    }
    if ($state.DateMismatch) {
        $problems.Add(("date mismatch: {0}" -f $state.DateMismatch))
    }
    if ($listed -and $state.Missing.Count -eq 0) {
        $problems.Add('stale allowlist entry (file has all four fields)')
        $staleEntries++
    }

    if ($problems.Count -gt 0) {
        $missingFiles++
        foreach ($problem in $problems) {
            Write-Output ("{0}: {1}" -f $entry, $problem)
        }
    }
}

if ($allowlistActive -and -not $Changed) {
    foreach ($entry in $allowlistEntries) {
        if ($matchedEntries.Contains($entry)) { continue }
        $missingFiles++
        $staleEntries++
        Write-Output ("{0}: stale allowlist entry (file not found)" -f $entry)
    }
}

$mode = if ($Strict) { 'strict' } else { 'compatibility' }
$scope = if ($Changed) { " (changed since $Changed)" } else { '' }
$summary = "checked {0} evidence files in {1} mode{2}; {3} missing" -f $files.Count, $mode, $scope, $missingFiles
if ($allowlistActive) {
    $summary += "; allowlist {0} entries, {1} stale" -f $allowlistEntries.Count, $staleEntries
}
Write-Output $summary

if ($missingFiles -gt 0) {
    exit 1
}
exit 0
