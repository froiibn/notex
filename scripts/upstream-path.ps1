# Shared external source location. The root contains the four pinned input trees.
function Get-NotexUpstreamRoot {
    param([string] $ProjectRoot = ([IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))), [string] $SourceRoot)
    $project = [IO.Path]::GetFullPath($ProjectRoot).TrimEnd('\', '/')
    if (!$SourceRoot) { $SourceRoot = $env:NOTEX_UPSTREAM_DIR }
    if (!$SourceRoot) {
        $pin = Get-Content -LiteralPath (Join-Path $project 'scripts/upstream-source.json') -Raw | ConvertFrom-Json
        $SourceRoot = Join-Path (Split-Path $project -Parent) ('notex-upstream/' + $pin.Revision)
    }
    if (![IO.Path]::IsPathFullyQualified($SourceRoot) -or $SourceRoot -match '(^|[\\/])\.\.([\\/]|$)') { throw 'NOTEX_UPSTREAM_DIR / SourceRoot must be an absolute path without parent traversal.' }
    $source = [IO.Path]::GetFullPath($SourceRoot).TrimEnd('\', '/')
    if ($source -ieq $project -or $source.StartsWith($project + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'External upstream sources must be outside the NoteX checkout.'
    }
    $source
}
