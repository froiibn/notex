# Local Azure Artifact Signing. No certificate, private key or token files.
[CmdletBinding()]
param(
    [string] $DlibPath,
    [switch] $CheckOnly,
    [switch] $VerifyOnly
)

$ErrorActionPreference = 'Stop'
$notexRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$notexExecutable = Join-Path $notexRoot 'rust-port/target/release/notex.exe'
$notexMetadata = Join-Path $notexRoot 'metadata.json'
$notexSignTool = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\signtool.exe'
$notexTenant = 'a3c2eb5e-9c75-49fd-a8cc-00bd7acb2b88'
$notexLogin = 'ceo@seizia.com'
$notexSubject = 'CN=Seizia, O=Seizia, L=Cheongju-si, S=North Chungcheong, C=KR'
$notexTimestamp = 'http://timestamp.acs.microsoft.com'

function Assert-NotexLocalBuild([string] $Root, [string] $Path) {
    # Deliberately accept only the canonical application, never arbitrary files.
    $expected = [IO.Path]::GetFullPath((Join-Path $Root 'rust-port/target/release/notex.exe'))
    $file = Get-Item -LiteralPath $Path -Force
    if ($file.PSIsContainer -or $file.FullName -ine $expected) {
        throw 'Only this project''s rust-port/target/release/notex.exe may be signed.'
    }
    $item = $file
    while ($null -ne $item) {
        if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw "Signing through a symlink or junction is prohibited: $($item.FullName)"
        }
        # FileInfo has Directory; DirectoryInfo has Parent.
        if ($item -is [IO.FileInfo]) { $item = $item.Directory } else { $item = $item.Parent }
    }
    if ($file.VersionInfo.ProductName -cne 'notex' -or $file.VersionInfo.OriginalFilename -cne 'notex.exe') {
        throw 'The canonical executable must have notex product and filename metadata.'
    }
    Assert-NotexPeMachine $file.FullName @(0x8664, 0xAA64)
    $file.FullName
}

function Assert-NotexPeMachine([string] $Path, [int[]] $Machines) {
    $stream = [IO.File]::OpenRead($Path)
    $reader = [IO.BinaryReader]::new($stream)
    try {
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "Not a PE file: $Path" }
        $stream.Position = 0x3C
        $offset = $reader.ReadInt32()
        if ($offset -lt 64 -or $offset -gt ($stream.Length - 24)) { throw "Invalid PE header: $Path" }
        $stream.Position = $offset
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -notin $Machines) {
            throw "Unexpected PE architecture: $Path"
        }
    } finally { $reader.Dispose() }
}

function Assert-NotexAzureMetadata([string] $Path) {
    $metadata = Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json
    $excluded = @('ManagedIdentityCredential', 'EnvironmentCredential', 'WorkloadIdentityCredential',
        'SharedTokenCacheCredential', 'VisualStudioCredential', 'VisualStudioCodeCredential',
        'AzurePowerShellCredential', 'AzureDeveloperCliCredential', 'InteractiveBrowserCredential')
    if ($metadata.Endpoint -cne 'https://krc.codesigning.azure.net/' -or
        $metadata.CodeSigningAccountName -cne 'seizia-signing' -or
        $metadata.CertificateProfileName -cne 'seizia-public' -or
        @($metadata.ExcludeCredentials).Count -ne $excluded.Count -or
        @(Compare-Object $excluded @($metadata.ExcludeCredentials) -CaseSensitive).Count -ne 0 -or
        @($metadata.PSObject.Properties.Name).Count -ne 4) {
        throw 'metadata.json must select the approved Seizia profile and Azure CLI credentials only.'
    }
}

function Get-NotexAzureDlib([string] $Path) {
    if ($Path) {
        $file = Get-Item -LiteralPath $Path
        if ($file.Name -cne 'Azure.CodeSigning.Dlib.dll') { throw 'Select Azure.CodeSigning.Dlib.dll.' }
        Assert-NotexPeMachine $file.FullName @(0x8664)
        return $file.FullName
    }
    $registryRoots = @('HKLM:/SOFTWARE/Microsoft/Windows/CurrentVersion/Uninstall',
        'HKLM:/SOFTWARE/WOW6432Node/Microsoft/Windows/CurrentVersion/Uninstall',
        'HKCU:/SOFTWARE/Microsoft/Windows/CurrentVersion/Uninstall')
    $locations = @(Get-ChildItem $registryRoots -ErrorAction SilentlyContinue |
        Get-ItemProperty -ErrorAction SilentlyContinue |
        Where-Object { $_.DisplayName -match 'Artifact.*Signing|Signing.*Client' } |
        ForEach-Object { $_.InstallLocation } | Where-Object { $_ -and (Test-Path -LiteralPath $_) })
    # Search actual installed files; do not assume an installation/version path.
    $locations += @($env:ProgramFiles, ${env:ProgramFiles(x86)}, (Join-Path $env:LOCALAPPDATA 'Microsoft'))
    foreach ($location in ($locations | Select-Object -Unique)) {
        foreach ($file in (Get-ChildItem -LiteralPath $location -Filter Azure.CodeSigning.Dlib.dll -File -Recurse -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTimeUtc -Descending)) {
            try { Assert-NotexPeMachine $file.FullName @(0x8664); return $file.FullName } catch { continue }
        }
    }
    throw 'Artifact Signing Client Tools missing. Install: winget install -e --id Microsoft.Azure.ArtifactSigningClientTools'
}

