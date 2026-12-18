use opentally::lab::*;
use serde_json::{Value, json};

fn main() {
    if let Err(e) = execute() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
fn execute() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let op = args.next().unwrap_or_default();
    if op == "--help" || op.is_empty() {
        println!(
            "ot book ID YEAR REPORT | company | catalog | statements | groups | ledgers | daybook | trial-balance | numbers | history ID | request FILE | self-test (disposable REA only)"
        );
        return Ok(());
    }
    if op == "self-test" {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
            .to_string();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env("OT_REA_RUN", &id)
            .arg("check-rea")
            .status()
            .map_err(|e| e.to_string())?;
        return if status.success() {
            Ok(())
        } else {
            Err("REA self-test failed".into())
        };
    }
    if op=="book"{
        let id=args.next().ok_or("Expected company ID")?;
        let year=args.next().ok_or("Expected starting year")?.parse().map_err(|_|"Invalid year")?;
        let report=args.next().ok_or("Expected report")?;
        if !matches!(report.as_str(),"company"|"daybook"|"ledgers"|"groups"|"statements"|"trial-balance"){return Err("Select a book report".into())}
        let mut lab=Lab::select_company(&id)?;
        lab.set_year(year)?;
        println!("{}",serde_json::to_string_pretty(&lab.read(&report)?).unwrap());
        return Ok(())
    }
    let mut lab = Lab::open()?;
    let result=match op.as_str(){
 "request"=>lab.run(serde_json::from_slice(&std::fs::read(args.next().ok_or("Expected command JSON file")?).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?)?,
 "history"=>lab.run(json!({"v":1,"company":"100000","op":"history","id":args.next().ok_or("ID required")?.parse::<i64>().map_err(|e|e.to_string())?}))?,
 "check-rea" if std::env::var("OT_REA_RUN").is_ok()=>check(lab)?,
 "company"|"ledgers"|"trial-balance"|"daybook"|"numbers"|"groups"|"catalog"|"statements"=>lab.read(&op)?,
 _=>return Err("Run ot --help".into())};
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
    Ok(())
}
include!("../lab_check.rs");
fn check(mut db: Lab) -> Result<Value, String> {
    assert!(Lab::open().is_err());
    assert!(
        db.run(json!({"v":1,"company":"0000","op":"company"}))
            .is_err()
    );
    let b = db.read("daybook")?;
    let docs = b["docs"].as_array().unwrap();
    assert_eq!(docs.len(), 7);
    let st = db.read("statements")?;
    assert_eq!(st["net"], "-1200");
    assert_eq!(st["cost"], "8200");
    assert_eq!(st["total"], "27256");
    assert_eq!(b["stock"][0]["average"], "4800");
    assert_eq!(b["stock"][0]["fifo"], "5600");
    let ls = db.read("ledgers")?;
    let ledger = |s: &str| {
        ls.as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == s)
            .unwrap()["id"]
            .clone()
    };
    let mut trade = json!({"company":"100000","v":1,"op":"entry","form":{"company":NAME,"commit":false,"cancel":false,"kind":"Sales","date":"2026-05-01","reference":"","note":"Test","party":ledger("Cash"),"account":ledger("REA Sales"),"tax":ledger("REA IGST"),"percent":"18","actor":"REA","reason":"","rows":[{"name":"REA Widget","qty":"1","rate":"10","unit":"REApc","location":"Main Location","batch":"","divisor":"1"}]}});
    assert_eq!(db.run(trade.clone())?["net"], "1180");
    trade["form"]["rows"][0]["qty"] = json!("9");
    trade["form"]["commit"] = json!(true);
    assert!(db.run(trade).is_err());
    assert_eq!(db.read("daybook")?, b);
    let tb = db.read("trial-balance")?;
    assert_eq!(tb["closing_debit_paise"], "40456");
    assert_eq!(tb["closing_credit_paise"], "40456");
    assert_eq!(tb["debit_paise"], "57776");
    assert_eq!(tb["credit_paise"], "57776");
    assert_eq!(db.read("numbers")?["receipt"], "3");
    let d = docs
        .iter()
        .find(|x| x["type"] == "Receipt" && x["code"] == "1")
        .unwrap();
    let cash = d["lines"][1]["ledger_id"].clone();
    let other = d["lines"][0]["ledger_id"].clone();
    let mut q = json!({"v":1,"company":"100000","op":"save","id":d["id"],"revision":d["revision"],"reason":"Test correction","voucher":{"date":d["date"],"kind":"receipt","cash_ledger_id":cash,"other_ledger_id":other,"amount":"235.56","narration":"Test"}});
    db.run(q.clone())?;
    assert!(db.run(q.clone()).is_err());
    let r = db.read("daybook")?;
    let changed = r["docs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == d["id"])
        .unwrap();
    assert_eq!(changed["guid"], d["guid"]);
    assert_eq!(changed["code"], "1");
    assert_eq!(changed["lines"][0]["amount"], "23556");
    q["id"] = Value::Null;
    q["voucher"]["date"] = json!("2026-05-01");
    let a = db.run(q.clone())?;
    assert_eq!(a["code"], "3");
    q["id"] = a["id"].clone();
    q["revision"] = json!(1);
    q["voucher"]["amount"] = json!("10.00");
    db.run(q.clone())?;
    q["revision"] = json!(2);
    q["op"] = json!("cancel");
    db.run(q.clone())?;
    q["op"] = json!("save");
    q["id"] = Value::Null;
    q["voucher"]["kind"] = json!("payment");
    let p = db.run(q)?;
    assert_eq!(p["code"], "1");
    drop(db);
    let mut reopened = Lab::open()?;
    assert_eq!(reopened.read("numbers")?["receipt"], "4");
    assert_eq!(
        reopened.read("daybook")?["docs"].as_array().unwrap().len(),
        9
    );
    Ok({
        check_masters(&mut reopened)?;
        json!({"passed":true,"company":NAME,"checks":"lock, isolation, balances, imported GUID, stale edit, creation, edit, cancellation, numbering, reopen, master creation, series and profiles"})
    })
}
