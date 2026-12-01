param([string]$Package)

$ErrorActionPreference = 'Stop'
if ($Package) {
    Add-AppxPackage -Path (Resolve-Path -LiteralPath $Package).Path
    exit
}

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
[xml]$manifest = Get-Content -LiteralPath (Join-Path $root 'packaging\AppxManifest.xml') -Encoding utf8 -Raw
$version = ($manifest.Package.Identity.Version -split '\.')[0..2] -join '.'
$setup = (Resolve-Path -LiteralPath (Join-Path $root "dist\GlanceNotify-$version-x64-Setup.exe")).Path
$process = Start-Process -FilePath $setup -PassThru -Wait
exit $process.ExitCode
