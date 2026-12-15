[CmdletBinding(DefaultParameterSetName = 'Install', SupportsShouldProcess)]
param(
    [Parameter(Mandatory, ParameterSetName = 'Install')]
    [string] $PortableArchive,
    [Parameter(Mandatory, ParameterSetName = 'Uninstall')]
    [switch] $Uninstall,
    [string] $InstallDirectory,
    [Parameter(ParameterSetName = 'Install')]
    [switch] $DesktopShortcut,
    [Parameter(ParameterSetName = 'Install')]
    [switch] $ShellIntegration,
    [switch] $RequireSignature,
    [string[]] $TrustedPublisherSha256 = @()
)

$ErrorActionPreference = 'Stop'
# The registered uninstaller may be started by a PowerShell 7 process that
# passes its own module search path to Windows PowerShell 5.1.
if ($PSVersionTable.PSEdition -eq 'Desktop') {
    $env:PSModulePath = (Join-Path $PSHOME 'Modules') + ';' + $env:PSModulePath
}
$setupScript = $PSCommandPath
$uninstallerName = 'Install-NoteX.ps1'
$manifestName = '.notex-install.json'
$pendingName = '.notex-install-pending.json'
$packageFiles = [ordered]@{
    'README.md' = 4MB
    'LICENSE' = 4MB
    'licenses/Scintilla.txt' = 4MB
    'licenses/Lexilla.txt' = 4MB
    'licenses/Boost.txt' = 4MB
    'licenses/Editor-Sort-NOTICE.txt' = 4MB
    'licenses/GCC-GPL-3.0.txt' = 4MB
    'licenses/GCC-Runtime-Exception-3.1.txt' = 4MB
    'licenses/Microsoft-STL-Apache-LLVM.txt' = 4MB
    'NoteX.exe' = 256MB
}
$ownedFiles = @($packageFiles.Keys) + $uninstallerName
$sortLicenseFiles = @('licenses/Editor-Sort-NOTICE.txt', 'licenses/GCC-GPL-3.0.txt',
    'licenses/GCC-Runtime-Exception-3.1.txt', 'licenses/Microsoft-STL-Apache-LLVM.txt')
# Releases before the translated selection sort shipped this exact smaller set.
$legacyPackageFiles = [ordered]@{}
foreach ($name in $packageFiles.Keys) {
    if ($name -cnotin $sortLicenseFiles) { $legacyPackageFiles[$name] = $packageFiles[$name] }
}
$legacyOwnedFiles = @($legacyPackageFiles.Keys) + $uninstallerName
# Releases up to 0.1.16 spelled the product and these two files in lowercase.
# Their ownership records stay valid; the files are the same directory entries.
$legacyProduct = 'notex'
$legacyFileNames = @{ 'notex.exe' = 'NoteX.exe'; 'install-notex.ps1' = 'Install-NoteX.ps1' }
$uninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall'
# The tests replace it with a temporary path after loading the functions.
$desktopShortcutPath = Join-Path ([Environment]::GetFolderPath('CommonDesktopDirectory')) 'NoteX.lnk'
$utf8 = [Text.UTF8Encoding]::new($false)
# The file types NoteX --register-shell lists under Open with.
$shellTextTypes = @(
    '.txt', '.log', '.md', '.csv', '.ini', '.cfg', '.properties', '.json', '.xml',
    '.yaml', '.yml', '.toml', '.diff', '.patch', '.rs', '.c', '.cpp', '.h',
    '.hpp', '.py', '.js', '.ts', '.html', '.css', '.bat', '.cmd', '.ps1'
)
# Replaced only in the production script copy, before that copy is signed.
$notexEmbeddedSignatureRequired = $false # NOTEX_SIGNING_REQUIRED
$notexEmbeddedPublisherSha256 = @() # NOTEX_SIGNING_PUBLISHERS

function Get-NotexCertificateSha256([Security.Cryptography.X509Certificates.X509Certificate2] $Certificate) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { [BitConverter]::ToString($sha.ComputeHash($Certificate.RawData)).Replace('-', '') }
    finally { $sha.Dispose() }
}

function ConvertTo-NotexPublisherPins([string[]] $Pins) {
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($pin in $Pins) {
        if ($pin -cmatch '^[A-Fa-f0-9]{64}$') { $pin = $pin.ToUpperInvariant() }
        elseif ($pin -cnotmatch '^AzureArtifactProfile:1\.3\.6\.1\.4\.1\.311\.97\.[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$') {
            throw 'Publisher pins must be SHA-256 certificate fingerprints (64 hex digits) or AzureArtifactProfile:<public profile EKU>.'
        }
        if ($seen.Add($pin)) { $pin }
    }
}

function Assert-NotexAuthenticode([string] $Path, [string[]] $PublisherSha256) {
    $pins = @(ConvertTo-NotexPublisherPins $PublisherSha256)
    if ($pins.Count -eq 0) { throw 'Signed releases require an approved publisher certificate fingerprint.' }
    $signature = Get-AuthenticodeSignature -LiteralPath $Path -ErrorAction Stop
    if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or
        $null -eq $signature.SignerCertificate) {
        throw "A trusted embedded Authenticode signature is required for $Path ($($signature.Status))."
    }
    $pin = Get-NotexCertificateSha256 $signature.SignerCertificate
    if ($null -eq $signature.TimeStamperCertificate) { throw "A trusted timestamp is required for $Path" }
    if ($pin -cin $pins) { return $pin }
    # Artifact Signing leaf keys change daily. Pin the profile EKU and the
    # Microsoft root, in addition to the verified subject and Authenticode trust.
    $certificate = $signature.SignerCertificate
    if ($certificate.Subject -ceq 'CN=Seizia, O=Seizia, L=Cheongju-si, S=North Chungcheong, C=KR') {
        $usage = $certificate.Extensions | Where-Object { $_.Oid.Value -ceq '2.5.29.37' }
        $oids = @($usage.EnhancedKeyUsages | ForEach-Object { $_.Value })
        $matched = @($pins | Where-Object {
            $_.StartsWith('AzureArtifactProfile:', [StringComparison]::Ordinal) -and $_.Substring(21) -cin $oids
        })
        if ($matched.Count -gt 0 -and '1.3.6.1.5.5.7.3.3' -cin $oids -and '1.3.6.1.4.1.311.97.1.0' -cin $oids) {
            $chain = [Security.Cryptography.X509Certificates.X509Chain]::new()
            try {
                # Authenticode above validates revocation and signing time. This
                # second chain is solely for root identity, including expired
                # but correctly timestamped leaf certificates.
                $chain.ChainPolicy.VerificationFlags = [Security.Cryptography.X509Certificates.X509VerificationFlags]::IgnoreNotTimeValid
                $chain.ChainPolicy.RevocationMode = [Security.Cryptography.X509Certificates.X509RevocationMode]::NoCheck
                if ($chain.Build($certificate)) {
                    $root = $chain.ChainElements[$chain.ChainElements.Count - 1].Certificate
                    if ((Get-NotexCertificateSha256 $root) -ceq '5367F20C7ADE0E2BCA790915056D086B720C33C1FA2A2661ACF787E3292E1270') {
                        return $matched[0]
                    }
                }
            } finally { $chain.Dispose() }
        }
    }
    throw "The signed publisher is not approved for $Path"
}

