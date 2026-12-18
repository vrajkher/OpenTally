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
 Save-ReaFrame multiCompany
 $timer.Stop()
 Invoke-ReaKey 13
 Save-ReaFrame multiGateway

 Invoke-ReaKey 67
 Invoke-ReaKey 40
 Invoke-ReaKey 13
 foreach($value in 'ખર્ચ सेवा','Indirect Expenses','general'){Write-ReaChars $value;Invoke-ReaKey 9}
 Save-ReaFrame multilingual
 Invoke-ReaClick 386 805
 foreach($k in 116,117,115,118){
 Invoke-ReaKey $k
 if($k -ne 117){Invoke-ReaKey 221}
 Write-ReaChars $(if($k -eq 118){'Payable'}else{'Cash'})
 Invoke-ReaKey 13
 Write-ReaChars $(if($k -eq 118){'8.76'}else{'10.01'})
 Invoke-ReaKey 13
 Write-ReaChars $(if($k -eq 115){'Bank'}else{'Wages'})
 Invoke-ReaKey 13
 Write-ReaChars '4.51'
 Invoke-ReaKey 13
 Write-ReaChars $(if($k -eq 115){'Bank'}else{'Basic'})
 Invoke-ReaKey 13
 Write-ReaChars '5.50'
 Invoke-ReaKey 13
 if($k -eq 118){
 Write-ReaChars 'ખર્ચ'
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 }
 Write-ReaChars 'ચુકવણી परीक्षण'
 Save-ReaFrame "grid$k"
 Invoke-ReaClick 536 804
 Save-ReaFrame "book$k"
 if($k -eq 116){
 Invoke-ReaKey 13
 Save-ReaFrame gridEdit
 Invoke-ReaClick 955 268
 Write-ReaChars '5.51'
 Invoke-ReaKey 305
 Write-ReaChars 'split correction'
 Invoke-ReaKey 200
 Save-ReaFrame mismatch
 Invoke-ReaKey 320
 Invoke-ReaKey 123
 Save-ReaFrame multi
 Invoke-ReaKey 200
 Save-ReaFrame gridChanged
 }
 }
 foreach($k in 120,119,207){
 Invoke-ReaKey $k
 Invoke-ReaKey 222
 for($i=0;$i -lt 2;$i++){
 if($i -eq 0){Invoke-ReaKey 13;if($k -ne 207){Invoke-ReaKey 13}}
 else{Invoke-ReaKey 45}
 Invoke-ReaKey 13
 if($k -eq 207){if($i){Write-ReaChars 'Wages'};Invoke-ReaKey 13}
 Write-ReaChars '1'
 Invoke-ReaKey 13
 if($k -eq 207){Write-ReaChars '1';Invoke-ReaKey 13}
 Write-ReaChars $(if($i){'11'}else{'10'})
 if($i -and $k -ne 207){Invoke-ReaKey 301;Write-ReaChars 'Wages';Invoke-ReaKey 13}
 }
 Invoke-ReaKey 123
 Save-ReaFrame "line$k"
 Invoke-ReaKey 200
 Invoke-ReaKey 200
 Save-ReaFrame "book$k"
 }
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 if(!$proc.WaitForExit(5000)){throw 'Window did not close'}
 $wb=(& "$Folder\ot.exe" daybook|Out-String|ConvertFrom-Json)
 foreach($v in ($wb.docs|Where-Object {!$_.imported})){
 Write-Output "$($v.type) $($v.revision) $($v.lines.ledger) $($v.lines.amount) $($v.note)"
 if($v.type -eq 'Journal'){
 if($v.lines.Count -ne 4 -or $v.lines[3].ledger -ne 'ખર્ચ सेवा' -or $v.lines[3].side -ne 'credit' -or $v.lines[0].amount -ne '876'){throw 'Journal split or ledger name mismatch'}
 continue
 }
 if($v.lines.Count -ne 3){throw 'Expected three postings'}
 if($v.type -eq 'Payment' -and ($v.revision -ne 2 -or $v.lines[0].amount -ne '1002' -or $v.note -ne 'ચુકવણી परीक्षण')){throw 'Alteration or Unicode mismatch'}
 if($v.type -in 'Sales','Purchase','Payroll' -and ($v.lines[2].ledger -ne 'REA Wages' -or $v.lines[2].amount -ne '1100')){throw 'Line ledger mismatch'}
 if($v.type -eq 'Payroll' -and $v.splits.Count -ne 2){throw 'Payroll allocation mismatch'}
 }
 if(($wb.docs|Where-Object {!$_.imported}).Count -ne 7){throw 'Expected seven local vouchers'}
 if($wb.docs.Count -ne 14){throw 'Expected seven new vouchers'}
 Write-Output 'PASS multi-ledger Windows'
} finally {
 if(!$proc.HasExited){$proc.Kill()}
 [void][REAWindow]::SetThreadDpiAwarenessContext($old)
 Remove-Item Env:OT_REA_RUN
}