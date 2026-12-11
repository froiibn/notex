[CmdletBinding()]
param([Parameter(Mandatory)][string] $ReleaseDirectory,
      [string] $PreviousReleaseDirectory)
$ErrorActionPreference = 'Stop'
$release = (Get-Item -LiteralPath $ReleaseDirectory).FullName
$setupScriptPath = Join-Path $release 'Install-NoteX.ps1'
$archivePath = (Get-ChildItem -LiteralPath $release -Filter '*-portable.zip' -File | Select-Object -First 1).FullName
if (!$archivePath) { throw 'Missing portable release.' }
. $setupScriptPath -PortableArchive $archivePath
$expected = 'AzureArtifactProfile:1.3.6.1.4.1.311.97.619307756.814986404.2070029.662170539'
if (!$notexEmbeddedSignatureRequired -or @($notexEmbeddedPublisherSha256).Count -ne 1 -or
    $notexEmbeddedPublisherSha256[0] -cne $expected) { throw 'Expected enrolled Azure profile policy.' }
$null = Assert-NotexAuthenticode $setupScript @($expected)
$setup = Get-ChildItem -LiteralPath $release -Filter '*-setup.exe' -File | Select-Object -First 1
$null = Assert-NotexAuthenticode $setup.FullName @($expected)
# Setup asks for administrator rights, which showing its usage does not need.
# Start it with the caller's rights so this check raises no consent prompt.
$helpInfo = [Diagnostics.ProcessStartInfo]::new($setup.FullName)
$helpInfo.UseShellExecute = $false
$helpInfo.CreateNoWindow = $true
$helpInfo.Environment['__COMPAT_LAYER'] = 'RunAsInvoker'
foreach ($argument in @('--silent', '--help')) { $helpInfo.ArgumentList.Add($argument) }
$help = [Diagnostics.Process]::Start($helpInfo)
try {
    $help.WaitForExit()
    if ($help.ExitCode -ne 0) { throw "Signed native setup self-verification failed ($($help.ExitCode))." }
} finally { $help.Dispose() }