function Get-NotexItem([string] $Path) {
    try { Get-Item -LiteralPath $Path -Force -ErrorAction Stop }
    catch [System.Management.Automation.ItemNotFoundException] { $null }
}

# The name a file has in its directory, which may differ from $Path by case.
function Get-NotexDiskName([string] $Path) {
    $parent = [IO.Path]::GetDirectoryName($Path)
    if (![IO.Directory]::Exists($parent)) { return $null }
    foreach ($file in [IO.Directory]::GetFiles($parent, [IO.Path]::GetFileName($Path))) {
        return [IO.Path]::GetFileName($file)
    }
    $null
}

# Replacing a file keeps the directory entry an earlier release created, so an
# updated installation would keep showing notex.exe. The rename is cosmetic and
# runs after the installation is committed; a failure leaves a working install.
function Set-NotexDiskName([string] $Path) {
    $actual = Get-NotexDiskName $Path
    if ($null -eq $actual -or $actual -ceq [IO.Path]::GetFileName($Path)) { return }
    try { [IO.File]::Move((Join-Path ([IO.Path]::GetDirectoryName($Path)) $actual), $Path) }
    catch [IO.IOException], [UnauthorizedAccessException] { }
}

function Assert-NotexPlainPath([string] $Path, [bool] $Directory) {
    $item = Get-NotexItem $Path
    if ($null -ne $item -and (
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        ($item.PSIsContainer -ne $Directory)
    )) {
        throw "Expected an ordinary $(if ($Directory) { 'directory' } else { 'file' }) at $Path"
    }
    $ancestor = [IO.DirectoryInfo]::new([IO.Path]::GetDirectoryName($Path))
    while ($null -ne $ancestor) {
        $parent = Get-NotexItem $ancestor.FullName
        if ($null -ne $parent -and (
            !$parent.PSIsContainer -or ($parent.Attributes -band [IO.FileAttributes]::ReparsePoint)
        )) {
            throw "The path uses an unsupported parent directory at $($ancestor.FullName)"
        }
        $ancestor = $ancestor.Parent
    }
    $item
}

function Get-NotexHash([string] $Path) {
    if ($null -ne (Assert-NotexPlainPath $Path $false)) {
        return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
    }
    return $null
}

function Read-NotexJson([string] $Path) {
    $item = Assert-NotexPlainPath $Path $false
    if ($null -eq $item) { return $null }
    if ($item.Length -gt 128KB) { throw "Invalid NoteX installation record at $Path" }
    [IO.File]::ReadAllText($Path, $utf8) | ConvertFrom-Json
}

function Assert-NotexManifest($Manifest, [string] $Directory) {
    # Legacy x86 records stay readable so those installations can be removed.
    if ($null -eq $Manifest -or $Manifest.Schema -ne 1 -or $Manifest.Product -cnotin @('NoteX', $legacyProduct) -or
        $Manifest.Directory -ne $Directory -or $Manifest.Id -cnotmatch '^[a-f0-9]{32}$' -or
        $Manifest.Architecture -cnotin @('x86', 'x64', 'arm64') -or
        $Manifest.Version -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$') {
        throw "Invalid NoteX ownership record for $Directory"
    }
    $names = @($Manifest.Files.PSObject.Properties.Name)
    $expected = if ($names.Count -eq $ownedFiles.Count) { $ownedFiles }
        elseif ($names.Count -eq $legacyOwnedFiles.Count) { $legacyOwnedFiles }
        else { throw "Invalid NoteX file ownership record for $Directory" }
    foreach ($name in $names) {
        $current = if ($legacyFileNames.ContainsKey($name)) { $legacyFileNames[$name] } else { $name }
        if ($current -cnotin $expected) { throw "Invalid NoteX file ownership record for $name" }
    }
    foreach ($name in $expected) {
        if ($Manifest.Files.$name -cnotmatch '^[A-F0-9]{64}$') {
            throw "Invalid NoteX file ownership record for $name"
        }
    }
    $signatureFlag = $Manifest.PSObject.Properties['SignatureRequired']
    $signaturePins = $Manifest.PSObject.Properties['PublisherSha256']
    if ($null -ne $signatureFlag -and $signatureFlag.Value -isnot [bool]) { throw 'Invalid installation signature policy.' }
    if ($null -ne $signaturePins) {
        $validatedPins = @(ConvertTo-NotexPublisherPins @($signaturePins.Value))
        if ($null -eq $signatureFlag -or $signatureFlag.Value -ne $true -or $validatedPins.Count -eq 0) {
            throw 'Invalid installation publisher policy.'
        }
    } elseif ($null -ne $signatureFlag -and $signatureFlag.Value -eq $true) {
        throw 'The signed installation is missing its publisher policy.'
    }
}

function Assert-NotexExecutableIdle([string] $Path) {
    if ($null -eq (Assert-NotexPlainPath $Path $false)) { return }
    try {
        $stream = [IO.File]::Open(
            $Path, [IO.FileMode]::Open, [IO.FileAccess]::Write,
            ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)
        )
        $stream.Dispose()
    } catch [IO.IOException] {
        throw "Close NoteX and release any file locks before changing the installation at $Path"
    }
}

