param(
    [string]$MakeAppx,
    [string]$SignTool,
    [string]$Pfx,
    [string]$Publisher,
    [string]$Binary,
    [string]$TargetTriple,
    [string]$OutputDirectory = 'dist',
    [ValidateSet('x64', 'arm64')][string]$Architecture = 'x64',
    [string]$MakePri,
    [switch]$ReleaseOnly
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$target = if ($TargetTriple) { $TargetTriple } else { @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Architecture] }
$sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
if ($ReleaseOnly -and !$PSBoundParameters.ContainsKey('OutputDirectory')) {
    $OutputDirectory = 'dist\release'
}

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

function New-TestSigner($subject) {
    $key = [Security.Cryptography.RSA]::Create(3072)
    try {
        $request = [Security.Cryptography.X509Certificates.CertificateRequest]::new(
            $subject, $key, [Security.Cryptography.HashAlgorithmName]::SHA256,
            [Security.Cryptography.RSASignaturePadding]::Pkcs1)
        $request.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($false, $false, 0, $true))
        $request.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new('DigitalSignature', $true))
        $usages = [Security.Cryptography.OidCollection]::new()
        [void]$usages.Add([Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.3'))
        $request.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new($usages, $true))
        $now = [DateTimeOffset]::UtcNow
        $request.CreateSelfSigned($now.AddMinutes(-5), $now.AddYears(3))
    } finally { $key.Dispose() }
}

function Confirm-PackageSignature($path, $expectedCertificate) {
    $archive = [IO.Compression.ZipFile]::OpenRead($path)
    try {
        $entry = $archive.GetEntry('AppxSignature.p7x')
        if (!$entry) { throw 'The MSIX is missing its signature.' }
        $bytes = [IO.MemoryStream]::new()
        $stream = $entry.Open()
        try {
            $stream.CopyTo($bytes)
            $raw = $bytes.ToArray()
        } finally { $stream.Dispose(); $bytes.Dispose() }
    } finally { $archive.Dispose() }
    if ($raw.Length -le 4 -or [Text.Encoding]::ASCII.GetString($raw, 0, 4) -ne 'PKCX') {
        throw 'Invalid MSIX signature header.'
    }
    $signed = [Security.Cryptography.Pkcs.SignedCms]::new()
    $signed.Decode([byte[]]$raw[4..($raw.Length - 1)])
    $signed.CheckSignature($true)
    if ($expectedCertificate -and $signed.SignerInfos[0].Certificate.Thumbprint -ne $expectedCertificate.Thumbprint) {
        throw 'The embedded test certificate does not match the MSIX signer.'
    }
}

