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



 $types=@('Payment','Receipt','Contra','Journal','Sales','Purchase','Payroll','Credit Note','Debit Note')
 $keys=@(116,117,115,118,119,120,207,231,230)
 foreach($i in 0..8){
   Invoke-ReaKey 86
   Invoke-ReaKey 220
   Confirm-ReaField $(if($i -eq 2){'Bank'}elseif($i -in 1,4){'Cash'}else{'Payable'})
   Confirm-ReaField '12.34'
   Invoke-ReaKey $keys[$i]
   Invoke-ReaKey 221
   Confirm-ReaField $(if($i -in 1,4){'Payable'}else{'Cash'})
   Invoke-ReaKey 13
   Write-ReaChars "Draft $i"
   if($i -eq 4){Save-ReaFrame drcrSales}
   Invoke-ReaKey 200
   Save-ReaFrame "drcr$i"
   Invoke-ReaKey 27
 }
 Invoke-ReaKey 119
 Confirm-ReaField 'Cash'
 Confirm-ReaField '10'
 Confirm-ReaField 'REA Sales'
 Invoke-ReaKey 321
 Write-ReaChars '11'
 Invoke-ReaKey 325
 Write-ReaChars '11'
 Invoke-ReaKey 200
 Invoke-ReaKey 13
 Invoke-ReaKey 321
 Write-ReaChars '12'
 Invoke-ReaKey 325
 Write-ReaChars '12'
 Invoke-ReaKey 305
 Write-ReaChars 'Test change'
 Invoke-ReaKey 200
 Save-ReaFrame alteredLedgerSale
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 if(!$proc.WaitForExit(5000)){throw 'Window did not close'}
 $wb=(& "$Folder\ot.exe" daybook|Out-String|ConvertFrom-Json)
 $new=@($wb.docs|Where-Object {!$_.imported})
 $new|Select-Object type,note,code
 foreach($i in 0..8){
   $d=@($new|Where-Object note -eq "Draft $i")
   if($d.Count -ne 1 -or $d[0].type -ne $types[$i] -or $d[0].lines.Count -ne 2 -or ($d[0].lines.side -join ',') -ne 'debit,credit' -or ($d[0].lines.amount -join ',') -ne '1234,1234'){throw "Persisted draft $i mismatch"}
 }
 $sale=@($new|Where-Object revision -eq 2)
 if($sale.Count -ne 1 -or $sale[0].type -ne 'Sales' -or ($sale[0].lines.amount -join ',') -ne '1200,1200'){throw 'Alteration failed'}
 Write-Output 'PASS 9 drafts, amount changes during entry and saved revision'
} finally {
 if(!$proc.HasExited){$proc.Kill()}
 [void][REAWindow]::SetThreadDpiAwarenessContext($old)
 Remove-Item Env:OT_REA_RUN
}