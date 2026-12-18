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

 for(const kind of ['EPF PAYMENT','GJ 360','GJ 60','NONM NHM Payment','NON NHM Receipt','Reclaim','SNA','SNA Receipt']){
 const receipt=kind.endsWith('Receipt')
 run({op:'other',kind,voucher:{date,postings:[{ledger_id:kind==='Reclaim'?9:1,amount:'1',side:receipt?'debit':'credit'}, {ledger_id:5,amount:'1',side:receipt?'credit':'debit'}]}})
 assert.equal(read('daybook').docs.filter(d=>d.type===kind).length,1)
 }
 const bank=read('ledgers').find(l=>l.name==='Bank')
 assert.equal(bank.group,null)
 run({op:'master',master:{kind:'Group',name:'Bank Accounts',under:'Current Assets'}})
 const update={op:'regroup',id:bank.id,previous:null,under:'Bank Accounts'}
 run(update)
 assert.equal(read('ledgers').find(l=>l.id===bank.id).group,update.under)
 assert.throws(()=>run(update),/reopen the ledger/)
 const wages=read('ledgers').find(l=>l.name==='REA Wages')
 run({op:'regroup',id:wages.id,previous:wages.group,under:'Indirect Expenses'})
 assert.equal(read('ledgers').find(l=>l.id===wages.id).group,'Indirect Expenses')
 console.log('PASS eight custom voucher types and ledger grouping')
}finally{docker('rm','-f',id)}
