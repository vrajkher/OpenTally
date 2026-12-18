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

 const kind='Journal',series='Default'
 run({op:'series',rule:{kind,series,mode:'automatic',prefix:'SNA',suffix:'',start:1,width:0,reset:'year'}})
 const cost=(centre,amount)=>({category:'Primary Cost Category',centre,amount})
 const postings=[[4,'89999',[cost('REA TEST EMPLOYEE','900'),cost('REA A','89099')]],[9,'89000'],[8,'800'],[5,'179799',[cost('REA A','179799')]]].map(([ledger_id,amount,allocations=[]],i)=>({ledger_id,amount,allocations,side:i===3?'credit':'debit'}))
 const voucher={kind:'journal',series,date,narration:'salary',postings}
 const invalid=structuredClone(voucher)
 invalid.postings[0].allocations[1].amount='89098'
 assert.throws(()=>run({op:'save',voucher:invalid}))
 assert.equal(read('daybook').docs.length,7)
 run({op:'save',voucher})
 const saved=read('daybook').docs.find(d=>!d.imported)
 assert.equal(saved.code,'SNA1')
 assert.equal(saved.note,'salary')
 assert.deepEqual(saved.lines.map(l=>Number(l.amount)),[8999900,8900000,80000,17979900])
 assert.deepEqual(saved.splits.map(a=>Number(a.amount)),[90000,8909900,17979900])
 assert.equal(run({op:'proposal',filter:{kind,date,series}}).number,'SNA2')
 console.log('PASS Kiri recorded journal, incomplete split rejection, numbering')
}finally{docker('rm','-f',id)}