function Assert-NotexAzureLogin {
    $command = Get-Command az -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (!$command) {
        $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' +
            [Environment]::GetEnvironmentVariable('Path', 'User')
        $command = Get-Command az -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    }
    if (!$command) { throw 'Azure CLI is not installed or not on PATH.' }
    $accountJson = & $command.Source account show --query '{tenantId:tenantId,user:user.name,userType:user.type,state:state}' -o json
    if ($LASTEXITCODE -ne 0) { throw "Log in manually: az login --tenant $notexTenant" }
    $account = $accountJson | ConvertFrom-Json
    if ($account.tenantId -ine $notexTenant -or $account.user -ine $notexLogin -or
        $account.userType -ine 'user' -or $account.state -ine 'Enabled') {
        throw "Use $notexLogin and log in manually: az login --tenant $notexTenant"
    }
    Write-Host "Azure CLI: $($account.user), tenant $($account.tenantId)"
}

function Invoke-NotexSignTool([string[]] $Arguments) {
    # Native stderr must be captured as diagnostics on Windows PowerShell 5.1 too.
    $previous = $ErrorActionPreference
    try {
        $ErrorActionPreference = 'Continue'
        $output = @(& $notexSignTool @Arguments 2>&1)
        $code = $LASTEXITCODE
    } finally { $ErrorActionPreference = $previous }
    $lines = @($output | ForEach-Object { $_.ToString() })
    $lines | ForEach-Object { Write-Host $_ }
    [pscustomobject]@{ ExitCode = $code; Output = ($lines -join "`n") }
}

function Test-NotexAzureSignature([string] $Path) {
    $result = Invoke-NotexSignTool -Arguments @('verify', '/pa', '/v', '/all', '/tw', $Path)
    if ($result.ExitCode -ne 0) { throw "SignTool verification failed: $Path" }
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or
        $null -eq $signature.SignerCertificate -or $signature.SignerCertificate.Subject -cne $notexSubject -or
        $null -eq $signature.TimeStamperCertificate) {
        throw 'Expected a trusted, embedded Seizia Authenticode signature with a timestamp.'
    }
    [pscustomobject]@{
        File = $Path
        Status = $signature.Status.ToString()
        Subject = $signature.SignerCertificate.Subject
        CertificateNotBefore = $signature.SignerCertificate.NotBefore.ToUniversalTime().ToString('o')
        CertificateNotAfter = $signature.SignerCertificate.NotAfter.ToUniversalTime().ToString('o')
        TimestampSubject = $signature.TimeStamperCertificate.Subject
        SHA256 = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
    }
}

function Invoke-NotexAzureSignFile([string] $Path, [string] $Dlib) {
    # Callers validate the canonical build or a project-owned release stage.
    $existing = Get-AuthenticodeSignature -LiteralPath $Path
    if (!($existing.Status -eq 'Valid' -and $existing.SignerCertificate.Subject -ceq $notexSubject -and
        $null -ne $existing.TimeStamperCertificate)) {
        $arguments = @('sign', '/v', '/fd', 'SHA256', '/tr', $notexTimestamp, '/td', 'SHA256',
            '/dlib', $Dlib, '/dmdf', $notexMetadata, $Path)
        for ($attempt = 0; $attempt -lt 2; $attempt++) {
            $result = Invoke-NotexSignTool -Arguments $arguments
            if ($result.ExitCode -eq 0) { break }
            $forbidden = $result.Output -match '(?i)\b403\b|\bForbidden\b'
            if (!$forbidden -or $attempt -eq 1) {
                throw "Azure signing failed (exit $($result.ExitCode)). No Azure settings were changed."
            }
            for ($remaining = 180; $remaining -gt 0; $remaining -= 30) {
                Write-Host "Azure returned 403. One retry in $remaining seconds; Azure settings remain unchanged."
                Start-Sleep -Seconds 30
            }
        }
    }
    Test-NotexAzureSignature $Path
}

if ($MyInvocation.InvocationName -eq '.') { return }
if ($env:OS -ne 'Windows_NT' -or ![Environment]::Is64BitProcess) { throw 'Use 64-bit PowerShell on Windows.' }
if ($CheckOnly -and $VerifyOnly) { throw 'Choose either CheckOnly or VerifyOnly.' }
$notexExecutable = Assert-NotexLocalBuild $notexRoot $notexExecutable
Assert-NotexPeMachine $notexSignTool @(0x8664)
if ($VerifyOnly) { Test-NotexAzureSignature $notexExecutable; return }
Assert-NotexAzureMetadata $notexMetadata
Assert-NotexAzureLogin
$DlibPath = Get-NotexAzureDlib $DlibPath
Write-Host "SignTool: $notexSignTool"
Write-Host "Dlib: $DlibPath"
Write-Host "Target: $notexExecutable"
if ($CheckOnly) { Write-Host 'Preflight passed; no signature requested.'; return }

$report = Invoke-NotexAzureSignFile $notexExecutable $DlibPath
$reportPath = Join-Path (Split-Path $notexExecutable) 'notex-signature.json'
$report | ConvertTo-Json | Set-Content -LiteralPath $reportPath -Encoding UTF8
$report
Write-Host "Verification report: $reportPath"
