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



 Invoke-ReaKey 86
 Invoke-ReaKey 118
 for($i=1;$i -le 256;$i++){
   Invoke-ReaKey 220
   Confirm-ReaField 'Payable'
   Confirm-ReaField '1'
 }
 for($i=1;$i -le 256;$i++){
   Invoke-ReaKey 221
   Confirm-ReaField 'IGST'
   if($i -lt 256){Confirm-ReaField '1'}
 }
 Write-ReaChars '0.99'
 Invoke-ReaKey 200
 Save-ReaFrame mixedRejected
 Invoke-ReaKey 221
 Confirm-ReaField '1'
 Write-ReaChars 'Mixed 512'
 Save-ReaFrame mixedBalanced
 Invoke-ReaKey 200
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 if(!$proc.WaitForExit(5000)){throw 'Window did not close'}
 $wb=(& "$Folder\ot.exe" daybook|Out-String|ConvertFrom-Json)
 $new=@($wb.docs|Where-Object {!$_.imported})
 if($new.Count -ne 1 -or $new[0].note -ne 'Mixed 512' -or $new[0].lines.Count -ne 512){throw 'Incorrect voucher or posting count'}
 foreach($side in @('debit','credit')){
    $rows=@($new[0].lines|Where-Object side -eq $side)
    if($rows.Count -ne 256 -or ($rows|Measure-Object amount -Sum).Sum -ne 25600){throw "Incorrect $side lines"}
 }
 Write-Output "PASS one journal, 256 debit and 256 credit lines after reopening $env:OT_REA_RUN"
} finally {
 if(!$proc.HasExited){$proc.Kill()}
 [void][REAWindow]::SetThreadDpiAwarenessContext($old)
 Remove-Item Env:OT_REA_RUN
}