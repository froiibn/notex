[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string] $PortableArchive,
    [string] $SetupScript
)

# Installation for all users: moving an earlier installation made for one user,
# the default folder, and the request for administrator rights. Everything happens
# in a temporary folder and a volatile registry key; nothing is elevated.
$ErrorActionPreference = 'Stop'
if (!$SetupScript) { $SetupScript = Join-Path $PSScriptRoot '../Install-NoteX.ps1' }
$PortableArchive = (Get-Item -LiteralPath $PortableArchive).FullName
$SetupScript = (Get-Item -LiteralPath $SetupScript).FullName
. $SetupScript -PortableArchive $PortableArchive
$volatile = [Microsoft.Win32.RegistryOptions]::Volatile
$registryAccess = [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree
$hive = [Microsoft.Win32.RegistryKey]::OpenBaseKey('CurrentUser', 'Registry64')

function Assert-True([bool] $Condition, [string] $Reason) {
    if (!$Condition) { throw $Reason }
}
function Get-Value([Microsoft.Win32.RegistryKey] $Root, [string] $Path, [string] $Name = '') {
    $key = $Root.OpenSubKey($Path)
    if ($null -eq $key) { return $null }
    try { $key.GetValue($Name) } finally { $key.Dispose() }
}
function Set-Value([Microsoft.Win32.RegistryKey] $Root, [string] $Path, [string] $Name, [string] $Value) {
    $key = $Root.CreateSubKey($Path, $registryAccess, $volatile)
    try { $key.SetValue($Name, $Value) } finally { $key.Dispose() }
}
function New-TextFile([string] $Path, [string] $Text) {
    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Path))
    [IO.File]::WriteAllText($Path, $Text)
}

