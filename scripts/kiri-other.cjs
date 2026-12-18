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
 const kinds=['Credit Note','Debit Note','Memorandum','Reversing Journal','Receipt Note','Delivery Note','Rejections In','Rejections Out','Material In','Material Out','Stock Journal','Physical Stock','Sales Order','Purchase Order','Job Work In Order','Job Work Out Order','Attendance']
 const stock={name:'REA Widget',unit:'REApc',location:'Main Location',batch:'',value:'6',qty:'1'}
 const saved=[]
 const postings=[{ledger_id:9,side:'credit',amount:'2'},{ledger_id:5,side:'debit',amount:'2'}]
 const reject=(cmd,re)=>assert.throws(()=>run(cmd),e=>re.test(String(e.stderr)))
 const initial=read('daybook')
 for(const [i,kind] of kinds.entries()){
 const voucher={date,reference:kind==='Reversing Journal'?'2026-06-30':'REA',narration:'test'}
 if(i<4)voucher.postings=postings
 else if(i===10)voucher.rows=[{...stock,direction:'Out'},{...stock,location:'East',direction:'In'}]
 else if(i===11)voucher.rows=[{...stock,qty:'6'}]
 else if(i===16)voucher.rows=[{name:'REA A',unit:'Present',qty:'1'}]
 else voucher.rows=[stock]
 const cmd={op:'other',kind,voucher}
 const a=run(cmd)
 assert.equal(a.code,'1')
 assert.equal(a.status,[2,3].includes(i)?'optional':'posted')
 const edit={...cmd,id:a.id,revision:1,reason:'test adjustment',voucher:{...voucher,narration:'changed'}}
 const b=run(edit)
 assert.equal(b.revision,2)
 assert.equal(b.code,a.code)
 saved.push({...edit,revision:2,cancel:true})
 console.log('PASS create + alter',kind)
 }
 const changed=read('daybook')
 assert.equal(changed.stock[0].qty,7)
 assert.equal(changed.docs.length,24)
 reject({...saved[4]},/Physical Stock/)
 reject({...saved[0],revision:1},/Reopen/)
 reject({op:'other',kind:'Delivery Note',voucher:{date,rows:[{...stock,qty:'10000'}]}},/Stock issue/)
 for(const cmd of saved.reverse()){
 const a=run(cmd)
 assert.equal(a.status,'cancelled')
 assert.equal(a.code,'1')
 }
 assert.deepEqual(read('daybook').stock,initial.stock)
 const journal=initial.docs.find(v=>v.type==='Journal')
 const replacement=journal.lines.map((l,i)=>({ledger_id:l.ledger_id,side:l.side,amount:'50',allocations:journal.splits.filter(s=>s.owner===i+1).map(s=>({category:s.detail,centre:s.label,amount:(Number(s.amount)/100).toFixed(2)}))}))
 const credit=replacement.find(l=>l.side==='credit')
 credit.amount='30'
 replacement.push({ledger_id:3,amount:'20',side:'credit'})
 const change={date:journal.date,reference:'REA',guid:journal.guid,expected_revision:journal.revision,action:'alter',note:'journal split',reason:'test split',lines:[],items:[],replacement}
 const post=change=>run({op:'source-change',id:journal.id,change})
 const updated=post(change)
 const j=read('daybook').docs.find(v=>v.id===journal.id)
 assert.deepEqual(j.splits,journal.splits)
 assert.equal(j.lines.length,3)
 assert.equal(j.guid,journal.guid)
 post({...change,action:'restore',expected_revision:updated.revision,replacement:null})
 const restored=read('daybook').docs.find(v=>v.id===journal.id)
 assert.deepEqual(restored.lines,journal.lines)
 assert.deepEqual(restored.splits,journal.splits)
 const sale=initial.docs.find(d=>d.type==='Sales')
 const stockSplit={op:'reallocate',id:sale.id,guid:sale.guid,revision:sale.revision,stock:true,reason:'stock split',rows:[{...stock,item:stock.name,qty:'5',amount:'50'},{...stock,item:stock.name,qty:'7',amount:'70'}]}
 reject({...stockSplit,rows:stockSplit.rows.slice(0,1)},/Keep the quantity/)
 run(stockSplit)
 const payroll=initial.docs.find(d=>d.type==='Payroll')
 const cost={owner:String(payroll.splits[0].owner),category:payroll.splits[0].detail,centre:'REA Person',amount:'5'}
 run({op:'reallocate',id:payroll.id,guid:payroll.guid,revision:payroll.revision,stock:false,reason:'payroll split',rows:[cost,{...cost,centre:'REA Person 2'}]})
 const book=read('daybook')
 for(const old of [sale,payroll]){
 const v=book.docs.find(d=>d.id===old.id)
 assert.equal(v.splits.length,2)
 assert.deepEqual(v.lines,old.lines)
 assert.equal(v.guid,old.guid)
 }
 assert.deepEqual(book.stock,initial.stock)
 console.log('PASS stock and employee reallocation')
 console.log('PASS cancellations, rollback, count guard, stale revision, imported cost split and restoration')
}finally{docker('rm','-f',id)}
