[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string] $Setup,
    [switch] $SkipLaunch
)

$ErrorActionPreference = 'Stop'
$setupExe = (Get-Item -LiteralPath $Setup).FullName
# Setup installs for all users, so this test changes the machine registration and
# the common Start Menu. It needs an elevated session and a PC without NoteX.
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
try {
    if (!([Security.Principal.WindowsPrincipal]$identity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw 'The native setup smoke requires an elevated PowerShell session.'
    }
} finally { $identity.Dispose() }
$registration = 'HKLM:/Software/Microsoft/Windows/CurrentVersion/Uninstall/notex'
$shortcut = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'NoteX.lnk'
if ((Test-Path -LiteralPath $registration) -or (Test-Path -LiteralPath $shortcut)) {
    throw 'The native setup smoke requires an unused NoteX registration and shortcut.'
}
# Setup would move an earlier installation made for this user.
if (Test-Path -LiteralPath 'HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall/notex') {
    throw 'The native setup smoke requires a user without an earlier NoteX installation.'
}

function Invoke-NotexProgram([string] $FilePath, [string[]] $Arguments, [string] $RawArguments) {
    $info = [Diagnostics.ProcessStartInfo]::new($FilePath)
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    if ($RawArguments) {
        $info.Arguments = $RawArguments
    } else {
        foreach ($argument in $Arguments) { $info.ArgumentList.Add($argument) }
    }
    $process = [Diagnostics.Process]::Start($info)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(45000)) {
            $process.Kill()
            $process.WaitForExit()
            throw "Program did not exit in time at $FilePath"
        }
        [pscustomobject]@{
            Code = $process.ExitCode
            Text = $stdout.Result + $stderr.Result
        }
    } finally { $process.Dispose() }
}

function Assert-NotexSuccess($Result, [string] $Phase) {
    if ($Result.Code -ne 0) { throw "$Phase exited with code $($Result.Code). $($Result.Text)" }
}

