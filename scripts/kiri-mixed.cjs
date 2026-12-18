// Isolated REA image, no host mounts, network or published ports.
const {execFileSync}=require('node:child_process'), assert=require('node:assert/strict')
const docker=(...args)=>execFileSync('docker',['--context','kiri',...args],{encoding:'utf8',maxBuffer:32*1024*1024}).trim()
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

 const pairs=(n,dr,cr)=>Array.from({length:n},(_,i)=>posting(i%2?cr:dr,i%2?'credit':'debit',1))
 const bad=pairs(2048,9,8)
 bad[2047].amount='0.99'
 assert.throws(()=>run({op:'save',voucher:{kind:'journal',date,postings:bad}}),/debit|credit|balance/i)
 assert.equal(read('daybook').docs.length,7)
 for(const kind of ['payment','receipt','contra','journal']){
 const postings=kind==='journal'?pairs(2048,9,8):kind==='receipt'?pairs(512,1,9):pairs(512,kind==='contra'?2:9,1)
 run({op:'save',voucher:{kind,date,postings}})
 }

 const itemRows=fn=>Array.from({length:256},(_,i)=>fn(i))
 for(const kind of ['Credit Note','Debit Note','Memorandum','Reversing Journal','EPF PAYMENT','GJ 360','GJ 60','NONM NHM Payment','NON NHM Receipt','Reclaim','SNA','SNA Receipt']){
 const dr=kind.endsWith('Receipt')
 const postings=dr?pairs(512,1,9):pairs(512,9,1)
 run({op:'other',kind,voucher:{date,reference:'2026-06-30',postings}})
 }
 for(const kind of ['Purchase','Sales','Payroll']){
 const ledger=run({op:'other',kind,voucher:{date,postings:pairs(512,9,1)}})
 run({op:'other',kind,id:ledger.id,revision:ledger.revision,reason:'REA change',voucher:{date,postings:pairs(512,1,9)}})
 const updated=read('daybook').docs.find(d=>d.id===ledger.id)
 assert.equal(updated.lines[0].side,'debit');assert.equal(updated.revision,2);assert.equal(updated.lines[0].ledger,'Cash')
 const account={Purchase:7,Sales:6,Payroll:4}[kind]
 const rows=itemRows(i=>({name:(kind==='Payroll'?'Employee ':'Item ')+i,unit:'REApc',location:'Main Location',batch:'',qty:'1',rate:'5',divisor:'1',account}))
 run({op:'entry',form:{company:'REA TEST ONLY 20261217',commit:true,cancel:false,kind,date,reference:'',note:'',party:1,account,percent:'0',rows,actor:'REA test',reason:''}})
 }
 for(const kind of ['Receipt Note','Delivery Note','Rejections In','Rejections Out','Material In','Material Out','Stock Journal','Sales Order','Purchase Order','Job Work In Order','Job Work Out Order','Attendance','Physical Stock']){
 const rows=itemRows(i=>({name:kind==='Attendance'?'Employee '+i:'Item '+(kind==='Stock Journal'?i%128:i),unit:'REApc',location:kind==='Stock Journal'&&i>=128?'East':'Main Location',batch:'',qty:kind==='Receipt Note'?'3':'1',value:'5',direction:i>=128?'In':'Out'}))
 run({op:'other',kind,voucher:{date,rows}})
 }
 const saved=read('daybook').docs.filter(d=>!d.imported)
 assert.equal(new Set(saved.map(d=>d.type)).size,32)
 for(const d of saved){
 const count=d.form?JSON.parse(d.form).rows.length:d.lines.length
 assert.equal(count,d.form?256:d.type==='Journal'?2048:512)
 if(!d.form)for(const side of ['debit','credit'])assert.equal(d.lines.filter(l=>l.side===side).length,count/2)
 console.log(d.type,count)
 }
 console.log('PASS all 32 voucher types')
}finally{docker('rm','-f',id)}
