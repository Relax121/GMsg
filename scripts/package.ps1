param(
    [string]$MakeAppx,
    [string]$SignTool,
    [string]$Pfx,
    [string]$Publisher,
    [string]$Binary,
    [ValidateSet('x64', 'arm64')][string]$Architecture = 'x64'
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Architecture]
$sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'

function Find-SdkTool($name) {
    $command = Get-Command $name -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }
    $installed = Get-ChildItem $sdk -Directory -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Name } -Descending -ErrorAction SilentlyContinue |
        ForEach-Object { Join-Path $_.FullName "x64\$name" } |
        Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if ($installed) { return $installed }
    throw "Pass the path to $name or install Windows SDK build tools."
}

Push-Location $root
try {
    if (!$MakeAppx) { $MakeAppx = Find-SdkTool 'makeappx.exe' }
    $MakeAppx = (Resolve-Path -LiteralPath $MakeAppx).Path
    if ($Pfx -and !$Publisher) { throw 'Pass -Publisher with the exact subject of the signing certificate.' }
    if ($Publisher -and !$Pfx) { throw 'Pass -Pfx to sign with the requested publisher.' }
    if (!$Binary) {
        cargo build --release --locked --target $target
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
        $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
        $Binary = Join-Path $targetDir "$target\release\glance-notify.exe"
    }
    $Binary = (Resolve-Path -LiteralPath $Binary).Path
    [xml]$manifest = Get-Content -LiteralPath packaging\AppxManifest.xml -Raw -Encoding utf8
    $manifest.Package.Identity.ProcessorArchitecture = $Architecture
    if ($Publisher) { $manifest.Package.Identity.Publisher = $Publisher }
    $version = ($manifest.Package.Identity.Version -split '\.')[0..2] -join '.'
    $base = "GlanceNotify-$version-$Architecture"
    $dist = (New-Item -ItemType Directory -Force -Path dist).FullName
    $stage = Join-Path ([IO.Path]::GetTempPath()) ('glance-package-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage | Out-Null
    $tempPackage = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString('N') + '.msix')
    $exe = Join-Path $stage 'glance-notify.exe'
    $xml = Join-Path $stage 'AppxManifest.xml'
    $unsigned = if ($Pfx) { '' } else { '-dev' }
    $msix = Join-Path $dist "$base$unsigned.msix"
    try {
        Copy-Item -LiteralPath $Binary -Destination $exe
        Copy-Item -LiteralPath packaging\Assets -Destination (Join-Path $stage 'Assets') -Recurse
        $manifest.Save($xml)
        & $MakeAppx pack /d $stage /p $tempPackage /o
        if ($LASTEXITCODE -ne 0) { throw 'MSIX creation failed' }
        if ($Pfx) {
            if (!$SignTool) { $SignTool = Find-SdkTool 'signtool.exe' }
            $certificate = (Resolve-Path -LiteralPath $Pfx).Path
            & $SignTool sign /fd SHA256 /f $certificate $tempPackage
            if ($LASTEXITCODE -ne 0) { throw 'MSIX signing failed' }
        }
        Copy-Item -LiteralPath $tempPackage -Destination $msix -Force
        $zip = Join-Path $dist "$base-preview.zip"
        Compress-Archive -LiteralPath $exe, (Join-Path $root 'LICENSE') -DestinationPath $zip -Force
        $publishedExe = Join-Path $dist 'glance-notify.exe'
        Copy-Item -LiteralPath $exe -Destination $publishedExe -Force
        Get-Item -LiteralPath $msix, $zip, $publishedExe | Get-FileHash -Algorithm SHA256 |
            ForEach-Object { "$($_.Hash)  $(Split-Path $_.Path -Leaf)" } |
            Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
    } finally {
        $resolved = (Resolve-Path -LiteralPath $stage).Path
        if ($resolved -eq $stage -and (Split-Path $resolved -Parent) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath())) {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
        if (Test-Path -LiteralPath $tempPackage) { Remove-Item -LiteralPath $tempPackage -Force }
    }
} finally { Pop-Location }
