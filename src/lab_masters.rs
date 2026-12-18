use super::*;
use crate::store::{ensure_open, insert_ledger, parse_amount, required_text, validated_date};
use duckdb::params;
fn sql(e: duckdb::Error) -> String {
    e.to_string()
}
pub(super) fn init(db: &Store) -> Result<()> {
    db.connection.execute_batch("CREATE TABLE IF NOT EXISTS rea_catalog(category VARCHAR, name_key VARCHAR, payload VARCHAR NOT NULL, PRIMARY KEY(category,name_key))").map_err(sql)
}
pub(super) fn catalog(db: &Store) -> Result<Value> {
    let mut rows = vec![];
    let mut stmt = db
        .connection
        .prepare("SELECT payload FROM rea_catalog ORDER BY category,name_key")
        .map_err(sql)?;
    for raw in stmt.query_map([], |r| r.get::<_, String>(0)).map_err(sql)? {
        let v: Value = serde_json::from_str(&raw.map_err(sql)?).map_err(|e| e.to_string())?;
        rows.push(v)
    }
    Ok(json!(rows))
}
fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    required_text(v[key].as_str().unwrap_or(""), key, 100).map_err(err)
}
fn validate_profile(db: &Store, v: &Value) -> Result<()> {
    let kind = text(v, "voucher")?;
    if !matches!(kind, "Sales" | "Purchase" | "Payroll") {
        return Err("Select Sales, Purchase or Payroll".into());
    }
    let p = &v["profile"];
    if p["name"] != v["name"] {
        return Err("Profile name mismatch".into());
    }
    let start = validated_date(text(p, "effective")?).map_err(err)?;
    if start > validated_date(text(p, "through")?).map_err(err)? {
        return Err("End date precedes start".into());
    }
    let rate = text(v, "percent")?;
    if kind == "Payroll" && rate != "0" {
        return Err("Payroll uses contribution rates".into());
    }
    let ledger = |id: &Value| -> Result<()> {
        let id = id.as_i64().ok_or("Select a ledger")?;
        if crate::store::ledger_kind(&db.connection, id)
            .map_err(sql)?
            .as_deref()
            != Some("general")
        {
            return Err("Select a general ledger".into());
        }
        Ok(())
    };
    for key in ["igst", "cgst", "local"] {
        if !p[key].is_null() {
            ledger(&p[key])?
        }
    }
    for r in p["rules"].as_array().ok_or("Invalid profile rules")? {
        ledger(&r["ledger"])?;
        if r["category"].as_str().unwrap_or("").starts_with("Employer") {
            ledger(&r["expense"])?;
            if r["expense"] == r["ledger"] {
                return Err("Choose separate expense and liability ledgers".into());
            }
        }
    }
    let profile: crate::statutory::Profile = decode(p.clone())?;
    profile
        .calculate(
            kind,
            start,
            1000000,
            &[("Validation".into(), 1000000, String::new())],
            rate,
        )
        .map_err(err)?;
    Ok(())
}
pub(super) fn regroup(db:&mut Store,q:&Value,from:&str)->Result<Value>{
 let tx=db.connection.transaction().map_err(sql)?;
 ensure_open(&tx,from).map_err(err)?;
 let id=q["id"].as_i64().ok_or("Choose a ledger")?;
 let parent=text(q,"under")?;
 let changed = if q.get("previous")==Some(&Value::Null) {
    tx.execute("INSERT INTO ledger_groups (ledger_id, group_id)
                SELECT l.id,g.id FROM ledgers l CROSS JOIN account_groups g
                WHERE l.id=? AND g.name_key=? AND NOT EXISTS (SELECT 1 FROM ledger_groups WHERE ledger_id=l.id)",
                params![id,parent.to_lowercase()]).map_err(sql)?
 } else {
 let old=text(q,"previous")?;
 tx.execute("UPDATE ledger_groups SET group_id=(SELECT id FROM account_groups WHERE name_key=?) WHERE ledger_id=? AND group_id=(SELECT id FROM account_groups WHERE name_key=?) AND EXISTS (SELECT 1 FROM account_groups WHERE name_key=?)",params![parent.to_lowercase(),id,old.to_lowercase(),parent.to_lowercase()]).map_err(sql)?
 };
 if changed!=1{return Err("Select an existing parent or reopen the ledger".into())}
 tx.commit().map_err(sql)?;
 Ok(json!({"id":id,"under":parent}))
}
pub(super) fn create(db: &mut Store, mut v: Value,from:&str) -> Result<Value> {
    let kind = text(&v, "kind")?.to_owned();
    let name = text(&v, "name")?.to_owned();
    v["name"] = json!(name);
    if matches!(kind.as_str(), "Group" | "Ledger" | "Pay Head") {
        let parent = text(&v, "under")?;
        let group: i64 = db
            .connection
            .query_row(
                "SELECT id FROM account_groups WHERE name_key=?",
                [parent.to_lowercase()],
                |r| r.get(0),
            )
            .map_err(|_| "Select a valid parent group")?;
        if kind == "Group" {
            return Ok(json!(
                db.add_group(decode(json!({"name":name,"parent_id":group}))?)
                    .map_err(err)?
            ));
        }
        let class = if kind == "Pay Head" {
            "general"
        } else {
            text(&v, "class")?
        };
        if !matches!(class, "general" | "cash" | "bank") {
            return Err("Choose general, cash or bank".into());
        }
        let tx = db.connection.transaction().map_err(sql)?;
        ensure_open(&tx, from).map_err(err)?;
        let id = insert_ledger(&tx, &name, class).map_err(err)?;
        tx.execute("INSERT INTO ledger_groups VALUES (?,?)", params![id, group])
            .map_err(sql)?;
        tx.execute(
            "INSERT INTO ledger_openings VALUES (?,?::DATE,0,'REA zero opening')",
            params![id, from],
        )
        .map_err(sql)?;
        if kind == "Pay Head" {
            tx.execute(
                "INSERT INTO rea_catalog VALUES (?,?,?)",
                params![kind, name.to_lowercase(), v.to_string()],
            )
            .map_err(sql)?;
        }
        tx.commit().map_err(sql)?;
        return Ok(json!({"name":name,"id":id}));
    }
    match kind.as_str() {
        "Stock Item" => {
            text(&v, "unit")?;
            text(&v, "location")?;
            let gst = v["gst"].as_str().unwrap_or("");
            if !matches!(gst, "" | "0" | "0.00") && parse_amount(gst).map_err(err)? > 10000 {
                return Err("GST exceeds 100%".into());
            }
        }
        "Employee" => {
            text(&v, "under")?;
        }
        "Unit" | "Godown" | "Stock Group" | "Stock Category" | "Employee Category" | "Employee Group" | "Attendance/Production Type" | "Cost Centre" | "Cost Category" | "Currency" | "Budget" | "Scenario" => {if !v["under"].is_null(){text(&v,"under")?;}}
        "Profile" => validate_profile(db, &v)?,
        _ => return Err("Invalid master".into()),
    }
    let changed = db
        .connection
        .execute(
            "INSERT INTO rea_catalog VALUES (?,?,?) ON CONFLICT DO NOTHING",
            params![kind, name.to_lowercase(), v.to_string()],
        )
        .map_err(sql)?;
    if changed == 0 {
        return Err("Master already exists. Choose a distinct name.".into());
    }
    Ok(v)
}
