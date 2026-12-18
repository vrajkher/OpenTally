use duckdb::{Connection, OptionalExt, params};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use crate::store::{Store,StoreError,required_text,validated_text,validated_date};

type Result<T> = std::result::Result<T,StoreError>;
#[derive(Serialize,Deserialize)]
pub struct Rule {
    kind:String, series:String, mode:String, prefix:String, suffix:String,
    start:u32, width:usize, reset:String,
}
#[derive(Deserialize)]
pub struct Proposal { kind:String, date:String, series:Option<String> }

fn check(kind:&str)->Result<()> {
    if !crate::lab::OTHER.contains(&kind) && !matches!(kind,"Receipt"|"Payment"|"Contra"|"Journal"|"Sales"|"Purchase"|"Payroll") {
        return Err(StoreError::Invalid("Unknown voucher type".into()));
    }
    Ok(())
}

pub fn rule(db:&Connection,kind:&str,series:Option<&str>)->Result<Option<Rule>> {
    let raw:Option<String>=if let Some(s)=series.filter(|s|!s.is_empty()) {
        db.query_row("SELECT settings FROM named_series WHERE kind=? AND name_key=lower(?)",params![kind,s],|r|r.get(0)).optional()?
    }else{
        db.query_row("SELECT settings FROM number_rules WHERE kind=?",[kind],|r|r.get(0)).optional()?
    };
    raw.map(|s|serde_json::from_str(&s).map_err(|_|StoreError::Invalid("Unreadable voucher numbering rule".into()))).transpose()
}

impl Store {
    pub fn save_rule(&mut self, mut r:Rule)->Result<Value>{
        check(&r.kind)?;
        r.series=required_text(&r.series,"Series",60)?.into();
        validated_text(&r.prefix,"Prefix",30)?;
        validated_text(&r.suffix,"Suffix",30)?;
        if !matches!(r.mode.as_str(),"automatic"|"manual"|"override") || !matches!(r.reset.as_str(),"never"|"year"|"month")
            || r.start==0 || r.width>15 {
            return Err(StoreError::Invalid("Check numbering method, restart, starting number and width".into()))
        }
        let tx=self.connection.transaction()?;
        tx.execute("INSERT INTO named_series VALUES (?,lower(?),?) ON CONFLICT(kind,name_key) DO UPDATE SET settings=excluded.settings",
            params![r.kind,r.series,json!(&r).to_string()])?;
        tx.execute("INSERT INTO number_rules VALUES (?,?) ON CONFLICT(kind) DO UPDATE SET settings=excluded.settings",
            params![r.kind,json!(&r).to_string()])?;
        tx.commit()?;
        Ok(json!(r))
    }

    pub fn proposal(&self,p:Proposal)->Result<Value>{
        check(&p.kind)?;
        validated_date(&p.date)?;
        let r=rule(&self.connection,&p.kind,p.series.as_deref())?;
        let mut q=self.connection.prepare("SELECT json_extract_string(settings,'$.series') FROM named_series WHERE kind=? ORDER BY name_key")?;
        let names=q.query_map([&p.kind],|r|r.get::<_,String>(0))?.collect::<duckdb::Result<Vec<_>>>()?;
        let number=if r.is_some(){allocate(&self.connection,&p.kind,&p.date,None,true,p.series.as_deref())?.0}else{String::new()};
        Ok(json!({"rule":r,"number":number,"names":names}))
    }
}

fn period(date:&str,reset:&str)->String{
    let year=date[..4].parse::<i32>().unwrap_or_default()-i32::from(&date[5..7]<"04");
    match reset {"year"=>year.to_string(),"month"=>date[..7].into(),_=>String::new()}
}

pub fn allocate(db:&Connection,kind:&str,date:&str,manual:Option<&str>,preview:bool,series:Option<&str>)->Result<(String,String)>{
    let r=rule(db,kind,series)?.ok_or_else(||StoreError::Invalid("Choose a voucher type rule".into()))?;
    let scope=period(date,&r.reset);
    let fy=period(date,"year");
    let expand=|s:&str|s.replace("{FY}",&fy).replace("{MM}",&date[5..7]).replace("{YYYY}",&date[..4]);
    let (prefix,suffix)=(expand(&r.prefix),expand(&r.suffix));
    let mut stmt=db.prepare("SELECT code,voucher_date::VARCHAR FROM current_vouchers
        WHERE lower(type_name)=lower(?) AND lower(coalesce(nullif(series,''),'Default'))=lower(?)")?;
    let mut rows=stmt.query(params![kind,r.series])?;
    let mut used=std::collections::HashSet::new();
    let mut next=u64::from(r.start);
    while let Some(row)=rows.next()?{
        if period(&row.get::<_,String>(1)?,&r.reset)!=scope {continue}
        let code:String=row.get(0)?;
        if let Some(n)=code.strip_prefix(&prefix).and_then(|s|s.strip_suffix(&suffix)).and_then(|s|s.parse::<u64>().ok()){
            next=next.max(n.checked_add(1).ok_or_else(||StoreError::Invalid("Series exhausted".into()))?);
        }
        used.insert(code.trim().to_lowercase());
    }
    let input=manual.unwrap_or("").trim();
    let code=if r.mode=="manual" || (!input.is_empty() && r.mode=="override"){
        if !preview {required_text(input,"Voucher number",90)?;}
        input.into()
    }else{format!("{}{:0width$}{}",prefix,next,suffix,width=r.width)};
    if used.contains(&code.to_lowercase()){return Err(StoreError::Conflict("Voucher number already used, including cancellations".into()))}
    Ok((code,r.series))
}

pub fn check_move(db:&Connection,id:i64,kind:&str,series:&str,code:&str,date:&str)->Result<()>{
    if let Some(r)=rule(db,kind,Some(if series.is_empty(){"Default"}else{series}))? {
        let mut q=db.prepare("SELECT voucher_date::VARCHAR FROM current_vouchers
          WHERE id<>? AND lower(type_name)=lower(?) AND lower(code)=lower(?) AND lower(coalesce(nullif(series,''),'Default'))=lower(?)")?;
        let mut rows=q.query(params![id,kind,code,if series.is_empty(){"Default"}else{series}])?;
        while let Some(row)=rows.next()?{
            if period(&row.get::<_,String>(0)?,&r.reset)==period(date,&r.reset){
                return Err(StoreError::Conflict("Another voucher uses this number in the target period".into()))
            }
        }
    }
    Ok(())
}
