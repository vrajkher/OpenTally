//! Local REA edition. One owner per book. No network or external company paths.
use crate::{
    reports::Period,
    store::{Store, StoreError},
};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
#[path="other.rs"]
mod other;
#[path="reallocate.rs"] mod reallocate;
pub const NON_GL:[&str;12]=["Receipt Note","Delivery Note","Rejections In","Rejections Out","Material In","Material Out","Stock Journal","Physical Stock","Sales Order","Purchase Order","Job Work In Order","Job Work Out Order"];
pub const OTHER:[&str;25]=["Credit Note","Debit Note","Memorandum","Reversing Journal","Receipt Note","Delivery Note","Rejections In","Rejections Out","Material In","Material Out","Stock Journal","Physical Stock","Sales Order","Purchase Order","Job Work In Order","Job Work Out Order","Attendance","EPF PAYMENT","GJ 360","GJ 60","NONM NHM Payment","NON NHM Receipt","Reclaim","SNA","SNA Receipt"];
pub fn parent_kind(kind:&str)->&str{match kind{
 "EPF PAYMENT"|"GJ 360"|"GJ 60"|"NONM NHM Payment"|"SNA"=>"Payment",
 "NON NHM Receipt"|"SNA Receipt"=>"Receipt","Reclaim"=>"Journal",_=>kind
}}
pub fn other_accounting(k:&str)->bool{OTHER[..4].contains(&k)||parent_kind(k)!=k}
pub const NAME: &str = "REA TEST ONLY 20261217";
pub const GUID: &str = "536aa44f-e7a6-49c1-9e15-6539feae0225-";
pub const FROM: &str = "2026-04-01";
pub const TO: &str = "2027-03-31";
type Result<T> = std::result::Result<T, String>;
pub fn line_paise(s:&str)->Result<i64>{crate::store::parse_amount(s).map_err(err)}
fn err(e: StoreError) -> String {
    match e {
        StoreError::Invalid(s) | StoreError::Conflict(s) | StoreError::Missing(s) => s,
        other => format!("{other:?}"),
    }
}
fn decode<T: serde::de::DeserializeOwned>(v: Value) -> Result<T> {
    serde_json::from_value(v).map_err(|e| e.to_string())
}
fn period(from:&str,to:&str) -> Period {
    Period {
        from: from.into(),
        to: to.into(),
    }
}
pub fn root() -> PathBuf {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let suffix = std::env::var("OT_REA_RUN").unwrap_or_default();
    let mut base = dir.join("OpenTally-REA");
    if !suffix.is_empty() {
        assert!(suffix.bytes().all(|x| x.is_ascii_alphanumeric()));
        base = base.join(format!("scratch-{suffix}"))
    }
    base.join("100000")
}
#[path = "lab_masters.rs"]
mod masters;
#[path = "rea_statements.rs"]
mod rea_statements;
use rea_statements::statements;
#[path="lab_books.rs"] mod books; pub use books::{Book,companies};
pub struct Lab {pub book:Book,pub from:String,pub to:String,
    db: Store,
    _guard: fs::File,
}
impl Lab {
    pub fn open() -> Result<Self> {
        Self::connect(Book::fixture(),false) }
 fn connect(book:Book,creating:bool)->Result<Self>{let dir=root().with_file_name(&book.id);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let guard = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("owner.lock"))
            .map_err(|e| e.to_string())?;
        guard
            .try_lock()
            .map_err(|_| "Close the other OpenTally REA window or CLI first.")?;
        let path = dir.join("rea100000.duckdb");
        let mut db = Store::open(&path).map_err(|e| e.to_string())?;
        let from=format!("{}-04-01",book.first);let to=format!("{}-03-31",book.first+1);
 if book.id!="100000" {
 if creating {db.name_company(decode(json!({"name":book.name}))?).map_err(err)?;}
 let settings=json!(db.settings().map_err(err)?);
 if settings["company_name"]!=book.name || !settings["source_company"].is_null(){return Err("Wrong company file".into())}
 } else {
 let settings = json!(db.settings().map_err(err)?);
        if settings["source_company"].is_null() {
            if db
                .connection
                .query_row("select count(*) from current_vouchers", [], |r| {
                    r.get::<_, i64>(0)
                })
                .map_err(|e| e.to_string())?
                != 0
            {
                return Err("Unexpected book".into());
            }
            let content = fs::read_to_string(
                std::env::current_exe()
                    .unwrap()
                    .with_file_name("book100000.json"),
            )
            .map_err(|e| format!("Missing REA fixture: {e}"))?;
            let content = content.trim_start_matches('\u{feff}');
            let fixture: Value = serde_json::from_str(content).map_err(|e| e.to_string())?;
            if fixture["company"] != NAME
                || !fixture["vouchers"].as_array().is_some_and(|vs| {
                    vs.len() == 7
                        && vs
                            .iter()
                            .all(|v| v["guid"].as_str().is_some_and(|x| x.starts_with(GUID)))
                })
            {
                return Err("Wrong REA fixture".into());
            }
            db.name_company(decode(json!({"name":NAME}))?)
                .map_err(err)?;
            db.import(decode(
                json!({"format":"json","content":content,"commit":true}),
            )?)
            .map_err(err)?;
        }
        let s = json!(db.settings().map_err(err)?);
        if s["source_company"] != NAME || s["company_name"] != NAME {
            return Err("Only REA test company 100000 can open".into());
        }
        let bank = db
            .connection
            .query_row(
                "SELECT id FROM ledgers WHERE name='Bank' AND kind='bank'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|e| e.to_string())?;
        db.record_opening(
            bank,
            decode(json!({"date":FROM,"amount":"0.00","source":"REA synthetic Bank starter"}))?,
        )
        .map_err(err)?;
        } masters::init(&db)?;
        Ok(Self { book,from,to,db, _guard: guard })
    }
    pub fn run(&mut self, q: Value) -> Result<Value> {
        if q["v"] != 1 || q["company"] != self.book.id {
            return Err("Check protocol and active company".into());
        }
        let id = q["id"].as_i64().unwrap_or_default();
        let (from,to)=(self.from.as_str(),self.to.as_str());
 let opening=format!("{}-04-01",self.book.first);
 let db = &mut self.db;
        match q["op"].as_str().unwrap_or_default() {
            "reallocate"=>reallocate::write(db,&q).map_err(err),
            "other"=>other::write(db,&q,from,to).map_err(err),
            "company" => Ok(json!(db.settings().map_err(err)?)),
            "ledgers" => Ok(json!(db.ledgers().map_err(err)?)),
            "daybook" => db.workbook(period(from,to)).map_err(err),
            "trial-balance" => Ok(json!(db.trial_balance(period(from,to)).map_err(err)?)),
            "history" => Ok(json!(db.history(id).map_err(err)?)),
            "catalog" => masters::catalog(db),
            "regroup"=>masters::regroup(db,&q,from),
            "master" => masters::create(db, q["master"].clone(),&opening),
            "series" => db.save_rule(decode(q["rule"].clone())?).map_err(err),
            "proposal" => db.proposal(decode(q["filter"].clone())?).map_err(err),
            "groups" => Ok(json!(db.groups().map_err(err)?)),
            "statements" => statements(db,from,to),
            "source-change" => {
                let mut c = q["change"].clone();
                let date = c["date"].as_str().unwrap_or_default();
                if !(from..=to).contains(&date)
                    || !matches!(c["action"].as_str(), Some("alter" | "restore" | "cancel"))
                    || !c["guid"].as_str().is_some_and(|s| s.starts_with(GUID))
                {
                    return Err("Invalid REA source correction".into());
                }
                c["company"] = json!(NAME);
                c["actor"] = json!("REA Windows");
                c["request_id"] = json!(
                    db.connection
                        .query_row("SELECT uuid()::VARCHAR", [], |r| r.get::<_, String>(0))
                        .map_err(|e| e.to_string())?
                );
                db.change_source(id, decode(c)?).map_err(err)
            }
            "entry" => {
                let mut f = q["form"].clone();
                if !f.is_object() || f["company"] != self.book.name {
                    return Err("Expected the active REA test company".into());
                }
                let date = f["date"].as_str().unwrap_or_default();
                if !(from..=to).contains(&date) {
                    return Err("Date outside the REA year".into());
                }
                if f["request_id"].is_null() {
                    f["request_id"] = json!(
                        db.connection
                            .query_row("select uuid()::VARCHAR", [], |r| r.get::<_, String>(0))
                            .map_err(|e| e.to_string())?
                    )
                }
                db.entry(decode(f)?).map_err(err)
            }
            "numbers" => {
                let mut codes = db.next_codes().map_err(err)?;
                for kind in ["Sales", "Purchase", "Payroll"] {
                    let n:i64=db.connection.query_row("SELECT coalesce(max(try_cast(code AS BIGINT)),0)+1 FROM current_vouchers WHERE type_name=?",[kind],|r|r.get(0)).map_err(|e|e.to_string())?;
                    codes[kind.to_lowercase()] = json!(n.to_string());
                }
                Ok(codes)
            }
            "save" | "cancel" => {
                let cancel = q["op"] == "cancel";
                let mut v = q["voucher"].clone();
                if !cancel {
                    let date = v["date"].as_str().unwrap_or("");
                    if date < from || date > to {
                        return Err("Date outside REA financial year".into());
                    }
                    if !matches!(
                        v["kind"].as_str(),
                        Some("payment" | "receipt" | "journal" | "contra")
                    ) {
                        return Err("Unknown accounting type".into());
                    }
                    if v["request_id"].is_null() {
                        v["request_id"] = json!(
                            db.connection
                                .query_row("SELECT uuid()::VARCHAR", [], |r| r.get::<_, String>(0))
                                .map_err(|e| e.to_string())?
                        )
                    }
                }
                if q["id"].is_null() && !cancel {
                    return Ok(json!(db.add_voucher(decode(v)?).map_err(err)?.0));
                }
                let book = db.workbook(period(from,to)).map_err(err)?;
                let doc = book["docs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|d| d["id"] == id)
                    .ok_or("Unknown voucher")?;
                if q["revision"] != doc["revision"] || doc["status"] != "posted" {
                    return Err("Voucher changed. Reopen Day Book.".into());
                }
                let mut change = json!({"actor":"REA desktop lab","reason":q["reason"],"expected_revision":q["revision"]});
                if doc["imported"] == true {
                    if !matches!(doc["type"].as_str(), Some("Payment" | "Receipt"))
                        || doc["lines"].as_array().unwrap().len() != 2
                        || doc["splits"] != json!([])
                    {
                        return Err("Only simple imported cash entries are editable here".into());
                    }
                    if !cancel && v["kind"] != doc["type"].as_str().unwrap().to_lowercase() {
                        return Err("Type mismatch".into());
                    }
                    let lines:Vec<_>=doc["lines"].as_array().unwrap().iter().map(|line|{
 let is_cash=(line["side"]=="debit")== (doc["type"]=="Receipt");
 json!({"ledger_id":if cancel{&line["ledger_id"]}else if is_cash{&v["cash_ledger_id"]}else{&v["other_ledger_id"]},"amount":v["amount"].as_str().unwrap_or("0"),"allocations":[]})
 }).collect();
                    return db.change_source(id,decode(json!({"company":NAME,"guid":doc["guid"],"expected_revision":q["revision"],"request_id":if cancel{json!(db.connection.query_row("SELECT uuid()::VARCHAR",[],|r|r.get::<_,String>(0)).map_err(|e|e.to_string())?)}else{v["request_id"].clone()},"action":if cancel{"cancel"}else{"alter"},"date":v["date"].as_str().unwrap_or(""),"note":v["narration"].as_str().unwrap_or(""),"reference":doc["reference"],"actor":change["actor"],"reason":q["reason"],"lines":lines,"items":[]}))?).map_err(err);
                }
                if !cancel {
                    change["voucher"] = v
                }
                Ok(json!(db.change_voucher(id, decode(change)?).map_err(err)?))
            }
            _ => Err("Unknown command".into()),
        }
    }
    pub fn read(&mut self, op: &str) -> Result<Value> {
        self.run(json!({"company":self.book.id,"v":1,"op":op}))
    }
}
