# Exercise the prerequisite gates and archive extraction without networking or DXC.
$ErrorActionPreference = 'Stop'

$validator = Join-Path $PSScriptRoot 'dxil-validate.ps1'
$temp = Join-Path ([IO.Path]::GetTempPath()) ('dxil-validate-selftest-' + [guid]::NewGuid().ToString('N'))
$previousCache = $env:RIPTIDE_DXC_DIR
$previousSha = $env:RIPTIDE_DXC_SHA256
$downloadMarker = Join-Path $temp 'unexpected-download'

# Shadow the download cmdlet in the called script and record any call.
function Invoke-WebRequest {
    [IO.File]::WriteAllText($downloadMarker, 'Invoke-WebRequest')
    throw 'Unexpected DXC download attempt'
}

# Shadow the validator launch, assert the extracted files, and report success.
function Start-Process {
    param(
        [string]$FilePath,
        [string]$ArgumentList,
        [switch]$NoNewWindow,
        [switch]$Wait,
        [switch]$PassThru
    )
    if ([IO.Path]::GetFileName($FilePath) -cne 'dxv.exe') {
        throw "Unexpected validator executable: $FilePath"
    }
    $stage = Split-Path -Parent $FilePath
    $expected = @{
        'dxv.exe' = 'synthetic bin\x64\dxv.exe'
        'dxil.dll' = 'synthetic bin\x64\dxil.dll'
        'dxcompiler.dll' = 'synthetic bin\x64\dxcompiler.dll'
    }
    foreach ($file in $expected.Keys) {
        $path = Join-Path $stage $file
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            throw "Archive extraction missed $file"
        }
        if ([IO.File]::ReadAllText($path) -cne $expected[$file]) {
            throw "Archive extraction wrote unexpected bytes to $file"
        }
    }
    $inputCopy = Join-Path $stage 'input.dxil'
    if (-not (Test-Path -LiteralPath $inputCopy -PathType Leaf)) {
        throw 'Validator did not copy the input blob'
    }
    if ([IO.File]::ReadAllText($inputCopy) -cne 'placeholder input') {
        throw 'Validator changed the input copy'
    }
    if ($ArgumentList -cne ('"{0}"' -f $inputCopy)) {
        throw "Unexpected validator arguments: $ArgumentList"
    }
    [IO.File]::WriteAllText((Join-Path (Split-Path -Parent $stage) 'extraction-observed'), 'Start-Process')
    [pscustomobject]@{ ExitCode = 0 }
}

function New-SyntheticArchive([string]$Path, [string[]]$Entries) {
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    Remove-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    $zip = [IO.Compression.ZipFile]::Open($Path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($entryName in $Entries) {
            $entry = $zip.CreateEntry($entryName)
            $stream = $entry.Open()
            try {
                $bytes = [Text.Encoding]::ASCII.GetBytes("synthetic $entryName")
                $stream.Write($bytes, 0, $bytes.Length)
            } finally {
                $stream.Dispose()
            }
        }
    } finally {
        $zip.Dispose()
    }
}

function Invoke-Validator([string[]]$ValidatorArgs) {
    $previousError = [Console]::Error
    $stderr = [IO.StringWriter]::new()
    try {
        [Console]::SetError($stderr)
        $stdout = @(& $validator @ValidatorArgs)
        $code = $LASTEXITCODE
    } finally {
        [Console]::SetError($previousError)
        $err = $stderr.ToString().TrimEnd()
        $stderr.Dispose()
    }
    if (Test-Path -LiteralPath $downloadMarker) {
        throw 'Unexpected DXC download attempt'
    }
    [pscustomobject]@{
        Code = $code
        Out = ($stdout -join "`n")
        Err = $err
    }
}

function Assert-GateError([string]$Expected, [string[]]$ValidatorArgs) {
    $result = Invoke-Validator $ValidatorArgs
    if ($result.Code -ne 2 -or $result.Err -cne "dxil-validate: $Expected") {
        throw "Expected exit 2 and '$Expected', got exit $($result.Code) with stderr: $($result.Err)"
    }
}

try {
    $env:RIPTIDE_DXC_DIR = Join-Path $temp 'cache'
    $env:RIPTIDE_DXC_SHA256 = $null
    [void][IO.Directory]::CreateDirectory($env:RIPTIDE_DXC_DIR)
    $blob = Join-Path $temp 'control input.bc'
    $archiveName = 'dxc_2026_11_26.zip'
    $archive = Join-Path $env:RIPTIDE_DXC_DIR $archiveName
    $extractionMarker = Join-Path $env:RIPTIDE_DXC_DIR 'extraction-observed'

    Assert-GateError "Blob not found: $blob" @('--fetch', $blob)
    [IO.File]::WriteAllText($blob, 'placeholder input')
    Assert-GateError "DXC archive not found: $archive (use --fetch to download it)" @($blob)
    # The placeholder archive exercises the pinned default checksum.
    [IO.File]::WriteAllText($archive, 'not a DXC archive')
    Assert-GateError "DXC archive SHA-256 mismatch: $archiveName" @('--fetch', $blob)

    # A synthetic archive missing one entry reaches extraction via the override.
    New-SyntheticArchive $archive @('bin\x64\dxv.exe', 'bin\x64\dxcompiler.dll')
    $env:RIPTIDE_DXC_SHA256 = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash
    Assert-GateError "Cannot find dxil.dll in $archiveName" @($blob)
    if (Test-Path -LiteralPath $extractionMarker) {
        throw 'Validator ran before every archive entry was extracted'
    }
    Write-Output "PASS missing dxil.dll named error: dxil-validate: Cannot find dxil.dll in $archiveName"

    # The full synthetic archive exercises extraction; no DXC binary is launched.
    New-SyntheticArchive $archive @('bin\x64\dxv.exe', 'bin\x64\dxil.dll', 'bin\x64\dxcompiler.dll')
    $env:RIPTIDE_DXC_SHA256 = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash
    $result = Invoke-Validator @($blob)
    if ($result.Code -ne 0) {
        throw "Expected synthetic extraction to exit 0, got $($result.Code) with stderr: $($result.Err)"
    }
    if ($result.Out -notmatch 'DXIL validator: DXC v1\.10\.2611 \(Windows x64\)') {
        throw "Expected the validator banner, got: $($result.Out)"
    }
    if (-not (Test-Path -LiteralPath $extractionMarker)) {
        throw 'Synthetic archive never reached the validator launch'
    }
    Write-Output 'PASS synthetic archive extraction'
} finally {
    $env:RIPTIDE_DXC_DIR = $previousCache
    $env:RIPTIDE_DXC_SHA256 = $previousSha
    if (Test-Path -LiteralPath $temp) {
        Remove-Item -LiteralPath $temp -Recurse -Force
    }
}

Write-Output 'DXIL validator prerequisite gates passed.'
# Do not pass the validator's expected exit 2 to CI.
exit 0
