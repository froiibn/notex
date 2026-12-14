# Runs what GitHub Actions runs first: Clippy and the tests, with the Rust version the
# workflow names. GNU runs the debug build and MSVC, which is shipped, the release build.
# A passed commit is remembered, and the pre-push hook lets only such commits out.
# Once in a clone:
#   git config core.hooksPath scripts/git-hooks
#   git config notex.msvcEnvironment <script that sets up an x64 MSVC environment>
# The second is not needed in a Visual Studio x64 developer shell.
[CmdletBinding()]
param([string] $MsvcEnvironmentScript = (git config notex.msvcEnvironment))
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$environment = @{}
Get-ChildItem Env: | ForEach-Object { $environment[$_.Name] = $_.Value }
Push-Location $root
try {
    $workflow = [IO.File]::ReadAllText((Join-Path $root '.github/workflows/notex.yml'))
    $commit = git rev-parse HEAD
    $key = git -c 'alias.checked-key=!sh scripts/git-hooks/checked-key' checked-key $commit
    if ($LASTEXITCODE -or $key -notmatch '^[0-9a-f]{40}$') { throw 'Could not read the commit.' }
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
    # The original inputs come from the pinned archive, as they do in GitHub Actions. A Git
    # checkout of them can have other line endings.
    . (Join-Path $PSScriptRoot 'upstream-path.ps1')
    $inputs = (Get-NotexUpstreamRoot) + '-archive'
    & (Join-Path $PSScriptRoot 'prepare-source.ps1') -SourceRoot $inputs
    $env:NOTEX_UPSTREAM_DIR = $inputs
    $toolchains = @()
    foreach ($run in @(@('x86_64-pc-windows-gnu', @()), @('x86_64-pc-windows-msvc', @('--release')))) {
        $triple, $options = $run
        if ($workflow -notmatch "toolchain: (\d+\.\d+\.\d+-$triple)\s") { throw "The workflow names no Rust version for $triple." }
        $toolchain = $Matches[1]
        if ($triple -like '*msvc') {
            if ($MsvcEnvironmentScript) { & $MsvcEnvironmentScript }
            if ($env:VSCMD_ARG_TGT_ARCH -notin @('x64', 'amd64')) { throw 'Use an x64 MSVC developer shell or set notex.msvcEnvironment.' }
        }
        # A folder for each, because a build script of one does not run for the other.
        $common = @('--locked') + $options + @('--manifest-path', 'rust-port/Cargo.toml', '--target-dir', "rust-port/target/check/$triple")
        Write-Host "== $toolchain $options"
        cargo "+$toolchain" clippy @common --all-targets -- -D warnings
        if ($LASTEXITCODE) { throw "Clippy failed: $toolchain" }
        cargo "+$toolchain" test @common -- --test-threads=1
        if ($LASTEXITCODE) { throw "Tests failed: $toolchain" }
        $toolchains += $toolchain
    }
    if ((git rev-parse HEAD) -cne $commit -or (git status --porcelain -- . ':(exclude,glob)*.md' ':(exclude,glob)rust-port/*.md' ':(exclude)release-notes')) {
        Write-Warning 'Passed, but with uncommitted changes. Commit and run this again before a push.'
        return
    }
    $passed = Join-Path (git rev-parse --path-format=absolute --git-common-dir) 'notex-checked'
    $null = New-Item -ItemType Directory -Path $passed -Force
    [IO.File]::WriteAllText((Join-Path $passed $key), "$commit $toolchains")
    Write-Host "PASS $commit with $toolchains"
} finally {
    Pop-Location
    Get-ChildItem Env: | Where-Object { !$environment.ContainsKey($_.Name) } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
    foreach ($name in $environment.Keys) { [Environment]::SetEnvironmentVariable($name, $environment[$name]) }
}
