use super::OTHER;
use crate::store::*;
use duckdb::params;
use serde_json::{Value, json};
fn invalid(s: &str) -> StoreError {
    StoreError::Invalid(s.to_owned())
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

pub(super) fn write(db: &mut Store, q: &Value,from:&str,to:&str) -> Result<Value, StoreError> {
    let tx = db.connection.transaction()?;
    let f = &q["voucher"];
    let kind = text(&q["kind"]);
    let ledger_trade=matches!(kind,"Sales"|"Purchase"|"Payroll");
    if !OTHER.contains(&kind) && !ledger_trade {
        return Err(invalid("Unknown voucher type"));
    }
    let cancel = q["cancel"] == true;
    let date = validated_date(text(&f["date"]))?;
    if !(from..=to).contains(&date) {
        return Err(invalid("Outside REA year"));
    }
    ensure_open(&tx, date)?;
    let reason = text(&q["reason"]);
    let (id, rev, code, series, action) = if let Some(id) = q["id"].as_i64() {
        let (version,old,status,code,series):(i32,String,String,String,String)=tx.query_row(
 "SELECT revision,voucher_date::VARCHAR,status,code,series FROM current_vouchers WHERE id=? AND type_name=? AND source_guid IS NULL AND (NOT ? OR NOT EXISTS (SELECT 1 FROM entry_forms ef WHERE ef.voucher_id=current_vouchers.id AND ef.revision=current_vouchers.revision))",params![id,kind,ledger_trade],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
        if q["revision"] != version || status == "cancelled" || cancel && old != date {
            return Err(invalid("Reopen the current voucher before changing it"));
        }
        ensure_open(&tx, &old)?;
        ensure_unmatched(&tx, id, version)?;
        required_text(reason, "Reason", 500)?;
        crate::series::check_move(&tx, id, kind, &series, &code, date)?;
        (
            id,
            version + 1,
            code,
            series,
            if cancel { "cancelled" } else { "altered" },
        )
    } else {
        if cancel || !q["id"].is_null() || !q["revision"].is_null() {
            return Err(invalid("Select an existing voucher"));
        }
        let series = f["series"].as_str().filter(|v| !v.is_empty());
        let (code, series) = if series.is_some() || crate::series::rule(&tx, kind, None)?.is_some()
        {
            crate::series::allocate(
                &tx,
                kind,
                date,
                f["number"].as_str().filter(|v| !v.is_empty()),
                false,
                series,
            )?
        } else {
            if !text(&f["number"]).is_empty() {
                return Err(invalid("Configure manual numbering first"));
            }
            let n:i64=tx.query_row("SELECT coalesce(max(try_cast(code AS BIGINT)),0)+1 FROM current_vouchers WHERE type_name=?",[kind],|r|r.get(0))?;
            (n.to_string(), String::new())
        };
        let id:i64=tx.query_row("INSERT INTO book_vouchers(kind,local_number) SELECT 'other',coalesce(max(local_number),0)+1 FROM book_vouchers WHERE kind='other' RETURNING id",[],|r|r.get(0))?;
        (id, 1, code, series, "created")
    };
    let mut doc = Revision {
        type_name: kind.into(),
        date: date.into(),
        status: if cancel {
            "cancelled"
        } else if matches!(kind, "Memorandum" | "Reversing Journal") {
            "optional"
        } else {
            "posted"
        }
        .into(),
        series,
        code,
        cash_ledger_id: None,
        source_revision: None,
        postings: vec![],
        reference: validated_text(text(&f["reference"]), "Reference", 100)?.into(),
        narration: validated_text(text(&f["narration"]), "Narration", 500)?.into(),
    };
    if !cancel && (super::other_accounting(kind)||ledger_trade) {
        let lines = serde_json::from_value(f["postings"].clone())
            .map_err(|_| invalid("Enter ledger lines"))?;
        let parent=match super::parent_kind(kind){"Payment"=>VoucherKind::Payment,"Receipt"=>VoucherKind::Receipt,_=>VoucherKind::Journal};
 (doc.cash_ledger_id,doc.postings)=prepare_compound(&tx,parent,lines)?;
        if doc
            .postings
            .iter()
            .all(|p| p.ledger_id == doc.postings[0].ledger_id)
        {
            return Err(invalid("Choose distinct accounts"));
        }
        if kind == "Reversing Journal" {
            let until = validated_date(&doc.reference)?;
            if until < date || until > to {
                return Err(invalid("Use a valid scenario end date in the test year"));
            }
        }
    }
    save_revision(
        &tx,
        id,
        rev,
        None,
        &doc,
        Audit {
            actor: "REA Windows",
            action,
            reason,
        },
    )?;
    if !cancel && !super::other_accounting(kind) && !ledger_trade {
        let rows = f["rows"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| invalid("Add at least one line"))?;
        let mut transferred = 0i128;
        let mut counts = std::collections::HashSet::new();
        for (i, row) in rows.iter().enumerate() {
            let name = required_text(text(&row["name"]), "Item or employee", 200)?;
            let unit = required_text(text(&row["unit"]), "Unit or attendance type", 60)?;
            let raw = text(&row["qty"]);
            let qty = if kind == "Physical Stock" && matches!(raw, "0" | "0.0" | "0.00" | "0.000") {
                0
            } else {
                crate::entry::quantity(raw)?
            };
            if kind == "Attendance" {
                continue;
            }
            let location = required_text(text(&row["location"]), "Godown", 100)?;
            let batch = validated_text(text(&row["batch"]), "Batch", 100)?;
            if kind.ends_with("Order") {
                if !text(&row["value"]).is_empty() {
                    parse_amount(text(&row["value"]))?;
                }
                continue;
            }
            let movement = match kind {
                "Stock Journal" => match text(&row["direction"]) {
                    "In" => qty,
                    "Out" => -qty,
                    _ => return Err(invalid("Choose In or Out")),
                },
                "Physical Stock" => {
                    if !counts.insert((name, unit, location, batch)) {
                        return Err(invalid("Duplicate stock count"));
                    }
                    let prior:i64=tx.query_row("SELECT coalesce(sum(milli),0)::BIGINT FROM stock_moves i JOIN current_vouchers v ON i.voucher_id=v.id AND i.revision=v.revision WHERE v.status='posted' AND (v.voucher_date<?::DATE OR (v.voucher_date=?::DATE AND v.id<?)) AND item=? AND unit=? AND location_name=? AND batch=?",params![date,date,id,name,unit,location,batch],|r|r.get(0))?;
                    qty.checked_sub(prior)
                        .ok_or_else(|| invalid("Invalid stock count"))?
                }
                "Delivery Note" | "Rejections Out" | "Material Out" => -qty,
                _ => qty,
            };
            if movement == 0 {
                continue;
            }
            let value = parse_amount(text(&row["value"]))?;
            if kind == "Stock Journal" {
                transferred += i128::from(movement.signum()) * i128::from(value)
            }
            tx.execute(
                "INSERT INTO trade_items VALUES (?,?,?,?,?,?,?,?,?)",
                params![
                    id, rev, i as i32, name, unit, location, batch, movement, value
                ],
            )?;
        }
        if transferred != 0 {
            return Err(invalid(
                "Stock Journal inward and outward values must match",
            ));
        }
        tx.execute(
            "INSERT INTO entry_forms VALUES (?,?,?)",
            params![id, rev, f.to_string()],
        )?;
    }
    crate::workbook::inventory(&tx, "9999-12-31")?;
    tx.commit()?;
    Ok(json!({"id":id,"revision":rev,"code":doc.code,"status":doc.status,"date":date}))
}
