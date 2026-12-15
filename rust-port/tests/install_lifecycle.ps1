[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string] $PortableArchive,
    [string] $SetupScript,
    [string] $PreviousArchive,
    [switch] $SkipLaunch,
    [string] $InterruptedInstall
)

$ErrorActionPreference = 'Stop'
if (!$SetupScript) { $SetupScript = Join-Path $PSScriptRoot '../Install-NoteX.ps1' }
$PortableArchive = (Get-Item -LiteralPath $PortableArchive).FullName
$SetupScript = (Get-Item -LiteralPath $SetupScript).FullName
. $SetupScript -PortableArchive $PortableArchive
$volatile = [Microsoft.Win32.RegistryOptions]::Volatile
$registryAccess = [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree
$user = [Microsoft.Win32.RegistryKey]::OpenBaseKey('CurrentUser', 'Registry64')

if ($InterruptedInstall) {
    # Stop this dedicated child after the executable is replaced and while
    # the old manifest still identifies the rollback generation.
    $test = [IO.File]::ReadAllText($InterruptedInstall) | ConvertFrom-Json
    $registry = $user.OpenSubKey($test.Registry, $true)
    if ($null -eq $registry) { throw 'Interrupted-install registry fixture is missing.' }
    $copy = (Get-Command Copy-NotexAtomic -CommandType Function).ScriptBlock
    function Copy-NotexAtomic([string] $Source, [string] $Destination, [bool] $Replace) {
        & $copy $Source $Destination $Replace
        if ($Destination -eq (Join-Path $test.Directory 'NoteX.exe')) {
            Stop-Process -Id $PID -Force
        }
    }
    Install-NotexPackage $PortableArchive $test.Directory $registry $test.Shortcut $volatile
    throw 'The test process did not stop after executable replacement.'
}

function Assert-True([bool] $Condition, [string] $Reason) {
    if (!$Condition) { throw $Reason }
}

function Assert-Rejected([scriptblock] $Action, [string] $Reason) {
    $failure = $null
    try { $null = & $Action } catch { $failure = $_ }
    if ($null -eq $failure) { throw "Expected rejection matching $Reason." }
    if ($failure.ToString() -notmatch $Reason) { throw $failure }
}

function Get-RegisteredValue([string] $Value, [string] $Subkey = 'notex') {
    $key = $registry.OpenSubKey($Subkey)
    if ($null -eq $key) { return $null }
    try { $key.GetValue($Value) } finally { $key.Dispose() }
}

function Set-RegisteredValue([string] $Subkey, [string] $Name, [string] $Value) {
    $key = $registry.CreateSubKey($Subkey, $registryAccess, $volatile)
    try { $key.SetValue($Name, $Value) } finally { $key.Dispose() }
}

function Start-InstalledNotex([string] $Binary) {
    $arguments = @(
        '--multi-instance', '--no-session', '--profile', ('"' + $profile + '"'),
        '--', ('"' + $document + '"')
    )
    $start = @{ FilePath = $Binary; ArgumentList = $arguments; WorkingDirectory = $root }
    $p = Start-Process @start -WindowStyle Minimized -PassThru
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    do {
        Start-Sleep -Milliseconds 100
        $p.Refresh()
    } while (!$p.HasExited -and $p.MainWindowTitle -notlike '*install-test-document.txt*' -and
        [DateTime]::UtcNow -lt $deadline)
    if ($p.HasExited -or $p.MainWindowTitle -notlike '*install-test-document.txt*') {
        if (!$p.HasExited) { $p.Kill(); $p.WaitForExit() }
        $p.Dispose()
        throw 'The installed executable did not open the test document.'
    }
    $p
}

function Stop-InstalledNotex($Process) {
    try {
        Assert-True ($Process.CloseMainWindow() -and $Process.WaitForExit(15000) -and
            $Process.ExitCode -eq 0) 'Installed NoteX did not exit normally.'
    } finally {
        if (!$Process.HasExited) { $Process.Kill(); $Process.WaitForExit() }
        $Process.Dispose()
    }
}

function New-UpgradeFixture([string] $Original, [string] $Destination) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    Add-Type -TypeDefinition @'
using System;
using System.IO;

public static class NotexTestPeVersion
{
    public static void Advance(string path)
    {
        byte[] bytes = File.ReadAllBytes(path);
        int resource = -1;
        for (int i = 0; i <= bytes.Length - 52; i++)
        {
            if (bytes[i] != 0xbd || bytes[i + 1] != 0x04 ||
                bytes[i + 2] != 0xef || bytes[i + 3] != 0xfe ||
                BitConverter.ToUInt32(bytes, i + 4) != 0x00010000 ||
                BitConverter.ToUInt32(bytes, i + 32) != 0x00040004 ||
                BitConverter.ToUInt32(bytes, i + 36) != 1)
                continue;
            if (resource != -1)
                throw new InvalidDataException("Multiple matching fixed version resources.");
            resource = i;
        }
        if (resource == -1)
            throw new InvalidDataException("No NoteX fixed version resource.");
        foreach (int offset in new[] { 12, 20 })
        {
            uint version = BitConverter.ToUInt32(bytes, resource + offset);
            if ((version >> 16) == UInt16.MaxValue)
                throw new InvalidDataException("Build number cannot be increased.");
            Buffer.BlockCopy(BitConverter.GetBytes(version + 0x10000), 0, bytes, resource + offset, 4);
        }
        File.WriteAllBytes(path, bytes);
    }
}
'@
    $stage = Join-Path $root 'retagged'
    $null = [IO.Directory]::CreateDirectory($stage)
    Expand-NotexPackage $Original $stage
    $binary = Join-Path $stage 'NoteX.exe'
    $prior = Get-NotexExecutable $binary
    [NotexTestPeVersion]::Advance($binary)
    $new = Get-NotexExecutable $binary
    Assert-True ([version]$new.Version -gt [version]$prior.Version) 'Retagged PE version did not increase.'
    $newZip = [IO.Compression.ZipFile]::Open($Destination, [IO.Compression.ZipArchiveMode]::Create)
    try {
        $null = $newZip.CreateEntry('notex.portable')
        foreach ($name in $packageFiles.Keys) {
            $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($newZip, (Join-Path $stage $name), $name)
        }
    } finally { $newZip.Dispose() }
    $new
}

