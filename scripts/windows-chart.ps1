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
 Save-ReaFrame chartCompany
 $timer.Stop()
 Invoke-ReaKey 13
 Save-ReaFrame chartGateway



 Invoke-ReaKey 72
 Save-ReaFrame chart6
 Invoke-ReaKey 27
 Invoke-ReaKey 86
 Invoke-ReaKey 121
 Save-ReaFrame picker6
 Invoke-ReaKey 27
 Write-ReaChars 'Payable'
 Invoke-ReaKey 13
 Write-ReaChars '1'
 Invoke-ReaKey 13
 Write-ReaChars 'Cash'
 Invoke-ReaKey 13
 Save-ReaFrame firstAmount6
 Invoke-ReaKey 200
 Save-ReaFrame next6
 Invoke-ReaKey 27
 Invoke-ReaKey 86
 Invoke-ReaKey 118
 Write-ReaChars 'Wages'
 Invoke-ReaKey 13
 Write-ReaChars '1'
 Invoke-ReaKey 13
 Write-ReaChars 'REA A'
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Write-ReaChars 'Payable'
 Invoke-ReaKey 13
 Write-ReaChars '1'
 Save-ReaFrame journal6
 Invoke-ReaKey 200
 Save-ReaFrame journalSaved6
 Invoke-ReaKey 27
 for($i=24;$i -lt 32;$i++){
 Invoke-ReaKey 121
 Invoke-ReaKey 35
 for($j=31;$j -gt $i;$j--){Invoke-ReaKey 38}
 Invoke-ReaKey 13
 if($i -in 28,31){Write-ReaChars 'Cash'}else{Write-ReaChars 'Wages'}
 Invoke-ReaKey 13
 Write-ReaChars '1'
 Invoke-ReaKey 13
 if($i -in 28,29,31){Write-ReaChars 'Payable'}else{Write-ReaChars 'Cash'}
 Invoke-ReaKey 13
 Invoke-ReaKey 200
 Save-ReaFrame "alias$i"
 Invoke-ReaKey 27
 }
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 if(!$proc.WaitForExit(5000)){throw 'Window did not close'}
 $wb=(& "$Folder\ot.exe" daybook|Out-String|ConvertFrom-Json)
 $new=@($wb.docs|Where-Object {!$_.imported})
 $new|Format-Table type,status,code
 if($new.Count -ne 10 -or ($new.type|Sort-Object -Unique).Count -ne 10){throw 'Payment and custom types failed'}
 $journal=$new|Where-Object type -eq Journal
 if(!($journal.lines|Where-Object {$_.ledger -eq 'REA Wages' -and $_.side -eq 'debit'})){throw 'Expected wages debit'}
 Write-Output 'PASS debit-first journal, payment and eight derived types'
} finally {
 if(!$proc.HasExited){$proc.Kill()}
 [void][REAWindow]::SetThreadDpiAwarenessContext($old)
 Remove-Item Env:OT_REA_RUN
}