$root = Join-Path ([IO.Path]::GetTempPath()) ('notex-migration-test-' + [Guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($root)
$registryPath = 'Software\notex-migration-test-' + [Guid]::NewGuid().ToString('N')
$fixture = $hive.CreateSubKey($registryPath, $registryAccess, $volatile)
$application = 'Software\Classes\Applications\notex.exe'
$verb = 'Software\Classes\*\shell\notex.Edit'
$document = 'Software\Classes\notex.TextDocument\shell\open\command'

try {
    foreach ($case in 'separate', 'same-folder') {
        $base = Join-Path $root $case
        $userDirectory = Join-Path $base 'AppData\Programs\notex'
        $machineDirectory = if ($case -eq 'separate') { Join-Path $base 'Program Files\NoteX' } else { $userDirectory }
        $userShortcut = Join-Path $base 'User Menu\NoteX.lnk'
        $machineShortcut = Join-Path $base 'Common Menu\NoteX.lnk'
        $pluginRoot = Join-Path $base 'Profile\plugins'
        $userRegistry = $fixture.CreateSubKey("$case\UserUninstall", $registryAccess, $volatile)
        $machineRegistry = $fixture.CreateSubKey("$case\MachineUninstall", $registryAccess, $volatile)
        $shell = $fixture.CreateSubKey("$case\User", $registryAccess, $volatile)
        try {
            $earlier = Install-NotexPackage $PortableArchive $userDirectory $userRegistry $userShortcut $volatile
            $oldExecutable = Join-Path $userDirectory 'NoteX.exe'
            $newExecutable = Join-Path $machineDirectory 'NoteX.exe'
            $oldCommand = '"' + $oldExecutable + '" -- "%1"'
            $foreign = '"C:\Other\NoteX.exe" -- "%1"'
            Set-Value $shell "$application\shell\open\command" '' $oldCommand
            Set-Value $shell $application 'FriendlyAppName' 'notex'
            Set-Value $shell "$verb\command" '' $foreign
            Set-Value $shell $verb '' 'Edit with notex'
            Set-Value $shell $verb 'Icon' ('"' + $oldExecutable + '",0')
            Set-Value $shell $document '' $oldCommand
            New-TextFile (Join-Path $userDirectory 'plugins\Sample\Sample.dll') 'plugin'
            New-TextFile (Join-Path $userDirectory 'plugins\Taken\Taken.dll') 'earlier copy'
            New-TextFile (Join-Path $userDirectory 'plugins\Config\lexer.xml') 'definition'
            New-TextFile (Join-Path $userDirectory 'plugins\Config\shared.xml') 'earlier settings'
            New-TextFile (Join-Path $pluginRoot 'Taken\Taken.dll') 'profile copy'
            New-TextFile (Join-Path $pluginRoot 'Config\shared.xml') 'profile settings'

            $previous = Get-NotexUserInstall $userRegistry
            Assert-True ($null -ne $previous -and $previous.Directory -eq $userDirectory -and
                $previous.Manifest.Id -ceq $earlier.Id) 'The earlier installation for this user was not recognised.'
            $current = Install-NotexPackage $PortableArchive $machineDirectory $machineRegistry $machineShortcut $volatile
            Move-NotexUserInstall $previous $machineDirectory $userRegistry $userShortcut $shell $pluginRoot

            Assert-True ($null -eq $userRegistry.OpenSubKey('notex') -and !(Test-Path -LiteralPath $userShortcut) -and
                $null -eq (Get-NotexUserInstall $userRegistry)) "[$case] The registration or shortcut for one user remains."
            Assert-True ((Get-Value $machineRegistry 'notex' 'NotexInstallId') -ceq $current.Id -and
                (Get-Value $machineRegistry 'notex' 'InstallLocation') -eq $machineDirectory -and
                (Test-Path -LiteralPath $machineShortcut) -and
                (Get-NotexHash $newExecutable) -ceq $current.Files.'NoteX.exe' -and
                (Test-Path -LiteralPath (Join-Path $machineDirectory $manifestName))) "[$case] The installation for all users was changed."
            if ($case -eq 'separate') {
                Assert-True (!(Test-Path -LiteralPath $oldExecutable) -and
                    !(Test-Path -LiteralPath (Join-Path $userDirectory $manifestName)) -and
                    !(Test-Path -LiteralPath (Join-Path $userDirectory $uninstallerName))) 'Files owned by the earlier installation remain.'
                $newCommand = '"' + $newExecutable + '" -- "%1"'
                Assert-True ((Get-Value $shell "$application\shell\open\command") -ceq $newCommand -and
                    (Get-Value $shell $document) -ceq $newCommand -and
                    (Get-Value $shell $verb 'Icon') -ceq ('"' + $newExecutable + '",0')) 'Registrations of the earlier executable were not moved.'
            } else {
                Assert-True ($current.Id -ceq $earlier.Id -and
                    (Get-Value $shell "$application\shell\open\command") -ceq $oldCommand) 'Updating the same folder changed its identity or registrations.'
            }
            Assert-True ((Get-Value $shell "$verb\command") -ceq $foreign -and
                (Get-Value $shell $application 'FriendlyAppName') -ceq $(if ($case -eq 'separate') { 'NoteX' } else { 'notex' }) -and
                (Get-Value $shell $verb) -ceq $(if ($case -eq 'separate') { 'Edit with NoteX' } else { 'Edit with notex' })) "[$case] A registration of another executable changed, or a label was handled incorrectly."
            Assert-True ([IO.File]::ReadAllText((Join-Path $pluginRoot 'Sample\Sample.dll')) -ceq 'plugin' -and
                [IO.File]::ReadAllText((Join-Path $pluginRoot 'Config\lexer.xml')) -ceq 'definition' -and
                !(Test-Path -LiteralPath (Join-Path $userDirectory 'plugins\Sample'))) "[$case] Plugins were not moved to the profile."
            Assert-True ([IO.File]::ReadAllText((Join-Path $pluginRoot 'Taken\Taken.dll')) -ceq 'profile copy' -and
                [IO.File]::ReadAllText((Join-Path $pluginRoot 'Config\shared.xml')) -ceq 'profile settings' -and
                [IO.File]::ReadAllText((Join-Path $userDirectory 'plugins\Taken\Taken.dll')) -ceq 'earlier copy' -and
                [IO.File]::ReadAllText((Join-Path $userDirectory 'plugins\Config\shared.xml')) -ceq 'earlier settings') "[$case] A file already in the profile was replaced, or the earlier copy was lost."
            "PASS [$case] earlier installation for one user moved: files, registration, shortcut, shell entries and plugins"

            Remove-NotexInstall $machineDirectory $machineRegistry $machineShortcut $shell
            Assert-True (!(Test-Path -LiteralPath $newExecutable) -and $null -eq $machineRegistry.OpenSubKey('notex') -and
                !(Test-Path -LiteralPath $machineShortcut) -and
                [IO.File]::ReadAllText((Join-Path $pluginRoot 'Sample\Sample.dll')) -ceq 'plugin') "[$case] Removal left owned files or removed the user's plugins."
            "PASS [$case] removal of the installation for all users keeps the user's plugins"
        } finally { $userRegistry.Dispose(); $machineRegistry.Dispose(); $shell.Dispose() }
    }

    $other = $fixture.CreateSubKey('unowned', $registryAccess, $volatile)
    try {
        $directory = Join-Path $root 'unowned\notex'
        $installed = Install-NotexPackage $PortableArchive $directory $other (Join-Path $root 'unowned\NoteX.lnk') $volatile
        Set-Value $other 'notex' 'NotexInstallId' ('0' * 32)
        Assert-True ($null -eq (Get-NotexUserInstall $other)) 'A registration with another identity was treated as owned.'
        Set-Value $other 'notex' 'NotexInstallId' $installed.Id
        [IO.File]::Delete((Join-Path $directory $manifestName))
        Assert-True ($null -eq (Get-NotexUserInstall $other)) 'A registration without its ownership record was treated as owned.'
        'PASS registrations that do not match an ownership record are left alone'
    } finally { $other.Dispose() }

    $shellPath = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $programFiles = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
    $preview = & $shellPath -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $SetupScript -PortableArchive $PortableArchive -WhatIf 2>&1
    Assert-True ($LASTEXITCODE -eq 0 -and ($preview -join ' ').Contains('"' + (Join-Path $programFiles 'NoteX') + '"')) 'The default folder is not NoteX under Program Files.'
    'PASS the default installation folder is NoteX under Program Files'

    # The elevated copy must receive the same request whatever the paths contain.
    # Start-Process is replaced, so no elevation is requested here.
    $InstallDirectory = Join-Path $root "It's all users\NoteX"
    $RequireSignature = $true
    $DesktopShortcut = $true
    $ShellIntegration = $true
    $TrustedPublisherSha256 = @(('A' * 64), ('B' * 64))
    $script:request = $null
    function Start-Process {
        param($FilePath, $ArgumentList, $Verb, $WindowStyle, [switch] $PassThru, [switch] $Wait)
        $script:request = @{ File = $FilePath; Arguments = @($ArgumentList); Verb = $Verb }
        [PSCustomObject]@{ ExitCode = 7 } | Add-Member -PassThru -MemberType ScriptMethod -Name Dispose -Value { }
    }
    $exitCode = Start-NotexElevated
    Remove-Item Function:Start-Process
    $command = [Text.Encoding]::Unicode.GetString([Convert]::FromBase64String($script:request.Arguments[-1]))
    Assert-True ($exitCode -eq 7 -and $script:request.Verb -eq 'RunAs' -and $script:request.File -eq $shellPath -and
        $script:request.Arguments[-2] -ceq '-EncodedCommand') 'Administrator rights were not requested through Windows PowerShell.'
    $probe = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command + ' -WhatIf'))
    $preview = & $shellPath -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand $probe 2>&1
    Assert-True ($LASTEXITCODE -eq 0 -and ($preview -join ' ').Contains('"' + $InstallDirectory + '"') -and
        $command.Contains("-TrustedPublisherSha256 '" + ('A' * 64) + "','" + ('B' * 64) + "'") -and
        $command.Contains(' -RequireSignature') -and $command.Contains(' -DesktopShortcut') -and
        $command.Contains(' -ShellIntegration')) 'The elevated request does not carry the same folder and options.'
    'PASS the request for administrator rights carries the same archive, folder, task and signature options'
} finally {
    $fixture.Dispose()
    try { $hive.DeleteSubKeyTree($registryPath, $false) } finally { $hive.Dispose() }
    $verified = (Get-Item -LiteralPath $root).FullName
    if ($verified -ceq $root -and [IO.Path]::GetFileName($root) -cmatch '^notex-migration-test-[a-f0-9]{32}$' -and
        [IO.Path]::GetDirectoryName($root) -eq [IO.Path]::GetTempPath().TrimEnd('\')) {
        Remove-Item -LiteralPath $verified -Recurse -Force
    }
}
