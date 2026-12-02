# Lists the open claim issues: the public "someone is on this" signal.
#
#   powershell -File tools/claims.ps1          # table of open claims
#   powershell -File tools/claims.ps1 -Json    # raw gh JSON
#
# A claim's body carries Owner, Status, Scope, Files, Acceptance, Stop condition
# and Related. The protocol is pinned in issue #12 and documented in PROCESS.md.
param(
    [switch]$Json
)

$ErrorActionPreference = 'Stop'

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    Write-Output 'gh is not on PATH; install GitHub CLI or read issue #12 on the web.'
    exit 2
}

$raw = gh issue list --state open --json number,title,labels,body
if ($LASTEXITCODE -ne 0) {
    Write-Output 'gh issue list failed; check `gh auth status` and the repository remote.'
    exit $LASTEXITCODE
}

if ($Json) {
    $raw
    exit 0
}

$parsed = $raw | ConvertFrom-Json
$claims = @($parsed | Where-Object {
    @($_.labels | ForEach-Object { $_.name }) -contains 'claim'
})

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