$root = Join-Path ([IO.Path]::GetTempPath()) ('notex-azure-install-' + [Guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($root)
$directory = Join-Path $root '설치 A & B'
$shortcut = Join-Path $root 'Menu/NoteX.lnk'
$keyName = 'Software\notex-azure-test-' + [Guid]::NewGuid().ToString('N')
$user = [Microsoft.Win32.RegistryKey]::OpenBaseKey('CurrentUser', 'Registry64')
$volatile = [Microsoft.Win32.RegistryOptions]::Volatile
$registry = $user.CreateSubKey($keyName, [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree, $volatile)
$process = $null
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class NotexAzureWindow {
    delegate bool Callback(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    public static IntPtr Find(int process, string name) {
        IntPtr result = IntPtr.Zero;
        EnumWindows((window, data) => {
            uint owner; GetWindowThreadProcessId(window, out owner);
            if (owner == process) {
                var title = new StringBuilder(1024); GetWindowText(window, title, title.Capacity);
                if (title.ToString().Contains(name)) { result = window; return false; }
            }
            return true;
        }, IntPtr.Zero);
        return result;
    }
    public static void Close(IntPtr window) { PostMessage(window, 0x10, IntPtr.Zero, IntPtr.Zero); }
}
'@
function Assert-Rejected([scriptblock] $Action, [string] $Pattern) {
    $failure = $null
    try { $null = & $Action } catch { $failure = $_ }
    if (!$failure -or $failure.ToString() -notmatch $Pattern) { throw "Expected rejection $Pattern; observed $failure" }
}
try {
    $initialArchive = if ($PreviousReleaseDirectory) {
        (Get-ChildItem -LiteralPath $PreviousReleaseDirectory -Filter '*-portable.zip' -File | Select-Object -First 1).FullName
    } else { $archivePath }
    $initial = Install-NotexPackage $initialArchive $directory $registry $shortcut $volatile
    if (!$initial.SignatureRequired -or $initial.PublisherSha256[0] -cne $expected) { throw 'Initial trust was not persisted.' }
    $data = Join-Path $directory 'private-user-data.txt'
    [IO.File]::WriteAllText($data, 'private data must survive')
    $next = Install-NotexPackage $archivePath $directory $registry $shortcut $volatile -PublisherSha256 @('0' * 64)
    if ($next.Id -cne $initial.Id -or $next.PublisherSha256[0] -cne $expected -or
        [version]$next.Version -lt [version]$initial.Version) { throw 'Update changed ownership or weakened trust.' }
    if ($PreviousReleaseDirectory -and [version]$next.Version -le [version]$initial.Version) { throw 'Expected a real version increase.' }
    $binary = Join-Path $directory 'NoteX.exe'
    $null = Assert-NotexAuthenticode $binary @($expected)
    $shortcutShell = New-Object -ComObject WScript.Shell
    $installedLink = $null
    try {
        $installedLink = $shortcutShell.CreateShortcut($shortcut)
        # An older owned shortcut may use its executable's default icon. Keep
        # that user-visible link intact during update; new links are explicit.
        $iconMatches = $installedLink.IconLocation -ieq ($binary + ',0') -or
            ($PreviousReleaseDirectory -and [string]::IsNullOrEmpty($installedLink.IconLocation))
        if ($installedLink.TargetPath -ine $binary -or !$iconMatches) {
            throw 'Shortcut does not use the installed executable application icon.'
        }
    } finally {
        if ($installedLink) { $null = [Runtime.InteropServices.Marshal]::FinalReleaseComObject($installedLink) }
        $null = [Runtime.InteropServices.Marshal]::FinalReleaseComObject($shortcutShell)
    }
    'PASS installed shortcut targets the application and its embedded icon'
    'PASS real Azure signed install/update/reinstall, enrolled profile and caller policy isolation'
    $before = Get-NotexHash (Join-Path $directory $manifestName)
    $notexEmbeddedSignatureRequired = $false
    Assert-Rejected { Install-NotexPackage $archivePath $directory $registry $shortcut $volatile } 'production signed installer'
    $notexEmbeddedSignatureRequired = $true
    $wrong = @('AzureArtifactProfile:1.3.6.1.4.1.311.97.1.2.3.4')
    Assert-Rejected { Assert-NotexAuthenticode $binary $wrong } 'not approved'
    Assert-Rejected { Assert-NotexAuthenticode $PSHOME\pwsh.exe @($expected) } 'not approved|signature is required'
    $expanded = Join-Path $root 'tampered'
    [IO.Compression.ZipFile]::ExtractToDirectory($archivePath, $expanded)
    $modified = Join-Path $expanded 'NoteX.exe'
    $bytes = [IO.File]::ReadAllBytes($modified)
    $pe = [BitConverter]::ToInt32($bytes, 0x3c)
    $section = $pe + 24 + [BitConverter]::ToUInt16($bytes, $pe + 20)
    $raw = [BitConverter]::ToInt32($bytes, $section + 20)
    $bytes[$raw] = $bytes[$raw] -bxor 1
    [IO.File]::WriteAllBytes($modified, $bytes)
    $tampered = Join-Path $root 'tampered.zip'
    [IO.Compression.ZipFile]::CreateFromDirectory($expanded, $tampered)
    Assert-Rejected { Install-NotexPackage $tampered $directory $registry $shortcut $volatile } 'signature is required'
    if ((Get-NotexHash (Join-Path $directory $manifestName)) -cne $before) { throw 'Rejected update changed the ownership record.' }
    'PASS unsigned downgrade, foreign profile/publisher and tampered executable rejected without writes'

    $document = Join-Path $root 'open-me.txt'
    [IO.File]::WriteAllText($document, 'signed installation startup test')
    $info = [Diagnostics.ProcessStartInfo]::new($binary)
    $info.UseShellExecute = $false
    $info.WindowStyle = [Diagnostics.ProcessWindowStyle]::Hidden
    foreach ($argument in @('--multi-instance','--no-session','-noPlugin','--profile',(Join-Path $root 'profile'),'--',$document)) { $info.ArgumentList.Add($argument) }
    $process = [Diagnostics.Process]::Start($info)
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    do { Start-Sleep -Milliseconds 100; $process.Refresh(); $window = [NotexAzureWindow]::Find($process.Id, 'open-me.txt') }
    while (!$process.HasExited -and $window -eq [IntPtr]::Zero -and [DateTime]::UtcNow -lt $deadline)
    if ($process.HasExited -or $window -eq [IntPtr]::Zero) { throw 'Signed installed app failed to open a document.' }
    [NotexAzureWindow]::Close($window)
    if (!$process.WaitForExit(15000) -or $process.ExitCode -ne 0) { throw 'Installed app did not close cleanly.' }
    Remove-NotexInstall $directory $registry $shortcut $registry
    Remove-NotexInstall $directory $registry $shortcut $registry
    if ((Test-Path -LiteralPath $binary) -or (Test-Path -LiteralPath $shortcut) -or
        [IO.File]::ReadAllText($data) -cne 'private data must survive') { throw 'Uninstall did not preserve ownership boundaries.' }
    'PASS signed installed app launch and repeated removal with private data preserved'
} finally {
    if ($process) { if (!$process.HasExited) { $process.Kill(); $process.WaitForExit() }; $process.Dispose() }
    $registry.Dispose()
    try { $user.DeleteSubKeyTree($keyName, $false) } finally { $user.Dispose() }
    $resolved = (Get-Item -LiteralPath $root).FullName
    if ([IO.Path]::GetDirectoryName($resolved) -cne [IO.Path]::GetTempPath().TrimEnd('\') -or
        [IO.Path]::GetFileName($resolved) -cnotmatch '^notex-azure-install-[a-f0-9]{32}$') { throw 'Unsafe fixture cleanup.' }
    $null = Assert-NotexPlainPath $resolved $true
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