Push-Location $root
try {
    if (!$MakeAppx) { $MakeAppx = Find-SdkTool 'makeappx.exe' }
    if (!$SignTool) { $SignTool = Find-SdkTool 'signtool.exe' }
    $MakeAppx = (Resolve-Path -LiteralPath $MakeAppx).Path
    $SignTool = (Resolve-Path -LiteralPath $SignTool).Path
    if (!$MakePri) {
        $sibling = Join-Path (Split-Path $MakeAppx) 'makepri.exe'
        $MakePri = if (Test-Path -LiteralPath $sibling) { $sibling } else { Find-SdkTool 'makepri.exe' }
    }
    $MakePri = (Resolve-Path -LiteralPath $MakePri).Path
    if ($Pfx -and !$Publisher) { throw 'Pass -Publisher with the exact subject of the signing certificate.' }
    if ($Publisher -and !$Pfx) { throw 'Pass -Pfx to sign with the requested publisher.' }
    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $hostTarget = (rustc -vV | Select-String '^host: ').Line.Substring(6)
    $targetArguments = @()
    if ($target -ne $hostTarget) {
        $targetArguments += @('--target', $target)
        $targetDir = Join-Path $targetDir $target
    }
    $releaseDirectory = Join-Path $targetDir 'release'
    if (!$Binary) {
        cargo build --release --locked @targetArguments --bin gmsg
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
        $Binary = Join-Path $releaseDirectory 'gmsg.exe'
    }
    $Binary = (Resolve-Path -LiteralPath $Binary).Path
    [xml]$manifest = Get-Content -LiteralPath packaging\AppxManifest.xml -Raw -Encoding utf8
    $manifest.Package.Identity.ProcessorArchitecture = $Architecture
    if ($Publisher) { $manifest.Package.Identity.Publisher = $Publisher }
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq 'gmsg').version
    if (!$version) { throw 'GMsg release version is missing from Cargo metadata.' }
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'MSIX requires a three-part numeric GMsg version.' }
    $manifest.Package.Identity.Version = "$version.0"
    $base = "GMsg-$version-$Architecture"
    $dist = (New-Item -ItemType Directory -Force -Path $OutputDirectory).FullName
    $scratch = Join-Path ([IO.Path]::GetTempPath()) ('gmsg-package-' + [guid]::NewGuid().ToString('N'))
    $stage = Join-Path $scratch 'package'
    New-Item -ItemType Directory -Path $stage | Out-Null
    $tempPackage = Join-Path $scratch 'signed.msix'
    $exe = Join-Path $stage 'gmsg.exe'
    $xml = Join-Path $stage 'AppxManifest.xml'
    $suffix = if ($Pfx) { '' } else { '-local' }
    $msix = Join-Path $dist "$base$suffix.msix"
    $setup = Join-Path $dist "$base-Setup.exe"
    $testSigner = $null
    $testKeyPath = $null
    $signArguments = @('sign', '/fd', 'SHA256')
    $existingPayload = @{
        GMSG_SETUP_PACKAGE = $env:GMSG_SETUP_PACKAGE
        GMSG_SETUP_CERTIFICATE = $env:GMSG_SETUP_CERTIFICATE
        GMSG_SETUP_PUBLISHER = $env:GMSG_SETUP_PUBLISHER
    }
    try {
        Copy-Item -LiteralPath $Binary -Destination $exe
        $assets = Join-Path $stage 'Assets'
        Copy-Item -LiteralPath packaging\Assets -Destination $assets -Recurse
        Get-ChildItem -LiteralPath $assets -Filter 'Square44x44Logo.targetsize-*.png' | ForEach-Object {
            foreach ($form in 'unplated', 'lightunplated') {
                Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $assets "$($_.BaseName)_altform-$form.png")
            }
        }
        $manifest.Save($xml)
        $priConfig = Join-Path $scratch 'priconfig.xml'
        & $MakePri createconfig /cf $priConfig /dq 'en-US'
        if ($LASTEXITCODE -ne 0) { throw 'MSIX resource index configuration failed' }
        & $MakePri new /pr $stage /cf $priConfig /mn $xml /of (Join-Path $stage 'resources.pri')
        if ($LASTEXITCODE -ne 0) { throw 'MSIX resource index creation failed' }
        & $MakeAppx pack /d $stage /p $tempPackage /o
        if ($LASTEXITCODE -ne 0) { throw 'MSIX creation failed' }

        if ($Pfx) {
            $certificate = (Resolve-Path -LiteralPath $Pfx).Path
            $signArguments += @('/f', $certificate)
            Remove-Item Env:\GMSG_SETUP_CERTIFICATE -ErrorAction SilentlyContinue
        } else {
            $testSigner = New-TestSigner $manifest.Package.Identity.Publisher
            $certificate = Join-Path $scratch 'pinned-publisher.cer'
            $testKeyPath = Join-Path $scratch 'signing-key.pfx'
            $password = [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
            [IO.File]::WriteAllBytes($certificate, $testSigner.Export('Cert'))
            [IO.File]::WriteAllBytes($testKeyPath, $testSigner.Export('Pfx', $password))
            $signArguments += @('/f', $testKeyPath, '/p', $password)
            $env:GMSG_SETUP_CERTIFICATE = $certificate
        }
        & $SignTool @signArguments $tempPackage
        if ($LASTEXITCODE -ne 0) { throw 'MSIX signing failed' }
        Confirm-PackageSignature $tempPackage $testSigner

        $env:GMSG_SETUP_PACKAGE = $tempPackage
        $env:GMSG_SETUP_PUBLISHER = $manifest.Package.Identity.Publisher
        cargo build --release --locked @targetArguments --features installer --bin gmsg-setup
        if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
        $builtSetup = (Resolve-Path -LiteralPath (Join-Path $releaseDirectory 'gmsg-setup.exe')).Path
        $signedSetup = Join-Path $scratch 'setup.exe'
        Copy-Item -LiteralPath $builtSetup -Destination $signedSetup
        & $SignTool @signArguments $signedSetup
        if ($LASTEXITCODE -ne 0) { throw 'Installer signature failed' }
        $validation = Start-Process -FilePath $signedSetup -ArgumentList '--check-payload' -WindowStyle Hidden -PassThru -Wait
        if ($validation.ExitCode -ne 0) { throw 'Installer payload check failed' }

        Copy-Item -LiteralPath $signedSetup -Destination $setup -Force
        if ($ReleaseOnly) {
            $hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
            "$hash  $(Split-Path $setup -Leaf)" | Set-Content -LiteralPath "$setup.sha256" -Encoding ascii
            Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $dist 'LICENSE.txt') -Force
            return
        }

        $zip = Join-Path $dist "$base-preview.zip"
        $setupZip = Join-Path $dist "$base-Setup.zip"
        Copy-Item -LiteralPath $tempPackage -Destination $msix -Force
        Compress-Archive -LiteralPath $setup -DestinationPath $setupZip -Force
        Compress-Archive -LiteralPath $exe, (Join-Path $root 'LICENSE') -DestinationPath $zip -Force
        $publishedExe = Join-Path $dist 'gmsg.exe'
        Copy-Item -LiteralPath $exe -Destination $publishedExe -Force
        Get-Item -LiteralPath $setup, $setupZip, $msix, $zip, $publishedExe | Get-FileHash -Algorithm SHA256 |
            ForEach-Object { "$($_.Hash)  $(Split-Path $_.Path -Leaf)" } |
            Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
    } finally {
        if ($testKeyPath -and (Test-Path -LiteralPath $testKeyPath)) { Remove-Item -LiteralPath $testKeyPath -Force }
        if ($testSigner) { $testSigner.Dispose() }
        foreach ($key in $existingPayload.Keys) {
            [Environment]::SetEnvironmentVariable($key, $existingPayload[$key], 'Process')
        }
        $resolved = (Resolve-Path -LiteralPath $scratch).Path
        if ($resolved -eq $scratch -and (Split-Path $resolved -Parent) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath())) {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
} finally { Pop-Location }
