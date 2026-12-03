# Shared release signing operations. Private keys stay in the Windows store/KSP.
$ErrorActionPreference = 'Stop'
# Load only pure helpers in a child scope: installer parameter defaults must
# never overwrite the calling package script's production switches or pins.
$notexSigningFunctions = & {
    . (Join-Path $PSScriptRoot 'install-notex.ps1') -PortableArchive 'notex-functions-only.zip'
    $exports = @{}
    foreach ($name in @('Get-NotexCertificateSha256', 'ConvertTo-NotexPublisherPins', 'Assert-NotexAuthenticode', 'Get-NotexItem', 'Assert-NotexPlainPath')) {
        $exports[$name] = (Get-Command $name -CommandType Function).ScriptBlock
    }
    $exports
}
foreach ($name in $notexSigningFunctions.Keys) { Set-Item -Path "Function:$name" -Value $notexSigningFunctions[$name] }

function Get-NotexSignTool([string] $Path) {
    if ($Path) { return (Get-Command $Path -CommandType Application -ErrorAction Stop).Source }
    $command = Get-Command signtool.exe -CommandType Application -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }
    $sdk = Get-ItemPropertyValue -Path 'HKLM:/SOFTWARE/Microsoft/Windows Kits/Installed Roots' -Name KitsRoot10
    $hostArchitecture = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
    foreach ($directory in (Get-ChildItem -LiteralPath (Join-Path $sdk 'bin') -Directory |
        Where-Object { $_.Name -match '^10\.\d+\.\d+\.\d+$' } |
        Sort-Object { [version]$_.Name } -Descending)) {
        $tool = Join-Path $directory.FullName "$hostArchitecture/signtool.exe"
        if (Test-Path -LiteralPath $tool -PathType Leaf) { return $tool }
    }
    throw 'The Windows SDK SignTool is required for production signing.'
}

function Get-NotexSigningCertificate([string] $Thumbprint, [string] $StoreLocation) {
    if ($Thumbprint -cnotmatch '^[A-Fa-f0-9]{40}$') { throw 'Select a signing certificate by its 40-hex Windows store thumbprint.' }
    if ($StoreLocation -cnotin @('CurrentUser', 'LocalMachine')) { throw 'Invalid signing certificate store.' }
    $certificate = Get-Item -LiteralPath "Cert:/$StoreLocation/My/$Thumbprint" -ErrorAction Stop
    $now = [DateTime]::Now
    if (!$certificate.HasPrivateKey -or $certificate.NotBefore -gt $now -or $certificate.NotAfter -le $now) {
        throw 'The signing certificate must be current and have an accessible private key.'
    }
    $eku = @($certificate.EnhancedKeyUsageList | ForEach-Object { $_.ObjectId.Value })
    if ('1.3.6.1.5.5.7.3.3' -cnotin $eku) { throw 'A Code Signing certificate EKU is required.' }
    $certificate
}

function Invoke-NotexAuthenticodeSign(
    [string] $Path, [string] $SignTool, [string] $CertificateThumbprint,
    [string] $StoreLocation, [string] $TimestampServer, [string[]] $PublisherSha256
) {
    $uri = $null
    if (![Uri]::TryCreate($TimestampServer, [UriKind]::Absolute, [ref]$uri) -or
        $uri.Scheme -cne 'https' -or !$uri.Host -or $uri.UserInfo -or $uri.Fragment) {
        throw 'Production signing requires an HTTPS RFC 3161 timestamp service URL.'
    }
    $arguments = @('sign', '/fd', 'SHA256', '/sha1', $CertificateThumbprint, '/s', 'My',
        '/tr', $TimestampServer, '/td', 'SHA256', '/d', 'notex')
    if ($StoreLocation -ceq 'LocalMachine') { $arguments += '/sm' }
    $arguments += (Get-Item -LiteralPath $Path).FullName
    & $SignTool @arguments | ForEach-Object { Write-Host $_ }
    if ($LASTEXITCODE -ne 0) { throw "SignTool failed for $Path" }
    & $SignTool verify /pa /all /tw $Path | ForEach-Object { Write-Host $_ }
    if ($LASTEXITCODE -ne 0) { throw "SignTool verification failed for $Path" }
    $null = Assert-NotexAuthenticode $Path $PublisherSha256
}
