[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateSet('x64', 'arm64')]
    [string] $Architecture,
    [Parameter(Mandatory)]
    [string] $Executable,
    [Parameter(Mandatory)]
    [string] $PortableArchive,
    [string] $SetupExecutable,
    [string] $SetupArchive,
    [string] $Checksums,
    [string] $InstallerScript = (Join-Path $PSScriptRoot 'Install-NoteX.ps1'),
    [switch] $RequireSignature,
    [string[]] $TrustedPublisherSha256 = @()
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
# License texts of the original components come from the pinned external build
# inputs, which stay outside the checkout (UPSTREAM.md).
. (Join-Path $repo 'scripts/upstream-path.ps1')
$upstream = Get-NotexUpstreamRoot -ProjectRoot $repo
if (!(Test-Path -LiteralPath (Join-Path $upstream 'scintilla/License.txt') -PathType Leaf)) {
    throw "The original build inputs are missing at $upstream. Run scripts/prepare-source.ps1 first."
}

function Get-ReleasePeArchitecture([IO.FileInfo] $File) {
    $reader = [IO.BinaryReader]::new($File.OpenRead())
    try {
        $stream = $reader.BaseStream
        if ($stream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5a4d) {
            throw "Invalid executable header in $($File.Name)."
        }
        $stream.Position = 0x3c
        $offset = $reader.ReadUInt32()
        if ($offset -lt 64 -or $offset -gt ($stream.Length - 94)) {
            throw "Invalid PE offset in $($File.Name)."
        }
        $stream.Position = $offset
        if ($reader.ReadUInt32() -ne 0x4550) {
            throw "Invalid PE signature in $($File.Name)."
        }
        $machine = $reader.ReadUInt16()
        $stream.Position = $offset + 20
        $optionalHeaderSize = $reader.ReadUInt16()
        $characteristics = $reader.ReadUInt16()
        if ($optionalHeaderSize -lt 70 -or $stream.Length -lt ($offset + 24 + $optionalHeaderSize) -or
            ($characteristics -band 0x0002) -eq 0 -or ($characteristics -band 0x2000) -ne 0 -or
            $reader.ReadUInt16() -ne 0x020b) {
            throw "Expected a 64-bit PE executable in $($File.Name)."
        }
        $stream.Position = $offset + 92
        if ($reader.ReadUInt16() -ne 2) {
            throw "Expected a Windows GUI executable in $($File.Name)."
        }
        switch ($machine) {
            0x8664 { 'x64' }
            0xaa64 { 'arm64' }
            default { throw "Unsupported Windows architecture in $($File.Name)." }
        }
    } finally {
        $reader.Dispose()
    }
}

function Get-ReleaseEntryHash([IO.Compression.ZipArchiveEntry] $Entry) {
    $stream = $Entry.Open()
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '')
    } finally {
        $sha.Dispose()
        $stream.Dispose()
    }
}

function Test-ReleaseZip([IO.FileInfo] $File, $Expected) {
    $zip = [IO.Compression.ZipFile]::OpenRead($File.FullName)
    try {
        $remaining = [Collections.Generic.Dictionary[string, object]]::new([StringComparer]::Ordinal)
        foreach ($name in $Expected.Keys) {
            $remaining.Add($name, $Expected[$name])
        }
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName
            if (!$remaining.ContainsKey($name)) {
                throw "Unexpected or duplicate member $name in $($File.Name)."
            }
            $reference = $remaining[$name]
            if ($null -eq $reference) {
                if ($entry.Length -ne 0) { throw "Expected empty portable marker in $($File.Name)." }
            } else {
                if ($entry.Length -ne $reference.Length -or
                    (Get-ReleaseEntryHash $entry) -cne $reference.Hash) {
                    throw "Packaged $name differs from its source in $($File.Name)."
                }
            }
            $null = $remaining.Remove($name)
        }
        if ($remaining.Count -ne 0) {
            throw "Missing archive members in $($File.Name) - $($remaining.Keys -join ', ')."
        }
    } finally {
        $zip.Dispose()
    }
}

function Get-ReleaseReference([string] $Path) {
    $item = Get-Item -LiteralPath $Path
    @{
        Length = $item.Length
        Hash = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
    }
}

