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
 Invoke-ReaKey 83
 Save-ReaFrame average
 Invoke-ReaKey 119
 Save-ReaFrame fifo
 Invoke-ReaKey 27
 Invoke-ReaKey 66
 Save-ReaFrame balance
 Invoke-ReaKey 27
 Invoke-ReaKey 80
 Save-ReaFrame profit
 Invoke-ReaKey 27
 Invoke-ReaKey 72
 Save-ReaFrame chart
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Save-ReaFrame ledger
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 Invoke-ReaKey 87
 Save-ReaFrame payregister
 Invoke-ReaKey 27
 Invoke-ReaKey 75
 Save-ReaFrame daybook
 Invoke-ReaKey 13
 Write-ReaChars '153.40'
 Invoke-ReaKey 13
 Write-ReaChars '23.40'
 Invoke-ReaKey 13
 Write-ReaChars '130'
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Write-ReaChars '130'
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Write-ReaChars 'REA corrected imported sale'
 Save-ReaFrame sourceSale
 Invoke-ReaClick 216 804
 Save-ReaFrame saleChanged
 Invoke-ReaKey 121
 Write-ReaChars 'Restore test baseline'
 Save-ReaFrame restoreSale
 Invoke-ReaClick 216 804
 Save-ReaFrame saleRestored
 Invoke-ReaKey 40
 Invoke-ReaKey 13
 Write-ReaChars '12'
 Invoke-ReaKey 13
 Write-ReaChars '12'
 Invoke-ReaKey 13
 Write-ReaChars '12'
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Write-ReaChars 'Salary allocation test'
 Save-ReaFrame sourcePayroll
 Invoke-ReaClick 216 804
 Save-ReaFrame payChanged
 Invoke-ReaKey 121
 Write-ReaChars 'Restore payroll'
 Save-ReaFrame restorePayroll
 Invoke-ReaClick 216 804
 Save-ReaFrame payRestored
 Send-ReaMessage 260 113
 Invoke-ReaKey 36
 Invoke-ReaKey 40
 Invoke-ReaKey 40
 Invoke-ReaKey 13
 foreach($n in '55','55','30','25'){Write-ReaChars $n;Invoke-ReaKey 13}
 Invoke-ReaKey 13
 Write-ReaChars 'Change REA cost allocation'
 Save-ReaFrame costSplit
 Invoke-ReaClick 216 804
 Save-ReaFrame costChanged
 Invoke-ReaKey 121
 Write-ReaChars 'Restore original split'
 Save-ReaFrame costRestore
 Invoke-ReaClick 216 804
 Invoke-ReaKey 40
 Invoke-ReaKey 13
 foreach($n in '59','50','9','10','50'){Write-ReaChars $n;Invoke-ReaKey 13}
 Write-ReaChars 'Amended purchase narration'
 Invoke-ReaKey 13
 Write-ReaChars 'REA purchase correction'
 Save-ReaFrame purchaseEdit
 Invoke-ReaClick 216 804
 Save-ReaFrame purchaseChanged
 Invoke-ReaKey 121
 Write-ReaChars 'Restore original purchase'
 Save-ReaFrame purchaseRestore
 Invoke-ReaClick 216 804
 Invoke-ReaKey 36
 Invoke-ReaKey 13
 Invoke-ReaKey 320
 Invoke-ReaKey 13
 Write-ReaChars '235.56'
 Invoke-ReaKey 323
 Invoke-ReaKey 123
 Invoke-ReaKey 305
 Write-ReaChars 'REA amount correction'
 Save-ReaFrame imported
 Invoke-ReaKey 200
 Save-ReaFrame altered
 Invoke-ReaKey 27
 Invoke-ReaKey 84
 Save-ReaFrame trial
 Invoke-ReaKey 27
 function Add-TestPosting($dr,$amount,$cr){
 Write-ReaChars $dr
 Invoke-ReaKey 13
 Write-ReaChars $amount
 Invoke-ReaKey 13
 Write-ReaChars $cr
 Invoke-ReaKey 13
 }
 Invoke-ReaKey 116
 Save-ReaFrame payment
 Add-TestPosting 'Wages' '4.56' 'Cash'
 Invoke-ReaKey 13
 Write-ReaChars 'REA Windows payment'
 Save-ReaFrame preview
 Invoke-ReaKey 200
 Save-ReaFrame saved
 Invoke-ReaKey 115
 Add-TestPosting 'Bank' '1.20' 'Cash'
 Save-ReaFrame contra
 Invoke-ReaKey 200
 Invoke-ReaKey 118
 Add-TestPosting 'Payable' '2.34' 'Wages'
 Save-ReaFrame journal
 Invoke-ReaKey 200
 Save-ReaFrame posted
 Invoke-ReaKey 117
 Add-TestPosting 'Cash' '10.11' 'Capital'
 Save-ReaFrame receipt
 Invoke-ReaKey 200
 Send-ReaMessage 260 88
 Write-ReaChars 'REA cancellation'
 Save-ReaFrame cancel
 Invoke-ReaClick 461 374
 Save-ReaFrame cancelled
 Invoke-ReaKey 113
 Write-ReaChars '2026-05-01'
 Invoke-ReaKey 13
 foreach($k in 120,119){
 Invoke-ReaKey $k
 Invoke-ReaKey 222
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Write-ReaChars '2'
 Invoke-ReaKey 13
 Write-ReaChars '10'
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Write-ReaChars '18'
 Invoke-ReaKey 13
 Write-ReaChars 'IGST'
 Invoke-ReaKey 13
 Invoke-ReaKey 123
 Save-ReaFrame "entry$k"
 Invoke-ReaClick 355 805
 Invoke-ReaKey 200
 Save-ReaFrame "posted$k"
 }
 Invoke-ReaKey 13
 Write-ReaChars '1'
 Save-ReaFrame changeTrade
 Invoke-ReaClick 220 690
 Write-ReaChars 'REA revision'
 Invoke-ReaKey 123
 Save-ReaFrame revisedPreview
 Invoke-ReaClick 355 805
 Invoke-ReaKey 200
 Save-ReaFrame revised
 Invoke-ReaKey 207
 Invoke-ReaKey 222
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Invoke-ReaKey 13
 Write-ReaChars '15'
 Invoke-ReaKey 13
 Write-ReaChars '30'
 Invoke-ReaKey 13
 Write-ReaChars '100'
 Invoke-ReaKey 123
 Save-ReaFrame payroll
 Invoke-ReaClick 355 805
 Invoke-ReaKey 200
 Save-ReaFrame payrollSaved
 $proc.Refresh()
 Write-Output "Start through first frame $($timer.ElapsedMilliseconds) ms, working set $([math]::Round($proc.WorkingSet64/1MB,1)) MiB"
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 Invoke-ReaKey 27
 if(!$proc.HasExited){Invoke-ReaKey 27}
 if(!$proc.WaitForExit(5000)){throw 'Window did not close'}
 $wb=(& "$Folder\ot.exe" daybook|Out-String|ConvertFrom-Json)
 $receipt=$wb.docs|Where-Object {$_.type -eq 'Receipt' -and $_.code -eq '1'}
 $payment=$wb.docs|Where-Object {$_.type -eq 'Payment'}
 if($wb.docs.Count -ne 14 -or !($wb.docs|Where-Object {$_.type -eq "Receipt" -and $_.code -eq "3" -and $_.status -eq "cancelled" -and $_.lines.Count -eq 0}) -or !($wb.docs|Where-Object {$_.type -eq "Contra" -and $_.lines[0].amount -eq "120"}) -or !($wb.docs|Where-Object {$_.type -eq "Journal" -and $_.lines[0].amount -eq "234"}) -or $receipt.lines[0].amount -ne '23556' -or $receipt.guid -ne '536aa44f-e7a6-49c1-9e15-6539feae0225-00000001' -or $payment.lines[0].amount -ne '456'){throw 'Saved book mismatch'}
 foreach($kind in 'Sales','Payroll','Journal','Purchase'){
 $src=$wb.docs|Where-Object {$_.type -eq $kind -and $_.code -eq '1'}
 if($src.revision -ne 3 -or $src.action -ne 'restored'){throw "Failed to restore imported $kind"}
 }
 Write-Output 'PASS imported sale, purchase, allocated journal and payroll correction and source restoration'
 $sale=$wb.docs|Where-Object {$_.type -eq 'Sales' -and $_.code -eq '2'}
 $pay=$wb.docs|Where-Object {$_.type -eq 'Payroll' -and $_.code -eq '2'}
 if($sale.revision -ne 2 -or $sale.lines[0].amount -ne '1180' -or $pay.splits[0].amount -ne '5000' -or $wb.stock[0].qty -ne 9){throw 'Trade or payroll mismatch'}
 Write-Output 'PASS two inventory vouchers, 18% synthetic tax, alteration, allocation and prorated payroll'
 Write-Output 'PASS Windows native company, keyboard entry, receipt alteration, payment, contra, journal, receipt cancellation, close and CLI reopen'
} finally {
 if(!$proc.HasExited){$proc.Kill()}
 [void][REAWindow]::SetThreadDpiAwarenessContext($old)
 Remove-Item Env:OT_REA_RUN
}