function Get-NotexExecutable([string] $Path) {
    $app = Get-Item -LiteralPath $Path
    # A release from before the NoteX spelling is still this product.
    $brand = $app.VersionInfo.ProductName + '|' + $app.VersionInfo.OriginalFilename
    if ($brand -cnotin @('NoteX|NoteX.exe', ($legacyProduct + '|notex.exe'))) {
        throw 'The archive does not contain a branded NoteX executable.'
    }
    $reader = [IO.BinaryReader]::new($app.OpenRead())
    try {
        if ($reader.BaseStream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5a4d) {
            throw 'Invalid NoteX executable header.'
        }
        $reader.BaseStream.Position = 0x3c
        $offset = $reader.ReadUInt32()
        if ($offset -lt 64 -or $offset -gt ($reader.BaseStream.Length - 26)) {
            throw 'Invalid NoteX PE offset.'
        }
        $reader.BaseStream.Position = $offset
        if ($reader.ReadUInt32() -ne 0x4550) { throw 'Invalid NoteX PE signature.' }
        $architecture = switch ($reader.ReadUInt16()) {
            0x8664 { 'x64' }
            0xaa64 { 'arm64' }
            default { throw 'NoteX installation requires a Windows x64 or ARM64 executable.' }
        }
        $reader.BaseStream.Position = $offset + 22
        if ($reader.ReadUInt16() -band 0x2000) { throw 'Expected NoteX.exe, not a DLL.' }
        $nativeMachine = $env:PROCESSOR_ARCHITEW6432
        if (!$nativeMachine) { $nativeMachine = $env:PROCESSOR_ARCHITECTURE }
        if (![Environment]::Is64BitOperatingSystem -or
            ($nativeMachine -eq 'AMD64' -and $architecture -eq 'arm64')) {
            throw "The $architecture NoteX package is incompatible with this Windows installation."
        }
    } finally {
        $reader.Dispose()
    }
    $info = $app.VersionInfo
    @{
        Architecture = $architecture
        Version = '{0}.{1}.{2}.{3}' -f $info.ProductMajorPart, $info.ProductMinorPart,
            $info.ProductBuildPart, $info.ProductPrivatePart
    }
}

function Expand-NotexPackage([string] $Archive, [string] $Stage) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archivePath = (Get-Item -LiteralPath $Archive).FullName
    $zip = [IO.Compression.ZipFile]::OpenRead($archivePath)
    try {
        $expectedFiles = if ($zip.Entries.Count -eq ($packageFiles.Count + 1)) { $packageFiles }
            elseif ($zip.Entries.Count -eq ($legacyPackageFiles.Count + 1)) { $legacyPackageFiles }
            else {
            throw 'Expected the files from a NoteX portable ZIP.'
        }
        $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        $buffer = [byte[]]::new(64KB)
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName
            # Packages from before the NoteX spelling carry notex.exe.
            $member = if ($name -ceq 'notex.exe') { $legacyFileNames[$name] } else { $name }
            if (!$seen.Add($member)) { throw "Duplicate package member $name" }
            if ($name -ceq 'notex.portable' -and $entry.Length -eq 0) { continue }
            if ($member -cnotin $expectedFiles.Keys -or $entry.Length -le 0 -or
                $entry.Length -gt $expectedFiles[$member]) {
                throw "Unexpected package member $name"
            }
            $destination = Join-Path $Stage $member
            $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($destination))
            $inputFile = $entry.Open()
            try {
                $output = [IO.File]::Open($destination, [IO.FileMode]::CreateNew)
                try {
                    $remaining = $entry.Length
                    while ($remaining -gt 0) {
                        $read = $inputFile.Read($buffer, 0, [int][Math]::Min($remaining, $buffer.Length))
                        if ($read -eq 0) { throw "Truncated package member $name" }
                        $output.Write($buffer, 0, $read)
                        $remaining -= $read
                    }
                    if ($inputFile.ReadByte() -ne -1) { throw "Oversized package member $name" }
                    $output.Flush($true)
                } finally { $output.Dispose() }
            } finally { $inputFile.Dispose() }
        }
    } finally { $zip.Dispose() }
    [IO.File]::WriteAllBytes((Join-Path $Stage $uninstallerName), [IO.File]::ReadAllBytes($setupScript))
}

function Copy-NotexAtomic([string] $Source, [string] $Destination, [bool] $Replace) {
    $null = Assert-NotexPlainPath $Destination $false
    $parent = [IO.Path]::GetDirectoryName($Destination)
    $null = [IO.Directory]::CreateDirectory($parent)
    $temporary = Join-Path $parent ('.notex-copy-' + [Guid]::NewGuid().ToString('N'))
    [IO.File]::Copy($Source, $temporary)
    try {
        $stream = [IO.File]::Open($temporary, [IO.FileMode]::Open, [IO.FileAccess]::Write)
        try { $stream.Flush($true) } finally { $stream.Dispose() }
        if ($Replace) { [IO.File]::Replace($temporary, $Destination, [NullString]::Value) }
        else { [IO.File]::Move($temporary, $Destination) }
    } finally { [IO.File]::Delete($temporary) }
}

function Remove-NotexStage([string] $Stage) {
    foreach ($base in @($Stage, (Join-Path $Stage 'previous'))) {
        foreach ($name in $ownedFiles + @($manifestName, $pendingName)) {
            $path = Join-Path $base $name
            if ($null -ne (Assert-NotexPlainPath $path $false)) { [IO.File]::Delete($path) }
        }
        Remove-NotexEmptyDirectory (Join-Path $base 'licenses')
    }
    Remove-NotexEmptyDirectory (Join-Path $Stage 'previous')
    Remove-NotexEmptyDirectory $Stage
}

function Remove-NotexEmptyDirectory([string] $Directory) {
    if ($null -ne (Assert-NotexPlainPath $Directory $true) -and
        @(Get-ChildItem -LiteralPath $Directory -Force).Count -eq 0) {
        [IO.Directory]::Delete($Directory)
    }
}

