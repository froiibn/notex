[CmdletBinding()]
param([string] $ArchivePath, [switch] $AllowGitLineEndings, [string] $SourceRoot)

$ErrorActionPreference = 'Stop'
$project = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
. (Join-Path $PSScriptRoot 'upstream-path.ps1')
$sourceRoot = Get-NotexUpstreamRoot -ProjectRoot $project -SourceRoot $SourceRoot
$config = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'upstream-source.json') -Raw | ConvertFrom-Json
$cache = Join-Path (Split-Path $sourceRoot -Parent) '.archives'
$null = New-Item -ItemType Directory -Path $cache -Force
if (!$ArchivePath) {
    $ArchivePath = Join-Path $cache ($config.Revision + '.zip')
    if (!(Test-Path -LiteralPath $ArchivePath)) {
        $partial = $ArchivePath + '.' + [Guid]::NewGuid().ToString('N') + '.partial'
        Invoke-WebRequest -Uri $config.ArchiveUrl -OutFile $partial
        if ((Get-FileHash -LiteralPath $partial -Algorithm SHA256).Hash -ine $config.ArchiveSHA256) {
            throw 'Upstream archive SHA-256 mismatch. The archive was not extracted.'
        }
        [IO.File]::Move($partial, $ArchivePath)
    }
}
$ArchivePath = (Resolve-Path -LiteralPath $ArchivePath).Path
if ((Get-FileHash -LiteralPath $ArchivePath -Algorithm SHA256).Hash -ine $config.ArchiveSHA256) {
    throw 'Upstream archive SHA-256 mismatch. Existing sources were not changed.'
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead($ArchivePath)
try {
    $prefix = 'notepad-plus-plus-' + $config.Revision + '/'
    $projectPrefix = $sourceRoot.TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
    $entries = @($archive.Entries | Where-Object {
        if (!$_.FullName.StartsWith($prefix, [StringComparison]::Ordinal)) { return $false }
        $relative = $_.FullName.Substring($prefix.Length)
        $config.Directories -ccontains $relative.Split('/')[0] -and !$_.FullName.EndsWith('/')
    })
    if (!$entries.Count) { throw 'Pinned archive does not contain the expected source directories.' }
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        # Check all existing files before writing anything; never overwrite local edits.
        foreach ($entry in $entries) {
            $relative = $entry.FullName.Substring($prefix.Length)
            $destination = [IO.Path]::GetFullPath((Join-Path $sourceRoot $relative))
            if (!$destination.StartsWith($projectPrefix, [StringComparison]::OrdinalIgnoreCase)) {
                throw 'Unsafe upstream archive path.'
            }
            if (Test-Path -LiteralPath $destination) {
                $stream = $entry.Open()
                try { $expected = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '') }
                finally { $stream.Dispose() }
                if ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash -cne $expected) {
                    $equivalent = $false
                    if ($AllowGitLineEndings) {
                        # Legacy lexer samples can contain invalid UTF-8 and NUL.
                        # Accept only CRLF/LF differences, never overwrite either form.
                        $stream = $entry.Open()
                        $memory = [IO.MemoryStream]::new()
                        try {
                            $stream.CopyTo($memory)
                            $encoding = if ($relative.StartsWith('lexilla/test/examples/', [StringComparison]::Ordinal)) {
                                [Text.Encoding]::GetEncoding(28591) # One-to-one byte mapping, for reference samples only.
                            } else { [Text.UTF8Encoding]::new($false, $true) }
                            $original = $encoding.GetString($memory.ToArray())
                            $local = $encoding.GetString([IO.File]::ReadAllBytes($destination))
                            $equivalent = $original.Replace("`r`n", "`n") -ceq $local.Replace("`r`n", "`n")
                        } catch [Text.DecoderFallbackException] { $equivalent = $false }
                        finally { $memory.Dispose(); $stream.Dispose() }
                    }
                    if (!$equivalent) {
                        throw "An existing source differs from the pinned archive: $relative. No files were overwritten."
                    }
                }
            }
        }
        $written = 0
        foreach ($entry in $entries) {
            $destination = Join-Path $sourceRoot $entry.FullName.Substring($prefix.Length)
            if (Test-Path -LiteralPath $destination) { continue }
            $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($destination))
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $destination, $false)
            $written++
        }
    } finally { $sha.Dispose() }
} finally { $archive.Dispose() }
Write-Output "Prepared pinned upstream build inputs ($written files written) outside the checkout: $sourceRoot"
