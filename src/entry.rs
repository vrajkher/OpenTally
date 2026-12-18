use crate::store::{
    Allocation, Audit, Posting, PostingSide::{Credit, Debit}, Revision, Store, StoreError,
    ensure_open, ensure_unmatched, parse_amount, request_key, required_text, save_revision,
    validated_date, validated_text,
};
use duckdb::{OptionalExt, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

type Result<T> = std::result::Result<T, StoreError>;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    number:Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    series:Option<String>,
    #[serde(skip_serializing_if="Option::is_none")]
    profile:Option<crate::statutory::Profile>,
    company: String,
    request_id: String,
    commit: bool,
    id: Option<i64>,
    expected_revision: Option<i32>,
    cancel: bool,
    kind: String,
    date: String,
    reference: String,
    note: String,
    party: i64,
    account: i64,
    tax: Option<i64>,
    second: Option<i64>,
    percent: String,
    rows: Vec<Row>,
    actor: String,
    reason: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Row {
    #[serde(default,skip_serializing_if="Option::is_none")]
    account: Option<i64>,
    name: String,
    unit: String,
    location: String,
    batch: String,
    qty: String,
    rate: String,
    divisor: String,
    #[serde(default,skip_serializing_if="String::is_empty")]
    gst:String,
}

fn invalid(s: &str) -> StoreError { StoreError::Invalid(s.into()) }

pub(crate) fn quantity(s: &str) -> Result<i64> {
    let (a,b) = s.split_once('.').unwrap_or((s,""));
    if a.is_empty() || b.len()>3 || !a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit()) {
        return Err(invalid("Use a positive quantity with up to three decimal places."));
    }
    format!("{a}{b:0<3}").parse::<i64>().ok().filter(|n| *n>0)
        .ok_or_else(|| invalid("Invalid quantity."))
}

// Round at the line boundary, never in floating point.
fn product(a:i64, b:i64, divisor:i64) -> Result<i64> {
    i64::try_from((i128::from(a)*i128::from(b)+i128::from(divisor/2))/i128::from(divisor))
        .map_err(|_| invalid("Amount too large."))
}