function Repair-NotexPending([string] $Directory) {
    $pending = Join-Path $Directory $pendingName
    $journal = Read-NotexJson $pending
    if ($null -eq $journal) { return }
    if ($journal.Stage -cnotmatch '^\.notex-stage-[a-f0-9]{32}$' -or
        $journal.NextHash -cnotmatch '^[A-F0-9]{64}$') {
        throw 'The pending NoteX installation record is invalid.'
    }
    Assert-NotexManifest $journal.Next $Directory
    if ($null -ne $journal.Previous) {
        Assert-NotexManifest $journal.Previous $Directory
        if ($journal.Previous.Id -cne $journal.Next.Id -or
            $journal.PreviousHash -cnotmatch '^[A-F0-9]{64}$') {
            throw 'The pending NoteX installation does not match the installed owner.'
        }
    }
    $stage = Join-Path ([IO.Path]::GetDirectoryName($Directory)) $journal.Stage
    $stageItem = Assert-NotexPlainPath $stage $true
    if ($null -ne $stageItem -and
        (Get-NotexHash (Join-Path $stage $pendingName)) -cne (Get-NotexHash $pending)) {
        throw 'The NoteX staging directory does not match this pending installation.'
    }
    $manifestPath = Join-Path $Directory $manifestName
    $installedHash = Get-NotexHash $manifestPath
    if ($installedHash -cne $journal.NextHash) {
        if ($installedHash -cne $journal.PreviousHash) {
            throw 'The NoteX ownership record changed during the pending installation.'
        }
        $restore = @()
        foreach ($name in $ownedFiles) {
            $destination = Join-Path $Directory $name
            $current = Get-NotexHash $destination
            $old = if ($null -ne $journal.Previous) { $journal.Previous.Files.$name }
            if ($current -ceq $old) { continue }
            if ($current -cne $journal.Next.Files.$name) {
                throw "The file changed during the pending NoteX installation at $destination"
            }
            $backup = Join-Path (Join-Path $stage 'previous') $name
            if ($null -ne $old -and (Get-NotexHash $backup) -cne $old) {
                throw "The NoteX rollback copy is unavailable at $backup"
            }
            $restore += [PSCustomObject]@{ Destination = $destination; Backup = $backup; Old = $old }
        }
        foreach ($item in $restore) {
            if ($null -eq $item.Old) { [IO.File]::Delete($item.Destination) }
            else { Copy-NotexAtomic $item.Backup $item.Destination $true }
        }
    }
    [IO.File]::Delete($pending)
    if ($null -ne $stageItem) { Remove-NotexStage $stage }
}

function Open-NotexRegistry(
    [Microsoft.Win32.RegistryKey] $Parent, $Manifest, [switch] $AllowForeign
) {
    $key = $Parent.OpenSubKey('notex', $true)
    if ($null -eq $key) { return $null }
    $location = $key.GetValue('InstallLocation')
    if ($null -eq $Manifest -or $key.GetValue('NotexInstallId') -cne $Manifest.Id -or
        ($location -ne $Manifest.Directory -and !($AllowForeign -and $null -eq $location))) {
        $key.Dispose()
        if ($AllowForeign) { return $null }
        throw 'An existing NoteX registration belongs to another installation.'
    }
    $key
}

function Remove-NotexRegistryValue(
    [Microsoft.Win32.RegistryKey] $Root, [string] $Path, [string] $Name, [string] $Expected
) {
    $key = $Root.OpenSubKey($Path, $true)
    if ($null -eq $key) { return }
    try {
        # The values written before the NoteX spelling differ only by case.
        if ($key.GetValue($Name) -eq $Expected) {
            $key.DeleteValue($Name, $false)
        }
    } finally { $key.Dispose() }
}

function Remove-NotexEmptyRegistryKey([Microsoft.Win32.RegistryKey] $Root, [string] $Path) {
    $key = $Root.OpenSubKey($Path, $true)
    if ($null -eq $key) { return }
    try { $empty = $key.ValueCount -eq 0 -and $key.SubKeyCount -eq 0 }
    finally { $key.Dispose() }
    if ($empty) { $Root.DeleteSubKey($Path, $false) }
}

function Remove-NotexShellRegistration([Microsoft.Win32.RegistryKey] $Root, [string] $Executable) {
    $command = '"' + $Executable + '" -- "%1"'
    $application = 'Software\Classes\Applications\notex.exe'
    $open = "$application\shell\open\command"
    $verb = 'Software\Classes\*\shell\notex.Edit'
    # These are the names written by NoteX --register-shell.
    foreach ($entry in @($open, "$verb\command")) {
        $key = $Root.OpenSubKey($entry, $true)
        if ($null -eq $key) { continue }
        try {
            if ($key.GetValue('', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) -ne $command -or
                $key.GetValueKind('') -ne [Microsoft.Win32.RegistryValueKind]::String) { continue }
            if ($entry -eq $open) {
                Remove-NotexRegistryValue $Root $application 'FriendlyAppName' 'NoteX'
                foreach ($extension in $shellTextTypes) {
                    Remove-NotexRegistryValue $Root "$application\SupportedTypes" $extension ''
                }
            } else {
                Remove-NotexRegistryValue $Root $verb '' 'Edit with NoteX'
                Remove-NotexRegistryValue $Root $verb 'Icon' ('"' + $Executable + '",0')
            }
            $key.DeleteValue('', $false)
        } finally { $key.Dispose() }
        if ($entry -eq $open) {
            foreach ($path in @($open, "$application\shell\open", "$application\shell",
                "$application\SupportedTypes", $application)) {
                Remove-NotexEmptyRegistryKey $Root $path
            }
        } else {
            Remove-NotexEmptyRegistryKey $Root "$verb\command"
            Remove-NotexEmptyRegistryKey $Root $verb
        }
    }
}

function Get-NotexRegistryValues($Manifest) {
    $directory = $Manifest.Directory
    $scriptPath = Join-Path $directory $uninstallerName
    $powerShell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $command = '"' + $powerShell + '" -NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File "' +
        $scriptPath + '" -Uninstall -InstallDirectory "' + $directory + '"'
    # Installed apps in Windows Settings starts UninstallString. NoteX.exe asks
    # first and shows the result; the quiet command is the same script as before.
    $interactive = '"' + (Join-Path $directory 'NoteX.exe') + '" --uninstall'
    [ordered]@{
        NotexInstallId = $Manifest.Id
        InstallLocation = $directory
        DisplayName = 'NoteX'
        Publisher = 'SEIZIA'
        DisplayVersion = $Manifest.Version
        DisplayIcon = '"' + (Join-Path $directory 'NoteX.exe') + '",0'
        UninstallString = $interactive
        QuietUninstallString = $command
        NoModify = 1
        NoRepair = 1
    }
}

# WScript.Shell rejects a path that the system code page cannot represent, so an
# installation folder such as a Korean one on English Windows would fail. The
# shell folder object stores Unicode; it opens an empty file as a new shortcut.
function New-NotexShortcut([string] $Path, [string] $Executable) {
    [IO.File]::WriteAllBytes($Path, [byte[]]::new(0))
    $shell = New-Object -ComObject Shell.Application
    $folder = $shell.NameSpace([IO.Path]::GetDirectoryName($Path))
    $item = if ($null -ne $folder) { $folder.ParseName([IO.Path]::GetFileName($Path)) }
    $link = if ($null -ne $item) { $item.GetLink }
    if ($null -eq $link) { throw "The shortcut could not be created at $Path" }
    $link.Path = $Executable
    $link.SetIconLocation($Executable, 0)
    $link.WorkingDirectory = [IO.Path]::GetDirectoryName($Executable)
    $link.Description = 'NoteX'
    $link.Save($Path)
}

