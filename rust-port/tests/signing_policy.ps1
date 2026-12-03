[CmdletBinding()]
param([string] $Executable)
$ErrorActionPreference = 'Stop'
if (!$Executable) { $Executable = Join-Path $PSScriptRoot '../target/release/notex.exe' }
$repository = Split-Path -Parent $PSScriptRoot
. (Join-Path $repository 'release-signing.ps1')
$root = Join-Path ([IO.Path]::GetTempPath()) ('notex-signing-test-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $root
function Assert-Rejected([scriptblock] $Action, [string] $Expected) {
    $failure = $null
    try { $null = & $Action } catch { $failure = $_ }
    if ($null -eq $failure -or $failure.ToString() -notmatch $Expected) { throw "Expected rejection: $Expected. Actual: $failure" }
}
try {
    $tool = Get-NotexSignTool ''
    $signature = Get-AuthenticodeSignature -LiteralPath $tool
    if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or !$signature.TimeStamperCertificate) {
        throw 'The Windows SDK SignTool test fixture needs a trusted timestamped embedded signature.'
    }
    $pin = Get-NotexCertificateSha256 $signature.SignerCertificate
    if ((Assert-NotexAuthenticode $tool @($pin)) -cne $pin) { throw 'Trusted fixture pin mismatch.' }
    Assert-Rejected { Assert-NotexAuthenticode $tool @('0' * 64) } 'not approved'
    $appSignature = Get-AuthenticodeSignature -LiteralPath $Executable
    $appRejection = if ($appSignature.Status -eq 'Valid') { 'not approved' } else { 'signature is required' }
    Assert-Rejected { Assert-NotexAuthenticode $Executable @($pin) } $appRejection
    Assert-Rejected { Assert-NotexAuthenticode $tool @() } 'approved publisher'
    Assert-Rejected { ConvertTo-NotexPublisherPins @('wrong pin') } '64 hex'
    if (@(ConvertTo-NotexPublisherPins @($pin.ToLowerInvariant(), $pin)).Count -ne 1) { throw 'Pins must be normalized and deduplicated.' }
    $tampered = Join-Path $root 'tampered.exe'
    [IO.File]::Copy($tool, $tampered)
    $bytes = [IO.File]::ReadAllBytes($tampered)
    $pe = [BitConverter]::ToInt32($bytes, 0x3c)
    $sections = [BitConverter]::ToUInt16($bytes, $pe + 6)
    $optional = [BitConverter]::ToUInt16($bytes, $pe + 20)
    $section = $pe + 24 + $optional
    $raw = [BitConverter]::ToInt32($bytes, $section + 20)
    if ($sections -eq 0 -or $raw -le 0 -or $raw -ge $bytes.Length) { throw 'Invalid trusted PE fixture layout.' }
    $bytes[$raw] = $bytes[$raw] -bxor 1
    [IO.File]::WriteAllBytes($tampered, $bytes)
    Assert-Rejected { Assert-NotexAuthenticode $tampered @($pin) } 'signature is required'
    'PASS real trusted signature, timestamp, publisher pin, unsigned and modified executable rejection'

    # Inject only the signature observation to cover every policy branch without
    # adding test CAs or publishers to the user's Windows trust stores.
    function Get-AuthenticodeSignature {
        param([string] $LiteralPath)
        [PSCustomObject]@{ Status='Valid'; SignatureType='Authenticode'; SignerCertificate=$signature.SignerCertificate; TimeStamperCertificate=$null }
    }
    Assert-Rejected { Assert-NotexAuthenticode $tool @($pin) } 'timestamp is required'
    Remove-Item Function:Get-AuthenticodeSignature
    'PASS missing timestamp rejection without modifying the Windows trust stores'

    # Dot sourcing signing helpers must not reset caller production switches.
    $RequireSignature = $true
    $TrustedPublisherSha256 = @($pin)
    . (Join-Path $repository 'release-signing.ps1')
    if (!$RequireSignature -or $TrustedPublisherSha256.Count -ne 1 -or $TrustedPublisherSha256[0] -cne $pin) {
        throw 'Signing helper import weakened the caller policy.'
    }
    Assert-Rejected { & (Join-Path $repository 'package-portable.ps1') -Executable $Executable -OutputDirectory (Join-Path $root 'rejected') -RequireSignature -TrustedPublisherSha256 $pin } $appRejection
    Assert-Rejected { & (Join-Path $repository 'package-release.ps1') -Mode Production -Executable $Executable -OutputDirectory (Join-Path $root 'production') } 'require a certificate'
    if (Test-Path -LiteralPath (Join-Path $root 'production')) { throw 'Missing credentials created a production release.' }
    'PASS production fail-closed packaging and policy-preserving helper import'

    $guard = Join-Path $root 'unsigned-production-setup.exe'
    & rustc --edition=2024 --cfg notex_signed_release -C opt-level=s -C strip=symbols -o $guard (Join-Path $repository 'setup/launcher.rs')
    if ($LASTEXITCODE -ne 0) { throw 'Production launcher guard fixture did not compile.' }
    $start = [Diagnostics.ProcessStartInfo]::new($guard)
    $start.Arguments = '--silent'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(20000)) { $process.Kill(); throw 'Production setup signature validation did not return.' }
        if ($process.ExitCode -eq 0 -or ($stdout.Result + $stderr.Result) -notmatch 'Authenticode signature is not trusted') {
            throw 'Unsigned production setup did not fail before reading or executing payloads.'
        }
    } finally { $process.Dispose() }
    'PASS native WinVerifyTrust production setup self-check rejects an unsigned envelope'

    $nativeTests = Join-Path $root 'signature-tests.exe'
    & rustc --edition=2024 --test -C opt-level=s -o $nativeTests (Join-Path $repository 'setup/signature.rs')
    if ($LASTEXITCODE -ne 0) { throw 'Native signature tests did not compile.' }
    $oldSignedFixture = $env:NOTEX_TEST_SIGNED_PE
    $oldTamperedFixture = $env:NOTEX_TEST_TAMPERED_PE
    try {
        $env:NOTEX_TEST_SIGNED_PE = $tool
        $env:NOTEX_TEST_TAMPERED_PE = $tampered
        & $nativeTests
        if ($LASTEXITCODE -ne 0) { throw 'Native trusted/tampered signature tests failed.' }
    } finally {
        $env:NOTEX_TEST_SIGNED_PE = $oldSignedFixture
        $env:NOTEX_TEST_TAMPERED_PE = $oldTamperedFixture
    }
} finally {
    $resolved = (Get-Item -LiteralPath $root).FullName
    if ($resolved -ceq $root -and [IO.Path]::GetDirectoryName($resolved) -ceq [IO.Path]::GetTempPath().TrimEnd('\') -and
        [IO.Path]::GetFileName($resolved) -cmatch '^notex-signing-test-[a-f0-9]{32}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
