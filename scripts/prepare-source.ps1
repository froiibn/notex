[CmdletBinding()]
param([string] $ArchivePath)

$ErrorActionPreference = 'Stop'
$project = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$config = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'upstream-source.json') -Raw | ConvertFrom-Json
$cache = Join-Path $project 'rust-port/target/upstream'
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
    $projectPrefix = $project.TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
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
            $destination = [IO.Path]::GetFullPath((Join-Path $project $relative))
            if (!$destination.StartsWith($projectPrefix, [StringComparison]::OrdinalIgnoreCase)) {
                throw 'Unsafe upstream archive path.'
            }
            if (Test-Path -LiteralPath $destination) {
                $stream = $entry.Open()
                try { $expected = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '') }
                finally { $stream.Dispose() }
                if ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash -cne $expected) {
                    throw "An existing source differs from the pinned archive: $relative. No files were overwritten."
                }
            }
        }
        $written = 0
        foreach ($entry in $entries) {
            $destination = Join-Path $project $entry.FullName.Substring($prefix.Length)
            if (Test-Path -LiteralPath $destination) { continue }
            $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($destination))
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $destination, $false)
            $written++
        }
    } finally { $sha.Dispose() }
} finally { $archive.Dispose() }
Write-Output "Prepared pinned upstream build inputs ($written files written). These directories are ignored by Git."
