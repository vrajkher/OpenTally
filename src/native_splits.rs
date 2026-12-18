const SPLIT_STOCK: &str = "Imported stock allocations";
const SPLIT_COST: &str = "Imported cost allocations";
impl Setup {
    fn split_width(&self) -> usize {
        match self.mode.as_str() {
            SPLIT_STOCK => 6,
            SPLIT_COST => 4,
            _ => 0,
        }
    }
    fn split_keys(&self) -> &'static [&'static str] {
        if self.mode == SPLIT_STOCK {
            &["item", "unit", "location", "batch", "qty", "amount"]
        } else {
            &["owner", "category", "centre", "amount"]
        }
    }
    fn add_split(&mut self, row: &Value) {
        for key in self.split_keys() {
            let v = match *key {
                "item" | "centre" => val(&row["label"]).to_owned(),
                "amount" => money(&row["amount"]),
                "category" => val(&row["detail"]).to_owned(),
                "owner" => row["owner"].to_string(),
                "qty" => {
                    let q = row["milli"].as_i64().unwrap_or(0).unsigned_abs();
                    format!("{}.{:03}", q / 1000, q % 1000)
                }
                _ => val(&row[*key]).to_owned(),
            };
            self.field(
                match *key {
                    "owner" => "Posting line number",
                    "category" => "Cost category",
                    "centre" => "Centre / employee",
                    "item" => "Stock item",
                    "unit" => "Unit",
                    "location" => "Godown",
                    "batch" => "Batch",
                    "qty" => "Quantity",
                    _ => "Amount",
                },
                &v,
            )
        }
    }
}
impl Ui {
    fn edit_splits(&mut self) -> Res<()> {
        let d = self.active().ok_or("Select an imported voucher")?;
        if d["imported"] != true || d["status"] != "posted" {
            return Err("Select a posted imported voucher".into());
        }
        let splits = d["splits"].as_array().unwrap();
        if splits.is_empty() {
            return Err("Voucher has no allocations".into());
        }
        let stock = splits[0]["milli"].is_number();
        let s = &mut self.setup;
        s.start(if stock { SPLIT_STOCK } else { SPLIT_COST });
        s.field("Reason for change", "");
        for row in splits.iter().filter(|r| r["milli"].is_number() == stock) {
            s.add_split(row)
        }
        self.editing = d;
        Ok(())
    }
    fn accept_splits(&mut self) -> Res<()> {
        let s = &self.setup;
        let keys = s.split_keys();
        let mut rows = vec![];
        for start in (1..s.rows.len()).step_by(keys.len()) {
            let mut row = json!({});
            for (i, k) in keys.iter().enumerate() {
                row[*k] = json!(s.get(start + i))
            }
            rows.push(row)
        }
        let d = &self.editing;
        let a=self.db.run(json!({"company":self.db.book.id,"v":1,"op":"reallocate","id":d["id"],"guid":d["guid"],"revision":d["revision"],"rows":rows,"stock":s.mode==SPLIT_STOCK,"reason":s.get(0)}))?;
        self.setup.mode.clear();
        self.reload()?;
        self.hint = format!("Allocations saved   •   Revision {}", a["revision"]);
        Ok(())
    }
}
