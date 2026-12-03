[CmdletBinding()]
param([Parameter(Mandatory)][string] $PortableArchive)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../install-notex.ps1') -PortableArchive $PortableArchive
$root = Join-Path ([IO.Path]::GetTempPath()) ('notex-signed-policy-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $root
$user = [Microsoft.Win32.RegistryKey]::OpenBaseKey('CurrentUser', 'Registry64')
$keyName = 'Software\notex-signed-policy-' + [Guid]::NewGuid().ToString('N')
$registry = $user.CreateSubKey($keyName, [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree, [Microsoft.Win32.RegistryOptions]::Volatile)
$directory = Join-Path $root 'installed'
$shortcut = Join-Path $root 'notex.lnk'
$oldPin = 'A' * 64
$nextPin = 'B' * 64
$foreignPin = 'C' * 64
$observedPins = [Collections.Generic.List[object]]::new()
$testSigner = $oldPin

# Cryptographic checks are exercised with real signed/tampered PEs by signing_policy.ps1.
# Here only the verification result is injected to test installer transactions and
# persisted trust without installing a CA or accessing a production private key.
function Assert-NotexAuthenticode([string] $Path, [string[]] $PublisherSha256) {
    $observedPins.Add(@($PublisherSha256))
    if ($testSigner -cnotin $PublisherSha256) { throw 'Test publisher is not approved.' }
    $testSigner
}
function Assert-Rejected([scriptblock] $Action, [string] $Pattern) {
    $failure = $null
    try { $null = & $Action } catch { $failure = $_ }
    if (!$failure -or $failure.ToString() -notmatch $Pattern) { throw "Expected rejection $Pattern. Actual: $failure" }
}
try {
    $notexEmbeddedSignatureRequired = $true
    $notexEmbeddedPublisherSha256 = @($oldPin)
    $installed = Install-NotexPackage $PortableArchive $directory $registry $shortcut ([Microsoft.Win32.RegistryOptions]::Volatile)
    if (!$installed.SignatureRequired -or @($installed.PublisherSha256).Count -ne 1 -or $installed.PublisherSha256[0] -cne $oldPin) {
        throw 'Signed install did not persist publisher policy.'
    }
    $before = Get-NotexHash (Join-Path $directory $manifestName)
    $notexEmbeddedSignatureRequired = $false
    Assert-Rejected { Install-NotexPackage $PortableArchive $directory $registry $shortcut } 'production signed installer'
    if ((Get-NotexHash (Join-Path $directory $manifestName)) -cne $before) { throw 'Unsigned update changed the install record.' }
    'PASS signed installation policy persists and unsigned downgrade cannot disable it'

    $notexEmbeddedSignatureRequired = $true
    $notexEmbeddedPublisherSha256 = @($oldPin, $nextPin)
    $rotated = Install-NotexPackage $PortableArchive $directory $registry $shortcut -PublisherSha256 @($foreignPin)
    if ($rotated.PublisherSha256.Count -ne 2 -or $rotated.PublisherSha256[1] -cne $nextPin) { throw 'Signed rollover policy was not saved.' }
    foreach ($pins in $observedPins) { if ($foreignPin -cin $pins) { throw 'Caller-provided pins overrode installed trust.' } }
    $before = Get-NotexHash (Join-Path $directory $manifestName)
    $testSigner = $foreignPin
    Assert-Rejected { Install-NotexPackage $PortableArchive $directory $registry $shortcut -PublisherSha256 @($foreignPin) } 'not approved'
    if ((Get-NotexHash (Join-Path $directory $manifestName)) -cne $before) { throw 'Wrong publisher changed the install record.' }
    'PASS rollover requires existing trust and caller pins cannot authorize another publisher'

    $testSigner = $oldPin
    $notexEmbeddedPublisherSha256 = @($nextPin)
    Assert-Rejected { Install-NotexPackage $PortableArchive $directory $registry $shortcut } 'retain its active publisher'
    if ((Get-NotexHash (Join-Path $directory $manifestName)) -cne $before) { throw 'Rejected next policy changed installed trust.' }
    $notexEmbeddedPublisherSha256 = @($oldPin, $nextPin)
    'PASS replacement publisher policy must validate the actual application signature'
    $expanded = Join-Path $root 'altered'
    [IO.Compression.ZipFile]::ExtractToDirectory((Get-Item -LiteralPath $PortableArchive).FullName, $expanded)
    $stream = [IO.File]::Open((Join-Path $expanded 'notex.exe'), [IO.FileMode]::Append)
    try { $stream.WriteByte(66) } finally { $stream.Dispose() }
    $changed = Join-Path $root 'same-version.zip'
    $archive = [IO.Compression.ZipFile]::Open($changed, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in @('notex.portable') + @($packageFiles.Keys)) {
            $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, (Join-Path $expanded $name), $name)
        }
    } finally { $archive.Dispose() }
    Assert-Rejected { Install-NotexPackage $changed $directory $registry $shortcut } 'requires a newer version'
    if ((Get-NotexHash (Join-Path $directory $manifestName)) -cne $before) { throw 'Replay rejection changed the install record.' }
    'PASS different signed executable bytes require a version increase before transaction writes'
    Remove-NotexInstall $directory $registry $shortcut $registry
    'PASS signed installation remains removable with its existing ownership checks'
} finally {
    $registry.Dispose()
    try { $user.DeleteSubKeyTree($keyName, $false) } finally { $user.Dispose() }
    $resolved = (Get-Item -LiteralPath $root).FullName
    if ($resolved -ceq $root -and [IO.Path]::GetDirectoryName($resolved) -ceq [IO.Path]::GetTempPath().TrimEnd('\') -and
        [IO.Path]::GetFileName($resolved) -cmatch '^notex-signed-policy-[a-f0-9]{32}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
