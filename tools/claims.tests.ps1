<#
.SYNOPSIS
  Offline self-test for tools/claims.ps1 with a temporary fake gh on PATH.

.DESCRIPTION
  The fake gh serves a 32-issue fixture and mirrors gh's 30-issue default when
  --limit is absent, so the test fails on the pre-#817 truncation instead of
  only checking the command line. The table and -Json runs each start from the
  unlabeled fixture: the table proves 32 rows and one label edit, the
  assignee-only claim stays unlabelled, and the -Json run proves a fresh
  title-only claim still yields parseable raw JSON. No network and no real gh
  binary are used.

.EXAMPLE
  pwsh -NoProfile -File tools/claims.tests.ps1
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$script = Join-Path $PSScriptRoot 'claims.ps1'
$hostExe = (Get-Process -Id $PID).Path
$python = $null
foreach ($name in 'python', 'py') {
    $command = Get-Command $name -ErrorAction SilentlyContinue
    if ($command) {
        $python = $command.Source
        break
    }
}
if (-not $python) {
    throw 'Python 3 is required by claims.ps1 and is not on PATH.'
}
$root = Join-Path ([System.IO.Path]::GetTempPath()) ('claims-selftest-' + [guid]::NewGuid().ToString('N'))
$shimDir = Join-Path $root 'bin'
$log = Join-Path $root 'gh.log'
$edits = Join-Path $root 'gh-edits.log'
$marker = Join-Path $root 'label-added'
$unlabeledFixture = Join-Path $root 'issues-unlabeled.json'
$labeledFixture = Join-Path $root 'issues-labeled.json'

$previousPath = $env:PATH
$previousEnv = @{}
foreach ($name in 'GH_FAKE_LOG', 'GH_FAKE_EDITS', 'GH_FAKE_MARKER', 'GH_FAKE_UNLABELED', 'GH_FAKE_LABELED', 'CLAIM_STATE_PYTHON') {
    $previousEnv[$name] = [Environment]::GetEnvironmentVariable($name)
}

function Invoke-Claims {
    param([string[]]$Arguments = @())

    # Capture stdout only. -Json must parse without any repair notice.
    $output = & $hostExe -NoProfile -ExecutionPolicy Bypass -File $script @Arguments | Out-String
    [pscustomobject]@{
        ExitCode = $LASTEXITCODE
        Output = $output
    }
}

function Reset-FakeGh {
    Remove-Item -LiteralPath $marker -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $log -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $edits -Force -ErrorAction SilentlyContinue
}

function Assert-ListCalls {
    $listLines = @(Get-Content -LiteralPath $log -ErrorAction SilentlyContinue | Where-Object { $_ -match '^issue list ' })
    if ($listLines.Count -lt 1) {
        throw 'No gh issue list invocation was logged.'
    }
    foreach ($line in $listLines) {
        if ($line -notmatch '--state open') {
            throw "gh issue list lost --state open: $line"
        }
        if ($line -notmatch '--limit 200') {
            throw "gh issue list did not carry --limit 200: $line"
        }
        if ($line -notmatch '--json number,title,labels,body,assignees') {
            throw "gh issue list lost the JSON field list: $line"
        }
    }
}

function Assert-OneEdit {
    $editLines = @(Get-Content -LiteralPath $edits -ErrorAction SilentlyContinue | Where-Object { $_ })
    if ($editLines.Count -ne 1) {
        throw "Expected exactly one gh issue edit, got $($editLines.Count): $($editLines -join '; ')"
    }
    if ($editLines[0] -ne 'issue edit 131 --add-label claim') {
        throw "Unexpected label edit: $($editLines[0])"
    }
}

