[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string] $PortableArchive,
    [Parameter(Mandatory)]
    [ValidateSet('x86_64-pc-windows-msvc', 'x86_64-pc-windows-gnu', 'aarch64-pc-windows-msvc')]
    [string] $Target,
    [string] $Toolchain = $(rustup show active-toolchain).Split(' ')[0],
    [string] $OutputDirectory = (Join-Path $PSScriptRoot 'target/dist'),
    [string] $InstallerScript = (Join-Path $PSScriptRoot 'Install-NoteX.ps1'),
    [switch] $RequireSignature,
    [string[]] $TrustedPublisherSha256 = @()
)

$ErrorActionPreference = 'Stop'
$InstallerScript = (Get-Item -LiteralPath $InstallerScript).FullName
if ($RequireSignature) {
    . (Join-Path $PSScriptRoot 'release-signing.ps1')
    $null = Assert-NotexAuthenticode $InstallerScript $TrustedPublisherSha256
    $policy = [IO.File]::ReadAllText($InstallerScript)
    if (!$policy.Contains('$notexEmbeddedSignatureRequired = $true # NOTEX_SIGNING_REQUIRED')) {
        throw 'Production setup requires an embedded fail-closed installer policy.'
    }
}
$archive = Get-Item -LiteralPath $PortableArchive
$architecture = if ($Target -eq 'aarch64-pc-windows-msvc') { 'arm64' } else { 'x64' }
$pattern = '^NoteX-(?<version>\d+\.\d+\.\d+)-windows-' + $architecture + '-portable\.zip$'
if ($archive.PSIsContainer -or $archive.Name -cnotmatch $pattern) {
    throw "Expected a NoteX portable archive for $architecture."
}
$version = $Matches.version
$versionNumbers = $version.Replace('.', ',') + ',0'
$setupName = $archive.BaseName -creplace '-portable$', '-setup'
$null = New-Item -ItemType Directory -Force -Path $OutputDirectory
$output = (Get-Item -LiteralPath $OutputDirectory).FullName
$work = Join-Path $output ('.notex-setup-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $work

function Get-NotexResourceCompiler {
    $variable = 'RC_' + $Target.Replace('-', '_')
    $configured = [Environment]::GetEnvironmentVariable($variable)
    if (![string]::IsNullOrWhiteSpace($configured)) {
        return (Get-Command $configured -CommandType Application -ErrorAction Stop).Source
    }
    $sdk = Get-Command rc.exe -CommandType Application -ErrorAction SilentlyContinue
    if ($null -ne $sdk) { return $sdk.Source }
    $sdkRoot = Get-ItemPropertyValue -Path 'HKLM:/SOFTWARE/Microsoft/Windows Kits/Installed Roots' -Name KitsRoot10
    $hostFolder = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
    foreach ($directory in (Get-ChildItem -LiteralPath (Join-Path $sdkRoot 'bin') -Directory |
        Where-Object { $_.Name -match '^10\.\d+\.\d+\.\d+$' } |
        Sort-Object { [version]$_.Name } -Descending)) {
        $compiler = Join-Path $directory.FullName "$hostFolder/rc.exe"
        if (Test-Path -LiteralPath $compiler -PathType Leaf) { return $compiler }
    }
    throw 'Windows SDK resource compiler (rc.exe) was not found.'
}

function Assert-NotexMachine($Stream) {
    $reader = [IO.BinaryReader]::new($Stream)
    try {
        if ($reader.ReadUInt16() -ne 0x5a4d) { throw 'Invalid DOS header.' }
        $header = $reader.ReadBytes(58)
        if ($header.Length -ne 58) { throw 'Truncated DOS header.' }
        $offset = $reader.ReadUInt32()
        if ($offset -lt 64 -or $offset -gt 1MB) { throw 'Invalid PE offset.' }
        if ($reader.ReadBytes([int]($offset - 64)).Length -ne $offset - 64 -or
            $reader.ReadUInt32() -ne 0x4550) {
            throw 'Invalid PE header.'
        }
        $expected = if ($architecture -eq 'arm64') { 0xaa64 } else { 0x8664 }
        if ($reader.ReadUInt16() -ne $expected) { throw "Expected a Windows $architecture PE." }
    } finally {
        $reader.Dispose()
    }
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
try {
    $portable = [IO.Compression.ZipFile]::OpenRead($archive.FullName)
    try {
        $editor = $portable.GetEntry('NoteX.exe')
        if ($null -eq $editor -or $null -eq $portable.GetEntry('notex.portable')) {
            throw 'Archive is missing the NoteX executable or portable marker.'
        }
        Assert-NotexMachine ($editor.Open())
        $editorPath = Join-Path $work 'NoteX.exe'
        [IO.Compression.ZipFileExtensions]::ExtractToFile($editor, $editorPath)
        # The wizard shows the license before installing.
        $license = $portable.GetEntry('LICENSE')
        if ($null -eq $license) { throw 'Archive is missing the NoteX license.' }
        [IO.Compression.ZipFileExtensions]::ExtractToFile($license, (Join-Path $work 'LICENSE.txt'))
        if ($RequireSignature) { $null = Assert-NotexAuthenticode $editorPath $TrustedPublisherSha256 }
    } finally {
        $portable.Dispose()
    }

    . (Join-Path $PSScriptRoot 'icon-resources.ps1')
    Export-NotexIconGroup $editorPath (Join-Path $work 'notex.ico')
    Copy-Item -LiteralPath $InstallerScript -Destination (Join-Path $work 'Install-NoteX.ps1')
    Copy-Item -LiteralPath $archive.FullName -Destination (Join-Path $work 'portable.zip')
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'setup/notex-setup.manifest') -Destination $work
    $resource = @(
        "#define NOTEX_VERSION_NUM $versionNumbers",
        ('#define NOTEX_VERSION_TEXT "{0}"' -f $version),
        [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'setup/notex-setup.rc'))
    )
    [IO.File]::WriteAllLines((Join-Path $work 'notex-setup.rc'), $resource)
    Push-Location -LiteralPath $work
    try {
        if ($Target.EndsWith('-gnu')) {
            & windres.exe notex-setup.rc -O coff -o notex-setup.o
            $native = 'notex-setup.o'
            $linkArgs = @('-C', 'link-arg=-Wl,--no-insert-timestamp')
        } else {
            $rc = Get-NotexResourceCompiler
            # Outside a developer environment INCLUDE is not set, so name the headers
            # that belong to the SDK compiler.
            $includeArgs = @()
            if ($rc -match '^(?<root>.+)\\bin\\(?<version>10\.[\d.]+)\\[^\\]+\\rc\.exe$') {
                $headers = Join-Path $Matches.root "Include/$($Matches.version)"
                $includeArgs = @('/i', (Join-Path $headers 'um'), '/i', (Join-Path $headers 'shared'))
            }
            & $rc /nologo @includeArgs /fo notex-setup.res notex-setup.rc | Out-Host
            $native = 'notex-setup.res'
            $linkArgs = @('-C', 'link-arg=/MANIFEST:NO', '-C', 'link-arg=/Brepro', '-C', 'target-feature=+crt-static')
            $variable = 'CARGO_TARGET_' + $Target.Replace('-', '_').ToUpperInvariant() + '_LINKER'
            $linker = [Environment]::GetEnvironmentVariable($variable)
            if (![string]::IsNullOrWhiteSpace($linker)) { $linkArgs += @('-C', "linker=$linker") }
        }
        if ($LASTEXITCODE -ne 0) { throw 'Could not compile NoteX setup resources.' }
        $source = Join-Path $PSScriptRoot 'setup/launcher.rs'
        $compilerArgs = @(
            '--edition=2024', '--crate-name', 'notex_setup', '--target', $Target,
            '-C', 'opt-level=s', '-C', 'panic=abort', '-C', 'strip=symbols',
            '-C', "link-arg=$native", '--remap-path-prefix', "$work=notex-setup",
            '-o', "$setupName.exe", $source
        )
        if ($RequireSignature) { $compilerArgs += @('--cfg', 'notex_signed_release') }
        & rustup run $Toolchain rustc @compilerArgs @linkArgs
        if ($LASTEXITCODE -ne 0) { throw 'Could not build the NoteX setup executable.' }
    } finally {
        Pop-Location
    }

    $setupExe = Get-Item -LiteralPath (Join-Path $work "$setupName.exe")
    Assert-NotexMachine ($setupExe.OpenRead())
    if ($setupExe.VersionInfo.ProductName -cne 'NoteX' -or $setupExe.VersionInfo.ProductVersion -cne $version) {
        throw 'The setup executable has incorrect product metadata.'
    }
    $setupZip = Join-Path $work "$setupName.zip"
    $zip = [IO.Compression.ZipFile]::Open($setupZip, [IO.Compression.ZipArchiveMode]::Create)
    try {
        $files = [ordered]@{}
        $files[$archive.Name] = Join-Path $work 'portable.zip'
        $files['Install-NoteX.ps1'] = Join-Path $work 'Install-NoteX.ps1'
        $files['INSTALL.txt'] = Join-Path $PSScriptRoot 'INSTALL.txt'
        foreach ($name in $files.Keys) {
            $entry = $zip.CreateEntry($name, [IO.Compression.CompressionLevel]::Optimal)
            $entry.LastWriteTime = [DateTimeOffset]::new(1980, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
            $inputStream = [IO.File]::OpenRead($files[$name])
            try {
                $outputStream = $entry.Open()
                try { $inputStream.CopyTo($outputStream) } finally { $outputStream.Dispose() }
            } finally { $inputStream.Dispose() }
        }
    } finally {
        $zip.Dispose()
    }
    $destination = Join-Path $output "$setupName.exe"
    [IO.File]::Move($setupZip, (Join-Path $output "$setupName.zip"), $true)
    [IO.File]::Move($setupExe.FullName, $destination, $true)
    Get-Item -LiteralPath $destination
} finally {
    $root = (Resolve-Path -LiteralPath $output).Path.TrimEnd('\', '/')
    $stage = (Resolve-Path -LiteralPath $work -ErrorAction SilentlyContinue).Path
    if ($stage -and $stage.StartsWith("$root\", [StringComparison]::OrdinalIgnoreCase)) {
        Remove-Item -LiteralPath $stage -Recurse -Force
    }
}
