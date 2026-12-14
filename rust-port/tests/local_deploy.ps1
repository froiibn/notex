#Requires -Version 7.2
# Offline orchestration/partial-publication tests. No Azure signing or GitHub writes.
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$work = Join-Path $root ('rust-port/target/verification/local-deploy-tests-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $work
. (Join-Path $root 'scripts/deploy.ps1')
$script:checks = 0
function Assert-DeployTest([bool] $Condition, [string] $Message) {
    if (!$Condition) { throw $Message }
    $script:checks++
}
function Assert-DeployRejected([scriptblock] $Action, [string] $Message) {
    $rejected = $false
    try { & $Action | Out-Null } catch { $rejected = $_.Exception.Message -like "*$Message*"; if (!$rejected) { throw } }
    Assert-DeployTest $rejected "Expected rejection: $Message"
}

# A real failed child process must stop the chain, including PS 7 native stderr.
Assert-DeployRejected { Invoke-NotexDeployCommand (Get-Process -Id $PID).Path @('-NoProfile','-Command','[Console]::Error.WriteLine("fixture error"); exit 7') -Capture } 'exit 7'
$fixture = Join-Path $work 'project'
$signed = Join-Path $fixture 'signed'
foreach ($directory in @('scripts','rust-port/target/release','signed')) { $null = New-Item -ItemType Directory -Path (Join-Path $fixture $directory) -Force }
[IO.File]::WriteAllText((Join-Path $fixture 'rust-port/Cargo.toml'), "[package]`nname = `"notex`"`nversion = `"0.1.15`"`n")
$null = New-Item -ItemType Directory -Path (Join-Path $fixture '.cargo')
$cargoConfig = Join-Path $fixture '.cargo/config.toml'
[IO.File]::WriteAllText($cargoConfig, "[build]`ntarget = 'i686-pc-windows-msvc'`n")
Assert-DeployRejected { Assert-NotexDeployBuildConfiguration $fixture } 'does not accept Cargo build.target'
[IO.File]::WriteAllText($cargoConfig, "[net]`noffline = true`n")
Assert-NotexDeployBuildConfiguration $fixture
Copy-Item -LiteralPath (Join-Path $root 'scripts/upstream-source.json') -Destination (Join-Path $fixture 'scripts/upstream-source.json')
$canonical = Join-Path $fixture 'rust-port/target/release/NoteX.exe'
[IO.File]::WriteAllText($canonical, 'fixture application; not an executable')
$prefix = 'NoteX-0.1.15-windows-x64'
$names = @('Install-NoteX.ps1', "$prefix-portable.zip", "$prefix-setup.exe", "$prefix-setup.zip", 'SHA256SUMS.txt')
$inventory = @()
foreach ($name in $names) {
    $file = Join-Path $signed $name
    [IO.File]::WriteAllText($file, ('fixture:' + $name))
    $inventory += @{ Name=$name; Bytes=(Get-Item $file).Length; SHA256=(Get-FileHash $file -Algorithm SHA256).Hash }
}
$manifest = @{ Product='NoteX'; Mode='Azure'; Architecture='x64'; SignatureRequired=$true
    SourceSha256=(Get-FileHash $canonical -Algorithm SHA256).Hash; Files=$inventory
    Signatures=@(@{File=$canonical;Status='Valid'},@{File=(Join-Path $signed "$prefix-setup.exe");Status='Valid'}) }
$manifestPath = Join-Path $signed 'RELEASE.json'
$manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $manifestPath
$assets = Join-Path $work 'public-assets'
Assert-DeployTest ((Get-NotexDeployVersion $fixture) -ceq '0.1.15') 'Cargo version detection failed'
New-NotexDeployAssets $signed $assets '0.1.15' $fixture 'example/notex' 'abc123'
$public = Get-Content (Join-Path $assets 'RELEASE.json') -Raw | ConvertFrom-Json
Assert-DeployTest ($public.SourceCommit -ceq 'abc123') 'Missing source commit'
Assert-DeployTest ((Get-Content (Join-Path $assets 'RELEASE.json') -Raw) -notlike "*$fixture*") 'Private path leaked'
Assert-DeployTest (@(Get-ChildItem $assets -File).Count -eq 6) 'Wrong public asset count'
foreach ($line in Get-Content (Join-Path $assets 'SHA256SUMS.txt')) {
    $hash,$name = $line -split '  ',2
    Assert-DeployTest ($hash -ceq (Get-FileHash (Join-Path $assets $name) -Algorithm SHA256).Hash.ToLowerInvariant()) "Bad checksum: $name"
}
$sourceFile = Join-Path $signed "$prefix-portable.zip"
$originalBytes = [IO.File]::ReadAllBytes($sourceFile)
[IO.File]::AppendAllText($sourceFile, 'tampered')
Assert-DeployRejected { New-NotexDeployAssets $signed (Join-Path $work 'tampered') '0.1.15' $fixture 'example/notex' 'abc123' } 'Signed package hash mismatch'
Assert-DeployTest (!(Test-Path (Join-Path $work 'tampered'))) 'Tampered payload was staged'
[IO.File]::WriteAllBytes($sourceFile, $originalBytes)
$manifest.Files[0].Name = '../outside.ps1'
$manifest | ConvertTo-Json -Depth 8 | Set-Content $manifestPath
Assert-DeployRejected { New-NotexDeployAssets $signed (Join-Path $work 'unsafe') '0.1.15' $fixture 'example/notex' 'abc123' } 'Unsafe signed manifest filename'
$manifest.Files[0].Name = $names[0]
$manifest | ConvertTo-Json -Depth 8 | Set-Content $manifestPath

# Real publisher logic, simulated GitHub responses and failures. Verify that no
# edit/publish/delete is issued when uploads, metadata or hashes fail.
$script:journal = [Collections.Generic.List[string]]::new()
$script:mode = 'success'
function Invoke-NotexDeployCommand {
    param([string] $Program, [string[]] $Arguments, [switch] $Capture)
    $call = $Arguments -join ' '
    $script:journal.Add($call)
    if ($call -like 'api repos/*/git/ref/heads/*') { return '{"object":{"sha":"abc123"}}' }
    if ($call -like 'api repos/*/git/matching-refs/*') { if ($script:mode -eq 'tag-exists') { return '[{"ref":"refs/tags/notex-v0.1.15"}]' }; return '[]' }
    if ($call -like 'api repos/*/releases*') { if ($script:mode -eq 'draft-exists') { return 'notex-v0.1.15' }; if ($script:mode -eq 'newer-exists') { return 'notex-v0.2.0' }; return '' }
    if ($call -like 'api repos/*') { return '{"default_branch":"main"}' }
    if ($call -like 'release upload*' -and $script:mode -eq 'upload-failure') { throw 'simulated upload failure' }
    if ($call -like '*--json isDraft,targetCommitish,assets') {
        $items = @(Get-ChildItem $assets -File | ForEach-Object { @{name=$_.Name;size=$_.Length;digest=('sha256:'+(Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())} })
        if ($script:mode -eq 'hash-mismatch') { $items[0].digest = 'sha256:wrong' }
        if ($script:mode -eq 'missing-asset') { $items = $items[0..3] }
        return (@{isDraft=$true;targetCommitish='abc123';assets=$items} | ConvertTo-Json -Depth 5)
    }
    if ($call -like 'release edit*') { $script:publishedPrerelease = $Arguments -ccontains '--prerelease=true' }
    if ($call -like '*--json isDraft,isPrerelease,url') { return (@{isDraft=$false;isPrerelease=$script:publishedPrerelease;url='https://github.com/example/notex/releases/tag/notex-v0.1.15'} | ConvertTo-Json) }
}
$notes = Join-Path $work 'notes.md'
[IO.File]::WriteAllText($notes, 'Fixture notes')
foreach ($case in @('upload-failure','hash-mismatch','missing-asset')) {
    $script:mode = $case; $script:journal.Clear()
    $expected = if ($case -eq 'upload-failure') { 'simulated upload failure' } elseif ($case -eq 'hash-mismatch') { 'GitHub asset hash mismatch' } else { 'release metadata' }
    Assert-DeployRejected { Publish-NotexDeployAssets 'example/notex' 'notex-v0.1.15' 'abc123' $assets $notes } $expected
    Assert-DeployTest (@($script:journal | Where-Object { $_ -like 'release edit*' -or $_ -like '*delete*' -or $_ -like '*--clobber*' }).Count -eq 0) "Unsafe publication after $case"
}
foreach ($case in @('tag-exists','draft-exists')) {
    $script:mode = $case
    Assert-DeployRejected { Assert-NotexDeployDestination 'example/notex' 'notex-v0.1.15' 'abc123' } 'already exists'
}
$script:mode = 'newer-exists'
Assert-DeployRejected { Assert-NotexDeployDestination 'example/notex' 'notex-v0.1.15' 'abc123' } 'Version must increase'
$script:mode = 'success'; $script:journal.Clear()
Assert-DeployRejected { Assert-NotexDeployDestination 'example/notex' 'notex-v0.1.15' 'wrong-commit' } 'HEAD must match'
$script:journal.Clear()
$url = Publish-NotexDeployAssets 'example/notex' 'notex-v0.1.15' 'abc123' $assets $notes -Prerelease
Assert-DeployTest ($url -like 'https://github.com/*') 'Missing published URL'
Assert-DeployTest ($script:journal[0] -like '*--draft*--prerelease') 'Release was not first created as a prerelease draft'
Assert-DeployTest ($script:journal.FindIndex({param($v) $v -like 'release edit*'}) -gt $script:journal.FindIndex({param($v) $v -like '*--json isDraft,targetCommitish,assets'})) 'Published before digest verification'
Assert-DeployTest $script:publishedPrerelease 'Preview became a stable release'
$null = Publish-NotexDeployAssets 'example/notex' 'notex-v0.1.15' 'abc123' $assets $notes
Assert-DeployTest (!$script:publishedPrerelease) 'Stable release became a preview'

# Preparation accepts Windows text checkouts without changing them, including
# BOM and NUL-bearing UTF-8 test fixtures. Actual edits still fail before writes.
$prepareRoot = Join-Path $work 'prepare'
$null = New-Item -ItemType Directory -Path (Join-Path $prepareRoot 'scripts') -Force
Copy-Item (Join-Path $root 'scripts/prepare-source.ps1') (Join-Path $prepareRoot 'scripts/prepare-source.ps1')
Copy-Item (Join-Path $root 'scripts/upstream-path.ps1') (Join-Path $prepareRoot 'scripts/upstream-path.ps1')
$prepareInputs = Join-Path $work 'external-inputs'
$zipPath = Join-Path $work 'inputs.zip'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::Open($zipPath, 'Create')
try {
    $entry = $zip.CreateEntry('notepad-plus-plus-fixture/PowerEditor/test.txt')
    $stream = $entry.Open()
    try { $data = [Text.UTF8Encoding]::new($false).GetBytes("`u{FEFF}a`0b`nc`n"); $stream.Write($data,0,$data.Length) } finally { $stream.Dispose() }
    $entry = $zip.CreateEntry('notepad-plus-plus-fixture/PowerEditor/new.txt')
    $stream = $entry.Open()
    try { $stream.WriteByte(65) } finally { $stream.Dispose() }
    foreach ($name in @('lexilla/test/examples/raw.styled','PowerEditor/data.bin')) {
        $entry = $zip.CreateEntry('notepad-plus-plus-fixture/' + $name)
        $stream = $entry.Open()
        try { $stream.Write([byte[]]@(255,0,10),0,3) } finally { $stream.Dispose() }
    }
} finally { $zip.Dispose() }
@{Revision='fixture';Directories=@('PowerEditor','lexilla');ArchiveSHA256=(Get-FileHash $zipPath -Algorithm SHA256).Hash} | ConvertTo-Json | Set-Content (Join-Path $prepareRoot 'scripts/upstream-source.json')
$null = New-Item -ItemType Directory -Path (Join-Path $prepareInputs 'PowerEditor') -Force
$text = Join-Path $prepareInputs 'PowerEditor/test.txt'
[IO.File]::WriteAllBytes($text,[Text.UTF8Encoding]::new($false).GetBytes("`u{FEFF}a`0b`r`nc`r`n"))
$hash = (Get-FileHash $text -Algorithm SHA256).Hash
Assert-DeployRejected { & (Join-Path $prepareRoot 'scripts/prepare-source.ps1') -ArchivePath $zipPath -SourceRoot $prepareInputs } 'existing source differs'
& (Join-Path $prepareRoot 'scripts/prepare-source.ps1') -ArchivePath $zipPath -SourceRoot $prepareInputs -AllowGitLineEndings | Out-Null
Assert-DeployTest ((Get-FileHash $text -Algorithm SHA256).Hash -ceq $hash) 'Newline verification rewrote a local file'
Assert-DeployTest ((Get-Content (Join-Path $prepareInputs 'PowerEditor/new.txt') -Raw) -ceq 'A') 'Missing archive entry not prepared'
Assert-DeployTest (!(Test-Path (Join-Path $prepareRoot 'PowerEditor'))) 'Preparation recreated upstream inside the checkout'
. (Join-Path $root 'scripts/upstream-path.ps1')
Assert-DeployTest ((Get-NotexUpstreamRoot -ProjectRoot $prepareRoot -SourceRoot $prepareInputs) -ceq $prepareInputs) 'External override ignored'
Assert-DeployRejected { Get-NotexUpstreamRoot -ProjectRoot $prepareRoot -SourceRoot $prepareRoot } 'outside the NoteX checkout'
Assert-DeployRejected { Get-NotexUpstreamRoot -ProjectRoot $prepareRoot -SourceRoot 'relative-inputs' } 'absolute path'
$legacy = Join-Path $prepareInputs 'lexilla/test/examples/raw.styled'
[IO.File]::WriteAllBytes($legacy,[byte[]]@(255,0,13,10))
& (Join-Path $prepareRoot 'scripts/prepare-source.ps1') -ArchivePath $zipPath -SourceRoot $prepareInputs -AllowGitLineEndings | Out-Null
Assert-DeployTest ((Get-Item $legacy).Length -eq 4) 'Legacy sample was rewritten'
$binary = Join-Path $prepareInputs 'PowerEditor/data.bin'
[IO.File]::WriteAllBytes($binary,[byte[]]@(255,0,13,10))
Assert-DeployRejected { & (Join-Path $prepareRoot 'scripts/prepare-source.ps1') -ArchivePath $zipPath -SourceRoot $prepareInputs -AllowGitLineEndings } 'existing source differs'
[IO.File]::WriteAllBytes($binary,[byte[]]@(255,0,10))
[IO.File]::AppendAllText($text,'real edit')
Assert-DeployRejected { & (Join-Path $prepareRoot 'scripts/prepare-source.ps1') -ArchivePath $zipPath -SourceRoot $prepareInputs -AllowGitLineEndings } 'existing source differs'

# Full entrypoint preflight must stay read-only, preserve parameters/environment,
# and a failed build must never reach packaging or publication.
Copy-Item (Join-Path $root 'scripts/deploy.ps1') (Join-Path $fixture 'scripts/deploy.ps1')
@'
param([string]$DlibPath,[switch]$CheckOnly,[switch]$VerifyOnly)
$notexMetadata='fixture';$notexSignTool='fixture';$notexExecutable=Join-Path $PSScriptRoot '../rust-port/target/release/NoteX.exe'
$script:signCheckOnly=[bool]$CheckOnly
function Assert-NotexAzureMetadata { }
function Assert-NotexAzureLogin { }
function Assert-NotexPeMachine { }
function Get-NotexAzureDlib { 'fixture-dlib' }
'@ | Set-Content (Join-Path $fixture 'scripts/sign.ps1')
$bin = Join-Path $fixture 'bin'; $null=New-Item -ItemType Directory -Path $bin
foreach ($tool in @('cl.exe','link.exe','rc.exe')) { [IO.File]::WriteAllText((Join-Path $bin $tool),'fixture') }
"`$env:PATH='$bin;' + `$env:PATH; `$env:VSCMD_ARG_TGT_ARCH='x64'; `$env:NOTEX_FIXTURE_ENV='temporary'" | Set-Content (Join-Path $fixture 'env.ps1')
. (Join-Path $fixture 'scripts/deploy.ps1')
$script:stages = [Collections.Generic.List[string]]::new()
$script:fullRun = $false
function Invoke-NotexDeployCommand {
    param([string]$Program,[string[]]$Arguments,[switch]$Capture)
    $call=$Arguments -join ' ';$script:stages.Add("${Program}:$call")
    switch ($call) {
        'rev-parse --show-toplevel' { return $fixture }
        'rev-parse HEAD' { return 'abc123' }
        'remote get-url origin' { return 'https://github.com/example/notex.git' }
        'toolchain list' { return 'stable-x86_64-pc-windows-msvc' }
    }
    if ($Program -eq 'cargo' -and $call -like 'clippy*' -and !$script:fullRun) { throw 'simulated build failure' }
    if ($Program -eq 'gh') {
        if ($call -like 'api repos/*/git/ref/heads/*') { return '{"object":{"sha":"abc123"}}' }
        if ($call -like 'api repos/*/git/matching-refs/*') { return '[]' }
        if ($call -like 'api repos/*/releases*') { return '' }
        if ($call -like 'api repos/*') { return '{"default_branch":"main"}' }
        if ($call -like 'release upload*') { $script:uploadedFiles = @($Arguments[5..($Arguments.Count-1)]) }
        if ($call -like '*--json isDraft,targetCommitish,assets') {
            $items = @($script:uploadedFiles | ForEach-Object { $f=Get-Item $_; @{name=$f.Name;size=$f.Length;digest=('sha256:'+(Get-FileHash $_ -Algorithm SHA256).Hash.ToLowerInvariant())} })
            return (@{isDraft=$true;targetCommitish='abc123';assets=$items} | ConvertTo-Json -Depth 5)
        }
        if ($call -like '*--json isDraft,isPrerelease,url') { return '{"isDraft":false,"isPrerelease":true,"url":"https://github.com/example/notex/releases/tag/notex-v0.1.15"}' }
    }
}
$envBefore = $env:PATH
$envNamesBefore = @((Get-ChildItem Env:).Name | Sort-Object)
Invoke-NotexLocalDeploy -Repository 'example/notex' -CheckOnly -PackageOnly -MsvcEnvironmentScript (Join-Path $fixture 'env.ps1')
Assert-DeployTest $script:signCheckOnly 'CheckOnly was lost when loading sign.ps1'
Assert-DeployTest (($env:PATH -ceq $envBefore) -and !$env:NOTEX_FIXTURE_ENV) 'Caller environment changed'
Assert-DeployTest (@(Compare-Object $envNamesBefore @((Get-ChildItem Env:).Name | Sort-Object)).Count -eq 0) 'New empty environment variables were left behind'
Assert-DeployTest (@($script:stages | Where-Object {$_ -like 'cargo:*' -or $_ -like 'gh:*'}).Count -eq 0) 'Preflight built or uploaded files'
'param($ArchivePath,[switch]$AllowGitLineEndings); [IO.File]::WriteAllText((Join-Path $PSScriptRoot "prepared.txt"), "prepared")' | Set-Content (Join-Path $fixture 'scripts/prepare-source.ps1')
Assert-DeployRejected { Invoke-NotexLocalDeploy -Repository 'example/notex' -PackageOnly -MsvcEnvironmentScript (Join-Path $fixture 'env.ps1') } 'simulated build failure'
Assert-DeployTest (Test-Path (Join-Path $fixture 'scripts/prepared.txt')) 'Build inputs were not prepared before validation'
Assert-DeployTest (($env:PATH -ceq $envBefore) -and !$env:NOTEX_FIXTURE_ENV) 'Failure changed caller environment'
Assert-DeployTest (@(Compare-Object $envNamesBefore @((Get-ChildItem Env:).Name | Sort-Object)).Count -eq 0) 'Failure left new environment variables behind'
Assert-DeployTest (@($script:stages | Where-Object {$_ -like 'gh:*'}).Count -eq 0) 'Failed build contacted publisher'

# Complete the orchestration with simulated signer/installer/GitHub boundaries;
# production staging, checksum generation, source guards and publisher are real.
$script:fullRun = $true; $script:stages.Clear()
@'
param($DlibPath)
if($DlibPath -cne 'fixture-dlib'){throw 'Dlib option was lost'}
Get-Item -LiteralPath (Join-Path $PSScriptRoot '../signed/NoteX-0.1.15-windows-x64-setup.exe')
'@ | Set-Content (Join-Path $fixture 'rust-port/package-azure.ps1')
$null = New-Item -ItemType Directory -Path (Join-Path $fixture 'rust-port/tests')
@'
param($ReleaseDirectory,$PreviousReleaseDirectory)
if(!(Test-Path (Join-Path $ReleaseDirectory 'RELEASE.json'))){throw 'Wrong signed package for lifecycle'}
[IO.File]::WriteAllText((Join-Path $PSScriptRoot 'lifecycle.txt'),'passed')
'@ | Set-Content (Join-Path $fixture 'rust-port/tests/azure_install_lifecycle.ps1')
$completed = @(Invoke-NotexLocalDeploy -Repository 'example/notex' -NotesFile $notes -Prerelease -MsvcEnvironmentScript (Join-Path $fixture 'env.ps1'))
$result = @($completed | Where-Object { $_ -is [pscustomobject] -and $_.PSObject.Properties['Result'] })
Assert-DeployTest ($result.Count -eq 1 -and $result[0].Result -ceq 'Published') 'Full deployment did not finish'
Assert-DeployTest (Test-Path (Join-Path $fixture 'rust-port/tests/lifecycle.txt')) 'Installer lifecycle was skipped'
Assert-DeployTest ($script:uploadedFiles.Count -eq 6) 'Full flow did not upload the six verified assets'
$cargoStages = @($script:stages | Where-Object { $_ -like 'cargo:*' })
Assert-DeployTest ($cargoStages.Count -eq 3) 'Unexpected build/test stages'
Assert-DeployTest ($cargoStages[0] -like 'cargo:clippy*' -and $cargoStages[1] -ceq 'cargo:test --locked --release --manifest-path rust-port/Cargo.toml -- --test-threads=1' -and $cargoStages[2] -ceq 'cargo:build --locked --release --manifest-path rust-port/Cargo.toml') 'Canonical build or validation order changed'
Assert-DeployTest (@($script:stages | Where-Object { $_ -like 'gh:run*' -or $_ -like 'gh:workflow*' }).Count -eq 0) 'Local deployment depended on GitHub CI'
Assert-DeployTest (@(Compare-Object $envNamesBefore @((Get-ChildItem Env:).Name | Sort-Object)).Count -eq 0 -and $env:PATH -ceq $envBefore) 'Successful deployment changed caller environment'
$releaseResult = Get-Content (Join-Path (Split-Path $result[0].Assets) 'result.json') -Raw | ConvertFrom-Json
Assert-DeployTest ($releaseResult.SourceCommit -ceq 'abc123') 'Deployment receipt missing source commit'
$publicNotes = Get-Content (Join-Path (Split-Path $result[0].Assets) 'release-notes.md') -Raw
Assert-DeployTest ($publicNotes -like '*UPSTREAM.md*' -and $publicNotes -like '*ARM64*') 'Source availability or architecture notes were omitted'

[pscustomobject]@{ Result='PASS'; Checks=$script:checks; NetworkWrites=$false; SigningRequests=$false } |
    ConvertTo-Json | Set-Content (Join-Path $work 'result.json')
Write-Host "PASS $script:checks local deployment checks; no signing or GitHub writes. Evidence: $work"
$global:LASTEXITCODE = 0
