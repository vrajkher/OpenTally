param([string]$Folder="target\release",[string]$Executable="ot-desktop.exe")
$ErrorActionPreference='Stop'
$Folder=(Resolve-Path $Folder).Path
$env:OT_REA_RUN=[guid]::NewGuid().ToString("N")
$artifacts=Join-Path $PSScriptRoot '..\.kiri-cache\native'
New-Item -ItemType Directory -Force $artifacts|Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type -Path "$PSScriptRoot\REAWindow.cs"
function Send-ReaMessage([int]$m,[long]$w=0,[long]$l=0){[void][REAWindow]::SendMessageW($handle,$m,[IntPtr]$w,[IntPtr]$l)}
function Invoke-ReaKey([int]$k){Send-ReaMessage 256 $k}
function Write-ReaChars([string]$s){foreach($ch in $s.ToCharArray()){Send-ReaMessage 258 ([int]$ch)}}
function Save-ReaFrame([string]$name){
 $bmp=[Drawing.Bitmap]::new($width,$height)
 $g=[Drawing.Graphics]::FromImage($bmp)
 $dc=$g.GetHdc()
 if(![REAWindow]::PrintWindow($handle,$dc,1)){throw "Capture failed"}
 $g.ReleaseHdc($dc)
 $bmp.Save("$artifacts\$name.png",[Drawing.Imaging.ImageFormat]::Png)
 $g.Dispose();$bmp.Dispose()
}
function Invoke-ReaClick([int]$x,[int]$y){Send-ReaMessage 513 1 (([int]($y*$height/820) -shl 16)+[int]($x*$width/1400))}
$old=[REAWindow]::SetThreadDpiAwarenessContext([IntPtr](-4))
$timer=[Diagnostics.Stopwatch]::StartNew()
$proc=Start-Process -FilePath "$Folder\$Executable" -WindowStyle Hidden -PassThru
try{
 do{Start-Sleep -Milliseconds 30;$handle=[REAWindow]::Find($proc.Id)}until($handle -ne [IntPtr]::Zero -or $timer.ElapsedMilliseconds -gt 15000 -or $proc.HasExited)
 if($handle -eq [IntPtr]::Zero){throw "Window unavailable. Exit code $($proc.ExitCode)"}
 $proc.WaitForInputIdle(3000)|Out-Null
 $r=[int[]]::new(4)
 $r=[REAWindow]::Size($handle)
 $width=$r[2];$height=$r[3]
 Write-Output "Window size $width x $height"

 function Confirm-ReaField([string]$v){if($v){Write-ReaChars $v};Invoke-ReaKey 13}
 Invoke-ReaKey 67
 Confirm-ReaField 'REA TEST NEW'
 Confirm-ReaField '2025'
 Save-ReaFrame newBook
 Invoke-ReaKey 86
 Confirm-ReaField 'Basic'
 Confirm-ReaField '12'
 Confirm-ReaField 'Cash'
 Invoke-ReaKey 200
 Invoke-ReaKey 27
 Invoke-ReaKey 201
 Confirm-ReaField '2026'
 Save-ReaFrame yearChanged
 Invoke-ReaKey 86
 Confirm-ReaField 'Basic'
 Confirm-ReaField '15'
 Confirm-ReaField 'Cash'
 Invoke-ReaKey 200
 Invoke-ReaKey 27
 Invoke-ReaKey 114
 Invoke-ReaKey 76
 Confirm-ReaField '100000'
 Save-ReaFrame backOriginal
 Invoke-ReaKey 114
 Invoke-ReaKey 76
 Confirm-ReaField '100001'
 Save-ReaFrame reopenedBook
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 if(!$proc.WaitForExit(5000)){throw 'Window did not close'}
 $wb=(& "$Folder\ot.exe" daybook|Out-String|ConvertFrom-Json)
 if($wb.docs.Count -ne 7){throw 'Fixture changed'}
 $path=Join-Path $env:LOCALAPPDATA "OpenTally-REA\scratch-$env:OT_REA_RUN\100001"
 Write-Output $path
 if(!(Test-Path "$path\company.json")){throw 'New company missing'}
 $first=(& "$Folder\ot.exe" book 100001 2025 daybook|Out-String|ConvertFrom-Json)
 $second=(& "$Folder\ot.exe" book 100001 2026 daybook|Out-String|ConvertFrom-Json)
 $tb=(& "$Folder\ot.exe" book 100001 2026 trial-balance|Out-String|ConvertFrom-Json)
 $cash=$tb.rows|Where-Object ledger -eq 'Cash'
 if($first.docs.Count -ne 1 -or $second.docs.Count -ne 1 -or $first.docs[0].date -ne '2025-04-01' -or $second.docs[0].date -ne '2026-04-01' -or $cash.opening_paise -ne '-1200' -or $cash.closing_paise -ne '-2700'){throw 'Year or balance carry-forward mismatch'}
 $statements=(& "$Folder\ot.exe" book 100001 2026 statements|Out-String|ConvertFrom-Json)
 if($statements.net -ne '-1500'){throw 'Incorrect current year net'}
 Write-Output 'PASS company isolation, year selection, opening cash and current-year net'
} finally {
 if(!$proc.HasExited){$proc.Kill()}
 [void][REAWindow]::SetThreadDpiAwarenessContext($old)
 Remove-Item Env:OT_REA_RUN
}