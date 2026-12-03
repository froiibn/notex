[CmdletBinding()]
param(
    [string] $PreviousArchive,
    [string] $Evidence,
    [switch] $RunExistingLifecycle
)
$ErrorActionPreference = 'Stop'
if (!$PreviousArchive) { $PreviousArchive = Join-Path $PSScriptRoot '../target/dist/azure/notex-release-690610d59cd148c789012950f53f04fb/notex-0.1.6-windows-x64-portable.zip' }
if (!$Evidence) { $Evidence = Join-Path $PSScriptRoot '../target/verification/installer-legacy-schema/report.json' }
$PreviousArchive = (Get-Item -LiteralPath $PreviousArchive).FullName
. (Join-Path $PSScriptRoot '../install-notex.ps1') -PortableArchive $PreviousArchive
Add-Type -AssemblyName System.IO.Compression.FileSystem
$fixtureRoot = Join-Path ([IO.Path]::GetTempPath()) ('notex-legacy-schema-' + [Guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($fixtureRoot)
$registryName = 'Software\notex-legacy-schema-' + [Guid]::NewGuid().ToString('N')
$registryRoot = [Microsoft.Win32.RegistryKey]::OpenBaseKey('CurrentUser', 'Registry64')
$registry = $registryRoot.CreateSubKey($registryName, [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree, [Microsoft.Win32.RegistryOptions]::Volatile)
$volatile = [Microsoft.Win32.RegistryOptions]::Volatile
$directory = Join-Path $fixtureRoot '설치 A & B'
$shortcut = Join-Path $fixtureRoot 'Menu/notex.lnk'
$copyOriginal = (Get-Command Copy-NotexAtomic).ScriptBlock
$repairOriginal = (Get-Command Repair-NotexPending).ScriptBlock
$checks = [Collections.Generic.List[string]]::new()
function Assert-True([bool] $Value, [string] $Message) { if (!$Value) { throw $Message } }
function Assert-Rejected([scriptblock] $Action, [string] $Pattern) {
    $failure = $null
    try { $null = & $Action } catch { $failure = $_ }
    if (!$failure -or $failure.ToString() -notmatch $Pattern) { throw "Expected $Pattern; observed $failure" }
}
function Write-Entry($Zip, [string] $Name, [byte[]] $Bytes) {
    $stream = $Zip.CreateEntry($Name).Open()
    try { $stream.Write($Bytes, 0, $Bytes.Length) } finally { $stream.Dispose() }
}
function New-Archive([string] $InputArchive, [string] $Output, [string] $Drop = '', [string] $Add = '', [switch] $AddNotices, [switch] $EmptyReadme) {
    $inputZip = [IO.Compression.ZipFile]::OpenRead($InputArchive)
    $outputZip = [IO.Compression.ZipFile]::Open($Output, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($entry in $inputZip.Entries) {
            if ($entry.FullName -ceq $Drop) { continue }
            $memory = [IO.MemoryStream]::new()
            $stream = $entry.Open()
            try { $stream.CopyTo($memory) } finally { $stream.Dispose() }
            try {
                $bytes = $memory.ToArray()
                if ($entry.FullName -ceq 'README.md' -and $AddNotices) { $bytes = [Text.Encoding]::UTF8.GetBytes('new fixture readme for rollback') }
                if ($entry.FullName -ceq 'README.md' -and $EmptyReadme) { $bytes = [byte[]]::new(0) }
                Write-Entry $outputZip $entry.FullName $bytes
            } finally { $memory.Dispose() }
        }
        if ($AddNotices) {
            foreach ($name in $sortLicenseFiles) { Write-Entry $outputZip $name ([IO.File]::ReadAllBytes((Join-Path $PSScriptRoot ('../assets/' + $name)))) }
        }
        if ($Add) { Write-Entry $outputZip $Add ([Text.Encoding]::UTF8.GetBytes('unexpected member')) }
    } finally { $outputZip.Dispose(); $inputZip.Dispose() }
}
function Assert-LegacyRestored($Initial, [string] $ManifestHash) {
    Assert-True ((Get-NotexHash (Join-Path $directory $manifestName)) -ceq $ManifestHash) 'Legacy manifest was not restored byte for byte.'
    foreach ($name in $legacyOwnedFiles) { Assert-True ((Get-NotexHash (Join-Path $directory $name)) -ceq $Initial.Files.$name) "Legacy file differs: $name" }
    foreach ($name in $sortLicenseFiles) { Assert-True (!(Test-Path -LiteralPath (Join-Path $directory $name))) "New file survived rollback: $name" }
    Assert-True (!(Test-Path -LiteralPath (Join-Path $directory $pendingName))) 'Pending record survived completed rollback.'
}
try {
    $currentArchive = Join-Path $fixtureRoot 'new-schema.zip'
    New-Archive $PreviousArchive $currentArchive -AddNotices
    $initial = Install-NotexPackage $PreviousArchive $directory $registry $shortcut $volatile
    Assert-True (@($initial.Files.PSObject.Properties).Count -eq 7) 'Expected the exact legacy owned-file set.'
    $manifestPath = Join-Path $directory $manifestName
    $manifestBytes = [IO.File]::ReadAllBytes($manifestPath)
    $manifestHash = Get-NotexHash $manifestPath
    $checks.Add('legacy7-member portable installs with exact7-file ownership')

    foreach ($mode in 0, 1) {
        $failCopy = $true
        $deferRepair = $mode -eq 1
        function Copy-NotexAtomic([string] $Source, [string] $Destination, [bool] $Replace) {
            & $copyOriginal $Source $Destination $Replace
            if ($failCopy -and $Destination -ceq (Join-Path $directory $sortLicenseFiles[0])) { throw 'fixture interrupted after new file creation' }
        }
        function Repair-NotexPending([string] $Directory) {
            if ($deferRepair -and (Test-Path -LiteralPath (Join-Path $Directory $pendingName))) { throw 'fixture deferred restart recovery' }
            & $repairOriginal $Directory
        }
        Assert-Rejected { Install-NotexPackage $currentArchive $directory $registry $shortcut $volatile } 'fixture interrupted|fixture deferred'
        Set-Item Function:Copy-NotexAtomic $copyOriginal
        Set-Item Function:Repair-NotexPending $repairOriginal
        if ($deferRepair) {
            Assert-True (Test-Path -LiteralPath (Join-Path $directory $pendingName)) 'Expected durable mixed-schema pending record.'
            $added = Join-Path $directory $sortLicenseFiles[0]
            [IO.File]::AppendAllText($added, 'private change')
            Assert-Rejected { Repair-NotexPending $directory } 'file changed'
            Assert-True ([IO.File]::ReadAllText($added).EndsWith('private change')) 'Recovery overwrote changed data.'
            [IO.File]::WriteAllBytes($added, [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot ('../assets/' + $sortLicenseFiles[0]))))
            Repair-NotexPending $directory
        }
        Assert-LegacyRestored $initial $manifestHash
    }
    $checks.Add('mixed-schema immediate rollback and durable restart recovery remove only newly owned files; changed files stop recovery')

    $collision = Join-Path $directory $sortLicenseFiles[0]
    [IO.File]::WriteAllText($collision, 'private file')
    Assert-Rejected { Install-NotexPackage $currentArchive $directory $registry $shortcut $volatile } 'does not own'
    Assert-True ([IO.File]::ReadAllText($collision) -ceq 'private file') 'Private new-name collision was overwritten.'
    [IO.File]::Delete($collision)
    $checks.Add('legacy upgrade refuses an unowned new-license filename')

    $signed = [Text.Encoding]::UTF8.GetString($manifestBytes) | ConvertFrom-Json
    $signed | Add-Member SignatureRequired $true
    $signed | Add-Member PublisherSha256 @('AzureArtifactProfile:1.3.6.1.4.1.311.97.619307756.814986404.2070029.662170539')
    [IO.File]::WriteAllText($manifestPath, ($signed | ConvertTo-Json -Depth 5))
    Assert-Rejected { Install-NotexPackage $currentArchive $directory $registry $shortcut $volatile } 'production signed installer'
    [IO.File]::WriteAllBytes($manifestPath, $manifestBytes)
    $checks.Add('legacy persisted signature policy still rejects an unsigned updater')

    $current = Install-NotexPackage $currentArchive $directory $registry $shortcut $volatile
    Assert-True ($current.Id -ceq $initial.Id -and @($current.Files.PSObject.Properties).Count -eq 11) 'Legacy upgrade lost identity or new file ownership.'
    foreach ($name in $sortLicenseFiles) { Assert-True ((Get-NotexHash (Join-Path $directory $name)) -ceq $current.Files.$name) "New notice hash differs: $name" }
    $again = Install-NotexPackage $currentArchive $directory $registry $shortcut $volatile
    Assert-True ($again.Id -ceq $initial.Id) 'Current schema reinstall changed ownership.'
    Assert-Rejected { Install-NotexPackage $PreviousArchive $directory $registry $shortcut $volatile } 'cannot remove required'
    $checks.Add('legacy-to-current upgrade/reinstall retain identity; current-to-legacy file-set regression is rejected')

    $variant = 0
    foreach ($spec in @(
        @{Drop='README.md';Add='unknown.txt'},
        @{Drop='README.md';Add='../escape.txt'},
        @{Drop=$sortLicenseFiles[0];Add='README.md'},
        @{Drop=$sortLicenseFiles[0]},
        @{EmptyReadme=$true}
    )) {
        $bad = Join-Path $fixtureRoot ("bad-$variant.zip")
        New-Archive $currentArchive $bad @spec
        $stage = Join-Path $fixtureRoot ("bad-stage-$variant")
        $null = [IO.Directory]::CreateDirectory($stage)
        Assert-Rejected { Expand-NotexPackage $bad $stage } 'Expected the files|Unexpected package member|Duplicate package member'
        ++$variant
    }
    foreach ($source in $initial, $current) {
        $bad = $source | ConvertTo-Json -Depth 6 | ConvertFrom-Json
        $bad.Files.PSObject.Properties.Remove('README.md')
        Assert-Rejected { Assert-NotexManifest $bad $directory } 'ownership record'
        $bad.Files | Add-Member unknown.txt ('A' * 64)
        Assert-Rejected { Assert-NotexManifest $bad $directory } 'ownership record'
    }
    $checks.Add('partial, unknown, traversal, duplicate and empty package entries and malformed legacy/current manifests are rejected')

    Remove-NotexInstall $directory $registry $shortcut $registry
    Assert-True (!(Test-Path -LiteralPath $manifestPath)) 'Current uninstall retained ownership record.'
    $legacy = Install-NotexPackage $PreviousArchive $directory $registry $shortcut $volatile
    $private = Join-Path $directory $sortLicenseFiles[0]
    [IO.File]::WriteAllText($private, 'private legacy uninstall data')
    Remove-NotexInstall $directory $registry $shortcut $registry
    Remove-NotexInstall $directory $registry $shortcut $registry
    Assert-True ([IO.File]::ReadAllText($private) -ceq 'private legacy uninstall data') 'Legacy uninstall removed an unowned new-name file.'
    Assert-True (!(Test-Path -LiteralPath $manifestPath) -and !(Test-Path -LiteralPath (Join-Path $directory 'notex.exe'))) 'Legacy uninstall retained owned files.'
    $checks.Add('current and legacy repeated uninstall preserve files outside the recorded ownership set')

    if ($RunExistingLifecycle) {
        & (Join-Path $PSScriptRoot 'install_lifecycle.ps1') -PortableArchive $currentArchive -SetupScript $setupScript -SkipLaunch
        $checks.Add('existing no-launch lifecycle passes current11-member package including abrupt process-stop recovery and version checks')
    }
    $report = [ordered]@{Schema=1;NoGui=$true;FinalPackaging=$false;PowerShell=$PSVersionTable.PSVersion.ToString();PreviousArchive=$PreviousArchive;Checks=@($checks.ToArray());Status='passed'}
    $evidencePath = [IO.Path]::GetFullPath($Evidence)
    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($evidencePath))
    [IO.File]::WriteAllText($evidencePath, ($report | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
    $checks | ForEach-Object { "PASS $_" }
} finally {
    Set-Item Function:Copy-NotexAtomic $copyOriginal
    Set-Item Function:Repair-NotexPending $repairOriginal
    $registry.Dispose()
    try { $registryRoot.DeleteSubKeyTree($registryName, $false) } finally { $registryRoot.Dispose() }
    $resolved = [IO.Path]::GetFullPath($fixtureRoot)
    if ([IO.Path]::GetDirectoryName($resolved) -cne [IO.Path]::GetTempPath().TrimEnd('\') -or
        [IO.Path]::GetFileName($resolved) -cnotmatch '^notex-legacy-schema-[a-f0-9]{32}$') { throw 'Unsafe legacy fixture cleanup path.' }
    $null = Assert-NotexPlainPath $resolved $true
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
