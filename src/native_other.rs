// Uses the same keyboard list and option picker as the Windows master editor.
const PICKER: &str = "Other Vouchers";
fn row_size(kind: &str) -> usize {
    match kind {
        "Attendance" => 3,
        "Stock Journal" => 7,
        _ => 6,
    }
}
impl Ui {
    fn scenario_register(&mut self) {
        let mut totals = std::collections::BTreeMap::<String, i128>::new();
        let s = &mut self.setup;
        s.start("Scenario effects");
        for d in &self.docs {
            if d["status"] != "optional"
                || val(&d["date"]) > self.day.as_str()
                || (d["type"] == "Reversing Journal" && val(&d["reference"]) < self.day.as_str())
            {
                continue;
            }
            for l in d["lines"].as_array().unwrap() {
                let n = val(&l["amount"]).parse::<i128>().unwrap_or(0);
                *totals.entry(val(&l["ledger"]).into()).or_default() +=
                    if l["side"] == "debit" { n } else { -n };
            }
        }
        s.field("Scenario movement through", &self.day);
        for (ledger, total) in totals {
            s.field(
                &ledger,
                &format!(
                    "{}.{:02} {}",
                    total.abs() / 100,
                    total.abs() % 100,
                    if total < 0 { "Cr" } else { "Dr" }
                ),
            )
        }
    }
    fn other_picker(&mut self) {
        self.setup.start(PICKER);
        for (t, key) in VK {
            self.setup.field(t, key)
        }
        for t in &OTHER[17..] {
            self.setup.field(t, parent_kind(t))
        }
        let pos = if matches!(self.screen, FORM | TRADE) {
            self.setup
                .rows
                .iter()
                .position(|r| r.0 == self.kind)
                .unwrap_or(4)
        } else {
            4
        };
        self.setup.focus(pos)
    }
    fn append_other(&mut self, row: &Value) {
        let s = &mut self.setup;
        let attendance = self.kind == "Attendance";
        let mut names: Vec<String> = s
            .catalog
            .iter()
            .filter(|m| m["kind"] == if attendance { "Employee" } else { "Stock Item" })
            .map(|m| val(&m["name"]).into())
            .collect();
        if attendance {
            for d in self.docs.iter().filter(|d| d["type"] == "Payroll") {
                for a in d["splits"].as_array().unwrap() {
                    names.push(val(&a["label"]).into())
                }
            }
        } else {
            names.extend(
                self.extra.book["stock"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|m| val(&m["item"]).to_string()),
            )
        }
        names.sort();
        names.dedup();
        let number = 1 + (s.rows.len() - 6) / row_size(&self.kind);
        s.add(
            &format!(
                "{}    {}",
                number,
                if attendance { "Employee" } else { "Stock item" }
            ),
            val(&row["name"]),
            names,
        );
        s.field(
            if attendance {
                "Attendance / production type"
            } else {
                "Unit"
            },
            val(&row["unit"]),
        );
        s.field(
            if self.kind == "Physical Stock" {
                "Counted quantity"
            } else {
                "Quantity"
            },
            val(&row["qty"]),
        );
        if !attendance {
            s.field(
                "Godown",
                if row.is_null() {
                    "Main Location"
                } else {
                    val(&row["location"])
                },
            );
            s.field("Batch", val(&row["batch"]));
            s.field(
                if self.kind == "Physical Stock" {
                    "Adjustment value"
                } else {
                    "Line value"
                },
                val(&row["value"]),
            );
            if self.kind == "Stock Journal" {
                s.add(
                    "Movement",
                    if row.is_null() {
                        if number == 1 { "Out" } else { "In" }
                    } else {
                        val(&row["direction"])
                    },
                    words(&["Out", "In"]),
                )
            }
        }
    }
    pub(super) fn other_open(&mut self, kind: &str, d: Value, cancel: bool) -> Res<()> {
        self.setup.mode.clear();
        if other_accounting(kind) {
            self.enter(kind, d);

            if cancel {
                self.screen = CANCEL;
                self.focus(5)
            } else if kind == "Reversing Journal" && self.editing.is_null() {
                self.reference_box()
            }
            return Ok(());
        }
        let form: Value = if d.is_null() {
            Value::Null
        } else {
            serde_json::from_str(val(&d["form"])).map_err(|_| "Missing original form")?
        };
        self.kind = kind.into();
        self.editing = d;
        self.fields[4] = if self.editing.is_null() {
            self.day.clone()
        } else {
            val(&self.editing["date"]).into()
        };
        self.refresh_series(true)?;
        let s = &mut self.setup;
        s.start(kind);
        s.field("Date (YYYY-MM-DD)", &self.fields[4]);
        s.field("Party / Reference", val(&form["reference"]));
        s.field("Narration", val(&form["narration"]));
        s.field("Reason for change", "");
        s.add("Numbering series", &s.series.clone(), s.names.clone());
        s.field(
            "Manual / override number",
            if self.editing.is_null() {
                ""
            } else {
                val(&self.editing["code"])
            },
        );
        if let Some(rows) = form["rows"].as_array() {
            for r in rows {
                self.append_other(r)
            }
        } else {
            self.append_other(&Value::Null)
        }
        self.setup.focus(if cancel { 3 } else { 1 });
        self.setup.cancel_other = cancel;
        Ok(())
    }
    fn other_accept(&mut self) -> Res<()> {
        let s = &self.setup;
        let mut rows = vec![];
        for i in (6..s.rows.len()).step_by(row_size(&self.kind)) {
            let mut row = json!({"name":s.get(i),"unit":s.get(i+1),"qty":s.get(i+2)});
            if self.kind != "Attendance" {
                row["location"] = json!(s.get(i + 3));
                row["batch"] = json!(s.get(i + 4));
                row["value"] = json!(s.get(i + 5));
                if self.kind == "Stock Journal" {
                    row["direction"] = json!(s.get(i + 6))
                }
            }
            rows.push(row)
        }
        let d = &self.editing;
        if !d.is_null() && (s.get(4) != val(&d["series"]) || s.get(5) != val(&d["code"])) {
            return Err("Alteration keeps the original number and series".into());
        }
        let r=self.db.run(json!({"v":1,"company":self.db.book.id,"op":"other","kind":self.kind,"id":d["id"],"revision":d["revision"],"reason":s.get(3),"cancel":s.cancel_other,"voucher":{"date":s.get(0),"reference":s.get(1),"narration":s.get(2),"series":s.get(4),"number":s.get(5),"rows":rows}}))?;
        self.setup.mode.clear();
        self.screen = DAY;
        self.whole = false;
        self.day = val(&r["date"]).into();
        self.reload()?;
        self.index = self
            .list()
            .iter()
            .position(|v| v["id"] == r["id"])
            .unwrap_or(0);
        self.hint = format!(
            "{} No. {}   •   {}   •   Revision {}",
            self.kind,
            val(&r["code"]),
            val(&r["status"]),
            r["revision"]
        );
        Ok(())
    }
    fn reference_box(&mut self) {
        self.setup.start("Voucher reference");
        self.setup.field(
            if self.kind == "Reversing Journal" {
                "Valid until (YYYY-MM-DD)"
            } else {
                "Reference"
            },
            &self.reference,
        )
    }
}
