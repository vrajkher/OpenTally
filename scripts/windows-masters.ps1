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
 Save-ReaFrame company
 $timer.Stop()
 Invoke-ReaKey 13
 Save-ReaFrame gateway

 function Set-ReaFields([string[]]$values){
 foreach($v in $values){if($v){Write-ReaChars $v};Invoke-ReaKey 9}
 }
 function Save-ReaSetup([string]$name){
 Save-ReaFrame $name
 Invoke-ReaClick 386 805
 Save-ReaFrame "$name-done"
 }
 function New-ReaMaster([int]$n,[string]$name,[string[]]$values){
 Invoke-ReaKey 67
 for($i=0;$i -lt $n;$i++){Invoke-ReaKey 40}
 Invoke-ReaKey 13
 Set-ReaFields $values
 Save-ReaSetup $name
 }
 Invoke-ReaKey 67
 Save-ReaFrame createList
 Invoke-ReaKey 27
 New-ReaMaster 0 group @('M3 Costs','Indirect Expenses')
 New-ReaMaster 1 ledger @('M3 Fees','M3 Costs','general')
 New-ReaMaster 1 cgst @('M3 CGST','Duties & Taxes','general')
 New-ReaMaster 1 sgst @('M3 SGST','Duties & Taxes','general')
 New-ReaMaster 3 unit @('Boxes')
 New-ReaMaster 4 godown @('East')
 New-ReaMaster 5 item @('M3 Goods','Boxes','East','5')
 New-ReaMaster 6 employee @('M3 Employee')
 New-ReaMaster 7 payHead @('M3 Salary')
 New-ReaMaster 2 retail @('Sales','Retail','automatic','1','3','R-{MM}-','A','month')
 New-ReaMaster 2 online @('Sales','Online','automatic','1','3','O-','','year')
 New-ReaMaster 2 manual @('Receipt','Manual','manual')
 New-ReaMaster 8 salesProfile @('M3 Local','','','18','domestic','24','24','REA IGST','M3 CGST','M3 SGST','1','REA Payable','0','0')
 New-ReaMaster 9 purchaseProfile @('M3 Purchase','','','18','domestic','24','27','REA IGST','','','2','REA Payable')
 New-ReaMaster 10 payrollProfile @('M3 Payroll','','','10','REA Payable','0','40','1','REA Payable','','','12','REA Payable','0','40','M3 Fees')
 Invoke-ReaKey 77
 Save-ReaFrame masters
 Invoke-ReaKey 27
 Invoke-ReaKey 117
 Invoke-ReaKey 217
 Set-ReaFields @('Manual','RCPT-01')
 Save-ReaSetup receiptSeries
 Write-ReaChars 'Cash'
 Invoke-ReaKey 13
 Write-ReaChars '7.12'
 Invoke-ReaKey 13
 Write-ReaChars 'Capital'
 Invoke-ReaKey 13
 Write-ReaChars '7.12'
 Save-ReaFrame manualPosted
 Invoke-ReaKey 200
 Save-ReaFrame receiptSaved
 foreach($kind in 'purchase','retail','online','retail2','payroll'){
 if($kind -eq 'purchase'){Invoke-ReaKey 120;Invoke-ReaKey 222}
 elseif($kind -eq 'payroll'){Invoke-ReaKey 207;Invoke-ReaKey 222}
 else{
 Invoke-ReaKey 119
 Invoke-ReaKey 222
 Invoke-ReaKey 217
 if($kind -eq 'online'){Write-ReaChars 'Online'}else{Write-ReaChars 'Retail'}
 Invoke-ReaKey 13
 Save-ReaSetup "$kind-series"
 }
 Invoke-ReaKey 122
 Invoke-ReaKey 13
 Save-ReaSetup "$kind-profile"
 Invoke-ReaKey 13
 if($kind -eq 'payroll'){
 Write-ReaChars 'M3 Employee'
 Invoke-ReaKey 13
 Write-ReaChars 'M3 Salary'
 Invoke-ReaKey 13
 Set-ReaFields @('15','30','100')
 }else{
 Invoke-ReaKey 13
 if($kind -eq 'purchase'){Write-ReaChars 'M3 Goods'}else{Write-ReaChars 'REA Widget'}
 Invoke-ReaKey 13
 Set-ReaFields @('1','20')
 }
 Invoke-ReaKey 123
 Save-ReaFrame "$kind-taxpreview"
 Invoke-ReaClick 368 805
 Save-ReaFrame "$kind-postings"
 Invoke-ReaKey 200
 Save-ReaFrame "$kind-saved"
 }
 Invoke-ReaKey 27
 Invoke-ReaKey 74
 Save-ReaFrame statutoryRegister
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 if(!$proc.WaitForExit(3000)){throw 'Unexpected open form'}
 $wb=(& "$Folder\ot.exe" daybook|Out-String|ConvertFrom-Json)
 $masters=(& "$Folder\ot.exe" catalog|Out-String|ConvertFrom-Json)
 $wb.docs|Select-Object type,code,series,revision|Format-Table
 if($wb.docs.Count -ne 13 -or $masters.Count -ne 8){throw "Records $($wb.docs.Count) and masters $($masters.Count)"}
 foreach($code in 'R-05-001A','O-001','R-05-002A','RCPT-01'){
 if(!($wb.docs|Where-Object {$_.code -eq $code})){throw "Missing $code"}
 }
 foreach($v in $wb.docs|Where-Object {$_.calculation}){
 $expect=@{Sales='2380';Purchase='2060';Payroll='4550'}[$v.type]
 if($v.lines[0].amount -ne $expect){throw "Incorrect $($v.type) net amount"}
 }
 if(($wb.docs|Where-Object {$_.calculation}).Count -ne 5){throw "Missing calculation snapshots"}
 Write-Output 'PASS master creation, multiple series, manual receipt, item GST, split tax, TCS, TDS, payroll, restart'
} finally {
 if(!$proc.HasExited){$proc.Kill()}
 [void][REAWindow]::SetThreadDpiAwarenessContext($old)
 Remove-Item Env:OT_REA_RUN
}