use super::*;
fn amount(v: &Value) -> Result<i128> {
    v.as_str()
        .and_then(|s| s.parse().ok())
        .ok_or("Missing REA opening or amount".into())
}

// The isolated REA fixture has zero opening stock and no separate stock ledger.
pub(super) fn statements(db: &Store,from:&str,to:&str) -> Result<Value> {
    let tb = json!(db.trial_balance(period(from,to)).map_err(err)?);
    let groups = json!(db.groups().map_err(err)?);
    let groups = groups.as_array().unwrap();
    let book = db.workbook(period(from,to)).map_err(err)?;
    let mut opening=0;
    for item in book["opening_stock"].as_array().unwrap(){opening+=amount(&item["average"])?;}
    let mut retained=opening;
    let mut closing = 0;
    for item in book["stock"].as_array().unwrap() {
        closing += amount(&item["average"])?;
    }
    let mut assets = vec![];
    let mut liabilities = vec![];
    let (mut sales, mut purchases, mut direct, mut indirect, mut income) = (0, 0, 0, 0, 0);
    let (mut left, mut right) = (closing, 0);
    for l in tb["rows"].as_array().unwrap() {
        let n = amount(&l["closing_paise"])?;
        if n == 0 && amount(&l["opening_paise"])?==0 {
            continue;
        }
        let mut g = groups.iter().find(|g| g["name"] == l["group"]);
        for _ in 0..groups.len() {
            let Some(group) = g else { break };
            if group["parent_id"].is_null() {
                break;
            }
            g = groups.iter().find(|p| p["id"] == group["parent_id"]);
        }
        let root = g.and_then(|v| v["name"].as_str()).unwrap_or("Bank");
        let n=if matches!(root,"Sales Accounts"|"Purchase Accounts"|"Direct Expenses"|"Indirect Expenses"|"Direct Incomes"|"Indirect Incomes"){
          let prior=amount(&l["opening_paise"])?;retained-=prior;n-prior
        }else{n};
        match root {
            "Sales Accounts" => sales -= n,
            "Purchase Accounts" => purchases += n,
            "Direct Expenses" => direct += n,
            "Indirect Expenses" => indirect += n,
            "Direct Incomes" | "Indirect Incomes" => income -= n,
            "Capital Account" | "Current Liabilities" | "Duties & Taxes" => {
                right -= n;
                liabilities.push(json!([l["ledger"], (-n).to_string()]));
            }
            "Bank" | "Cash-in-Hand" | "Current Assets" => {
                left += n;
                assets.push(json!([l["ledger"], n.to_string()]));
            }
            _ => return Err(format!("Unmapped REA group {root}")),
        }
    }
    if retained!=0 {right+=retained;liabilities.push(json!(["Prior earnings",retained.to_string()]));}
    let cost = opening + purchases + direct - closing;
    let net = sales + income - cost - indirect;
    right += net;
    if left != right {
        return Err("Balance Sheet did not reconcile".into());
    }
    assets.push(json!(["Closing Stock", closing.to_string()]));
    liabilities.push(json!(["Profit & Loss A/c", net.to_string()]));
    Ok(
        json!({"assets":assets,"liabilities":liabilities,"total":left.to_string(),"net":net.to_string(),"cost":cost.to_string(),
 "pl":[["Opening stock",opening.to_string()],["Sales Accounts",sales.to_string()],["Other Income",income.to_string()],["Purchase Accounts",purchases.to_string()],["Direct Expenses",direct.to_string()],["Less closing stock",closing.to_string()],["Cost of sales",cost.to_string()],["Indirect Expenses",indirect.to_string()]]}),
    )
}
