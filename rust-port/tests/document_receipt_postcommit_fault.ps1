param([switch]$Msvc)
$ErrorActionPreference='Stop'
$port=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$output=Join-Path $port 'target/verification/document-receipt-postcommit-fault'
$null=New-Item -ItemType Directory -Force -Path $output
$sourcePath=Join-Path $port 'src/document.rs'
$source=[IO.File]::ReadAllText($sourcePath)
$needle='FileState::read(&published)'
if(($source.Split(@($needle),[StringSplitOptions]::None).Count-1) -ne 2){throw 'Expected pre/post publication metadata reads.'}
$last=$source.LastIndexOf($needle,[StringComparison]::Ordinal)
$generated=$source.Substring(0,$last)+'crate::receipt_fault::read(&published)'+$source.Substring($last+$needle.Length)
$generated=[regex]::Replace($generated,'#\[path = "([^"]+)"\]',{
    param($match)
    $path=[IO.Path]::GetFullPath((Join-Path (Join-Path $port 'src') $match.Groups[1].Value)).Replace('\','/')
    '#[path = "'+$path+'"]'
})
$generatedPath=Join-Path $output 'document_injected.rs'
[IO.File]::WriteAllText($generatedPath,$generated,[Text.UTF8Encoding]::new($false))
$wrapper=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'elevated_save_standalone.rs'))
foreach($module in @('document','file_rename','elevated_save')){
    $modulePath=if($module -eq 'document'){$generatedPath}else{Join-Path $port ('src/'+$module+'.rs')}
    $wrapper=$wrapper.Replace('#[path = "../src/'+$module+'.rs"]','#[path = "'+$modulePath.Replace('\','/')+'"]')
}
$wrapper+="`n#[path = `""+(Join-Path $PSScriptRoot 'document_receipt_postcommit_fault_tests.rs').Replace('\','/')+"`"] mod receipt_fault;`n"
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
if($LASTEXITCODE -ne 0){throw 'Isolated fault fixture compilation failed.'}
& $binary receipt_fault:: --nocapture
if($LASTEXITCODE -ne 0){throw 'Post-publication fault test failed.'}
[ordered]@{schema=1;compiler=$suffix;source=$sourcePath;sourceSha256=(Get-FileHash $sourcePath -Algorithm SHA256).Hash;injection='Only final FileState::read after publication is injected: error, or foreign same-object content mutation followed by genuine metadata read. Real pre-validation, staging, ReplaceFileW and final content-state filter/fallback execute.';cases=@('new destination','existing destination');tests=2;result='passed'}|ConvertTo-Json -Depth 4|Set-Content -LiteralPath (Join-Path $output ('report-'+$suffix+'.json')) -Encoding UTF8