function Register-NotexInstall(
    [Microsoft.Win32.RegistryKey] $Parent, $Manifest, [string] $Shortcut,
    [Microsoft.Win32.RegistryOptions] $Options
) {
    $key = Open-NotexRegistry $Parent $Manifest
    if ($null -eq $key) {
        $key = $Parent.CreateSubKey('notex', [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree, $Options)
    }
    try {
        foreach ($value in (Get-NotexRegistryValues $Manifest).GetEnumerator()) {
            $key.SetValue($value.Key, $value.Value)
        }
        # Earlier releases created notex.lnk. Replace it only while it is still
        # the unmodified shortcut this installer recorded.
        $shortcutName = Get-NotexDiskName $Shortcut
        $shortcutHash = $key.GetValue('NotexShortcutHash')
        if ($null -ne $shortcutName -and $shortcutName -cne [IO.Path]::GetFileName($Shortcut) -and
            $null -ne (Assert-NotexPlainPath $Shortcut $false) -and
            $shortcutHash -and (Get-NotexHash $Shortcut) -ceq $shortcutHash) {
            [IO.File]::Delete($Shortcut)
        }
        if ($null -eq (Assert-NotexPlainPath $Shortcut $false)) {
            $parentDirectory = [IO.Path]::GetDirectoryName($Shortcut)
            $null = [IO.Directory]::CreateDirectory($parentDirectory)
            $stagedShortcut = Join-Path $parentDirectory ('.notex-' + [Guid]::NewGuid().ToString('N') + '.lnk')
            try {
                New-NotexShortcut $stagedShortcut (Join-Path $Manifest.Directory 'NoteX.exe')
                $hash = Get-NotexHash $stagedShortcut
                [IO.File]::Move($stagedShortcut, $Shortcut)
                $key.SetValue('NotexShortcutHash', $hash)
            } finally { [IO.File]::Delete($stagedShortcut) }
        }
    } finally { $key.Dispose() }
}

# The desktop shortcut is optional. Like the Start Menu one it is recorded by the
# hash of the shortcut this installer wrote, so a shortcut the user replaced or
# changed is left alone, and removing the option deletes only the recorded one.
function Set-NotexDesktopShortcut([Microsoft.Win32.RegistryKey] $Registry, $Manifest, [bool] $Wanted) {
    $key = Open-NotexRegistry $Registry $Manifest
    if ($null -eq $key) { return }
    try {
        $hash = $key.GetValue('NotexDesktopShortcutHash')
        $current = Get-NotexHash $desktopShortcutPath
        if (!$Wanted) {
            if ($hash -and $current -ceq $hash) { [IO.File]::Delete($desktopShortcutPath) }
            $key.DeleteValue('NotexDesktopShortcutHash', $false)
            return
        }
        if ($null -ne $current) { return }
        $parentDirectory = [IO.Path]::GetDirectoryName($desktopShortcutPath)
        $null = [IO.Directory]::CreateDirectory($parentDirectory)
        $staged = Join-Path $parentDirectory ('.notex-' + [Guid]::NewGuid().ToString('N') + '.lnk')
        try {
            New-NotexShortcut $staged (Join-Path $Manifest.Directory 'NoteX.exe')
            $hash = Get-NotexHash $staged
            [IO.File]::Move($staged, $desktopShortcutPath)
            $key.SetValue('NotexDesktopShortcutHash', $hash)
        } finally { [IO.File]::Delete($staged) }
    } finally { $key.Dispose() }
}

# Edit with NoteX in the Explorer menu and NoteX in Open with, for every user of
# the PC. These are the values NoteX --register-shell writes for one user, and
# Remove-NotexShellRegistration removes either set.
function Set-NotexShellIntegration(
    [Microsoft.Win32.RegistryKey] $Root, [string] $Executable, [bool] $Wanted,
    [Microsoft.Win32.RegistryOptions] $Options = [Microsoft.Win32.RegistryOptions]::None
) {
    if (!$Wanted) {
        Remove-NotexShellRegistration $Root $Executable
        return
    }
    $command = '"' + $Executable + '" -- "%1"'
    $access = [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree
    $application = $Root.CreateSubKey('Software\Classes\Applications\notex.exe', $access, $Options)
    try {
        $application.SetValue('FriendlyAppName', 'NoteX')
        $open = $application.CreateSubKey('shell\open\command', $access, $Options)
        try { $open.SetValue('', $command) } finally { $open.Dispose() }
        $types = $application.CreateSubKey('SupportedTypes', $access, $Options)
        try { foreach ($extension in $shellTextTypes) { $types.SetValue($extension, '') } }
        finally { $types.Dispose() }
    } finally { $application.Dispose() }
    $verb = $Root.CreateSubKey('Software\Classes\*\shell\notex.Edit', $access, $Options)
    try {
        $verb.SetValue('', 'Edit with NoteX')
        $verb.SetValue('Icon', '"' + $Executable + '",0')
        $verbCommand = $verb.CreateSubKey('command', $access, $Options)
        try { $verbCommand.SetValue('', $command) } finally { $verbCommand.Dispose() }
    } finally { $verb.Dispose() }
}

function Install-NotexPackage(
    [string] $Archive, [string] $Directory, [Microsoft.Win32.RegistryKey] $Registry, [string] $Shortcut,
    [Microsoft.Win32.RegistryOptions] $RegistryOptions = [Microsoft.Win32.RegistryOptions]::None,
    [switch] $SignatureRequired,
    [string[]] $PublisherSha256 = @()
) {
    $null = Assert-NotexPlainPath $Directory $true
    Repair-NotexPending $Directory
    $manifestPath = Join-Path $Directory $manifestName
    $old = Read-NotexJson $manifestPath
    if ($null -ne $old) { Assert-NotexManifest $old $Directory }
    $oldSigned = $null -ne $old -and $old.SignatureRequired -eq $true
    $signed = $oldSigned -or $notexEmbeddedSignatureRequired -or $SignatureRequired
    if ($oldSigned -and !$notexEmbeddedSignatureRequired) {
        throw 'A signed installation can only be updated with a production signed installer.'
    }
    $pins = if ($oldSigned) { @($old.PublisherSha256) }
        elseif ($notexEmbeddedSignatureRequired) { @($notexEmbeddedPublisherSha256) }
        else { @($PublisherSha256) }
    $pins = @(ConvertTo-NotexPublisherPins $pins)
    if ($signed) {
        $null = Assert-NotexAuthenticode $setupScript $pins
    }
    $nextPins = if ($notexEmbeddedSignatureRequired) { @(ConvertTo-NotexPublisherPins $notexEmbeddedPublisherSha256) } else { $pins }
    $registered = Open-NotexRegistry $Registry $old
    if ($null -ne $registered) { $registered.Dispose() }
    if ($null -ne (Get-NotexItem (Join-Path $Directory 'notex.portable'))) {
        throw 'This directory contains a portable profile marker. Choose a separate installation directory.'
    }
    if ($null -ne $old) { Assert-NotexExecutableIdle (Join-Path $Directory 'NoteX.exe') }
    foreach ($name in $ownedFiles) {
        $current = Get-NotexHash (Join-Path $Directory $name)
        $previous = if ($null -ne $old) { $old.Files.$name }
        if ($current -cne $previous) {
            throw "The installer does not own the current contents of $(Join-Path $Directory $name)"
        }
    }

    $parent = [IO.Path]::GetDirectoryName($Directory)
    $stageName = '.notex-stage-' + [Guid]::NewGuid().ToString('N')
    $stage = Join-Path $parent $stageName
    $null = [IO.Directory]::CreateDirectory($stage)
    $journalWritten = $false
    try {
        Expand-NotexPackage $Archive $stage
        $metadata = Get-NotexExecutable (Join-Path $stage 'NoteX.exe')
        if ($signed) {
            $null = Assert-NotexAuthenticode (Join-Path $stage 'NoteX.exe') $pins
            # The same valid signature can match both a leaf pin and a profile
            # pin. Verify the next policy itself when transitioning formats.
            try { $null = Assert-NotexAuthenticode (Join-Path $stage 'NoteX.exe') $nextPins }
            catch { throw 'The next release policy must retain its active publisher.' }
        }
        if ($null -ne $old -and (
            $old.Architecture -cne $metadata.Architecture -or [version]$old.Version -gt [version]$metadata.Version
        )) {
            throw 'An update must use the installed architecture and the same or a newer version.'
        }
        if ($oldSigned -and [version]$old.Version -eq [version]$metadata.Version -and
            (Get-NotexHash (Join-Path $stage 'NoteX.exe')) -cne $old.Files.'NoteX.exe') {
            throw 'A signed update with different executable bytes requires a newer version.'
        }
        $files = [ordered]@{}
        foreach ($name in $ownedFiles) {
            $hash = Get-NotexHash (Join-Path $stage $name)
            if ($null -eq $hash -and $name -cin $sortLicenseFiles) { continue }
            if ($null -eq $hash) { throw "Missing staged NoteX file $name" }
            $files[$name] = $hash
            if ($null -ne $old) {
                $source = Join-Path $Directory $name
                if ((Get-NotexHash $source) -cne $old.Files.$name) { throw "Installed file changed at $source" }
                if ($null -ne $old.Files.$name) {
                    $backup = Join-Path (Join-Path $stage 'previous') $name
                    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($backup))
                    [IO.File]::Copy($source, $backup)
                    if ((Get-NotexHash $backup) -cne $old.Files.$name) { throw "Installed file changed at $source" }
                }
            }
        }
        $next = [PSCustomObject]@{
            Schema = 1
            Product = 'NoteX'
            Directory = $Directory
            Id = if ($null -eq $old) { [Guid]::NewGuid().ToString('N') } else { $old.Id }
            Architecture = $metadata.Architecture
            Version = $metadata.Version
            Files = [PSCustomObject]$files
        }
        Assert-NotexManifest $next $Directory
        if ($null -ne $old -and @($old.Files.PSObject.Properties).Count -gt $files.Count) {
            throw 'An update cannot remove required NoteX package files.'
        }
        if ($signed) {
            $next | Add-Member -NotePropertyName SignatureRequired -NotePropertyValue $true
            $next | Add-Member -NotePropertyName PublisherSha256 -NotePropertyValue @($nextPins)
        }
        $stagedManifest = Join-Path $stage $manifestName
        [IO.File]::WriteAllText($stagedManifest, ($next | ConvertTo-Json -Depth 5), $utf8)
        $journal = @{
            Stage = $stageName
            Next = $next
            NextHash = Get-NotexHash $stagedManifest
        }
        if ($null -ne $old) {
            $journal.Previous = $old
            $journal.PreviousHash = Get-NotexHash $manifestPath
        }
        $stagedJournal = Join-Path $stage $pendingName
        [IO.File]::WriteAllText($stagedJournal, ($journal | ConvertTo-Json -Depth 7), $utf8)
        Copy-NotexAtomic $stagedJournal (Join-Path $Directory $pendingName) $false
        $journalWritten = $true
        try {
            foreach ($name in $files.Keys) {
                $destination = Join-Path $Directory $name
                $before = if ($null -ne $old) { $old.Files.$name }
                if ((Get-NotexHash $destination) -cne $before) { throw "Installed file changed at $destination" }
                if ($before -cne $files[$name]) {
                    Copy-NotexAtomic (Join-Path $stage $name) $destination ($null -ne $before)
                }
            }
            if ((Get-NotexHash $manifestPath) -cne $journal.PreviousHash) {
                throw 'The NoteX ownership record changed during installation.'
            }
            Copy-NotexAtomic $stagedManifest $manifestPath ($null -ne $old)
        } catch {
            $failure = $_
            Repair-NotexPending $Directory
            throw $failure
        }
        Repair-NotexPending $Directory
        foreach ($name in $files.Keys) { Set-NotexDiskName (Join-Path $Directory $name) }
        Register-NotexInstall $Registry $next $Shortcut $RegistryOptions
        $next
    } finally {
        if (!$journalWritten) { Remove-NotexStage $stage }
    }
}

# Removes the shortcut and the uninstall values this installation registered.
function Remove-NotexRegistration([Microsoft.Win32.RegistryKey] $Registry, $Manifest, [string] $Shortcut) {
    $key = Open-NotexRegistry $Registry $Manifest -AllowForeign
    if ($null -eq $key) { return }
    try {
        $hash = $key.GetValue('NotexShortcutHash')
        if ($hash -and (Get-NotexHash $Shortcut) -ceq $hash) { [IO.File]::Delete($Shortcut) }
        if ($hash -cmatch '^[A-F0-9]{64}$') { $key.DeleteValue('NotexShortcutHash', $false) }
        $hash = $key.GetValue('NotexDesktopShortcutHash')
        if ($hash -and (Get-NotexHash $desktopShortcutPath) -ceq $hash) { [IO.File]::Delete($desktopShortcutPath) }
        if ($hash -cmatch '^[A-F0-9]{64}$') { $key.DeleteValue('NotexDesktopShortcutHash', $false) }
        foreach ($value in (Get-NotexRegistryValues $Manifest).GetEnumerator()) {
            if ($value.Key -cin @('NotexInstallId', 'InstallLocation')) { continue }
            # An installation written before the NoteX spelling holds the
            # same values in lowercase.
            if ($key.GetValue($value.Key) -eq $value.Value) {
                $key.DeleteValue($value.Key, $false)
            }
        }
        $key.DeleteValue('InstallLocation', $false)
        $key.DeleteValue('NotexInstallId', $false)
        $removeRegistryKey = $key.ValueCount -eq 0 -and $key.SubKeyCount -eq 0
    } finally { $key.Dispose() }
    if ($removeRegistryKey) { $Registry.DeleteSubKey('notex', $false) }
}

function Remove-NotexInstall(
    [string] $Directory, [Microsoft.Win32.RegistryKey] $Registry, [string] $Shortcut,
    [Microsoft.Win32.RegistryKey] $ShellRegistry
) {
    $null = Assert-NotexPlainPath $Directory $true
    Repair-NotexPending $Directory
    $manifestPath = Join-Path $Directory $manifestName
    $manifest = Read-NotexJson $manifestPath
    if ($null -eq $manifest) { return }
    Assert-NotexManifest $manifest $Directory
    Assert-NotexExecutableIdle (Join-Path $Directory 'NoteX.exe')
    foreach ($name in @('NoteX.exe') + @($manifest.Files.PSObject.Properties.Name | Where-Object { $_ -ne 'NoteX.exe' -and $_ -ne $uninstallerName })) {
        $path = Join-Path $Directory $name
        if ((Get-NotexHash $path) -ceq $manifest.Files.$name) { [IO.File]::Delete($path) }
    }
    if ($null -ne $ShellRegistry) {
        Remove-NotexShellRegistration $ShellRegistry (Join-Path $Directory 'NoteX.exe')
    }
    Remove-NotexRegistration $Registry $manifest $Shortcut
    $scriptPath = Join-Path $Directory $uninstallerName
    if ((Get-NotexHash $scriptPath) -ceq $manifest.Files.$uninstallerName) { [IO.File]::Delete($scriptPath) }
    [IO.File]::Delete($manifestPath)
    Remove-NotexEmptyDirectory (Join-Path $Directory 'licenses')
    Remove-NotexEmptyDirectory $Directory
}

# Releases up to 0.1.16 installed for one user, under that user's registry and
# Start Menu. Returns that installation when its registration and its ownership
# record agree, otherwise nothing.
function Get-NotexUserInstall([Microsoft.Win32.RegistryKey] $Registry) {
    $key = $Registry.OpenSubKey('notex')
    if ($null -eq $key) { return $null }
    try {
        $location = $key.GetValue('InstallLocation')
        $id = $key.GetValue('NotexInstallId')
    } finally { $key.Dispose() }
    if ($location -isnot [string] -or $id -isnot [string]) { return $null }
    try {
        $directory = [IO.Path]::GetFullPath($location).TrimEnd('\', '/')
        $manifest = Read-NotexJson (Join-Path $directory $manifestName)
        if ($null -eq $manifest) { return $null }
        Assert-NotexManifest $manifest $directory
    } catch { return $null }
    if ($manifest.Id -cne $id) { return $null }
    [PSCustomObject]@{ Directory = $directory; Manifest = $manifest }
}

# Open with, Edit with NoteX and file type registrations belong to the user and
# name the executable. They keep working by naming the new one; a value that
# names anything else is left alone.
function Move-NotexShellRegistration(
    [Microsoft.Win32.RegistryKey] $Root, [string] $OldExecutable, [string] $NewExecutable
) {
    $application = 'Software\Classes\Applications\notex.exe'
    $verb = 'Software\Classes\*\shell\notex.Edit'
    $values = @(
        @("$application\shell\open\command", '', '"{0}" -- "%1"'),
        @("$verb\command", '', '"{0}" -- "%1"'),
        @($verb, 'Icon', '"{0}",0'),
        @('Software\Classes\notex.TextDocument\shell\open\command', '', '"{0}" -- "%1"'),
        # The labels follow only where the earlier release wrote them.
        @($application, 'FriendlyAppName', 'notex', 'NoteX'),
        @($verb, '', 'Edit with notex', 'Edit with NoteX')
    )
    foreach ($value in $values) {
        $key = $Root.OpenSubKey($value[0], $true)
        if ($null -eq $key) { continue }
        try {
            $current = $key.GetValue($value[1], $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            if ($current -isnot [string] -or
                $key.GetValueKind($value[1]) -ne [Microsoft.Win32.RegistryValueKind]::String) { continue }
            if ($value.Count -eq 4) {
                if ($current -ceq $value[2]) { $key.SetValue($value[1], $value[3]) }
            } elseif ($current -eq ($value[2] -f $OldExecutable)) {
                $key.SetValue($value[1], ($value[2] -f $NewExecutable))
            }
        } finally { $key.Dispose() }
    }
}

# An installed copy loads each user's plugins from the profile, because its own
# folder can be changed only by administrators. Plugins kept beside the earlier
# executable move there. Nothing already in the profile is replaced.
function Move-NotexUserPlugins([string] $Source, [string] $Destination) {
    if ($null -eq (Assert-NotexPlainPath $Source $true)) { return }
    $null = [IO.Directory]::CreateDirectory($Destination)
    $null = Assert-NotexPlainPath $Destination $true
    foreach ($entry in [IO.Directory]::GetFileSystemEntries($Source)) {
        $item = Get-NotexItem $entry
        if ($null -eq $item -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
        $target = Join-Path $Destination $item.Name
        if ($null -eq (Get-NotexItem $target)) {
            if ($item.PSIsContainer) { [IO.Directory]::Move($entry, $target) } else { [IO.File]::Move($entry, $target) }
        } elseif ($item.PSIsContainer -and $item.Name -eq 'Config') {
            # Definition files join the plugin settings the profile already holds.
            Move-NotexUserPlugins $entry $target
        }
    }
    Remove-NotexEmptyDirectory $Source
}

# After the installation for all users is in place: carry over what belongs to
# the user, then remove the files and registration the earlier one owned.
function Move-NotexUserInstall(
    $Previous, [string] $Directory, [Microsoft.Win32.RegistryKey] $Registry, [string] $Shortcut,
    [Microsoft.Win32.RegistryKey] $ShellRegistry, [string] $PluginRoot
) {
    $oldExecutable = Join-Path $Previous.Directory 'NoteX.exe'
    $newExecutable = Join-Path $Directory 'NoteX.exe'
    if ($oldExecutable -ne $newExecutable) {
        Move-NotexShellRegistration $ShellRegistry $oldExecutable $newExecutable
    }
    Move-NotexUserPlugins (Join-Path $Previous.Directory 'plugins') $PluginRoot
    if ($Previous.Directory -eq $Directory) {
        Remove-NotexRegistration $Registry $Previous.Manifest $Shortcut
    } else {
        Remove-NotexInstall $Previous.Directory $Registry $Shortcut $null
    }
}

function Test-NotexAdministrator {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    try {
        ([Security.Principal.WindowsPrincipal]$identity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    } finally { $identity.Dispose() }
}

# Starts this script again with administrator rights and returns its exit code.
# The request travels as an encoded command, so no path needs command-line quoting.
function Start-NotexElevated {
    $literal = { param($Value) "'" + ([string]$Value -replace "'", "''") + "'" }
    $command = '& ' + (& $literal $setupScript)
    if ($Uninstall) { $command += ' -Uninstall' }
    else {
        $command += ' -PortableArchive ' + (& $literal (Get-Item -LiteralPath $PortableArchive).FullName)
        if ($DesktopShortcut) { $command += ' -DesktopShortcut' }
        if ($ShellIntegration) { $command += ' -ShellIntegration' }
    }
    $command += ' -InstallDirectory ' + (& $literal $InstallDirectory)
    if ($RequireSignature) { $command += ' -RequireSignature' }
    if ($TrustedPublisherSha256.Count -gt 0) {
        $command += ' -TrustedPublisherSha256 ' + (@($TrustedPublisherSha256 | ForEach-Object { & $literal $_ }) -join ',')
    }
    $arguments = @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'RemoteSigned', '-EncodedCommand',
        [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command)))
    $powerShell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    try {
        $process = Start-Process -FilePath $powerShell -ArgumentList $arguments -Verb RunAs -WindowStyle Hidden -PassThru -Wait
    } catch {
        throw 'Administrator approval is required to change the NoteX installation for all users.'
    }
    try { $process.ExitCode } finally { $process.Dispose() }
}

if ($MyInvocation.InvocationName -eq '.') { return }
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)

if ([string]::IsNullOrWhiteSpace($InstallDirectory)) {
    # A 32-bit host reports the x86 folder in ProgramFiles.
    $programFiles = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
    $InstallDirectory = Join-Path $programFiles 'NoteX'
}
$InstallDirectory = [IO.Path]::GetFullPath($InstallDirectory)
if ($InstallDirectory -eq [IO.Path]::GetPathRoot($InstallDirectory)) {
    throw 'Choose an installation directory below the drive root.'
}
$InstallDirectory = $InstallDirectory.TrimEnd('\', '/')
$profileDirectory = [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'notex'))
if ($InstallDirectory -eq $profileDirectory -or
    $InstallDirectory.StartsWith(($profileDirectory + '\'), [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose an installation directory separate from the NoteX profile.'
}
$action = if ($Uninstall) { 'Uninstall NoteX for all users' } else { 'Install NoteX for all users' }
if (!$PSCmdlet.ShouldProcess($InstallDirectory, $action)) { return }

if (!(Test-NotexAdministrator)) {
    # Program Files, the machine registry and the common Start Menu need
    # administrator rights. The elevated copy cannot write to this console.
    $exitCode = Start-NotexElevated
    if ($exitCode -ne 0) {
        throw "The elevated NoteX installer stopped with exit code $exitCode. Run this script from an elevated PowerShell to see the reason."
    }
    if ($Uninstall) { "Removed owned NoteX files from $InstallDirectory" } else { "Installed NoteX at $InstallDirectory" }
    return
}

$lock = [Threading.Mutex]::new($false, 'Global\notex-setup')
$acquired = $false
try {
    try { $acquired = $lock.WaitOne(0) } catch [Threading.AbandonedMutexException] { $acquired = $true }
    if (!$acquired) { throw 'Another NoteX installer is running.' }
    $view = if ([Environment]::Is64BitOperatingSystem) { 'Registry64' } else { 'Registry32' }
    $machine = [Microsoft.Win32.RegistryKey]::OpenBaseKey('LocalMachine', $view)
    $user = [Microsoft.Win32.RegistryKey]::OpenBaseKey('CurrentUser', $view)
    try {
        $registry = $machine.CreateSubKey($uninstallKey)
        $userRegistry = $user.CreateSubKey($uninstallKey)
        try {
            $shortcut = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'NoteX.lnk'
            $userShortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'NoteX.lnk'
            $previous = Get-NotexUserInstall $userRegistry
            if ($null -ne $previous) { Assert-NotexExecutableIdle (Join-Path $previous.Directory 'NoteX.exe') }
            if ($Uninstall) {
                Remove-NotexInstall $InstallDirectory $registry $shortcut $user
                Remove-NotexShellRegistration $machine (Join-Path $InstallDirectory 'NoteX.exe')
                if ($null -ne $previous) {
                    if ($previous.Directory -eq $InstallDirectory) {
                        Remove-NotexRegistration $userRegistry $previous.Manifest $userShortcut
                    } else {
                        Remove-NotexInstall $previous.Directory $userRegistry $userShortcut $user
                    }
                }
                "Removed owned NoteX files from $InstallDirectory"
            } else {
                $manifest = Install-NotexPackage $PortableArchive $InstallDirectory $registry $shortcut -SignatureRequired:$RequireSignature -PublisherSha256 $TrustedPublisherSha256
                Set-NotexDesktopShortcut $registry $manifest $DesktopShortcut.IsPresent
                Set-NotexShellIntegration $machine (Join-Path $InstallDirectory 'NoteX.exe') $ShellIntegration.IsPresent
                "Installed NoteX $($manifest.Version) at $InstallDirectory"
                if ($null -ne $previous) {
                    # The new installation is complete either way.
                    try {
                        Move-NotexUserInstall $previous $InstallDirectory $userRegistry $userShortcut $user (Join-Path $profileDirectory 'plugins')
                        "Moved the earlier installation for this user from $($previous.Directory)"
                    } catch {
                        "The earlier installation for this user remains at $($previous.Directory): $_"
                    }
                }
            }
        } finally { $registry.Dispose(); $userRegistry.Dispose() }
    } finally { $machine.Dispose(); $user.Dispose() }
} finally {
    if ($acquired) { $lock.ReleaseMutex() }
    $lock.Dispose()
}
