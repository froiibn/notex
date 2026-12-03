# Local Seizia release. Nothing is uploaded or published by this script.
[CmdletBinding()]
param([string] $DlibPath)
$ErrorActionPreference = 'Stop'
$notexDlibOverride = $DlibPath
. (Join-Path $PSScriptRoot '../scripts/sign.ps1') -DlibPath $notexDlibOverride
. (Join-Path $PSScriptRoot 'release-signing.ps1')
if ($env:OS -ne 'Windows_NT' -or ![Environment]::Is64BitProcess) { throw 'Use 64-bit PowerShell on Windows.' }
$source = Assert-NotexLocalBuild $notexRoot $notexExecutable
Assert-NotexAzureMetadata $notexMetadata
Assert-NotexAzureLogin
Assert-NotexPeMachine $notexSignTool @(0x8664)
$dlib = Get-NotexAzureDlib $notexDlibOverride
# Explicitly enrolled from the verified Seizia certificate issued by the
# approved Azure profile. Never learn publisher trust from a received package.
$pins = @('AzureArtifactProfile:1.3.6.1.4.1.311.97.619307756.814986404.2070029.662170539')
$appReport = Invoke-NotexAzureSignFile $source $dlib
$null = Assert-NotexAuthenticode $source $pins
$appReport | ConvertTo-Json | Set-Content -LiteralPath (Join-Path (Split-Path $source) 'notex-signature.json') -Encoding UTF8
$root = Join-Path $PSScriptRoot 'target/dist/azure'
$null = Assert-NotexPlainPath $root $true
$null = [IO.Directory]::CreateDirectory($root)
$root = [IO.Path]::GetFullPath($root)
$work = Join-Path $root ('.notex-release-' + [Guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($work)
try {
    $installer = Join-Path $work 'install-notex.ps1'
    $script = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'install-notex.ps1'))
    $required = '$notexEmbeddedSignatureRequired = $false # NOTEX_SIGNING_REQUIRED'
    $publishers = '$notexEmbeddedPublisherSha256 = @() # NOTEX_SIGNING_PUBLISHERS'
    if (!$script.Contains($required) -or !$script.Contains($publishers)) { throw 'Installer policy markers are missing.' }
    $script = $script.Replace($required, '$notexEmbeddedSignatureRequired = $true # NOTEX_SIGNING_REQUIRED')
    $script = $script.Replace($publishers, ('$notexEmbeddedPublisherSha256 = @(''' + $pins[0] + ''') # NOTEX_SIGNING_PUBLISHERS'))
    [IO.File]::WriteAllText($installer, $script, [Text.UTF8Encoding]::new($true))
    # These are freshly generated project artifacts in our private stage;
    # the entry point deliberately has no external target-file parameter.
    $scriptReport = Invoke-NotexAzureSignFile $installer $dlib
    $portable = & (Join-Path $PSScriptRoot 'package-portable.ps1') -Executable $source -OutputDirectory $work -RequireSignature -TrustedPublisherSha256 $pins
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($source))
    try {
        $reader.BaseStream.Position = 0x3C
        $offset = $reader.ReadUInt32()
        $reader.BaseStream.Position = $offset + 4
        $machine = $reader.ReadUInt16()
    } finally { $reader.Dispose() }
    $target = if ($machine -eq 0xAA64) { 'aarch64-pc-windows-msvc' }
        elseif ((rustup show active-toolchain) -match 'windows-gnu') { 'x86_64-pc-windows-gnu' }
        else { 'x86_64-pc-windows-msvc' }
    $architecture = if ($machine -eq 0xAA64) { 'arm64' } else { 'x64' }
    $setup = & (Join-Path $PSScriptRoot 'package-setup.ps1') -PortableArchive $portable.FullName -Target $target -OutputDirectory $work -InstallerScript $installer -RequireSignature -TrustedPublisherSha256 $pins
    $setupReport = Invoke-NotexAzureSignFile $setup.FullName $dlib
    $checksums = Join-Path $work 'SHA256SUMS.txt'
    & (Join-Path $PSScriptRoot 'verify-release.ps1') -Architecture $architecture -Executable $source -PortableArchive $portable.FullName -SetupExecutable $setup.FullName -SetupArchive ([IO.Path]::ChangeExtension($setup.FullName, '.zip')) -Checksums $checksums -InstallerScript $installer -RequireSignature -TrustedPublisherSha256 $pins
    $destination = Join-Path $root ([IO.Path]::GetFileName($work).TrimStart('.'))
    $scriptReport.File = Join-Path $destination 'install-notex.ps1'
    $setupReport.File = Join-Path $destination $setup.Name
    $report = [ordered]@{ Schema=1; Product='notex'; Mode='Azure'; Architecture=$architecture; SignatureRequired=$true; PublisherSha256=$pins; TimestampServer=$notexTimestamp; SourceSha256=$appReport.SHA256; Signatures=@($appReport,$scriptReport,$setupReport); Files=@() }
    foreach ($file in (Get-ChildItem -LiteralPath $work -File)) {
        $report.Files += [ordered]@{ Name=$file.Name; Bytes=$file.Length; SHA256=(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash }
    }
    [IO.File]::WriteAllText((Join-Path $work 'RELEASE.json'), ($report | ConvertTo-Json -Depth 6), [Text.UTF8Encoding]::new($false))
    [IO.Directory]::Move($work, $destination)
    Get-Item -LiteralPath (Join-Path $destination $setup.Name)
} finally {
    if (Test-Path -LiteralPath $work) {
        $resolved = (Get-Item -LiteralPath $work).FullName
        if ([IO.Path]::GetDirectoryName($resolved) -cne $root -or [IO.Path]::GetFileName($resolved) -cnotmatch '^\.notex-release-[a-f0-9]{32}$') { throw 'Unsafe release cleanup path.' }
        $null = Assert-NotexPlainPath $resolved $true
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
