param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][string]$Report
)
$ErrorActionPreference='Stop'
$binary=(Resolve-Path -LiteralPath $Executable).Path
$workspace=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$verification=[IO.Path]::GetFullPath((Join-Path $workspace 'target/verification'))
if(-not $binary.StartsWith($verification+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Use an isolated verification executable.'}
$reportPath=[IO.Path]::GetFullPath($Report)
if(-not $reportPath.StartsWith($verification+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Report must remain below target/verification.'}
$outputPath=$reportPath+'.stdout.txt'
$errorPath=$reportPath+'.stderr.txt'
$process=Start-Process -FilePath $binary -ArgumentList @('--ignored','--exact','elevated_save::tests::over_one_gibibyte_cross_process_utf16_hash_matches','--nocapture') -WindowStyle Hidden -PassThru -RedirectStandardOutput $outputPath -RedirectStandardError $errorPath
$null=$process.Handle
$samples=@{}
while(-not $process.HasExited){
    foreach($candidate in [Diagnostics.Process]::GetProcessesByName([IO.Path]::GetFileNameWithoutExtension($binary))){
        try{
            if(-not [string]::Equals($candidate.MainModule.FileName,$binary,[StringComparison]::OrdinalIgnoreCase)){continue}
            $candidate.Refresh()
            $idKey=[string]$candidate.Id
            if(-not $samples.ContainsKey($idKey)){$samples[$idKey]=[ordered]@{pid=$candidate.Id;role=$(if($candidate.Id -eq $process.Id){'producer'}else{'verified receiver'});peakWorkingSet=0L;peakPagedMemory=0L}}
            $samples[$idKey].peakWorkingSet=[Math]::Max($samples[$idKey].peakWorkingSet,$candidate.PeakWorkingSet64)
            $samples[$idKey].peakPagedMemory=[Math]::Max($samples[$idKey].peakPagedMemory,$candidate.PeakPagedMemorySize64)
        }catch [System.InvalidOperationException]{}catch [System.ComponentModel.Win32Exception]{}
        finally{$candidate.Dispose()}
    }
    Start-Sleep -Milliseconds 100
    $process.Refresh()
}
$process.WaitForExit()
$exitCode=$process.ExitCode
$stdout=[IO.File]::ReadAllText($outputPath)
$stderr=[IO.File]::ReadAllText($errorPath)
$result=[ordered]@{schema=1;executable=$binary;exitCode=$exitCode;samples=@($samples.Values);payloadBytes=1073823746;sectionCount=129;sectionBytes=8388608;payloadSectionCommitBytes=1082130432;maximumPayloadViewBytesPerProcess=8388608;memoryInterpretation='Views/copies are bounded, but all immutable section backing is retained until receiver exit. Process paged-memory counters do not account for all shared section commit. These observed peaks are measurements, not an asserted whole-app memory ceiling.';stdout=$stdout;stderr=$stderr}
$result|ConvertTo-Json -Depth 6|Set-Content -LiteralPath $reportPath -Encoding UTF8
if($exitCode -ne 0){throw "Large transfer test failed: $exitCode`n$stdout`n$stderr"}
if($stdout -notmatch 'bytes=1073823746 sections=129 SHA256=900DB4D9273A48F4ACF6F860C7C67F9C21A9571899E98ED7E6B667CCF305FB4F'){throw 'Expected transfer evidence missing.'}
Write-Output ($result|ConvertTo-Json -Depth 6)