function Get-PackagedReadmeReference {
    $readme = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot 'README.md'))
    $noticeSource = Join-Path $upstream 'PowerEditor/src/uchardet/uchardet.cpp'
    $encoding = [Text.Encoding]::UTF8
    $source = [IO.File]::ReadAllText($noticeSource, $encoding)
    $notice = [regex]::Match($source, '(?s)/\* \*{5} BEGIN LICENSE BLOCK \*{5}.*?\*{5} END LICENSE BLOCK \*{5} \*/')
    if (!$notice.Success) { throw 'The bundled uchardet notice could not be read.' }
    $appendix = $encoding.GetBytes("`r`n`r`n## uchardet license notice`r`n`r`n$($notice.Value)`r`n")
    $lucideHeading = $encoding.GetBytes("`r`n## Lucide icon license notice`r`n`r`n")
    $lucideLicense = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot 'assets/Lucide-LICENSE.txt'))
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $null = $sha.TransformBlock($readme, 0, $readme.Length, $null, 0)
        $null = $sha.TransformBlock($appendix, 0, $appendix.Length, $null, 0)
        $null = $sha.TransformBlock($lucideHeading, 0, $lucideHeading.Length, $null, 0)
        $null = $sha.TransformFinalBlock($lucideLicense, 0, $lucideLicense.Length)
        @{
            Length = $readme.Length + $appendix.Length + $lucideHeading.Length + $lucideLicense.Length
            Hash = [BitConverter]::ToString($sha.Hash).Replace('-', '')
        }
    } finally {
        $sha.Dispose()
    }
}

function Assert-ReleaseSetupPayload([IO.FileInfo] $Setup, $Payloads) {
    # Map setup as data. Verification never runs code from the assembled EXE.
    if (!('NotexSetupResources' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.Cryptography;

public static class NotexSetupResources
{
    private const uint LoadAsDataFile = 0x2;
    private const uint LoadAsImageResource = 0x20;
    private static readonly IntPtr RawData = (IntPtr)10;

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, ExactSpelling = true, SetLastError = true)]
    private static extern IntPtr LoadLibraryExW(string path, IntPtr file, uint flags);
    [DllImport("kernel32.dll", ExactSpelling = true)]
    private static extern bool FreeLibrary(IntPtr module);
    [DllImport("kernel32.dll", ExactSpelling = true, SetLastError = true)]
    private static extern IntPtr FindResourceW(IntPtr module, IntPtr name, IntPtr type);
    [DllImport("kernel32.dll", ExactSpelling = true, SetLastError = true)]
    private static extern uint SizeofResource(IntPtr module, IntPtr resource);
    [DllImport("kernel32.dll", ExactSpelling = true, SetLastError = true)]
    private static extern IntPtr LoadResource(IntPtr module, IntPtr resource);
    [DllImport("kernel32.dll", ExactSpelling = true)]
    private static extern IntPtr LockResource(IntPtr data);

    public static string Hash(string path, int id, long expectedLength)
    {
        IntPtr module = LoadLibraryExW(path, IntPtr.Zero, LoadAsDataFile | LoadAsImageResource);
        if (module == IntPtr.Zero)
            throw new Win32Exception();
        try
        {
            IntPtr resource = FindResourceW(module, (IntPtr)id, RawData);
            if (resource == IntPtr.Zero)
                throw new Win32Exception();
            uint length = SizeofResource(module, resource);
            if (length == 0 || length != expectedLength)
                throw new ArgumentException("Embedded resource length does not match the release file.");
            IntPtr data = LoadResource(module, resource);
            if (data == IntPtr.Zero)
                throw new Win32Exception();
            IntPtr bytes = LockResource(data);
            if (bytes == IntPtr.Zero)
                throw new InvalidOperationException("Could not read the embedded release payload.");
            using (SHA256 sha = SHA256.Create())
            {
                byte[] buffer = new byte[65536];
                for (int offset = 0; offset < length;)
                {
                    int count = (int)Math.Min(buffer.Length, length - offset);
                    Marshal.Copy(IntPtr.Add(bytes, offset), buffer, 0, count);
                    sha.TransformBlock(buffer, 0, count, null, 0);
                    offset += count;
                }
                sha.TransformFinalBlock(buffer, 0, 0);
                return BitConverter.ToString(sha.Hash).Replace("-", "");
            }
        }
        finally
        {
            FreeLibrary(module);
        }
    }
}
'@
    }
    foreach ($id in $Payloads.Keys) {
        $reference = $Payloads[$id]
        if ([NotexSetupResources]::Hash($Setup.FullName, $id, $reference.Length) -cne $reference.Hash) {
            throw "The embedded setup payload $id differs from the release file."
        }
    }
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
$app = Get-Item -LiteralPath $Executable
if ($RequireSignature) {
    . (Join-Path $PSScriptRoot 'release-signing.ps1')
    $null = Assert-NotexAuthenticode $app.FullName $TrustedPublisherSha256
    $null = Assert-NotexAuthenticode $InstallerScript $TrustedPublisherSha256
    if (!$SetupExecutable) { throw 'Production release verification requires the signed setup executable.' }
}
if ($app.Name -cne 'NoteX.exe' -or $app.VersionInfo.ProductName -cne 'NoteX' -or
    $app.VersionInfo.OriginalFilename -cne 'NoteX.exe' -or $app.VersionInfo.CompanyName -cne 'SEIZIA' -or
    (Get-ReleasePeArchitecture $app) -cne $Architecture) {
    throw "The release executable product or architecture does not match NoteX Windows $Architecture."
}
$productVersion = $app.VersionInfo
$version = '{0}.{1}.{2}' -f $productVersion.ProductMajorPart, $productVersion.ProductMinorPart,
    $productVersion.ProductBuildPart
