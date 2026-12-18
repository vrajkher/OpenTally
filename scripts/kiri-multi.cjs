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
 for(const kind of ['payment','receipt','contra','journal']){
 const side=kind==='receipt'?'debit':'credit',opposite=side==='credit'?'debit':'credit'
 const postings=[[kind==='journal'?9:1,side,'10.01'],[kind==='contra'?2:4,opposite,'4.51'],[kind==='contra'?2:5,opposite,'5.50']].map(([ledger_id,side,amount])=>({ledger_id,side,amount}))
 run({op:'save',voucher:{kind,date,postings,narration:'ચુકવણી'}})
 }
 for(const kind of ['Purchase','Sales','Payroll']){
 const account={Purchase:7,Sales:6,Payroll:4}[kind]
 const rows=['10','11'].map((rate,i)=>({name:kind==='Payroll'?'REA Person '+i:'REA inventory',unit:'REApc',location:'Main Location',batch:'',qty:'1',rate,divisor:'1',account:i?5:account}))
 const form={company:'REA TEST ONLY 20261217',commit:true,cancel:false,kind,date,reference:'',note:'',party:1,account,percent:'0',rows,actor:'REA test',reason:''}
 const saved=run({op:'entry',form})
 rows[1].rate='12'
 run({op:'entry',form:{...form,id:saved.id,expected_revision:1,reason:'reprice second line'}})
 }
 const docs=read('daybook').docs.filter(v=>!v.imported)
 assert.equal(docs.length,7)
 for(const v of docs){
 assert.equal(v.lines.length,3)
 assert.equal(v.lines.reduce((sum,l)=>sum+(l.side==='debit'?1:-1)*Number(l.amount),0),0)
 if(v.form){
 assert.equal(v.revision,2)
 assert.equal(v.lines[2].ledger,'REA Wages')
 assert.equal(v.lines[2].amount,'1200')
 }else assert.equal(v.note,'ચુકવણી')
 console.log('PASS',v.type,v.lines.map(l=>l.ledger+' '+l.amount).join(', '))
 }
}finally{docker('rm','-f',id)}