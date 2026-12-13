<#
.SYNOPSIS
Build, validate, sign and publish a Windows x64 release locally, without GitHub CI.
.EXAMPLE
./scripts/deploy.ps1 -NotesFile ./release-notes.md -Prerelease
.EXAMPLE
./scripts/deploy.ps1 -CheckOnly -MsvcEnvironmentScript ./local-env.ps1
#>

#Requires -Version 7.2

[CmdletBinding()]
param(
    [ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')]
    [string] $Repository = 'froiibn/notex',
    [string] $NotesFile,
    [string] $Toolchain,
    [string] $MsvcEnvironmentScript,
    [string] $DlibPath,
    [string] $UpstreamArchivePath,
    [string] $PreviousReleaseDirectory,
    [switch] $Prerelease,
    [switch] $CheckOnly,
    [switch] $PackageOnly
)

function Invoke-NotexDeployCommand {
    param([string] $Program, [string[]] $Arguments, [switch] $Capture)
    $null = Get-Command $Program -CommandType Application -ErrorAction Stop
    $previous = $ErrorActionPreference
    $nativePreference = $PSNativeCommandUseErrorActionPreference
    try {
        $ErrorActionPreference = 'Continue'
        $PSNativeCommandUseErrorActionPreference = $false
        if ($Capture) { $lines = @(& $Program @Arguments 2>&1) }
        else { & $Program @Arguments 2>&1 | ForEach-Object { Write-Host $_ } }
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
        $PSNativeCommandUseErrorActionPreference = $nativePreference
    }
    if ($code -ne 0) {
        if ($Capture) { $lines | ForEach-Object { Write-Host $_ } }
        throw "$Program failed (exit $code): $($Arguments -join ' ')"
    }
    if ($Capture) { ($lines | ForEach-Object { $_.ToString() }) -join "`n" }
}

function Get-NotexDeployVersion([string] $Root) {
    $toml = [IO.File]::ReadAllText((Join-Path $Root 'rust-port/Cargo.toml'))
    $package = [regex]::Match($toml, '(?ms)^\[package\]\s*\r?\n(?<body>.*?)(?=^\[|\z)')
    $match = [regex]::Match($package.Groups['body'].Value, '(?m)^version\s*=\s*"(?<v>\d+\.\d+\.\d+)"\s*$')
    if (!$match.Success) { throw 'Expected a numeric x.y.z package version in Cargo.toml.' }
    $match.Groups['v'].Value
}

function Assert-NotexDeployBuildConfiguration([string] $Root) {
    # A configured build.target would change both architecture and output path
    # even when the canonical cargo build command has no --target argument.
    $directories = @()
    $directory = [IO.DirectoryInfo]::new($Root)
    while ($directory) { $directories += Join-Path $directory.FullName '.cargo'; $directory = $directory.Parent }
    $directories += if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    foreach ($base in $directories | Select-Object -Unique) {
        foreach ($name in @('config', 'config.toml')) {
            $path = Join-Path $base $name
            if (!(Test-Path -LiteralPath $path -PathType Leaf)) { continue }
            $text = [IO.File]::ReadAllText($path)
            $build = [regex]::Match($text, '(?ms)^\s*\[build\](?<body>.*?)(?=^\s*\[|\z)').Groups['body'].Value
            if ($build -match '(?m)^\s*["'']?target["'']?\s*=' -or $text -match '(?m)^\s*(build\s*\.\s*target|include)\s*=') {
                throw "Canonical local deployment does not accept Cargo build.target or included config: $path"
            }
        }
    }
}

function Assert-NotexDeploySource([string] $Root, [string] $Repository) {
    $top = Invoke-NotexDeployCommand git @('rev-parse', '--show-toplevel') -Capture
    if ([IO.Path]::GetFullPath($top) -ine $Root) { throw 'Run from the project checkout.' }
    if (Invoke-NotexDeployCommand git @('status', '--porcelain', '--untracked-files=normal') -Capture) {
        throw 'Commit and push source changes before deployment; the worktree must be clean.'
    }
    $tracked = Invoke-NotexDeployCommand git @('ls-files', '--', 'PowerEditor', 'scintilla', 'lexilla', 'boostregex') -Capture
    if ($tracked) { throw 'Full upstream trees must not be tracked in the public repository.' }
    $origin = Invoke-NotexDeployCommand git @('remote', 'get-url', 'origin') -Capture
    $normalized = $origin -replace '^git@github.com:', 'https://github.com/' -replace '^ssh://git@github.com/', 'https://github.com/' -replace '\.git$', ''
    if ($normalized.TrimEnd('/') -ine "https://github.com/$Repository") { throw 'origin does not match the requested GitHub repository.' }
    Invoke-NotexDeployCommand git @('rev-parse', 'HEAD') -Capture
}

function Assert-NotexDeployDestination([string] $Repository, [string] $Tag, [string] $Commit) {
    $info = Invoke-NotexDeployCommand gh @('api', "repos/$Repository") -Capture | ConvertFrom-Json
    $branch = [Uri]::EscapeDataString($info.default_branch)
    $remote = Invoke-NotexDeployCommand gh @('api', "repos/$Repository/git/ref/heads/$branch") -Capture | ConvertFrom-Json
    if ($remote.object.sha -cne $Commit) { throw 'HEAD must match the GitHub default branch. Push reviewed source first.' }
    $refs = @(Invoke-NotexDeployCommand gh @('api', "repos/$Repository/git/matching-refs/tags/$Tag") -Capture | ConvertFrom-Json)
    $releases = Invoke-NotexDeployCommand gh @('api', "repos/$Repository/releases?per_page=100", '--paginate', '--jq', '.[].tag_name') -Capture
    if (@($refs | Where-Object ref -CEQ "refs/tags/$Tag").Count -or $Tag -cin @($releases -split "`n")) {
        throw "Tag or release $Tag already exists. Increase Cargo.toml version; existing releases are never overwritten."
    }
    $version = [version]$Tag.Substring(7)
    foreach ($existing in $releases -split "`n") {
        if ($existing -cmatch '^notex-v(?<number>\d+\.\d+\.\d+)$' -and [version]$Matches.number -ge $version) {
            throw "Version must increase beyond existing release $existing. Downgrade publication is blocked."
        }
    }
}

function New-NotexDeployAssets {
    param([string] $ReleaseDirectory, [string] $Destination, [string] $Version,
          [string] $Root, [string] $Repository, [string] $Commit)
    $prefix = "NoteX-$Version-windows-x64"
    $names = @('Install-NoteX.ps1', "$prefix-portable.zip", "$prefix-setup.exe", "$prefix-setup.zip", 'RELEASE.json', 'SHA256SUMS.txt')
    $files = @(Get-ChildItem -LiteralPath $ReleaseDirectory -File)
    if (@(Compare-Object ($names | Sort-Object) ($files.Name | Sort-Object) -CaseSensitive).Count) { throw 'Unexpected signed release file set.' }
    $report = Get-Content -LiteralPath (Join-Path $ReleaseDirectory 'RELEASE.json') -Raw | ConvertFrom-Json
    if ($report.Product -cne 'NoteX' -or $report.Mode -cne 'Azure' -or $report.Architecture -cne 'x64' -or $report.SignatureRequired -ne $true) {
        throw 'Expected a verified Azure-signed x64 package manifest.'
    }
    $canonical = (Get-FileHash -LiteralPath (Join-Path $Root 'rust-port/target/release/NoteX.exe') -Algorithm SHA256).Hash
    if ($canonical -cne $report.SourceSha256) { throw 'Canonical executable changed after signing.' }
    if (@($report.Files).Count -ne 5 -or @($report.Files.Name | Select-Object -Unique).Count -ne 5) { throw 'Incomplete signed file inventory.' }
    foreach ($entry in $report.Files) {
        if ($entry.Name -cnotin $names -or $entry.Name -ceq 'RELEASE.json') { throw 'Unsafe signed manifest filename.' }
        $file = Get-Item -LiteralPath (Join-Path $ReleaseDirectory $entry.Name)
        if ($file.Length -ne $entry.Bytes -or (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash -cne $entry.SHA256) {
            throw "Signed package hash mismatch: $($entry.Name)"
        }
    }
    $null = New-Item -ItemType Directory -Path $Destination
    foreach ($name in $names | Where-Object { $_ -cnotin @('RELEASE.json', 'SHA256SUMS.txt') }) {
        Copy-Item -LiteralPath (Join-Path $ReleaseDirectory $name) -Destination (Join-Path $Destination $name)
    }
    foreach ($signature in $report.Signatures) { $signature.File = [IO.Path]::GetFileName($signature.File) }
    $report.Files = @($report.Files | Where-Object Name -CNE 'SHA256SUMS.txt')
    $report | Add-Member -Force -NotePropertyMembers @{
        SourceRepository="https://github.com/$Repository"; SourceTag="notex-v$Version"; SourceCommit=$Commit
        UpstreamBuildInputs=(Get-Content -LiteralPath (Join-Path $Root 'scripts/upstream-source.json') -Raw | ConvertFrom-Json)
        SourceDirections="https://github.com/$Repository/blob/notex-v$Version/UPSTREAM.md"
    }
    [IO.File]::WriteAllText((Join-Path $Destination 'RELEASE.json'), ($report | ConvertTo-Json -Depth 10) + "`n", [Text.UTF8Encoding]::new($false))
    $lines = Get-ChildItem -LiteralPath $Destination -File | Sort-Object Name | ForEach-Object {
        (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + $_.Name
    }
    [IO.File]::WriteAllText((Join-Path $Destination 'SHA256SUMS.txt'), ($lines -join "`n") + "`n", [Text.UTF8Encoding]::new($false))
}

function Publish-NotexDeployAssets {
    param([string] $Repository, [string] $Tag, [string] $Commit,
          [string] $Assets, [string] $NotesFile, [switch] $Prerelease)
    $arguments = @('release', 'create', $Tag, '--repo', $Repository, '--target', $Commit,
        '--title', "NoteX $($Tag.Substring(7)) - Windows x64", '--notes-file', $NotesFile, '--draft')
    if ($Prerelease) { $arguments += '--prerelease' }
    Invoke-NotexDeployCommand gh $arguments
    try {
        $files = @(Get-ChildItem -LiteralPath $Assets -File | Sort-Object Name)
        Invoke-NotexDeployCommand gh (@('release', 'upload', $Tag, '--repo', $Repository) + @($files.FullName))
        $release = Invoke-NotexDeployCommand gh @('release', 'view', $Tag, '--repo', $Repository, '--json', 'isDraft,targetCommitish,assets') -Capture | ConvertFrom-Json
        if (!$release.isDraft -or $release.targetCommitish -cne $Commit -or @($release.assets).Count -ne $files.Count) { throw 'Uploaded release metadata does not match the verified draft.' }
        foreach ($file in $files) {
            $asset = @($release.assets | Where-Object name -CEQ $file.Name)
            $digest = 'sha256:' + (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($asset.Count -ne 1 -or $asset[0].size -ne $file.Length -or $asset[0].digest -cne $digest) {
                throw "GitHub asset hash mismatch: $($file.Name). Release remains a draft."
            }
        }
        $releaseType = '--prerelease=' + ([bool]$Prerelease).ToString().ToLowerInvariant()
        Invoke-NotexDeployCommand gh @('release', 'edit', $Tag, '--repo', $Repository, '--draft=false', $releaseType)
        $published = Invoke-NotexDeployCommand gh @('release', 'view', $Tag, '--repo', $Repository, '--json', 'isDraft,isPrerelease,url') -Capture | ConvertFrom-Json
        if ($published.isDraft -or $published.isPrerelease -ne [bool]$Prerelease) { throw 'GitHub did not publish the verified release type.' }
        $published.url
    } catch {
        Write-Warning "Publication did not complete. Inspect $Repository release $Tag before retrying. Existing tags/releases are never deleted automatically."
        throw
    }
}

function Invoke-NotexLocalDeploy {
    [CmdletBinding()]
    param([string] $Repository, [string] $NotesFile, [string] $Toolchain, [string] $MsvcEnvironmentScript,
          [string] $DlibPath, [string] $UpstreamArchivePath, [string] $PreviousReleaseDirectory,
          [switch] $Prerelease, [switch] $CheckOnly, [switch] $PackageOnly)
    $ErrorActionPreference = 'Stop'
    if ($env:OS -ne 'Windows_NT' -or ![Environment]::Is64BitProcess -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Use PowerShell 7.2+ on Windows x64. ARM64 configuration is retained separately.' }
    $root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
    $environment = @{}
    Get-ChildItem Env: | ForEach-Object { $environment[$_.Name] = $_.Value }
    $lock = $null
    Push-Location $root
    try {
        foreach ($command in @('git','gh','rustup','cargo')) { $null = Get-Command $command -CommandType Application -ErrorAction Stop }
        Assert-NotexDeployBuildConfiguration $root
        $commit = Assert-NotexDeploySource $root $Repository
        $version = Get-NotexDeployVersion $root
        $tag = "notex-v$version"
        $notes = ''
        if (!$PackageOnly -and !$CheckOnly) {
            if (!$NotesFile) { throw 'Provide -NotesFile with release notes. No automatic version bump or source push is performed.' }
            $notes = [IO.File]::ReadAllText((Resolve-Path -LiteralPath $NotesFile))
            if ([string]::IsNullOrWhiteSpace($notes)) { throw 'Release notes must not be empty.' }
        }
        if (!$PackageOnly) { Assert-NotexDeployDestination $Repository $tag $commit }
        if ($MsvcEnvironmentScript) { & (Resolve-Path -LiteralPath $MsvcEnvironmentScript) }
        foreach ($command in @('cl.exe','link.exe','rc.exe')) { $null = Get-Command $command -CommandType Application -ErrorAction Stop }
        if ($env:VSCMD_ARG_TGT_ARCH -notin @('x64','amd64')) { throw 'Use an x64 MSVC developer environment or pass -MsvcEnvironmentScript.' }
        if (!$Toolchain) {
            $installed = (Invoke-NotexDeployCommand rustup @('toolchain', 'list') -Capture) -split "`n" | ForEach-Object { ($_ -split '\s+')[0] } | Where-Object { $_ -match '-x86_64-pc-windows-msvc$' }
            $Toolchain = @($installed | Sort-Object { if ($_ -ceq 'stable-x86_64-pc-windows-msvc') { 0 } else { 1 } }) | Select-Object -First 1
        }
        if ($Toolchain -notmatch '^[A-Za-z0-9_.-]+-x86_64-pc-windows-msvc$') { throw 'Select an installed Windows x64 MSVC Rust toolchain.' }
        $env:RUSTUP_TOOLCHAIN = $Toolchain
        $env:CARGO_TARGET_DIR = Join-Path $root 'rust-port/target'
        $env:CARGO_BUILD_TARGET = $null
        $env:RUSTFLAGS = $null
        $env:CARGO_ENCODED_RUSTFLAGS = $null
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
        $env:CARGO_BUILD_JOBS = '4'
        Invoke-NotexDeployCommand rustup @('run', $Toolchain, 'rustc', '--version')
        Invoke-NotexDeployCommand rustup @('run', $Toolchain, 'cargo', 'clippy', '--version')
        . (Join-Path $PSScriptRoot 'sign.ps1') -DlibPath $DlibPath -CheckOnly:$CheckOnly
        Assert-NotexAzureMetadata $notexMetadata
        Assert-NotexAzureLogin
        Assert-NotexPeMachine $notexSignTool @(0x8664)
        $dlib = Get-NotexAzureDlib $DlibPath
        if ($CheckOnly) { Write-Host "PASS preflight: $tag, $commit, $Toolchain. No build/sign/upload requested."; return }
        $run = Join-Path $root ('rust-port/target/deploy/run-' + [Guid]::NewGuid().ToString('N'))
        $null = New-Item -ItemType Directory -Path $run -Force
        $lock = [IO.File]::Open((Join-Path $root 'rust-port/target/deploy/deploy.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
        Start-Transcript -LiteralPath (Join-Path $run 'deploy.log') | Out-Null
        try {
            & (Join-Path $PSScriptRoot 'prepare-source.ps1') -ArchivePath $UpstreamArchivePath -AllowGitLineEndings
            Invoke-NotexDeployCommand cargo @('clippy', '--locked', '--release', '--manifest-path', 'rust-port/Cargo.toml', '--all-targets', '--', '-D', 'warnings')
            Invoke-NotexDeployCommand cargo @('test', '--locked', '--release', '--manifest-path', 'rust-port/Cargo.toml', '--features', 'native-lexer-reference-tests', '--', '--test-threads=1')
            # The reference tests build the C++ engine into the product, so test the shipped one too.
            Invoke-NotexDeployCommand cargo @('test', '--locked', '--release', '--manifest-path', 'rust-port/Cargo.toml', '--bin', 'NoteX', '--', '--test-threads=1')
            # Canonical local release command and output path, without --target.
            Invoke-NotexDeployCommand cargo @('build', '--locked', '--release', '--manifest-path', 'rust-port/Cargo.toml')
            Assert-NotexPeMachine $notexExecutable @(0x8664)
            $packageOutput = @(& (Join-Path $root 'rust-port/package-azure.ps1') -DlibPath $dlib)
            $setup = @($packageOutput | Where-Object { $_ -is [IO.FileInfo] -and $_.Name -ceq "NoteX-$version-windows-x64-setup.exe" })
            if ($setup.Count -ne 1) { throw 'Azure packaging did not return exactly one version-matched setup.' }
            $releaseDirectory = $setup[0].DirectoryName
            & (Join-Path $root 'rust-port/tests/azure_install_lifecycle.ps1') -ReleaseDirectory $releaseDirectory -PreviousReleaseDirectory $PreviousReleaseDirectory
            # Guard source changes throughout the long build/test/sign operation.
            if ((Assert-NotexDeploySource $root $Repository) -cne $commit) { throw 'Source HEAD changed during deployment.' }
            $assets = Join-Path $run 'assets'
            New-NotexDeployAssets $releaseDirectory $assets $version $root $Repository $commit
            $result = [ordered]@{ Result='Packaged'; Version=$version; SourceCommit=$commit; Package=$releaseDirectory; Assets=$assets; URL=$null }
            if (!$PackageOnly) {
                Assert-NotexDeployDestination $Repository $tag $commit
                $notes += "`n`n## Source and build inputs`n`nSource: https://github.com/$Repository/tree/$tag`n`nComplete source downloads and pinned external input archive: https://github.com/$Repository/blob/$tag/UPSTREAM.md`n`nBuilt and validated locally on Windows x64; Seizia Authenticode signatures include Microsoft timestamps. ARM64 configuration is retained; no ARM64 binaries are included in this release.`n"
                $publicNotes = Join-Path $run 'release-notes.md'
                [IO.File]::WriteAllText($publicNotes, $notes, [Text.UTF8Encoding]::new($false))
                $result.URL = Publish-NotexDeployAssets $Repository $tag $commit $assets $publicNotes -Prerelease:$Prerelease
                $result.Result = 'Published'
            }
            [IO.File]::WriteAllText((Join-Path $run 'result.json'), ($result | ConvertTo-Json), [Text.UTF8Encoding]::new($false))
            [pscustomobject]$result
        } finally { Stop-Transcript | Out-Null }
    } finally {
        if ($lock) { $lock.Dispose() }
        # MSVC setup and Azure PATH refresh must not alter the caller's shell.
        foreach ($entry in @(Get-ChildItem Env:)) { if (!$environment.ContainsKey($entry.Name)) { Remove-Item -LiteralPath ('Env:' + $entry.Name) } }
        foreach ($name in $environment.Keys) { Set-Item -LiteralPath ('Env:' + $name) -Value $environment[$name] }
        Pop-Location
    }
}

if ($MyInvocation.InvocationName -ne '.') {
    $deployArguments = @{} + $PSBoundParameters
    $deployArguments.Repository = $Repository
    Invoke-NotexLocalDeploy @deployArguments
}
