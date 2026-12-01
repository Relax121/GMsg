param([string]$Package = (Join-Path $PSScriptRoot '..\dist\GlanceNotify-0.1.0-x64-dev.msix'))

$ErrorActionPreference = 'Stop'
$path = (Resolve-Path -LiteralPath $Package).Path
if ($path.EndsWith('-dev.msix', [StringComparison]::OrdinalIgnoreCase)) {
    Add-AppxPackage -Path $path -AllowUnsigned
} else {
    Add-AppxPackage -Path $path
}
