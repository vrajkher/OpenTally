use crate::{reports::Period,store::{Store,StoreError}};
use duckdb::params;
use serde_json::{json,Value};
use std::collections::{BTreeMap,VecDeque};

#[derive(Default)]
struct Position {
    qty:i64,
    average:i128,
    lots:VecDeque<(i64,i128)>,
}

impl Position {
    fn apply(&mut self,qty:i64,value:i64)->Result<(),StoreError>{
        if qty>0 {
            self.qty=self.qty.checked_add(qty).ok_or_else(||StoreError::Invalid("Quantity overflow".into()))?;
            self.average+=i128::from(value);
            self.lots.push_back((qty,i128::from(value)));
        } else {
            let mut issue=qty.unsigned_abs();
            if issue>self.qty as u64 {return Err(StoreError::Invalid("Stock issue exceeds available quantity".into()))}
            self.average-=prorate(self.average,issue as i64,self.qty)?;
            self.qty+=qty;
            while issue>0 {
                let (q,v)=self.lots.front_mut().unwrap();
                let take=(*q).min(issue as i64);
                *v-=prorate(*v,take,*q)?;
                *q-=take;
                issue-=take as u64;
                if *q==0 {self.lots.pop_front();}
            }
        }
        Ok(())
    }
}
fn prorate(value:i128,n:i64,d:i64)->Result<i128,StoreError>{
    let d=i128::from(d);
    value.checked_mul(n.into()).and_then(|v|v.checked_add(d/2)).map(|v|v/d)
        .ok_or_else(||StoreError::Invalid("Stock valuation overflow".into()))
}

