// A split-only revision preserves the original ledger and item totals.
use super::GUID;
use crate::store::*;
use duckdb::params;
use serde_json::{Value, json};
use std::collections::BTreeMap;
fn invalid(s: &str) -> StoreError {
    StoreError::Invalid(s.into())
}
fn field<'a>(row: &'a Value, k: &str) -> &'a str {
    row[k].as_str().unwrap_or("")
}
fn costs(doc: &Revision) -> BTreeMap<(usize, String), i128> {
    let mut totals = BTreeMap::new();
    for (i, p) in doc.postings.iter().enumerate() {
        for a in &p.allocations {
            *totals.entry((i, a.category.clone())).or_default() += i128::from(a.amount)
        }
    }
    totals
}
pub(super) fn write(db: &mut Store, q: &Value) -> Result<Value, StoreError> {
    let tx = db.connection.transaction()?;
    let id = q["id"]
        .as_i64()
        .ok_or_else(|| invalid("Select an imported voucher"))?;
    let (version,guid):(i32,String)=tx.query_row("SELECT revision,source_guid FROM current_vouchers WHERE id=? AND source_guid IS NOT NULL AND status='posted'",[id],|r|Ok((r.get(0)?,r.get(1)?)))?;
    if !guid.starts_with(GUID) || q["guid"] != guid || q["revision"] != version {
        return Err(invalid("Reopen the current imported voucher"));
    }
    let rows = q["rows"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| invalid("Supply allocation lines"))?;
    let reason = required_text(field(q, "reason"), "Reason", 500)?;
    let mut doc = read_revision(&tx, id, version)?;
    ensure_open(&tx, &doc.date)?;
    ensure_unmatched(&tx, id, version)?;
    let next = version + 1;
    let stock = q["stock"] == true;
    if !stock {
        let before = costs(&doc);
        for p in &mut doc.postings {
            p.allocations.clear()
        }
        for row in rows {
            let i = field(row, "owner")
                .parse::<usize>()
                .ok()
                .and_then(|v| v.checked_sub(1))
                .ok_or_else(|| invalid("Select a posting number"))?;
            let p = doc
                .postings
                .get_mut(i)
                .ok_or_else(|| invalid("Unknown posting"))?;
            p.allocations.push(Allocation {
                category: required_text(field(row, "category"), "Category", 100)?.into(),
                centre: required_text(field(row, "centre"), "Centre", 100)?.into(),
                amount: parse_amount(field(row, "amount"))?,
            });
        }
        if costs(&doc) != before {
            return Err(invalid("Keep the total for each posting and cost category"));
        }
    }
    save_revision(
        &tx,
        id,
        next,
        None,
        &doc,
        Audit {
            actor: "REA Windows",
            action: "source override",
            reason,
        },
    )?;
    if stock {
        let sign = match doc.type_name.as_str() {
            "Sales" => -1,
            "Purchase" => 1,
            _ => return Err(invalid("Select a sale or purchase")),
        };
        for (i, row) in rows.iter().enumerate() {
            let item = required_text(field(row, "item"), "Item", 200)?;
            let unit = required_text(field(row, "unit"), "Unit", 60)?;
            let location = required_text(field(row, "location"), "Godown", 100)?;
            let batch = validated_text(field(row, "batch"), "Batch", 100)?;
            let qty = crate::entry::quantity(field(row, "qty"))? * sign;
            let amount = parse_amount(field(row, "amount"))?;
            tx.execute(
                "INSERT INTO trade_items VALUES (?,?,?,?,?,?,?,?,?)",
                params![id, next, i as i32, item, unit, location, batch, qty, amount],
            )?;
        }
        let changed:bool=tx.query_row("SELECT EXISTS(SELECT item,unit FROM stock_moves WHERE voucher_id=? AND revision IN (?,?) GROUP BY item,unit HAVING sum(if(revision=?,milli,-milli))<>0 OR sum(if(revision=?,value_paise,-value_paise))<>0)",params![id,version,next,version,version],|r|r.get(0))?;
        if changed {
            return Err(invalid("Keep the quantity and value of each stock item"));
        }
    } else {
        tx.execute("INSERT INTO trade_items SELECT voucher_id,?,ordinal,item,unit,location_name,batch,milli,value_paise FROM stock_moves WHERE voucher_id=? AND revision=?",params![next,id,version])?;
    }
    crate::workbook::inventory(&tx, "9999-12-31")?;
    tx.commit()?;
    Ok(json!({"id":id,"revision":next,"code":doc.code}))
}
