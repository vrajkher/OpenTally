use crate::store::{Store,StoreError,Audit,PostingSide,ensure_open,ensure_unmatched,read_revision,save_revision,validated_date,validated_text,required_text,request_key,parse_amount};
use duckdb::params;
use serde::Deserialize;
use serde_json::{Value,json};
type Result<T>=std::result::Result<T,StoreError>;
#[derive(Deserialize)]
pub struct Change {
    company:String, guid:String, expected_revision:i32, request_id:String,
    action:String, date:String, note:String, reference:String, actor:String, reason:String,
    replacement:Option<Vec<crate::store::NewPosting>>, lines:Vec<Line>, items:Vec<Item>, number:Option<String>, series:Option<String>,
}
#[derive(Deserialize)]
struct Line {ledger_id:i64, amount:String, allocations:Vec<String>}
#[derive(Deserialize)]
struct Item { qty:String, amount:String }
fn invalid(s:&str)->StoreError {StoreError::Invalid(s.into())}

impl Store {
    pub fn change_source(&mut self,id:i64,input:Change)->Result<Value>{
        let tx=self.connection.transaction()?;
        let (version,guid,status,kind,company):(i32,String,String,String,String)=tx.query_row(
            "SELECT revision,vi.guid,status,kind,company_name FROM current_vouchers JOIN voucher_identity vi ON vi.voucher_id=current_vouchers.id,book_settings b
             WHERE current_vouchers.id=? AND b.id=1 AND NOT EXISTS (SELECT 1 FROM entry_forms ef WHERE ef.voucher_id=current_vouchers.id AND ef.revision=current_vouchers.revision)",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
        if input.company!=company || guid.is_empty() || guid!=input.guid || input.expected_revision!=version || (status=="cancelled" && input.action!="restore") {
            return Err(StoreError::Conflict("Company or voucher changed. Reopen Day Book.".into()))
        }
        let key=request_key(&input.request_id)?;
        let duplicate=input.action=="duplicate";
        let cancelling=input.action=="cancel";
        if !matches!(input.action.as_str(),"alter"|"optional"|"cancel"|"duplicate"|"restore") {return Err(invalid("Choose an action"))}
        let actor=required_text(&input.actor,"Operator",100)?;
        let reason=required_text(&input.reason,"Reason",500)?;
        let mut doc=read_revision(&tx,id,version)?;
        if !duplicate {ensure_open(&tx,&doc.date)?;ensure_unmatched(&tx,id,version)?;}
        if input.action=="restore" {
            let original:Option<i32>=tx.query_row("SELECT max(r.revision) FROM voucher_revisions r JOIN current_vouchers v ON v.id=r.voucher_id
                WHERE v.id=? AND v.source_guid IS NOT NULL AND v.action='source override' AND r.action IN ('imported','reimported')",
                [id],|r|r.get(0))?;
            let source=original.ok_or_else(||invalid("No source override to reconcile"))?;
            let original=read_revision(&tx,id,source)?;
            ensure_open(&tx,&original.date)?;
            crate::series::check_move(&tx,id,&original.type_name,&original.series,&original.code,&original.date)?;
            let rev=version+1;
            save_revision(&tx,id,rev,Some(&key),&original,Audit{actor,action:"restored",reason})?;
            tx.execute("INSERT INTO inventory_lines SELECT voucher_id,?,ordinal,item,unit,qty,value_paise
                FROM inventory_lines WHERE voucher_id=? AND revision=?",params![rev,id,source])?;
            crate::workbook::inventory(&tx,"9999-12-31")?;
            tx.commit()?;
            return Ok(json!({"id":id,"revision":rev,"code":original.code,"status":original.status,"date":original.date}))
        }
        let mut items=Vec::new();
        if cancelling {
            doc.postings.clear();
            doc.status="cancelled".into();
        }else{
            doc.date=validated_date(&input.date)?.into();
            doc.status=if input.action=="optional"{"optional"}else{"posted"}.into();
            doc.reference=validated_text(&input.reference,"Reference",100)?.into();
            doc.narration=validated_text(&input.note,"Narration",500)?.into();
            if let Some(replacement)=input.replacement {
                if input.action!="alter" || doc.source_revision.is_none() || !input.lines.is_empty(){return Err(invalid("Choose an imported voucher for ledger alteration"))}
                let ty=match doc.type_name.as_str(){
                    "Payment"=>crate::store::VoucherKind::Payment,"Receipt"=>crate::store::VoucherKind::Receipt,"Contra"=>crate::store::VoucherKind::Contra,
                    "Journal"|"Payroll"|"Sales"|"Purchase"=>crate::store::VoucherKind::Journal,_=>return Err(invalid("Unsupported imported type"))
                };
                let (cash,postings)=crate::store::prepare_compound(&tx,ty,replacement)?;
                if postings.iter().all(|p|p.ledger_id==postings[0].ledger_id){return Err(invalid("Use distinct ledgers"))}
                // Never lose or reassign an imported cost split to the opposite side.
                let allocations=|lines:&[crate::store::Posting]|{
                    let mut a:Vec<_>=lines.iter().flat_map(|p|p.allocations.iter().map(move |s|(p.side==PostingSide::Debit,s.category.clone(),s.centre.clone(),s.amount))).collect();
                    a.sort();a
                };
                if allocations(&doc.postings)!=allocations(&postings){return Err(invalid("Keep allocated lines and their sides. Edit amounts in the allocation form."))}
                doc.cash_ledger_id=cash;
                doc.postings=postings;
            }else{
            if doc.postings.len()!=input.lines.len(){return Err(invalid("Posting count changed"))}
            for (p,l) in doc.postings.iter_mut().zip(&input.lines) {
                let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM ledgers a JOIN ledgers b ON a.kind=b.kind WHERE a.id=? AND b.id=?)",
                    params![p.ledger_id,l.ledger_id],|r|r.get(0))?;
                if !valid{return Err(invalid("Choose an existing ledger of the same kind"))}
                if doc.cash_ledger_id==Some(p.ledger_id){doc.cash_ledger_id=Some(l.ledger_id)}
                p.ledger_id=l.ledger_id;
                p.amount=parse_amount(&l.amount)?;
                if p.allocations.len()!=l.allocations.len(){return Err(invalid("Allocation count changed"))}
                for (split,amount) in p.allocations.iter_mut().zip(&l.allocations){split.amount=parse_amount(amount)?;}
            }
            }
            let mut stmt=tx.prepare("SELECT item,unit,milli,location_name,batch FROM stock_moves WHERE voucher_id=? AND revision=? ORDER BY ordinal")?;
            let mut rows=stmt.query(params![id,version])?;
            let mut base=0i128;
            while let Some(row)=rows.next()?{
                let line=input.items.get(items.len()).ok_or_else(||invalid("Enter stock quantities and amounts"))?;
                let qty=crate::entry::quantity(&line.qty)? * row.get::<_,i64>(2)?.signum();
                let amount=parse_amount(&line.amount)?;
                base+=i128::from(amount);
                items.push((row.get::<_,String>(0)?,row.get::<_,String>(1)?,qty,row.get::<_,String>(3)?,row.get::<_,String>(4)?,amount));
            }
            if items.len()!=input.items.len(){return Err(invalid("Incorrect stock item count"))}
            if base>0 {
                let mut posted=0i128;
                for p in &doc.postings{
                    let group:String=tx.query_row("SELECT coalesce(max(g.name),'') FROM ledger_groups l JOIN account_groups g ON g.id=l.group_id WHERE ledger_id=?",[p.ledger_id],|r|r.get(0))?;
                    if matches!((group.as_str(),p.side),("Sales Accounts",PostingSide::Credit)|("Purchase Accounts",PostingSide::Debit)){posted+=i128::from(p.amount)}
                }
                if posted!=base{return Err(invalid("Stock line values must match the sales or purchase ledger before tax"))}
            }
        }
        ensure_open(&tx,&doc.date)?;
        let (target,rev)=if duplicate{
            doc.source_revision=None;
            if input.series.is_some() || crate::series::rule(&tx,&doc.type_name,None)?.is_some(){
                (doc.code,doc.series)=crate::series::allocate(&tx,&doc.type_name,&doc.date,input.number.as_deref(),false,input.series.as_deref())?;
            }else{
                let n:i64=tx.query_row("SELECT coalesce(max(try_cast(code AS BIGINT)),0)+1 FROM current_vouchers WHERE type_name=?",
                    [&doc.type_name],|r|r.get(0))?;
                doc.code=n.to_string();
            }
            let new_id:i64=tx.query_row("INSERT INTO book_vouchers(kind,local_number) SELECT ?,coalesce(max(local_number),0)+1 FROM book_vouchers WHERE kind=? RETURNING id",params![kind,kind],|r|r.get(0))?;
            (new_id,1)
        }else{
            crate::series::check_move(&tx,id,&doc.type_name,&doc.series,&doc.code,&doc.date)?;
            (id,version+1)
        };
        save_revision(&tx,target,rev,Some(&key),&doc,Audit{actor,action:if duplicate{"duplicated"}else{"source override"},reason})?;
        for (i,(item,unit,qty,location,batch,amount)) in items.into_iter().enumerate(){
            tx.execute("INSERT INTO trade_items VALUES (?,?,?,?,?,?,?,?,?)",params![target,rev,i as i32,item,unit,location,batch,qty,amount])?;
        }
        crate::workbook::inventory(&tx,"9999-12-31")?;
        tx.commit()?;
        Ok(json!({"id":target,"revision":rev,"code":doc.code,"status":doc.status}))
    }
}