try {
    New-Item -ItemType Directory -Path $shimDir -Force | Out-Null

    $issues = @(
        foreach ($number in 101..130) {
            [pscustomobject]@{
                number = $number
                title = "labeled claim $number"
                labels = @([pscustomobject]@{ name = 'claim' })
                assignees = @()
                body = "Owner: @tester`nStatus: active`n"
            }
        }
        [pscustomobject]@{
            number = 131
            title = '[claim] title-only claim 131'
            labels = @()
            assignees = @()
            body = "Owner: @tester`nStatus: active`n"
        }
        [pscustomobject]@{
            number = 132
            title = 'assigned claim 132'
            labels = @()
            assignees = @([pscustomobject]@{ login = 'holder' })
            body = "Owner: @holder`nStatus: active`n"
        }
    )
    $labeled = @(
        foreach ($issue in $issues) {
            [pscustomobject]@{
                number = $issue.number
                title = $issue.title
                labels = @([pscustomobject]@{ name = 'claim' })
                assignees = $issue.assignees
                body = $issue.body
            }
        }
    )
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    [IO.File]::WriteAllText($unlabeledFixture, (ConvertTo-Json -InputObject $issues -Depth 5), $utf8)
    [IO.File]::WriteAllText($labeledFixture, (ConvertTo-Json -InputObject $labeled -Depth 5), $utf8)

    # gh serves 30 rows unless --limit asks for at least the fixture size, like
    # the real 30-issue default. An edit records the new label for later lists.
    $shim = @'
# The real gh is a native binary, so PowerShell joins the comma-separated
# --json list into one argv entry. Normalize the script shim the same way.
$arguments = @(
    foreach ($argument in $args) {
        if ($argument -is [array]) { $argument -join ',' } else { [string]$argument }
    }
)
[IO.File]::AppendAllText($env:GH_FAKE_LOG, (($arguments -join ' ') + "`n"))
if ($arguments.Count -lt 2 -or $arguments[0] -ne 'issue') { exit 1 }
if ($arguments[1] -eq 'edit') {
    [IO.File]::AppendAllText($env:GH_FAKE_EDITS, (($arguments -join ' ') + "`n"))
    [IO.File]::WriteAllText($env:GH_FAKE_MARKER, 'labeled')
    exit 0
}
if ($arguments[1] -ne 'list') { exit 1 }
$limit = 0
for ($i = 2; $i -lt $arguments.Count - 1; $i++) {
    if ($arguments[$i] -eq '--limit') { $limit = [int]$arguments[$i + 1] }
}
$fixture = if (Test-Path -LiteralPath $env:GH_FAKE_MARKER) { $env:GH_FAKE_LABELED } else { $env:GH_FAKE_UNLABELED }
$all = @(Get-Content -LiteralPath $fixture -Raw | ConvertFrom-Json)
# Windows PowerShell 5.1 returns a JSON array as one nested array object.
if ($all.Count -eq 1 -and $all[0] -is [array]) { $all = @($all[0]) }
$take = if ($limit -ge $all.Count) { $all.Count } else { [Math]::Min(30, $all.Count) }
$selected = @($all[0..($take - 1)])
ConvertTo-Json -InputObject $selected -Depth 5
exit 0
'@
    [IO.File]::WriteAllText((Join-Path $shimDir 'gh.ps1'), $shim, $utf8)

    # The shim directory is the whole PATH, so the test cannot reach a real gh.
    # Python is passed by absolute path for the shared claim rule.
    $env:PATH = $shimDir
    $env:CLAIM_STATE_PYTHON = $python
    $env:GH_FAKE_LOG = $log
    $env:GH_FAKE_EDITS = $edits
    $env:GH_FAKE_MARKER = $marker
    $env:GH_FAKE_UNLABELED = $unlabeledFixture
    $env:GH_FAKE_LABELED = $labeledFixture

    # 1. The table lists every claim, including the 31st title-only one and the
    #    32nd assignee-only one, and repairs only the title's label.
    Reset-FakeGh
    $table = Invoke-Claims
    if ($table.ExitCode -ne 0) {
        throw "claims.ps1 exited $($table.ExitCode): $($table.Output)"
    }
    $rows = [regex]::Matches($table.Output, '(?m)^#\d+\s')
    if ($rows.Count -ne 32) {
        throw "Expected 32 claim rows, got $($rows.Count): $($table.Output)"
    }
    foreach ($number in 101..132) {
        if ($table.Output -notmatch ("(?m)^#" + $number + "\s")) {
            throw "Claim #$number is missing from the table: $($table.Output)"
        }
    }
    Assert-ListCalls
    Assert-OneEdit

    # 2. A fresh title-only queue makes -Json return parseable raw JSON with
    #    all 32 issues, not the 30-row default and not a repair notice.
    Reset-FakeGh
    $json = Invoke-Claims @('-Json')
    if ($json.ExitCode -ne 0) {
        throw "claims.ps1 -Json exited $($json.ExitCode): $($json.Output)"
    }
    if (-not $json.Output.TrimStart().StartsWith('[')) {
        throw "claims.ps1 -Json wrote non-JSON to stdout: $($json.Output)"
    }
    $parsed = @($json.Output | ConvertFrom-Json)
    # Windows PowerShell 5.1 returns a JSON array as one nested array object.
    if ($parsed.Count -eq 1 -and $parsed[0] -is [array]) { $parsed = @($parsed[0]) }
    if ($parsed.Count -ne 32) {
        throw "Expected 32 JSON issues, got $($parsed.Count): $($json.Output)"
    }
    Assert-ListCalls
    Assert-OneEdit

    Write-Output 'PASS: claims.ps1 lists all 32 claims, every gh issue list call carries --limit 200 and the assignees field, a fresh title-only queue yields 32 parseable JSON issues, and each run edits exactly one title-only claim.'
} finally {
    $env:PATH = $previousPath
    foreach ($name in $previousEnv.Keys) {
        if ($null -eq $previousEnv[$name]) {
            Remove-Item -LiteralPath ('Env:' + $name) -ErrorAction SilentlyContinue
        } else {
            Set-Item -LiteralPath ('Env:' + $name) -Value $previousEnv[$name]
        }
    }
    Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
}