$root = Join-Path ([IO.Path]::GetTempPath()) ('notex-setup-smoke-' + [Guid]::NewGuid().ToString('N'))
$target = Join-Path $root ('설치 A & B')
$profile = Join-Path $root 'profile'
$document = Join-Path $root 'sample.txt'
$binary = Join-Path $target 'NoteX.exe'
$app = $null
$startedInstall = $false
$null = New-Item -ItemType Directory -Path $root
try {
    $help = Invoke-NotexProgram $setupExe @('--silent', '--help')
    Assert-NotexSuccess $help 'Help'
    if ($help.Text -notmatch '--install-dir') { throw 'The setup help was not emitted.' }
    $invalid = Invoke-NotexProgram $setupExe @('--silent', '--install-dir', '--uninstall')
    if ($invalid.Code -eq 0 -or $invalid.Text -notmatch 'requires a path') {
        throw 'Setup accepted an option in place of the destination path.'
    }
    if ((Test-Path -LiteralPath $registration) -or (Test-Path -LiteralPath $shortcut)) {
        throw 'A help or invalid option created an installation.'
    }

    $startedInstall = $true
    Assert-NotexSuccess (Invoke-NotexProgram $setupExe @('--silent', '--install-dir', $target)) 'Initial install'
    $record = Get-ItemProperty -LiteralPath $registration
    $version = (Get-Item -LiteralPath $setupExe).VersionInfo
    $expectedVersion = "$($version.ProductMajorPart).$($version.ProductMinorPart).$($version.ProductBuildPart).$($version.ProductPrivatePart)"
    if ($record.InstallLocation -cne $target -or $record.DisplayName -cne 'NoteX' -or
        $record.DisplayVersion -cne $expectedVersion -or $record.Publisher -cne 'SEIZIA' -or
        !(Test-Path -LiteralPath $shortcut -PathType Leaf) -or
        !(Test-Path -LiteralPath $binary -PathType Leaf)) {
        throw "The install registration is incomplete. Expected path $target and version $expectedVersion, registered $($record.InstallLocation) and $($record.DisplayVersion)."
    }

    # WScript.Shell cannot read this folder name back on every system code page.
    $shell = New-Object -ComObject Shell.Application
    $link = $shell.NameSpace([IO.Path]::GetDirectoryName($shortcut)).ParseName([IO.Path]::GetFileName($shortcut)).GetLink
    try {
        if ($link.Path -cne $binary) { throw 'The Start Menu shortcut targets another executable.' }
    } finally {
        $null = [Runtime.InteropServices.Marshal]::ReleaseComObject($link)
        $null = [Runtime.InteropServices.Marshal]::ReleaseComObject($shell)
    }

    $before = (Get-FileHash -LiteralPath $binary).Hash
    $userFile = Join-Path $target 'private-user-data.txt'
    [IO.File]::WriteAllText($userFile, 'keep this private file')
    Assert-NotexSuccess (Invoke-NotexProgram $setupExe @('--silent', '--install-dir', $target)) 'Reinstall'
    if ((Get-ItemProperty -LiteralPath $registration).NotexInstallId -cne $record.NotexInstallId -or
        (Get-FileHash -LiteralPath $binary).Hash -cne $before -or
        [IO.File]::ReadAllText($userFile) -cne 'keep this private file') {
        throw 'Setup reinstall did not preserve its ownership or user data.'
    }

    if (!$SkipLaunch) {
        [IO.File]::WriteAllText($document, 'NoteX setup smoke test')
        $info = [Diagnostics.ProcessStartInfo]::new($binary)
        $info.UseShellExecute = $false
        foreach ($argument in @('--multi-instance', '--no-session', '--profile', $profile, '--', $document)) {
            $info.ArgumentList.Add($argument)
        }
        $app = [Diagnostics.Process]::Start($info)
        $deadline = [DateTime]::UtcNow.AddSeconds(20)
        do {
            Start-Sleep -Milliseconds 100
            $app.Refresh()
        } while (!$app.HasExited -and $app.MainWindowTitle -notlike '*sample.txt*' -and [DateTime]::UtcNow -lt $deadline)
        if ($app.HasExited -or $app.MainWindowTitle -notlike '*sample.txt*') {
            throw 'The installed editor did not open the test document.'
        }
        if (!$app.CloseMainWindow() -or !$app.WaitForExit(15000) -or $app.ExitCode -ne 0) {
            throw 'The installed editor did not close cleanly.'
        }
        'PASS installed editor opens a private document and closes cleanly.'
    }

    if ($record.UninstallString -cne ('"' + $binary + '" --uninstall')) {
        throw 'Windows Installed apps does not start the interactive uninstall.'
    }
    $registeredCommand = [regex]::Match($record.QuietUninstallString, '^"([^"]+)" (.+)$')
    $powerShell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $installedScript = Join-Path $target 'Install-NoteX.ps1'
    $expected = '-NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File "' + $installedScript +
        '" -Uninstall -InstallDirectory "' + $target + '"'
    if (!$registeredCommand.Success -or $registeredCommand.Groups[1].Value -cne $powerShell -or
        $registeredCommand.Groups[2].Value -cne $expected) {
        throw 'Windows Installed apps does not register the expected quiet uninstall command.'
    }
    Assert-NotexSuccess (Invoke-NotexProgram $registeredCommand.Groups[1].Value @() $registeredCommand.Groups[2].Value) 'Registered uninstall'
    if ((Test-Path -LiteralPath $registration) -or (Test-Path -LiteralPath $shortcut) -or
        (Test-Path -LiteralPath $binary) -or
        [IO.File]::ReadAllText($userFile) -cne 'keep this private file') {
        throw 'Registered uninstall retained owned artifacts or removed user data.'
    }

    Assert-NotexSuccess (Invoke-NotexProgram $setupExe @('--silent', '--install-dir', $target)) 'Second install'
    Assert-NotexSuccess (Invoke-NotexProgram $setupExe @('--silent', '--uninstall', '--install-dir', $target)) 'Direct uninstall'
    if ((Test-Path -LiteralPath $registration) -or (Test-Path -LiteralPath $shortcut) -or
        (Test-Path -LiteralPath $binary) -or
        [IO.File]::ReadAllText($userFile) -cne 'keep this private file') {
        throw 'Setup EXE uninstall retained owned artifacts or removed user data.'
    }
    'PASS native setup argument handling, install, Start Menu shortcut, reinstall, registered and direct uninstalls, and user file preservation.'
} finally {
    if ($null -ne $app) {
        if (!$app.HasExited) {
            $app.Kill()
            $app.WaitForExit()
        }
        $app.Dispose()
    }
    if ($startedInstall -and (Test-Path -LiteralPath (Join-Path $target '.notex-install.json'))) {
        Assert-NotexSuccess (Invoke-NotexProgram $setupExe @('--silent', '--uninstall', '--install-dir', $target)) 'Test cleanup'
    }
    $resolvedTemp = (Resolve-Path -LiteralPath ([IO.Path]::GetTempPath())).Path.TrimEnd('\', '/')
    $resolvedRoot = (Resolve-Path -LiteralPath $root -ErrorAction SilentlyContinue).Path
    if ($resolvedRoot -and $resolvedRoot.StartsWith("$resolvedTemp\notex-setup-smoke-", [StringComparison]::OrdinalIgnoreCase)) {
        Remove-Item -LiteralPath $resolvedRoot -Recurse -Force
    }
}
