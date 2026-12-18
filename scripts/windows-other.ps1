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
 Save-ReaFrame otherCompany
 $timer.Stop()
 Invoke-ReaKey 13
 Save-ReaFrame otherGateway


 function Add-ReaFields([string[]]$values){
 foreach($v in $values){if($v){Write-ReaChars $v};Invoke-ReaKey 9}
 }
 Invoke-ReaKey 75
 Save-ReaFrame beforeImport
 Invoke-ReaClick 890 805
 Invoke-ReaKey 321
 Write-ReaChars '140.60'
 Invoke-ReaKey 45
 Write-ReaChars 'Bank'
 Invoke-ReaKey 13
 Write-ReaChars '1'
 Invoke-ReaKey 305
 Write-ReaChars 'Split cash and bank'
 Save-ReaFrame importedGrid
 Invoke-ReaKey 200
 Save-ReaFrame afterImport
 Invoke-ReaClick 1110 805
 Add-ReaFields @('Split 12 units','','','','','5','50')
 Invoke-ReaKey 45
 Add-ReaFields @('','','7','70')
 Save-ReaFrame stockSplit5
 Invoke-ReaKey 200
 Save-ReaFrame stockRevised
 Invoke-ReaKey 40
 Invoke-ReaClick 1110 805
 Add-ReaFields @('Split payroll','','','','6')
 Invoke-ReaKey 45
 Add-ReaFields @('REA new employee','4')
 Save-ReaFrame employeeSplit5
 Invoke-ReaKey 200
 Save-ReaFrame employeeRevised
 Invoke-ReaKey 27
 for($i=0;$i -le 16;$i++){
 Invoke-ReaKey 121
 Invoke-ReaKey 36
 $target=@(1,2,8,9,14,10,15,16,11,12,17,13,21,20,18,19,22)[$i]
 for($j=0;$j -lt $target;$j++){Invoke-ReaKey 40}
 if($i -eq 0){Save-ReaFrame otherPicker}
 Invoke-ReaKey 13
 if($i -lt 4){
 if($i -eq 3){Write-ReaChars '2026-05-31';Invoke-ReaKey 200}
 Write-ReaChars 'Payable';Invoke-ReaKey 13;Write-ReaChars '5';Invoke-ReaKey 13
 Write-ReaChars 'Wages';Invoke-ReaKey 13;Write-ReaChars '5'
 }else{
 Add-ReaFields @('REA Test','','','','')
 if($i -eq 16){Add-ReaFields @('REA Worker','Present','1')}
 else{
 Add-ReaFields @('REA Widget','REApc',$(if($i -eq 11){'6'}else{'1'}),'','','6')
 if($i -eq 10){
 Invoke-ReaKey 45
 Add-ReaFields @('REA Widget','REApc','1','East','','6')
 }
 }
 }
 Save-ReaFrame "other$i"
 Invoke-ReaKey 200
 Save-ReaFrame "after$i"
 if($i -eq 0 -or $i -eq 16){
 Invoke-ReaKey 13
 if($i -eq 0){Invoke-ReaKey 305}else{Invoke-ReaKey 9;Invoke-ReaKey 9}
 Write-ReaChars 'REA revision'
 Invoke-ReaKey 200
 Save-ReaFrame "changed$i"
 Send-ReaMessage 260 88
 Write-ReaChars 'REA cancel'
 Invoke-ReaKey 200
 Save-ReaFrame "cancelled$i"
 }
 Invoke-ReaKey 27
 }
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 if(!$proc.WaitForExit(5000)){throw 'Window did not close'}
 $wb=(& "$Folder\ot.exe" daybook|Out-String|ConvertFrom-Json)
 $sale=$wb.docs|Where-Object {$_.type -eq 'Sales'}
 $new=$wb.docs|Where-Object {!$_.imported}
 $new|Format-Table type,status,code
 if($sale.lines.Count -ne 4 -or $sale.guid -ne '536aa44f-e7a6-49c1-9e15-6539feae0225-00000006' -or $sale.revision -ne 3 -or $sale.code -ne '1' -or $sale.lines[3].ledger -ne 'Bank' -or $sale.splits[0].milli -ne -5000 -or $sale.splits[1].milli -ne -7000 -or ($wb.docs|Where-Object type -eq Payroll).splits.Count -ne 2){throw 'Imported voucher split failed'}
 if(($new|Where-Object {$_.status -eq 'cancelled' -and $_.revision -eq 3}).Count -ne 2){throw 'Alter or cancel mismatch'}
 if($new.Count -ne 17 -or ($new.type|Sort-Object -Unique).Count -ne 17 -or ($new|Where-Object status -eq optional).Count -ne 2 -or $wb.stock[0].qty -ne 7){throw 'New voucher mismatch'}
 Write-Output 'PASS all 17 additional types, imported split, amounts and stock'
} finally {
 if(!$proc.HasExited){$proc.Kill()}
 [void][REAWindow]::SetThreadDpiAwarenessContext($old)
 Remove-Item Env:OT_REA_RUN
}