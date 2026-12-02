param([string]$Package)

$ErrorActionPreference = 'Stop'
if ($Package) {
    Add-AppxPackage -Path (Resolve-Path -LiteralPath $Package).Path
    exit
}

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$metadata = cargo metadata --format-version 1 --no-deps --locked --manifest-path (Join-Path $root 'Cargo.toml') | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -eq 'gmsg').version
if (!$version) { throw 'GMsg release version is missing from Cargo metadata.' }
$setup = (Resolve-Path -LiteralPath (Join-Path $root "dist\GMsg-$version-x64-Setup.exe")).Path
$process = Start-Process -FilePath $setup -PassThru -Wait
exit $process.ExitCode
