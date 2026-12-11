# These checks never request a signature or modify Azure/Windows trust settings.
$ErrorActionPreference = 'Stop'
$project = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
. (Join-Path $project 'scripts/sign.ps1')

function Assert-Rejected([scriptblock] $Action, [string] $Label) {
    $rejected = $false
    try { & $Action | Out-Null } catch { $rejected = $true }
    if (!$rejected) { throw "Expected rejection: $Label" }
    Write-Host "PASS: $Label"
}

Assert-NotexAzureMetadata (Join-Path $project 'metadata.json')
$null = Assert-NotexLocalBuild $project (Join-Path $project 'rust-port/target/release/NoteX.exe')
Write-Host 'PASS: approved public metadata and canonical NoteX build'
Assert-Rejected { Assert-NotexLocalBuild $project $notexSignTool } 'external signed executable'

. (Join-Path $project 'rust-port/release-signing.ps1')
$profilePin = 'AzureArtifactProfile:1.3.6.1.4.1.311.97.619307756.814986404.2070029.662170539'
if (@(ConvertTo-NotexPublisherPins @($profilePin, $profilePin)).Count -ne 1) { throw 'Azure profile pins must be deduplicated.' }
Assert-Rejected { ConvertTo-NotexPublisherPins @('AzureArtifactProfile:1.3.6.1.4.1.311.97.1.0') } 'generic public-trust EKU cannot identify a profile'
Assert-Rejected { ConvertTo-NotexPublisherPins @('AzureArtifactProfile:1.3.6.1.4.1.311.97.1.3.1.1.2.3.4') } 'private-trust identity is not a public code-signing profile'
if ((Get-AuthenticodeSignature $notexExecutable).Status -eq 'Valid') {
    if ((Assert-NotexAuthenticode $notexExecutable @($profilePin)) -cne $profilePin) { throw 'Enrolled Azure profile mismatch.' }
    Write-Host 'PASS: actual Seizia profile EKU, Microsoft root and timestamp'
}

$fixture = Join-Path ([IO.Path]::GetTempPath()) ('notex-azure-policy-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $fixture
try {
    $original = Get-Content -LiteralPath (Join-Path $project 'metadata.json') -Raw
    $bad = Join-Path $fixture 'metadata.json'
    $data = $original | ConvertFrom-Json
    $data.ExcludeCredentials += 'AzureCliCredential'
    $data | ConvertTo-Json | Set-Content -LiteralPath $bad -Encoding UTF8
    Assert-Rejected { Assert-NotexAzureMetadata $bad } 'Azure CLI excluded'

    $data = $original | ConvertFrom-Json
    $data.ExcludeCredentials = @($data.ExcludeCredentials | Where-Object { $_ -cne 'EnvironmentCredential' })
    $data | ConvertTo-Json | Set-Content -LiteralPath $bad -Encoding UTF8
    Assert-Rejected { Assert-NotexAzureMetadata $bad } 'environment credential enabled'

    $data = $original | ConvertFrom-Json
    $data.CertificateProfileName = 'another-profile'
    $data | ConvertTo-Json | Set-Content -LiteralPath $bad -Encoding UTF8
    Assert-Rejected { Assert-NotexAzureMetadata $bad } 'different signing profile'

    $data = $original | ConvertFrom-Json
    $data | Add-Member -NotePropertyName CredentialOverride -NotePropertyValue 'unexpected'
    $data | ConvertTo-Json | Set-Content -LiteralPath $bad -Encoding UTF8
    Assert-Rejected { Assert-NotexAzureMetadata $bad } 'unexpected metadata field'

    # Exercise junction rejection without moving or replacing the real build.
    $testRoot = Join-Path $fixture 'project'
    $null = New-Item -ItemType Directory -Path $testRoot
    $link = Join-Path $testRoot 'rust-port'
    $null = New-Item -ItemType Junction -Path $link -Target (Join-Path $project 'rust-port')
    try {
        Assert-Rejected { Assert-NotexLocalBuild $testRoot (Join-Path $link 'target/release/NoteX.exe') } 'junction to a build outside target root'
    } finally {
        # Delete only the junction itself, never traverse its target.
        [IO.Directory]::Delete($link)
    }
} finally {
    $resolved = [IO.Path]::GetFullPath($fixture)
    $temp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
    if (!$resolved.StartsWith($temp, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($resolved) -notmatch '^notex-azure-policy-[a-f0-9]{32}$' -or
        (Test-Path -LiteralPath (Join-Path $fixture 'project/rust-port'))) {
        throw "Refusing unsafe fixture cleanup: $fixture"
    }
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
