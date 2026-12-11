[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string] $Executable,
    [string] $OutputDirectory = (Join-Path $PSScriptRoot 'target/dist'),
    [switch] $RequireSignature,
    [string[]] $TrustedPublisherSha256 = @()
)

$ErrorActionPreference = 'Stop'
$app = Get-Item -LiteralPath $Executable
if ($RequireSignature) {
    . (Join-Path $PSScriptRoot 'release-signing.ps1')
    $null = Assert-NotexAuthenticode $app.FullName $TrustedPublisherSha256
}
if ($app.Name -cne 'NoteX.exe' -or $app.VersionInfo.ProductName -cne 'NoteX') {
    throw 'Expected a compiled NoteX.exe with NoteX product metadata.'
}

$pe = [IO.BinaryReader]::new($app.OpenRead())
try {
    if ($pe.ReadUInt16() -ne 0x5a4d) { throw 'Invalid executable header.' }
    $pe.BaseStream.Position = 0x3c
    $pe.BaseStream.Position = $pe.ReadUInt32()
    if ($pe.ReadUInt32() -ne 0x4550) { throw 'Invalid PE signature.' }
    $architecture = switch ($pe.ReadUInt16()) {
        0x8664 { 'x64' }
        0xaa64 { 'arm64' }
        default { throw 'NoteX portable packages require a Windows x64 or ARM64 executable.' }
    }
} finally {
    $pe.Dispose()
}

$null = New-Item -ItemType Directory -Force -Path $OutputDirectory
$destination = (Get-Item -LiteralPath $OutputDirectory).FullName
$version = $app.VersionInfo
$name = "NoteX-$($version.ProductMajorPart).$($version.ProductMinorPart).$($version.ProductBuildPart)-windows-$architecture-portable.zip"
$output = Join-Path $destination $name
$staging = Join-Path $destination ("." + $name + "." + [Guid]::NewGuid().ToString("N"))
$repo = Split-Path -Parent $PSScriptRoot
# License texts of the original components come from the pinned external build
# inputs, which stay outside the checkout (UPSTREAM.md).
. (Join-Path $repo 'scripts/upstream-path.ps1')
$upstream = Get-NotexUpstreamRoot -ProjectRoot $repo
if (!(Test-Path -LiteralPath (Join-Path $upstream 'scintilla/License.txt') -PathType Leaf)) {
    throw "The original build inputs are missing at $upstream. Run scripts/prepare-source.ps1 first."
}
$files = [ordered]@{
    'NoteX.exe' = $app.FullName
    'README.md' = Join-Path $PSScriptRoot 'README.md'
    'LICENSE' = Join-Path $repo 'LICENSE'
    'licenses/Scintilla.txt' = Join-Path $upstream 'scintilla/License.txt'
    'licenses/Lexilla.txt' = Join-Path $upstream 'lexilla/License.txt'
    'licenses/Boost.txt' = Join-Path $upstream 'scintilla/test/unit/LICENSE_1_0.txt'
    'licenses/Editor-Sort-NOTICE.txt' = Join-Path $PSScriptRoot 'assets/licenses/Editor-Sort-NOTICE.txt'
    'licenses/GCC-GPL-3.0.txt' = Join-Path $PSScriptRoot 'assets/licenses/GCC-GPL-3.0.txt'
    'licenses/GCC-Runtime-Exception-3.1.txt' = Join-Path $PSScriptRoot 'assets/licenses/GCC-Runtime-Exception-3.1.txt'
    'licenses/Microsoft-STL-Apache-LLVM.txt' = Join-Path $PSScriptRoot 'assets/licenses/Microsoft-STL-Apache-LLVM.txt'
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
try {
    $archive = [IO.Compression.ZipFile]::Open($staging, [IO.Compression.ZipArchiveMode]::Create)
    try {
        $timestamp = [DateTimeOffset]::new(1980, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
        $archive.CreateEntry('notex.portable').LastWriteTime = $timestamp
        foreach ($member in $files.GetEnumerator() | Where-Object Key -cne 'README.md') {
            $entry = $archive.CreateEntry($member.Key, [IO.Compression.CompressionLevel]::Optimal)
            $entry.LastWriteTime = $timestamp
            $inputStream = [IO.File]::OpenRead($member.Value)
            try {
                $outputStream = $entry.Open()
                try { $inputStream.CopyTo($outputStream) } finally { $outputStream.Dispose() }
            } finally { $inputStream.Dispose() }
        }
        $source = [IO.File]::ReadAllText((Join-Path $upstream 'PowerEditor/src/uchardet/uchardet.cpp'))
        $notice = [regex]::Match($source, '(?s)/\* \*{5} BEGIN LICENSE BLOCK \*{5}.*?\*{5} END LICENSE BLOCK \*{5} \*/')
        if (!$notice.Success) { throw 'The uchardet license notice could not be located.' }
        $readme = $archive.CreateEntry('README.md', [IO.Compression.CompressionLevel]::Optimal)
        $readme.LastWriteTime = $timestamp
        $stream = $readme.Open()
        try {
            $readmeBytes = [IO.File]::ReadAllBytes($files['README.md'])
            $stream.Write($readmeBytes, 0, $readmeBytes.Length)
            $newline = [string]([char]13) + [char]10
            $separator = $newline + $newline
            $appendix = $separator + '## uchardet license notice' + $separator + $notice.Value + $newline
            $appendixBytes = [Text.Encoding]::UTF8.GetBytes($appendix)
            $stream.Write($appendixBytes, 0, $appendixBytes.Length)
            $lucideHeading = [Text.Encoding]::UTF8.GetBytes($newline + '## Lucide icon license notice' + $separator)
            $stream.Write($lucideHeading, 0, $lucideHeading.Length)
            $lucideLicense = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot 'assets/Lucide-LICENSE.txt'))
            $stream.Write($lucideLicense, 0, $lucideLicense.Length)
        } finally {
            $stream.Dispose()
        }
    } finally {
        $archive.Dispose()
    }
    [IO.File]::Move($staging, $output, $true)
} finally {
    if ([IO.File]::Exists($staging)) {
        [IO.File]::Delete($staging)
    }
}

Get-Item -LiteralPath $output
