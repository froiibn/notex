param([switch]$Msvc)
$ErrorActionPreference='Stop'
$port=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$output=Join-Path $port 'target/verification/elevated-save-large-encoder'
$null=New-Item -ItemType Directory -Force -Path $output
$sourcePath=Join-Path $port 'src/elevated_save.rs'
$source=[IO.File]::ReadAllText($sourcePath)
$source=$source.Replace('#[path = "../tests/elevated_save_stream_tests.rs"]','#[path = "'+(Join-Path $PSScriptRoot 'elevated_save_stream_tests.rs').Replace('\','/')+'"]')
$source+="`n#[cfg(test)] #[path = `""+(Join-Path $PSScriptRoot 'elevated_save_large_encoder_tests.rs').Replace('\','/')+"`"] mod large_encoder_tests;`n"
$generatedPath=Join-Path $output 'elevated_save_extra_tests.rs'
[IO.File]::WriteAllText($generatedPath,$source,[Text.UTF8Encoding]::new($false))
$wrapper=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'elevated_save_standalone.rs'))
foreach($module in @('document','file_rename','elevated_save')){
    $modulePath=if($module -eq 'elevated_save'){$generatedPath}else{Join-Path $port ('src/'+$module+'.rs')}
    $wrapper=$wrapper.Replace('#[path = "../src/'+$module+'.rs"]','#[path = "'+$modulePath.Replace('\','/')+'"]')
}
$wrapperPath=Join-Path $output 'standalone.rs'
[IO.File]::WriteAllText($wrapperPath,$wrapper,[Text.UTF8Encoding]::new($false))
$deps=Join-Path $port 'target/release/deps'
if($Msvc){
    . (Join-Path $port 'target/verification/external-lexer-msvc/env-x64.ps1')
    $compiler=& rustup which --toolchain 1.99.1-x86_64-pc-windows-msvc rustc
    if($LASTEXITCODE -ne 0){throw 'MSVC Rust toolchain is not installed.'}
    $windows='508f521baee4cde2';$serde='448fdbda6e6e925a';$json='f640b38c37ca7ff4';$suffix='msvc'
}else{
    $compiler='rustc';$windows='1bb36ce03cd19312';$serde='fc1d5a2ca8dc63da';$json='5afd9d19c799d91b';$suffix='gnu'
}
$binary=Join-Path $output ('reference-'+$suffix+'.exe')
$args=@('--edition=2024','--test',$wrapperPath,'-L',('dependency='+$deps),'--extern',('windows_sys='+$deps+'/libwindows_sys-'+$windows+'.rlib'),'--extern',('serde='+$deps+'/libserde-'+$serde+'.rlib'),'--extern',('serde_json='+$deps+'/libserde_json-'+$json+'.rlib'),'-C','opt-level=2','-A','warnings','-o',$binary)
if($Msvc){$args+=@('-C','target-feature=+crt-static')}
& $compiler @args
if($LASTEXITCODE -ne 0){throw 'Large encoder fixture compilation failed.'}
$lines=& $binary --exact elevated_save::large_encoder_tests::actual_encoder_over_one_gibibyte_verified_child_transfer --nocapture
$testExit=$LASTEXITCODE
$lines|Write-Output
$lines|Set-Content -LiteralPath (Join-Path $output ('stdout-'+$suffix+'.txt')) -Encoding UTF8
if($testExit -ne 0){throw 'Actual large encoder transfer failed.'}
[ordered]@{schema=1;compiler=$suffix;source=$sourcePath;sourceSha256=(Get-FileHash $sourcePath -Algorithm SHA256).Hash;inputBytes=536875009;outputBytes=1073750020;sectionBytes=8388608;sectionCount=129;sectionCommitBytes=1082130432;result='passed';stdout=$lines}|ConvertTo-Json -Depth 5|Set-Content -LiteralPath (Join-Path $output ('report-'+$suffix+'.json')) -Encoding UTF8