$manifest = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Cargo.toml'))
$cargoVersion = [regex]::Match($manifest, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if ($cargoVersion -cne $version -or $productVersion.ProductPrivatePart -ne 0 -or
    $productVersion.ProductVersion -cne $cargoVersion -or
    $productVersion.FileVersion -cne $cargoVersion) {
    throw 'The Cargo version and executable version resource differ.'
}

$prefix = "NoteX-$version-windows-$Architecture"
$portable = Get-Item -LiteralPath $PortableArchive
if ($portable.Name -cne "$prefix-portable.zip") {
    throw "The portable filename does not match $prefix."
}
$releaseFiles = @($portable)
Test-ReleaseZip $portable @{
    'NoteX.exe' = Get-ReleaseReference $app.FullName
    'notex.portable' = $null
    'README.md' = Get-PackagedReadmeReference
    'LICENSE' = Get-ReleaseReference (Join-Path $repo 'LICENSE')
    'licenses/Scintilla.txt' = Get-ReleaseReference (Join-Path $upstream 'scintilla/License.txt')
    'licenses/Lexilla.txt' = Get-ReleaseReference (Join-Path $upstream 'lexilla/License.txt')
    'licenses/Boost.txt' = Get-ReleaseReference (Join-Path $upstream 'scintilla/test/unit/LICENSE_1_0.txt')
    'licenses/Editor-Sort-NOTICE.txt' = Get-ReleaseReference (Join-Path $PSScriptRoot 'assets/licenses/Editor-Sort-NOTICE.txt')
    'licenses/GCC-GPL-3.0.txt' = Get-ReleaseReference (Join-Path $PSScriptRoot 'assets/licenses/GCC-GPL-3.0.txt')
    'licenses/GCC-Runtime-Exception-3.1.txt' = Get-ReleaseReference (Join-Path $PSScriptRoot 'assets/licenses/GCC-Runtime-Exception-3.1.txt')
    'licenses/Microsoft-STL-Apache-LLVM.txt' = Get-ReleaseReference (Join-Path $PSScriptRoot 'assets/licenses/Microsoft-STL-Apache-LLVM.txt')
}

if ($SetupExecutable) {
    $setup = Get-Item -LiteralPath $SetupExecutable
    if ($RequireSignature) { $null = Assert-NotexAuthenticode $setup.FullName $TrustedPublisherSha256 }
    if ($setup.Name -cne "$prefix-setup.exe" -or (Get-ReleasePeArchitecture $setup) -cne $Architecture -or
        $setup.VersionInfo.ProductName -cne 'NoteX' -or $setup.VersionInfo.OriginalFilename -cne 'NoteX-setup.exe' -or
        $setup.VersionInfo.CompanyName -cne 'SEIZIA' -or
        $setup.VersionInfo.ProductVersion -cne $cargoVersion -or $setup.VersionInfo.FileVersion -cne $cargoVersion) {
        throw "The setup executable does not match $prefix."
    }
    Assert-ReleaseSetupPayload $setup @{
        1000 = Get-ReleaseReference $portable.FullName
        1001 = Get-ReleaseReference $InstallerScript
    }
    $releaseFiles += $setup
}
if ($SetupArchive) {
    $setupZip = Get-Item -LiteralPath $SetupArchive
    if ($setupZip.Name -cne "$prefix-setup.zip") {
        throw "The setup ZIP does not match $prefix."
    }
    Test-ReleaseZip $setupZip @{
        $portable.Name = Get-ReleaseReference $portable.FullName
        'Install-NoteX.ps1' = Get-ReleaseReference $InstallerScript
        'INSTALL.txt' = Get-ReleaseReference (Join-Path $PSScriptRoot 'INSTALL.txt')
    }
    $releaseFiles += $setupZip
}
if ($Checksums) {
    $lines = $releaseFiles | Sort-Object -Property Name | ForEach-Object {
        $digest = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
        "$($digest.ToLowerInvariant())  $($_.Name)"
    }
    [IO.File]::WriteAllText([IO.Path]::GetFullPath($Checksums), (($lines -join "`n") + "`n"), [Text.Encoding]::ASCII)
}
Write-Host "PASS Windows $Architecture NoteX $version release package integrity"
