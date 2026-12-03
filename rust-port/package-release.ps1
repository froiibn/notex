[CmdletBinding()]
param(
    [ValidateSet('Development', 'Production')][string] $Mode = 'Development',
    [string] $Executable = (Join-Path $PSScriptRoot 'target/release/notex.exe'),
    [ValidateSet('x86_64-pc-windows-msvc', 'x86_64-pc-windows-gnu', 'aarch64-pc-windows-msvc')]
    [string] $Target = 'x86_64-pc-windows-gnu',
    [string] $Toolchain = $(rustup show active-toolchain).Split(' ')[0],
    [string] $OutputDirectory,
    [string] $CertificateThumbprint,
    [ValidateSet('CurrentUser', 'LocalMachine')][string] $CertificateStore = 'CurrentUser',
    [string] $TimestampServer,
    [string[]] $TrustedPublisherSha256 = @(),
    [string] $SignTool
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'release-signing.ps1')
$production = $Mode -ceq 'Production'
$pins = @(ConvertTo-NotexPublisherPins $TrustedPublisherSha256)
if ($production) {
    if (!$CertificateThumbprint -or !$TimestampServer) { throw 'Production releases require a certificate thumbprint and an HTTPS timestamp server.' }
    $certificate = Get-NotexSigningCertificate $CertificateThumbprint $CertificateStore
    $activePin = Get-NotexCertificateSha256 $certificate
    if ($pins.Count -eq 0) { $pins = @($activePin) }
    if ($activePin -cnotin $pins) { throw 'The production policy must contain the active signing certificate SHA-256 fingerprint.' }
    $SignTool = Get-NotexSignTool $SignTool
} elseif ($CertificateThumbprint -or $TimestampServer -or $pins.Count -gt 0) {
    throw 'Signing settings require explicit -Mode Production.'
}
if (!$OutputDirectory) { $OutputDirectory = Join-Path $PSScriptRoot ('target/dist/' + $Mode.ToLowerInvariant()) }
$root = [IO.Path]::GetFullPath($OutputDirectory).TrimEnd('\', '/')
$null = Assert-NotexPlainPath $root $true
$null = [IO.Directory]::CreateDirectory($root)
$work = Join-Path $root ('.notex-release-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $work
try {
    $source = (Get-Item -LiteralPath $Executable).FullName
    $editor = Join-Path $work 'notex.exe'
    $installer = Join-Path $work 'install-notex.ps1'
    Copy-Item -LiteralPath $source -Destination $editor
    $script = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'install-notex.ps1'))
    if ($production) {
        $required = '$notexEmbeddedSignatureRequired = $false # NOTEX_SIGNING_REQUIRED'
        $publishers = '$notexEmbeddedPublisherSha256 = @() # NOTEX_SIGNING_PUBLISHERS'
        if (!$script.Contains($required) -or !$script.Contains($publishers)) { throw 'Installer production policy markers are missing.' }
        $script = $script.Replace($required, '$notexEmbeddedSignatureRequired = $true # NOTEX_SIGNING_REQUIRED')
        $literalPins = ($pins | ForEach-Object { "'$_'" }) -join ', '
        $script = $script.Replace($publishers, ('$notexEmbeddedPublisherSha256 = @(' + $literalPins + ') # NOTEX_SIGNING_PUBLISHERS'))
    }
    [IO.File]::WriteAllText($installer, $script, [Text.UTF8Encoding]::new($true))
    if (!$production) {
        # Keep byte-exact development script payloads for existing package fixtures.
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'install-notex.ps1') -Destination $installer -Force
    }
    if ($production) {
        $signing = @{ SignTool=$SignTool; CertificateThumbprint=$CertificateThumbprint; StoreLocation=$CertificateStore; TimestampServer=$TimestampServer; PublisherSha256=$pins }
        Invoke-NotexAuthenticodeSign -Path $editor @signing
        Invoke-NotexAuthenticodeSign -Path $installer @signing
    }
    $portable = & (Join-Path $PSScriptRoot 'package-portable.ps1') -Executable $editor -OutputDirectory $work -RequireSignature:$production -TrustedPublisherSha256 $pins
    $setup = & (Join-Path $PSScriptRoot 'package-setup.ps1') -PortableArchive $portable.FullName -Target $Target -Toolchain $Toolchain -OutputDirectory $work -InstallerScript $installer -RequireSignature:$production -TrustedPublisherSha256 $pins
    if ($production) { Invoke-NotexAuthenticodeSign -Path $setup.FullName @signing }
    $architecture = if ($Target -ceq 'aarch64-pc-windows-msvc') { 'arm64' } else { 'x64' }
    $checksums = Join-Path $work 'SHA256SUMS.txt'
    & (Join-Path $PSScriptRoot 'verify-release.ps1') -Architecture $architecture -Executable $editor -PortableArchive $portable.FullName -SetupExecutable $setup.FullName -SetupArchive ([IO.Path]::ChangeExtension($setup.FullName, '.zip')) -Checksums $checksums -InstallerScript $installer -RequireSignature:$production -TrustedPublisherSha256 $pins
    # The signed inputs and archives are published together only after all checks.
    $report = [ordered]@{ Schema=1; Product='notex'; Mode=$Mode; Architecture=$architecture; SignatureRequired=$production; PublisherSha256=$pins; TimestampServer=$(if ($production) { $TimestampServer } else { $null }); SourceSha256=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash; Files=@() }
    foreach ($file in @($portable, $setup, (Get-Item -LiteralPath ([IO.Path]::ChangeExtension($setup.FullName, '.zip'))), (Get-Item -LiteralPath $editor), (Get-Item -LiteralPath $installer))) {
        $report.Files += [ordered]@{ Name=$file.Name; Bytes=$file.Length; Sha256=(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash }
    }
    [IO.File]::WriteAllText((Join-Path $work 'RELEASE.json'), ($report | ConvertTo-Json -Depth 6), [Text.UTF8Encoding]::new($false))
    $published = Join-Path $root ([IO.Path]::GetFileName($work).TrimStart('.'))
    [IO.Directory]::Move($work, $published)
    Get-Item -LiteralPath (Join-Path $published $setup.Name)
} finally {
    $resolved = (Get-Item -LiteralPath $work -ErrorAction SilentlyContinue).FullName
    if ($resolved -and [IO.Path]::GetDirectoryName($resolved) -ceq $root -and [IO.Path]::GetFileName($resolved) -cmatch '^\.notex-release-[a-f0-9]{32}$') {
        $null = Assert-NotexPlainPath $resolved $true
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
