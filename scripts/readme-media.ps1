param([string]$Binary)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    $version = (Select-String -LiteralPath Cargo.toml -Pattern '^version = "([^"]+)"$').Matches[0].Groups[1].Value
    if (!$Binary) {
        cargo build --release --locked
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
        $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
        $Binary = Join-Path $targetDir 'release\gmsg.exe'
    }
    $Binary = (Resolve-Path -LiteralPath $Binary).Path
    $staged = (New-Item -ItemType Directory -Force -Path ".build-tools\media-frames\$version").FullName
    $report = Join-Path $staged 'error.txt'
    if (Test-Path -LiteralPath $report) { Remove-Item -LiteralPath $report }
    $command = '--export-media "' + $staged + '"'
    $process = Start-Process -FilePath $Binary -ArgumentList $command -WindowStyle Hidden -PassThru -Wait
    if ($process.ExitCode -ne 0) {
        if (Test-Path -LiteralPath $report) { Get-Content -LiteralPath $report }
        throw "Native media export failed with exit $($process.ExitCode)"
    }
    python scripts/readme_media.py $staged $version
    if ($LASTEXITCODE -ne 0) { throw 'Media composition failed' }
    python scripts/readme_features.py $staged $version
    if ($LASTEXITCODE -ne 0) { throw 'Feature animation composition failed' }
} finally { Pop-Location }
