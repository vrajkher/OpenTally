// Isolated REA image, no host mounts, network or published ports.
const {execFileSync}=require('node:child_process'), assert=require('node:assert/strict')
const docker=(...args)=>execFileSync('docker',['--context','kiri',...args],{encoding:'utf8'}).trim()
const id=docker('create','--network','none','-e','OT_REA_RUN=multi','--entrypoint','sleep','opentally-rea:desktop-core','240')
try {
 docker('cp','fixtures/book100000.json',id+':/usr/local/bin/book100000.json')
 docker('start',id)
 const read=(...args)=>JSON.parse(docker('exec',id,'ot',...args))
 function run(cmd){
 execFileSync('docker',['--context','kiri','exec','-i',id,'sh','-c','cat >/tmp/test.json'],{input:JSON.stringify({v:1,company:'100000',...cmd})})
 return read('request','/tmp/test.json')
 }
 const date='2026-05-01'
 assert.equal(read('daybook').docs.length,7)

 const posting=(ledger_id,side,amount)=>({ledger_id,side,amount:String(amount)})

 const cmds=[]
 for(const kind of ['payment','receipt','contra','journal']){
 const count=kind==='journal'?99:100,dr=kind==='receipt'
 const postings=[posting(1,dr?'debit':'credit',count),...Array.from({length:count},()=>posting(kind==='contra'?2:9,dr?'credit':'debit',1))]
 run({op:'save',voucher:{kind,date,postings}})
 }

 const hundred=fn=>Array.from({length:100},(_,i)=>fn(i))
 for(const kind of ['Credit Note','Debit Note','Memorandum','Reversing Journal','EPF PAYMENT','GJ 360','GJ 60','NONM NHM Payment','NON NHM Receipt','Reclaim','SNA','SNA Receipt']){
 const dr=kind.endsWith('Receipt')
 const postings=[posting(1,dr?'debit':'credit',99),...Array.from({length:99},()=>posting(9,dr?'credit':'debit',1))]
 run({op:'other',kind,voucher:{date,reference:'2026-06-30',postings}})
 }
 for(const kind of ['Purchase','Sales','Payroll']){
 const account={Purchase:7,Sales:6,Payroll:4}[kind]
 const rows=hundred(i=>({name:(kind==='Payroll'?'Employee ':'Item ')+i,unit:'REApc',location:'Main Location',batch:'',qty:'1',rate:'5',divisor:'1',account}))
 run({op:'entry',form:{company:'REA TEST ONLY 20261217',commit:true,cancel:false,kind,date,reference:'',note:'',party:1,account,percent:'0',rows,actor:'REA test',reason:''}})
 }
 for(const kind of ['Receipt Note','Delivery Note','Rejections In','Rejections Out','Material In','Material Out','Stock Journal','Sales Order','Purchase Order','Job Work In Order','Job Work Out Order','Attendance','Physical Stock']){
 const rows=hundred(i=>({name:kind==='Attendance'?'Employee '+i:'Item '+(kind==='Stock Journal'?i%50:i),unit:'REApc',location:kind==='Stock Journal'&&i>=50?'East':'Main Location',batch:'',qty:kind==='Receipt Note'?'3':'1',value:'5',direction:i>=50?'In':'Out'}))
 run({op:'other',kind,voucher:{date,rows}})
 }
 const saved=read('daybook').docs.filter(d=>!d.imported)
 assert.equal(new Set(saved.map(d=>d.type)).size,32)
 for(const d of saved){
 const count=d.form?JSON.parse(d.form).rows.length:d.lines.length
 assert.ok(count>=100,d.type+': '+count)
 console.log(d.type,count)
 }
 console.log('PASS all 32 voucher types')
}finally{docker('rm','-f',id)}
