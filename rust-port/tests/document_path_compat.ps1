[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$port=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$out=Join-Path $port 'target/verification/document-file-session-x64'
$root=Join-Path $out ('paths-'+[Guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path (Join-Path $root 'target') -Force
$null=New-Item -ItemType Junction -Path (Join-Path $root 'junction') -Target (Join-Path $root 'target')
$denied=Join-Path $root 'denied'
$null=New-Item -ItemType Directory -Path $denied
[IO.File]::WriteAllText((Join-Path $denied 'existing.txt'),'protected bytes')
$previous=[Environment]::GetEnvironmentVariable('NOTEX_COMPAT_ROOT','Process')
$acl=Get-Acl -LiteralPath $denied
$restricted=Get-Acl -LiteralPath $denied
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User
$restricted.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid,[Security.AccessControl.FileSystemRights]::Write,[Security.AccessControl.AccessControlType]::Deny))
try {
    Set-Acl -LiteralPath $denied -AclObject $restricted
    $env:NOTEX_COMPAT_ROOT=$root
    & cargo test --locked --release --manifest-path (Join-Path $port 'Cargo.toml') --features filesystem-acceptance-tests --test document_path_compat -- --skip over_one_gibibyte --test-threads=1
    if($LASTEXITCODE -ne 0){throw 'Document path compatibility failed'}
} finally {
    Set-Acl -LiteralPath $denied -AclObject $acl
    [Environment]::SetEnvironmentVariable('NOTEX_COMPAT_ROOT',$previous,'Process')
}
# Fixtures remain under target/verification for review; no user data or ACLs
# outside this fresh directory are changed and no external share is contacted.
