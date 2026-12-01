param([string]$Binary)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    if (!$Binary) {
        cargo build --release --locked
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
        $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
        $Binary = Join-Path $targetDir 'release\glance-notify.exe'
    }
    $Binary = (Resolve-Path -LiteralPath $Binary).Path
    $staged = (New-Item -ItemType Directory -Force -Path .build-tools\media-frames).FullName
    $command = '--export-media "' + $staged + '"'
    $process = Start-Process -FilePath $Binary -ArgumentList $command -WindowStyle Hidden -PassThru -Wait
    if ($process.ExitCode -ne 0) {
        $report = Join-Path $staged 'error.txt'
        if (Test-Path -LiteralPath $report) { Get-Content -LiteralPath $report }
        throw "Native media export failed with exit $($process.ExitCode)"
    }
    python scripts/readme_media.py $staged
    if ($LASTEXITCODE -ne 0) { throw 'Media composition failed' }
} finally { Pop-Location }
