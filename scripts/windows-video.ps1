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
 Invoke-ReaKey 13
 Invoke-ReaKey 72
 Invoke-ReaKey 40
 Invoke-ReaKey 13
 Save-ReaFrame voucherTypesVideo
 Invoke-ReaKey 74
 Invoke-ReaKey 79
 Invoke-ReaKey 85
 Invoke-ReaKey 13
 Save-ReaFrame journalTypeVideo
 Invoke-ReaKey 9
 Invoke-ReaKey 9
 Invoke-ReaKey 9
 Write-ReaChars 'SNA'
 Save-ReaFrame prefixVideo
 Invoke-ReaKey 200
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 Invoke-ReaKey 86
 Invoke-ReaKey 118
 Confirm-ReaField 'Basic'
 Confirm-ReaField '89999'
 Save-ReaFrame costsVideo
 Confirm-ReaField 'TEST EMPLOYEE'
 Confirm-ReaField '900'
 Confirm-ReaField 'REA A'
 Save-ReaFrame splitVideo
 Invoke-ReaKey 13
 Invoke-ReaKey 210
 Confirm-ReaField 'Payable'
 Confirm-ReaField '89000'
 Invoke-ReaKey 210
 Confirm-ReaField 'IGST'
 Confirm-ReaField '800'
 Confirm-ReaField 'Wages'
 Save-ReaFrame balanceVideo
 Invoke-ReaKey 13
 Confirm-ReaField 'REA A'
 Invoke-ReaKey 13
 Confirm-ReaField 'salary'
 Save-ReaFrame acceptVideo
 Invoke-ReaKey 13
 Save-ReaFrame savedVideo
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 if(!$proc.WaitForExit(5000)){throw 'Window did not close'}
 $wb=(& "$Folder\ot.exe" daybook|Out-String|ConvertFrom-Json)
 $new=@($wb.docs|Where-Object {!$_.imported})
 if(($new[0].lines.amount -join ',') -ne '8999900,8900000,80000,17979900' -or ($new[0].lines.side -join ',') -ne 'debit,debit,debit,credit' -or ($new[0].splits.amount -join ',') -ne '90000,8909900,17979900' -or $new[0].note -ne 'salary'){throw 'Incorrect journal details'}
 if($new.Count -ne 1 -or $new[0].type -ne 'Journal' -or $new[0].code -notlike 'SNA*' -or $new[0].lines.Count -ne 4 -or $new[0].splits.Count -ne 3){throw 'Recorded journal mismatch'}
 Write-Output 'PASS recorded journal'
} finally {
 if(!$proc.HasExited){$proc.Kill()}
 [void][REAWindow]::SetThreadDpiAwarenessContext($old)
 Remove-Item Env:OT_REA_RUN
}