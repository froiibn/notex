[CmdletBinding()]
param([Parameter(Mandatory)][string]$CaseDirectory)
$ErrorActionPreference='Stop'
$base=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../target/verification/document-menu-session-x64'))
$case=[IO.Path]::GetFullPath($CaseDirectory)
$run=[IO.Path]::GetDirectoryName($case)
if([IO.Path]::GetDirectoryName($run) -cne $base -or [IO.Path]::GetFileName($run) -cnotmatch '^run-[a-f0-9]{32}$' -or [IO.Path]::GetFileName($case) -cne 'recycle-accept') {throw 'Not a private recycle fixture'}
$source=Join-Path $case '원본 🦀 & source.txt'
if(Test-Path -LiteralPath $source){throw 'Fixture must have been recycled first'}
$shell=New-Object -ComObject Shell.Application
$bin=$shell.NameSpace(10)
$matches=@($bin.Items() | Where-Object { $_.ExtendedProperty('System.Recycle.DeletedFrom') -ceq $case })
if($matches.Count -ne 1){throw 'Expected one recycled item from this exact fresh fixture directory'}
$matches[0].InvokeVerb('undelete')
$deadline=[DateTime]::UtcNow.AddSeconds(10)
while(!(Test-Path -LiteralPath $source) -and [DateTime]::UtcNow -lt $deadline){Start-Sleep -Milliseconds 100}
if(![IO.File]::Exists($source) -or [IO.File]::ReadAllText($source) -cne "first line`r`nsecond line`r`n"){throw 'Recycle restore bytes differ'}
'PASS exact private Recycle Bin item restored; saved bytes preserved'