impl Store {
    pub fn entry(&mut self, f:Form) -> Result<Value> {
        let tx = self.connection.transaction()?;
        let company:String = tx.query_row("SELECT company_name FROM book_settings WHERE id=1",[],|r|r.get(0))?;
        if f.company!=company {return Err(invalid("Company changed. Reopen the form."))}
        let key = request_key(&f.request_id)?;
        let payload = serde_json::to_string(&f).map_err(|_|invalid("Invalid form."))?;
        if let Some((id,version,saved)) = tx.query_row(
            "SELECT r.voucher_id,r.revision,f.payload FROM voucher_revisions r LEFT JOIN entry_forms f
             USING(voucher_id,revision) WHERE r.request_key=?", [&key],
            |r|Ok((r.get::<_,i64>(0)?,r.get::<_,i32>(1)?,r.get::<_,Option<String>>(2)?))
        ).optional()? {
            if saved.as_deref()!=Some(payload.as_str()) {
                return Err(StoreError::Conflict("Request ID already used.".into()));
            }
            return Ok(json!({"id":id,"revision":version,"duplicate":true,"committed":true}));
        }
        let payroll = f.kind=="Payroll";
        let purchase = f.kind=="Purchase";
        if !payroll && !purchase && f.kind!="Sales" {return Err(invalid("Invalid type."))}
        let date = validated_date(&f.date)?;
        ensure_open(&tx,date)?;
        validated_text(&f.reason,"Reason",500)?;
        let actor = required_text(&f.actor,"Operator",100)?;
        let (id,version,code,action) = if let Some(id)=f.id {
            let (v,code,old,status,kind):(i32,String,String,String,String) = tx.query_row(
                "SELECT v.revision,v.code,v.voucher_date::VARCHAR,v.status,v.type_name
                 FROM current_vouchers v JOIN entry_forms f ON f.voucher_id=v.id AND f.revision=v.revision
                 WHERE v.id=?", [id], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))
            ).optional()?.ok_or_else(||invalid("Unknown local voucher."))?;
            if Some(v)!=f.expected_revision || status!="posted" || kind!=f.kind {
                return Err(StoreError::Conflict("Voucher changed. Reopen it before editing.".into()));
            }
            ensure_open(&tx,&old)?;
            ensure_unmatched(&tx,id,v)?;
            required_text(&f.reason,"Reason",500)?;
            if f.cancel && date!=old {return Err(invalid("Cancel on the original date."))}
            (id,v+1,code,if f.cancel {"cancelled"} else {"altered"})
        } else {
            if f.cancel || f.expected_revision.is_some(){return Err(invalid("Choose an existing entry."))}
            let n:i64=tx.query_row("SELECT COALESCE(MAX(TRY_CAST(code AS BIGINT)),0)+1
                FROM current_vouchers WHERE type_name=?", [&f.kind], |r|r.get(0))?;
            // DuckDB sequences advance on rollback. Use a temporary ID on preview.
            let id:i64=if f.commit {tx.query_row("INSERT INTO book_vouchers(kind,local_number)
                SELECT 'other',COALESCE(MAX(local_number),0)+1 FROM book_vouchers WHERE kind='other'
                RETURNING id",[],|r|r.get(0))?} else {
                tx.query_row("INSERT INTO book_vouchers(id,kind,local_number)
                    SELECT COALESCE(MAX(id),0)+1,'other',COALESCE(MAX(local_number),0)+1 FROM book_vouchers
                    RETURNING id",[],|r|r.get(0))?
            };
            (id,1,n.to_string(),"created")
        };
        if f.rows.is_empty() {return Err(invalid("Add at least one line."))}
        let mut seen=HashSet::new();
        for ledger in [Some(f.party),Some(f.account),f.tax,f.second].into_iter().flatten() {
            if !seen.insert(ledger) || !tx.query_row("SELECT EXISTS(SELECT 1 FROM ledgers WHERE id=?)",
                [ledger],|r|r.get::<_,bool>(0))? {
                return Err(invalid("Choose distinct, existing ledgers."));
            }
        }
        let mut items=Vec::new();
        let mut gross=0i64;
        let mut accounts:Vec<(i64,i64,Vec<Allocation>)>=Vec::new();
        let mut bases=Vec::new();
        let mut details=Vec::new();
        for row in &f.rows {
            let account=row.account.unwrap_or(f.account);
            if !accounts.iter().any(|a|a.0==account) {
                if account==f.party || Some(account)==f.tax || Some(account)==f.second ||
                    !tx.query_row("SELECT EXISTS(SELECT 1 FROM ledgers WHERE id=? AND kind='general')",[account],|r|r.get::<_,bool>(0))? {
                    return Err(invalid("Choose a separate general ledger for each item or pay head."))
                }
                accounts.push((account,0,Vec::new()));
            }
            let (_,subtotal,allocations)=accounts.iter_mut().find(|a|a.0==account).unwrap();
            let name=required_text(&row.name,"Item or employee",200)?;
            let qty=quantity(&row.qty)?;
            let divisor=if payroll {quantity(&row.divisor)?} else {1000};
            if payroll && qty>divisor {return Err(invalid("Paid days exceed period days."))}
            let amount=product(parse_amount(&row.rate)?,qty,divisor)?;
            if amount==0 {return Err(invalid("Line amount is below one paisa."))}
            gross=gross.checked_add(amount).ok_or_else(||invalid("Total too large."))?;
            *subtotal+=amount;
            bases.push((name.to_owned(),amount,row.gst.clone()));
            details.push(json!({"name":name,"amount":amount.to_string()}));
            if payroll {
                allocations.push(Allocation{category:"Primary Cost Category".into(),centre:name.into(),amount});
            } else {
                items.push((name,required_text(&row.unit,"Unit",40)?,
                    required_text(&row.location,"Location",100)?,validated_text(&row.batch,"Batch",100)?,
                    if purchase {qty} else {-qty},amount));
            }
        }
        let pct=if f.percent=="0"||f.percent=="0.00"||f.percent.is_empty(){0}else{parse_amount(&f.percent)?};
        if f.profile.is_some() && (f.tax.is_some() || f.second.is_some() || payroll && pct!=0){
            return Err(invalid("Clear manual statutory ledgers before using a profile."))
        }
        if f.profile.is_none() && f.rows.iter().any(|r|!r.gst.is_empty()){return Err(invalid("Item rates require a GST profile."))}
        if pct>10000 || (f.profile.is_none() && (pct>0)!=f.tax.is_some()) || (f.second.is_some() && (payroll||pct==0)) {
            return Err(invalid("Check percentage and tax or deduction ledgers."));
        }
        let mut charges=Vec::new();
        let mut breakdown=Vec::new();
        let net=if let Some(profile)=&f.profile{
            let calc=profile.calculate(&f.kind,date,gross,&bases,&f.percent)?;
            charges=calc.lines;
            breakdown=calc.breakdown;
            for p in &charges {
                if p.ledger_id==f.party || accounts.iter().any(|a|a.0==p.ledger_id) || !tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM ledgers WHERE id=? AND kind='general')",[p.ledger_id],|r|r.get::<_,bool>(0))?{
                    return Err(invalid("Choose statutory ledgers separate from the party and principal account"))
                }
            }
            calc.net
        }else{
            let value=product(gross,pct,10000)?;
            if payroll {gross-value} else {gross.checked_add(value).ok_or_else(||invalid("Total too large."))?}
        };
        let extra=if payroll{gross-net}else{net-gross};
        if net<=0 {return Err(invalid("Net pay must be positive."))}
        let mut postings=Vec::new();
        let mut post=|ledger_id,debit,amount,allocations| {
            if amount>0 {postings.push(Posting{ledger_id,side:if debit{Debit}else{Credit},
                amount,allocations,narration:String::new()})}
        };
        post(f.party,!purchase&&!payroll,net,vec![]);
        for (ledger,amount,splits) in accounts { post(ledger,purchase||payroll,amount,splits); }
        let split=if f.second.is_some(){extra/2}else{0};
        if let Some(t)=f.tax {post(t,purchase,extra-split,vec![])}
        if let Some(t)=f.second {post(t,purchase,split,vec![])}
        postings.extend(charges);
        let (code,series)=if f.id.is_some(){
            let series:String=tx.query_row("SELECT series FROM current_vouchers WHERE id=?",[id],|r|r.get(0))?;
            crate::series::check_move(&tx,id,&f.kind,&series,&code,date)?;
            (code,series)
        }else if f.series.as_ref().is_some_and(|s|!s.is_empty()) || crate::series::rule(&tx,&f.kind,None)?.is_some(){
            crate::series::allocate(&tx,&f.kind,date,f.number.as_deref(),!f.commit,f.series.as_deref())?
        }else{(code,String::new())};
        let doc=Revision{
            code:code.clone(),type_name:f.kind.clone(),series,date:date.into(),
            status:if f.cancel {"cancelled"} else {"posted"}.into(),cash_ledger_id:None,
            reference:validated_text(&f.reference,"Reference",100)?.into(),
            narration:validated_text(&f.note,"Narration",500)?.into(),source_revision:None,
            postings:if f.cancel {vec![]} else {postings},
        };
        save_revision(&tx,id,version,Some(&key),&doc,Audit{actor,action,reason:&f.reason})?;
        tx.execute("INSERT INTO entry_forms VALUES (?,?,?)",params![id,version,payload])?;
        if !f.cancel {
            if f.profile.is_some(){tx.execute("INSERT INTO statutory_calculations VALUES (?,?,?)",params![id,version,json!(breakdown).to_string()])?;}
            for (i,(name,unit,location,batch,qty,value)) in items.into_iter().enumerate(){
                tx.execute("INSERT INTO trade_items VALUES (?,?,?,?,?,?,?,?,?)",
                    params![id,version,i as i32,name,unit,location,batch,qty,value])?;
            }
        }
        crate::workbook::inventory(&tx,"9999-12-31")?;
        if f.commit {tx.commit()?} else {tx.rollback()?}
        Ok(json!({"id":if f.commit {Some(id)}else{None},"revision":version,"code":code,
            "postings":doc.postings.iter().map(|p|json!({"id":p.ledger_id,"side":if matches!(p.side,Debit){"debit"}else{"credit"},"amount":p.amount.to_string()})).collect::<Vec<_>>(),
            "series":doc.series,"breakdown":breakdown,"committed":f.commit,"details":details,"gross":gross.to_string(),"extra":extra.to_string(),
            "second":split.to_string(),"net":if f.cancel {0}else{net}.to_string()}))
    }
}

#[test]
fn fractional_and_payroll() {
    assert_eq!(quantity("1.025").unwrap(),1025);
    assert!(quantity("-1").is_err());
    assert!(quantity("0.0001").is_err());
    assert_eq!(product(105,500,1000).unwrap(),53);
    assert_eq!(product(300000,quantity("15").unwrap(),quantity("30").unwrap()).unwrap(),150000);
}