pub fn inventory(db:&duckdb::Connection,through:&str)->Result<Vec<Value>,StoreError>{
    // A backdated movement cannot silently invalidate a later counted balance.
    if through=="9999-12-31" {
        let mut counts=db.prepare("SELECT v.id,v.voucher_date::VARCHAR,f.payload FROM current_vouchers v JOIN entry_forms f ON f.voucher_id=v.id AND f.revision=v.revision WHERE v.type_name='Physical Stock' AND v.status='posted'")?;
        let mut checks=counts.query([])?;
        while let Some(r)=checks.next()?{
            let id:i64=r.get(0)?;
            let date:String=r.get(1)?;
            let form:Value=serde_json::from_str(&r.get::<_,String>(2)?).map_err(|_|StoreError::Invalid("Invalid physical count".into()))?;
            for row in form["rows"].as_array().ok_or_else(||StoreError::Invalid("No count rows".into()))?{
                let field=|key:&str|row[key].as_str().unwrap_or("").trim();
                let qty=match field("qty"){"0"|"0.0"|"0.00"|"0.000"=>0,s=>crate::entry::quantity(s)?};
                let actual:i64=db.query_row("SELECT coalesce(sum(milli),0)::BIGINT FROM stock_moves i JOIN current_vouchers v ON i.voucher_id=v.id AND i.revision=v.revision WHERE v.status='posted' AND (v.voucher_date<?::DATE OR (v.voucher_date=?::DATE AND v.id<=?)) AND item=? AND unit=? AND location_name=? AND batch=?",params![date,date,id,field("name"),field("unit"),field("location"),field("batch")],|r|r.get(0))?;
                if actual!=qty{return Err(StoreError::Conflict(format!("Would change Physical Stock count on {date}. Review that count first.")))}
            }
        }
    }
    let mut items=BTreeMap::<(String,String),Position>::new();
    let mut stmt=db.prepare("SELECT item,unit,milli,value_paise,location_name,batch FROM stock_moves i
        JOIN current_vouchers v ON v.id=i.voucher_id AND v.revision=i.revision
        WHERE v.status='posted' AND v.voucher_date<=?::DATE ORDER BY v.voucher_date,v.id,i.ordinal")?;
    let mut rows=stmt.query([through])?;
    let mut lots = BTreeMap::<(String,String,String,String),i128>::new();
    while let Some(r)=rows.next()?{
        let lot = lots.entry((r.get(0)?,r.get(1)?,r.get(4)?,r.get(5)?)).or_default();
        *lot += i128::from(r.get::<_,i64>(2)?);
        if *lot < 0 {
            return Err(StoreError::Invalid("Stock issue exceeds available quantity in batch or location".into()));
        }
        items.entry((r.get(0)?,r.get(1)?)).or_default().apply(r.get(2)?,r.get(3)?)?;
    }
    Ok(items.into_iter().map(|((item,unit),p)|json!({"item":item,"unit":unit,"qty":if p.qty%1000==0 {json!(p.qty/1000)} else {json!(format!("{}.{:03}",p.qty/1000,p.qty%1000))},
        "average":p.average.to_string(),"fifo":p.lots.iter().map(|l|l.1).sum::<i128>().to_string()})).collect())
}

impl Store {
    pub fn workbook(&self,period:Period)->Result<Value,StoreError>{
        period.validate()?;
        let mut stmt=self.connection.prepare("SELECT v.id,v.code,v.type_name,v.voucher_date::VARCHAR,v.status,v.narration,
         p.line_no,l.name,p.side,p.amount_paise::VARCHAR,p.narration,v.revision,v.source_revision,f.payload,p.ledger_id,
         vi.guid,e.change_id,v.reference,v.source_guid IS NOT NULL,v.kind,v.cash_ledger_id,v.series,v.action,sc.breakdown
         FROM current_vouchers v JOIN voucher_identity vi ON vi.voucher_id=v.id
         LEFT JOIN statutory_calculations sc ON sc.voucher_id=v.id AND sc.revision=v.revision
         JOIN voucher_events e ON e.voucher_id=v.id AND e.revision=v.revision LEFT JOIN entry_forms f ON f.voucher_id=v.id AND f.revision=v.revision LEFT JOIN posting_lines p ON p.voucher_id=v.id AND p.revision=v.revision
         LEFT JOIN ledgers l ON l.id=p.ledger_id WHERE v.voucher_date BETWEEN ?::DATE AND ?::DATE
         ORDER BY v.voucher_date,v.id,p.line_no")?;
        let mut rows=stmt.query(params![period.from,period.to])?;
        let mut docs=Vec::<Value>::new();
        let mut last=None;
        while let Some(r)=rows.next()?{
            let id:i64=r.get(0)?;
            if last!=Some(id){
                docs.push(json!({"id":id,"code":r.get::<_,String>(1)?,"type":r.get::<_,String>(2)?,
                "date":r.get::<_,String>(3)?,"status":r.get::<_,String>(4)?,"note":r.get::<_,String>(5)?,
                "revision":r.get::<_,i32>(11)?,"alter":r.get::<_,Option<i64>>(12)?,"guid":r.get::<_,String>(15)?,"change":r.get::<_,i64>(16)?,
                "reference":r.get::<_,String>(17)?,"imported":r.get::<_,bool>(18)?,
                "kind":r.get::<_,String>(19)?,"cash":r.get::<_,Option<i64>>(20)?,"calculation":r.get::<_,Option<String>>(23)?,"series":r.get::<_,String>(21)?,"action":r.get::<_,String>(22)?,"form":r.get::<_,Option<String>>(13)?,"lines":[],"splits":[]}));
                last=Some(id);
            }
            if let Some(ledger)=r.get::<_,Option<String>>(7)?{
                docs.last_mut().unwrap()["lines"].as_array_mut().unwrap().push(json!({
                    "ledger":ledger,"ledger_id":r.get::<_,i64>(14)?,"side":r.get::<_,String>(8)?,"amount":r.get::<_,String>(9)?,
                    "note":r.get::<_,String>(10)?}));
            }
        }

        // Read child collections separately to avoid multiplying posting lines.
        let mut split_stmt = self.connection.prepare(
            "WITH splits AS (
              SELECT voucher_id, revision, item AS label, (milli::DECIMAL(22,3)/1000)::VARCHAR || ' ' || unit || ' · ' || location_name || ' ' || batch AS detail,
                     value_paise AS amount, ordinal, 0 AS pos,milli,unit,location_name,batch FROM stock_moves
              UNION ALL
              SELECT voucher_id, revision, centre, category, amount_paise, ordinal, line_no,NULL,NULL,NULL,NULL
              FROM cost_allocations)
             SELECT v.id,s.label,s.detail,s.amount::VARCHAR,s.milli,s.pos,s.unit,s.location_name,s.batch FROM splits s
             JOIN current_vouchers v ON v.id=s.voucher_id AND v.revision=s.revision
             WHERE v.voucher_date BETWEEN ?::DATE AND ?::DATE
             ORDER BY v.voucher_date,v.id,s.pos,s.ordinal"
        )?;
        let mut splits = split_stmt.query(params![period.from,period.to])?;
        let mut index = 0;
        while let Some(row) = splits.next()? {
            let id: i64 = row.get(0)?;
            while index < docs.len() && docs[index]["id"] != id { index += 1; }
            let doc = docs.get_mut(index).ok_or_else(|| StoreError::Invalid("Missing voucher".into()))?;
            doc["splits"].as_array_mut().unwrap().push(json!({
                "unit":row.get::<_,Option<String>>(6)?,"location":row.get::<_,Option<String>>(7)?,"batch":row.get::<_,Option<String>>(8)?,"owner":row.get::<_,i32>(5)?,"milli":row.get::<_,Option<i64>>(4)?,"label":row.get::<_,String>(1)?, "detail":row.get::<_,String>(2)?,
                "amount":row.get::<_,String>(3)?
            }));
        }
        let mut lots_stmt = self.connection.prepare(
            "SELECT item,unit,location_name,batch,SUM(milli)::BIGINT
             FROM stock_moves i JOIN current_vouchers v ON i.voucher_id=v.id AND i.revision=v.revision
             WHERE v.status='posted' AND v.voucher_date<=?::DATE
             GROUP BY ALL HAVING SUM(milli)<>0 ORDER BY 1,2,3,4")?;
        let lots = lots_stmt.query_map([&period.to], |r| {
            let q:i64=r.get(4)?;
            Ok(json!({"item":r.get::<_,String>(0)?, "unit":r.get::<_,String>(1)?,
                "location":r.get::<_,String>(2)?, "batch":r.get::<_,String>(3)?,
                "qty":format!("{}.{:03}",q/1000,q%1000)}))
        })?.collect::<duckdb::Result<Vec<_>>>()?;
        let prior:String=self.connection.query_row("SELECT (?::DATE - 1)::VARCHAR",[&period.from],|r|r.get(0))?;
        Ok(json!({"docs":docs,"lots":lots,"stock":inventory(&self.connection,&period.to)?,"opening_stock":inventory(&self.connection,&prior)?}))
    }
}

#[test]
fn two_lots(){
    let mut p=Position::default();
    p.apply(10,5000).unwrap();p.apply(10,7000).unwrap();p.apply(-12,12000).unwrap();
    assert_eq!((p.qty,p.average,p.lots[0]),(8,4800,(8,5600)));
    assert!(p.apply(-9,0).is_err());
}
