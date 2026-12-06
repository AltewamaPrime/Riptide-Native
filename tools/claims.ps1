# Lists the open claim issues: the public "someone is on this" signal.
#
#   powershell -File tools/claims.ps1          # table of open claims
#   powershell -File tools/claims.ps1 -Json    # raw gh JSON
#
# A claim carries the `claim` label, a `[claim] ...` title, or at least one
# assignee. The rule is defined once in tools/claim_state.py, which this tool
# and tools/claim-conflicts.py both use, so they cannot disagree. The tool adds
# the label when the title has the prefix but the label is missing; it never
# labels an assignee-only claim. A claim's body carries Owner, Status, Scope,
# Files, Acceptance, Stop condition and Related. The protocol is pinned in
# issue #12 and documented in PROCESS.md.
param(
    [switch]$Json
)

$ErrorActionPreference = 'Stop'

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    Write-Output 'gh is not on PATH; install GitHub CLI or read issue #12 on the web.'
    exit 2
}

# gh defaults to 30 issues; page past it so a growing claim queue stays visible.
function Get-OpenIssues {
    gh issue list --state open --limit 200 --json number,title,labels,body,assignees
}

$raw = Get-OpenIssues
if ($LASTEXITCODE -ne 0) {
    Write-Output 'gh issue list failed; check `gh auth status` and the repository remote.'
    exit $LASTEXITCODE
}

function LabelNames($issue) {
    @($issue.labels | ForEach-Object { $_.name })
}

function Get-Python {
    if ($env:CLAIM_STATE_PYTHON) { return $env:CLAIM_STATE_PYTHON }
    foreach ($name in 'python', 'py') {
        $command = Get-Command $name -ErrorAction SilentlyContinue
        if ($command) { return $command.Source }
    }
    Write-Output 'python is not on PATH; install Python 3 or set CLAIM_STATE_PYTHON to its executable.'
    exit 2
}

# tools/claim_state.py owns the claim rule; ask it once for the whole queue.
function Get-ClaimStates([string]$Json, [int]$ExpectedCount) {
    $python = Get-Python
    $stateScript = Join-Path $PSScriptRoot 'claim_state.py'
    $previousEncoding = $OutputEncoding
    $OutputEncoding = New-Object System.Text.UTF8Encoding($false)
    try {
        $classified = $Json | & $python $stateScript --classify
    } finally {
        $OutputEncoding = $previousEncoding
    }
    if ($LASTEXITCODE -ne 0) {
        Write-Output 'claim_state.py could not classify the issue list.'
        exit $LASTEXITCODE
    }
    $states = @{}
    $decoded = @($classified | ConvertFrom-Json)
    # Windows PowerShell 5.1 returns a JSON array as one nested array object.
    if ($decoded.Count -eq 1 -and $decoded[0] -is [array]) { $decoded = @($decoded[0]) }
    foreach ($entry in $decoded) {
        $states[[int]$entry.number] = $entry
    }
    if ($states.Count -ne $ExpectedCount) {
        Write-Output 'claim_state.py returned a different issue count than gh did.'
        exit 2
    }
    return $states
}

$parsed = @($raw | ConvertFrom-Json)
# Windows PowerShell 5.1 returns a JSON array as one nested array object.
if ($parsed.Count -eq 1 -and $parsed[0] -is [array]) { $parsed = @($parsed[0]) }
$states = Get-ClaimStates -Json $raw -ExpectedCount $parsed.Count
$claims = @($parsed | Where-Object { $states[[int]$_.number].claimed })

# A title-only claim is still a claim; make the label match the title.
# An assignee-only claim is a claim too, but it gets no label. -Json documents
# raw gh JSON, so keep its stdout parseable even when a title-only claim still
# needs the label repaired.
foreach ($claim in $claims) {
    $state = $states[[int]$claim.number]
    if ((LabelNames $claim) -notcontains 'claim' -and $state.title_claim) {
        try {
            gh issue edit $claim.number --add-label claim | Out-Null
            if (-not $Json) {
                Write-Output "added label 'claim' to #$($claim.number)"
            }
        } catch {
            $message = "could not add label 'claim' to #$($claim.number): $($_.Exception.Message)"
            if ($Json) {
                [Console]::Error.WriteLine($message)
            } else {
                Write-Output $message
            }
        }
    }
}

if ($Json) {
    Get-OpenIssues
    exit $LASTEXITCODE
}

if ($claims.Count -eq 0) {
    Write-Output 'No open claim issues.'
    exit 0
}

function Field([string]$Body, [string]$Name) {
    $match = [regex]::Match($Body, "(?im)^\s*${Name}\s*:\s*(.+?)\s*$")
    if ($match.Success) { return $match.Groups[1].Value.Trim() }
    return ''
}

$rows = foreach ($claim in $claims) {
    [pscustomobject]@{
        Claim = "#$($claim.number)"
        Owner = Field $claim.body 'Owner'
        Status = Field $claim.body 'Status'
        Title = $claim.title
    }
}

$rows | Format-Table -AutoSize -Wrap | Out-String -Width 220