$root = Join-Path ([IO.Path]::GetTempPath()) ('notex-install-test-' + [Guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($root)
$directory = Join-Path $root ('NoteX install ' + [char]0xd55c)
$shortcut = Join-Path $root 'Start Menu/NoteX.lnk'
$profile = Join-Path $root 'separate profile'
$document = Join-Path $root 'install-test-document.txt'
$binary = Join-Path $directory 'NoteX.exe'
$manifestPath = Join-Path $directory $manifestName
$pendingPath = Join-Path $directory $pendingName
$registryPath = 'Software\notex-install-test-' + [Guid]::NewGuid().ToString('N')
$registry = $user.CreateSubKey($registryPath, $registryAccess, $volatile)
$process = $null

try {
    $null = [IO.Directory]::CreateDirectory($profile)
    [IO.File]::WriteAllText((Join-Path $profile 'settings.json'), 'private settings')
    [IO.File]::WriteAllText($document, 'the original document must survive')
    $initialArchive = if ($PreviousArchive) { $PreviousArchive } else { $PortableArchive }
    $initial = Install-NotexPackage $initialArchive $directory $registry $shortcut $volatile
    Assert-True ($initial.Architecture -ceq 'x64' -and $initial.Product -ceq 'NoteX') 'Expected the x64 NoteX package.'
    Assert-True ((Get-NotexHash $binary) -ceq $initial.Files.'NoteX.exe') 'Fresh install executable hash differs.'
    Assert-True ((Get-RegisteredValue 'NotexInstallId') -ceq $initial.Id) 'Uninstall registration identity differs.'
    Assert-True ((Get-RegisteredValue 'DisplayVersion') -ceq $initial.Version) 'Uninstall registration version differs.'
    Assert-True ((Get-RegisteredValue 'Publisher') -ceq 'SEIZIA') 'Uninstall registration has no publisher.'
    Assert-True ((Get-RegisteredValue 'UninstallString').Contains($directory)) 'Uninstall command points to a different directory.'
    # WScript.Shell cannot read this folder name back on every system code page.
    $shortcutFolder = (New-Object -ComObject Shell.Application).NameSpace([IO.Path]::GetDirectoryName($shortcut))
    $link = $shortcutFolder.ParseName([IO.Path]::GetFileName($shortcut)).GetLink
    Assert-True ($link.Path -eq $binary -and $link.WorkingDirectory -eq $directory) 'Shortcut does not target NoteX.'
    $shortcutHash = Get-NotexHash $shortcut
    $pluginFolder = Join-Path $directory 'plugins/Config'
    $null = [IO.Directory]::CreateDirectory($pluginFolder)
    $pluginData = Join-Path $pluginFolder 'private.xml'
    [IO.File]::WriteAllText($pluginData, 'private plugin configuration')

    if (!$SkipLaunch) {
        $process = Start-InstalledNotex $binary
        Assert-Rejected { Install-NotexPackage $PortableArchive $directory $registry $shortcut $volatile } 'release any file locks'
        Assert-Rejected { Remove-NotexInstall $directory $registry $shortcut $registry } 'release any file locks'
        Assert-True ((Get-NotexHash $binary) -ceq $initial.Files.'NoteX.exe') 'Running executable changed.'
        $closing = $process
        $process = $null
        Stop-InstalledNotex $closing
        'PASS real x64 launch, update and uninstall refused while running, clean shutdown'
    }

    $current = Install-NotexPackage $PortableArchive $directory $registry $shortcut $volatile
    Assert-True ($current.Id -ceq $initial.Id -and (Get-NotexHash $binary) -ceq $current.Files.'NoteX.exe') 'Update changed install ID or wrote incorrect bytes.'
    if ($PreviousArchive) {
        Assert-True ($current.Files.'NoteX.exe' -cne $initial.Files.'NoteX.exe') 'Previous release has the same executable bytes as the current archive.'
    }
    Assert-True ((Get-NotexHash $shortcut) -ceq $shortcutHash) 'Update unexpectedly replaced the existing shortcut.'
    $reinstalled = Install-NotexPackage $PortableArchive $directory $registry $shortcut $volatile
    Assert-True ($reinstalled.Id -ceq $current.Id -and $reinstalled.Files.'NoteX.exe' -ceq $current.Files.'NoteX.exe') 'Reinstall changed the installed generation.'
    'PASS fresh install, in-place update, same package reinstall, shortcut and manifest'

    Assert-True ((Get-RegisteredValue 'UninstallString') -ceq ('"' + $binary + '" --uninstall')) 'Installed apps does not start the interactive uninstall.'
    Assert-True ((Get-RegisteredValue 'QuietUninstallString') -clike '*powershell.exe" * -Uninstall -InstallDirectory "*') 'The quiet uninstall command is not the script.'
    $desktopShortcutPath = Join-Path $root 'Desktop/NoteX.lnk'
    Set-NotexDesktopShortcut $registry $reinstalled $true
    $desktopFolder = (New-Object -ComObject Shell.Application).NameSpace([IO.Path]::GetDirectoryName($desktopShortcutPath))
    $desktopLink = $desktopFolder.ParseName('NoteX.lnk').GetLink
    Assert-True ($desktopLink.Path -eq $binary) 'The desktop shortcut does not target NoteX.'
    Assert-True ((Get-RegisteredValue 'NotexDesktopShortcutHash') -ceq (Get-NotexHash $desktopShortcutPath)) 'The desktop shortcut is not recorded.'
    Set-NotexDesktopShortcut $registry $reinstalled $false
    Assert-True (!(Test-Path -LiteralPath $desktopShortcutPath) -and $null -eq (Get-RegisteredValue 'NotexDesktopShortcutHash')) 'Turning the desktop shortcut off left it behind.'
    [IO.File]::WriteAllText($desktopShortcutPath, 'a shortcut the user made')
    Set-NotexDesktopShortcut $registry $reinstalled $true
    Assert-True ([IO.File]::ReadAllText($desktopShortcutPath) -ceq 'a shortcut the user made' -and
        $null -eq (Get-RegisteredValue 'NotexDesktopShortcutHash')) 'Setup replaced or claimed a shortcut the user made.'
    [IO.File]::Delete($desktopShortcutPath)
    Set-NotexDesktopShortcut $registry $reinstalled $true

    $shellPath = 'Software\notex-shell-test-' + [Guid]::NewGuid().ToString('N')
    $shellRoot = $user.CreateSubKey($shellPath, $registryAccess, $volatile)
    try {
        Set-NotexShellIntegration $shellRoot $binary $true $volatile
        $verb = $shellRoot.OpenSubKey('Software\Classes\*\shell\notex.Edit\command')
        $open = $shellRoot.OpenSubKey('Software\Classes\Applications\notex.exe\shell\open\command')
        $types = $shellRoot.OpenSubKey('Software\Classes\Applications\notex.exe\SupportedTypes')
        try {
            $command = '"' + $binary + '" -- "%1"'
            Assert-True ($verb.GetValue('') -ceq $command -and $open.GetValue('') -ceq $command) 'Explorer commands do not start NoteX.'
            Assert-True ($types.ValueCount -eq $shellTextTypes.Count) 'Open with does not list the text file types.'
        } finally { $verb.Dispose(); $open.Dispose(); $types.Dispose() }
        Set-NotexShellIntegration $shellRoot $binary $false
        Assert-True ($shellRoot.SubKeyCount -eq 0 -or $null -eq $shellRoot.OpenSubKey('Software\Classes\Applications\notex.exe')) 'Turning Explorer commands off left them registered.'
        Assert-True ($null -eq $shellRoot.OpenSubKey('Software\Classes\*\shell\notex.Edit')) 'Turning Explorer commands off left Edit with NoteX.'
    } finally {
        $shellRoot.Dispose()
        $user.DeleteSubKeyTree($shellPath, $false)
    }
    'PASS interactive uninstall entry, optional desktop shortcut and Explorer commands'

    # Releases before the NoteX spelling wrote lowercase names. Put this
    # installation in that state, then update it with the current package.
    $legacyNames = @{ 'NoteX.exe' = 'notex.exe'; $uninstallerName = 'install-notex.ps1' }
    $legacyFiles = [ordered]@{}
    foreach ($property in $reinstalled.Files.PSObject.Properties) {
        $name = if ($legacyNames.ContainsKey($property.Name)) { $legacyNames[$property.Name] } else { $property.Name }
        $legacyFiles[$name] = $property.Value
    }
    foreach ($name in $legacyNames.Keys) {
        [IO.File]::Move((Join-Path $directory $name), (Join-Path $directory $legacyNames[$name]))
    }
    [IO.File]::Move($shortcut, (Join-Path ([IO.Path]::GetDirectoryName($shortcut)) 'notex.lnk'))
    $legacyRecord = [PSCustomObject]@{
        Schema = 1; Product = 'notex'; Directory = $directory; Id = $reinstalled.Id
        Architecture = $reinstalled.Architecture; Version = $reinstalled.Version; Files = [PSCustomObject]$legacyFiles
    }
    [IO.File]::WriteAllText($manifestPath, ($legacyRecord | ConvertTo-Json -Depth 5), $utf8)
    Set-RegisteredValue 'notex' 'DisplayName' 'notex'
    Assert-True ((Get-NotexDiskName $binary) -ceq 'notex.exe') 'The legacy spelling fixture was not created.'
    $renamed = Install-NotexPackage $PortableArchive $directory $registry $shortcut $volatile
    $recorded = @((Read-NotexJson $manifestPath).Files.PSObject.Properties.Name)
    Assert-True ($renamed.Id -ceq $reinstalled.Id -and $renamed.Product -ceq 'NoteX' -and
        $recorded -ccontains 'NoteX.exe' -and $recorded -ccontains $uninstallerName) 'Legacy spelling update lost identity or kept the old record names.'
    Assert-True ((Get-NotexDiskName $binary) -ceq 'NoteX.exe' -and
        (Get-NotexDiskName (Join-Path $directory $uninstallerName)) -ceq $uninstallerName -and
        (Get-NotexDiskName $shortcut) -ceq 'NoteX.lnk' -and
        (Get-RegisteredValue 'DisplayName') -ceq 'NoteX') 'Legacy spelling update kept a lowercase name.'
    Assert-True ((Get-NotexHash $binary) -ceq $renamed.Files.'NoteX.exe' -and
        (Get-NotexHash $shortcut) -ceq (Get-RegisteredValue 'NotexShortcutHash')) 'Legacy spelling update wrote incorrect bytes.'
    'PASS installation with the earlier lowercase names updated to the NoteX names'

    $upgrade = Join-Path $root 'next version.zip'
    $version = New-UpgradeFixture $PortableArchive $upgrade
    $fixture = Join-Path $root 'interrupted.json'
    [IO.File]::WriteAllText($fixture, (@{ Directory = $directory; Registry = $registryPath; Shortcut = $shortcut } | ConvertTo-Json))
    $before = Get-NotexHash $manifestPath
    $shell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $child = @('-File', $PSCommandPath, '-PortableArchive', $upgrade, '-SetupScript', $SetupScript,
        '-InterruptedInstall', $fixture)
    & $shell -NoProfile -NonInteractive -ExecutionPolicy Bypass @child
    Assert-True ($LASTEXITCODE -ne 0 -and (Test-Path -LiteralPath $pendingPath)) 'Upgrade was not interrupted during its transaction.'
    Assert-True ((Get-NotexHash $manifestPath) -ceq $before -and
        (Get-NotexHash $binary) -cne $current.Files.'NoteX.exe') 'Interrupted update did not leave the expected partial state.'
    Repair-NotexPending $directory
    Assert-True ((Get-NotexHash $binary) -ceq $current.Files.'NoteX.exe' -and
        (Get-NotexHash $manifestPath) -ceq $before -and !(Test-Path -LiteralPath $pendingPath)) 'Interrupted update rollback did not restore the last valid generation.'
    'PASS abrupt process stop, previous executable and manifest recovered on restart'

    $new = Install-NotexPackage $upgrade $directory $registry $shortcut $volatile
    Assert-True ($new.Version -ceq $version.Version -and $new.Id -ceq $current.Id -and
        (Get-RegisteredValue 'DisplayVersion') -ceq $new.Version) 'Newer package did not update the executable and registration version.'
    Assert-Rejected { Install-NotexPackage $PortableArchive $directory $registry $shortcut $volatile } 'same or a newer version'
    Assert-True ((Get-NotexHash $binary) -ceq $new.Files.'NoteX.exe') 'Downgrade changed the executable.'
    'PASS higher-version upgrade and downgrade refusal'

    if (!$SkipLaunch) {
        $updated = Start-InstalledNotex $binary
        Stop-InstalledNotex $updated
    }
    $appKey = 'Software\Classes\Applications\notex.exe'
    $appCommand = "$appKey\shell\open\command"
    $verbCommand = 'Software\Classes\*\shell\notex.Edit\command'
    $owner = '"' + $binary + '" -- "%1"'
    $foreign = '"C:\Other NoteX\NoteX.exe" -- "%1"'
    Set-RegisteredValue $appKey 'FriendlyAppName' 'NoteX'
    Set-RegisteredValue "$appKey\SupportedTypes" '.txt' ''
    Set-RegisteredValue "$appKey\SupportedTypes" '.own' 'keep'
    Set-RegisteredValue $appCommand '' $owner
    Set-RegisteredValue $verbCommand '' $foreign
    [IO.File]::AppendAllText((Join-Path $directory 'README.md'), 'private user changes')
    $heldShortcut = [IO.File]::Open($shortcut, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        $failed = $false
        try { Remove-NotexInstall $directory $registry $shortcut $registry }
        catch [IO.IOException] { $failed = $true }
        Assert-True ($failed -and (Test-Path -LiteralPath $manifestPath) -and
            $new.Id -ceq (Get-RegisteredValue 'NotexInstallId')) 'Partially interrupted removal lost ownership state.'
    } finally { $heldShortcut.Dispose() }
    Remove-NotexInstall $directory $registry $shortcut $registry
    Remove-NotexInstall $directory $registry $shortcut $registry
    Assert-True (!(Test-Path -LiteralPath $binary) -and !(Test-Path -LiteralPath $manifestPath) -and
        !(Test-Path -LiteralPath $shortcut) -and !(Test-Path -LiteralPath $desktopShortcutPath) -and
        $null -eq (Get-RegisteredValue 'DisplayName')) 'Owned NoteX executable, manifest, shortcuts or registry entry remains.'
    Assert-True ($null -eq (Get-RegisteredValue '' $appCommand) -and $foreign -ceq (Get-RegisteredValue '' $verbCommand) -and
        'keep' -ceq (Get-RegisteredValue '.own' "$appKey\SupportedTypes")) 'Owned shell registration was retained or foreign registration changed.'
    Assert-True ([IO.File]::ReadAllText($document) -ceq 'the original document must survive' -and
        [IO.File]::ReadAllText($pluginData) -ceq 'private plugin configuration' -and
        [IO.File]::ReadAllText((Join-Path $profile 'settings.json')) -ceq 'private settings' -and
        [IO.File]::ReadAllText((Join-Path $directory 'README.md')).EndsWith('private user changes')) 'Uninstall removed user-owned data.'
    'PASS removal retry after lock release, repeat removal, shell ownership, documents, profile and plugins preserved'
} finally {
    if ($null -ne $process) {
        if (!$process.HasExited) { $process.Kill(); $process.WaitForExit() }
        $process.Dispose()
    }
    $registry.Dispose()
    try { $user.DeleteSubKeyTree($registryPath, $false) } finally { $user.Dispose() }
    $verified = (Get-Item -LiteralPath $root).FullName
    if ($verified -ceq $root -and [IO.Path]::GetFileName($root) -cmatch '^notex-install-test-[a-f0-9]{32}$' -and
        [IO.Path]::GetDirectoryName($root) -eq [IO.Path]::GetTempPath().TrimEnd('\')) {
        Remove-Item -LiteralPath $verified -Recurse -Force
    }
}
