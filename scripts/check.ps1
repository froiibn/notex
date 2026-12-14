# Runs what GitHub Actions runs first: Clippy and the tests, with the Rust version the
# workflow names. A passed commit is remembered, and the pre-push hook lets only such
# commits out. Enable the hook once in a clone: git config core.hooksPath scripts/git-hooks
[CmdletBinding()]
param([string] $HostTriple = 'x86_64-pc-windows-gnu')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    $workflow = [IO.File]::ReadAllText((Join-Path $root '.github/workflows/notex.yml'))
    $pattern = 'toolchain: (\d+\.\d+\.\d+-' + [regex]::Escape($HostTriple) + ')\s'
    if ($workflow -notmatch $pattern) { throw "The workflow names no Rust version for $HostTriple." }
    $toolchain = $Matches[1]
    $commit = git rev-parse HEAD
    $key = git -c 'alias.checked-key=!sh scripts/git-hooks/checked-key' checked-key $commit
    if ($LASTEXITCODE -or $key -notmatch '^[0-9a-f]{40}$') { throw 'Could not read the commit.' }
    foreach ($profileOption in @(@(), @('--release'))) {
        $common = @('--locked') + $profileOption + @('--manifest-path', 'rust-port/Cargo.toml')
        cargo "+$toolchain" clippy @common --all-targets -- -D warnings
        if ($LASTEXITCODE) { throw "Clippy failed: $profileOption" }
        cargo "+$toolchain" test @common -- --test-threads=1
        if ($LASTEXITCODE) { throw "Tests failed: $profileOption" }
    }
    if ((git rev-parse HEAD) -cne $commit -or (git status --porcelain -- . ':(exclude,glob)*.md' ':(exclude,glob)rust-port/*.md' ':(exclude)release-notes')) {
        Write-Warning 'Passed, but with uncommitted changes. Commit and run this again before a push.'
        return
    }
    $passed = Join-Path (git rev-parse --path-format=absolute --git-common-dir) 'notex-checked'
    $null = New-Item -ItemType Directory -Path $passed -Force
    [IO.File]::WriteAllText((Join-Path $passed $key), "$commit $toolchain")
    Write-Host "PASS $commit with $toolchain"
} finally { Pop-Location }
