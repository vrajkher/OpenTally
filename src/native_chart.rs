const CHOOSE: &str = "Chart of Accounts";
const GROUPS: &[(&str, &str)] = &[
    ("Groups", "Group"),
    ("Ledgers", "Ledger"),
    ("Voucher Types", "Voucher Type"),
    ("Cost Categories", "Cost Category"),
    ("Cost Centres", "Cost Centre"),
    ("Currencies", "Currency"),
    ("Budgets", "Budget"),
    ("Scenarios", "Scenario"),
    ("Stock Groups", "Stock Group"),
    ("Stock Items", "Stock Item"),
    ("Stock Categories", "Stock Category"),
    ("Units", "Unit"),
    ("Godowns", "Godown"),
    ("Employee Categories", "Employee Category"),
    ("Employee Groups", "Employee Group"),
    ("Employees", "Employee"),
    ("Attendance/Production Types", "Attendance/Production Type"),
    ("Pay Heads", "Pay Head"),
];
const VK: &[(&str, &str)] = &[
    ("Contra", "F4"),
    ("Credit Note", "Alt+F6"),
    ("Debit Note", "Alt+F5"),
    ("Journal", "F7"),
    ("Payment", "F5"),
    ("Purchase", "F9"),
    ("Receipt", "F6"),
    ("Sales", "F8"),
    ("Memorandum", ""),
    ("Reversing Journal", ""),
    ("Delivery Note", "Alt+F8"),
    ("Material In", ""),
    ("Material Out", ""),
    ("Physical Stock", "Ctrl+F7"),
    ("Receipt Note", "Alt+F9"),
    ("Rejections In", "Ctrl+F6"),
    ("Rejections Out", "Ctrl+F5"),
    ("Stock Journal", "Alt+F7"),
    ("Job Work In Order", ""),
    ("Job Work Out Order", ""),
    ("Purchase Order", "Ctrl+F9"),
    ("Sales Order", "Ctrl+F8"),
    ("Attendance", ""),
    ("Payroll", "Ctrl+F4"),
];
impl Setup {
    fn picker(&self) -> bool {
        matches!(
            self.mode.as_str(),
            CHOOSE | PICKER | "Alter" | "Master records"
        )
    }
    fn pick_start(&self) -> usize {
        self.pos.saturating_sub(17)
    }
    fn paint_picker(&self, c: &mut Canvas) {
        c.hits.clear();
        c.fill(0, 93, 1252, 699, 0xb5bec3);
        let vouchers = self.mode == PICKER;
        let records = self.mode == "Master records";
        let title = if vouchers {
            "Change Voucher Type"
        } else if records {
            GROUPS[self.category].0
        } else {
            &self.mode
        };
        let w = if records { 680 } else { 410 };
        let x = (1252 - w) / 2;
        c.fill(x + 20, 93, w - 40, 62, WHITE);
        c.text(x + 22, 98, w - 44, title, INK, 16, true, DT_CENTER);
        c.fill(x + 29, 129, w - 58, 23, 0xffe9af);
        let current = self.rows.get(self.pos).map_or("", |r| r.0.as_str());
        c.b(
            x + 34,
            128,
            w - 68,
            if self.query.is_empty() {
                current
            } else {
                &self.query
            },
        );
        c.panel(
            x,
            155,
            w,
            635,
            if vouchers {
                "List of Voucher Types"
            } else if records {
                title
            } else {
                "List of Masters"
            },
        );
        if records || vouchers {
            c.right(x + 10, 193, w - 22, "Create");
            c.hit(x, 193, w, 24, 218)
        } else {
            c.right(x + 10, 193, w - 22, "Change Company");
            c.hit(x, 193, w, 24, 219)
        }
        c.right(
            x + 10,
            217,
            w - 22,
            if self.query.is_empty() {
                "Type to search"
            } else {
                "Backspace to edit"
            },
        );
        let mut y = 244;
        let sections: &[(usize, &str)] = if vouchers {
            &[
                (0, "Accounting Vouchers"),
                (10, "Inventory Vouchers"),
                (18, "Order Vouchers"),
                (22, "Payroll Vouchers"),
                (24, "Derived Vouchers"),
            ]
        } else if records {
            &[]
        } else {
            &[
                (0, "Accounting Masters"),
                (8, "Inventory Masters"),
                (13, "Payroll Masters"),
            ]
        };
        let start = self.pick_start();
        if self.rows.is_empty() {
            c.t(x + 16, y, w - 32, "No masters yet. Choose Create.")
        }
        for (i, (name, detail, _)) in self.rows.iter().enumerate().skip(start).take(18) {
            if let Some((_, section)) = sections.iter().find(|(n, _)| *n == i) {
                c.b(x + 8, y, w - 14, section);
                y += 23
            }
            if i == self.pos {
                c.fill(x + 1, y, w - 2, 23, YELLOW)
            }
            c.t(x + 18, y, if records { 345 } else { w - 96 }, name);
            if !detail.is_empty() {
                c.right(
                    x + w - if records { 302 } else { 126 },
                    y,
                    if records { 286 } else { 110 },
                    detail,
                )
            }
            c.hit(x, y, w, 23, 500 + (i - start) as u32);
            y += 23;
        }
        c.button(3, 794, 140, 27, "Esc: Back");
        c.button(385, 794, 173, 13, "Enter: Accept");
        if records {
            c.button(151, 794, 185, 218, "Alt+C: Create")
        }
    }
}
impl Ui {
    fn chart_picker(&mut self, alter: bool) {
        self.setup.alter = alter;
        self.setup.start(if alter { "Alter" } else { CHOOSE });
        for (name, _) in GROUPS {
            self.setup.field(name, "")
        }
        self.setup.focus(1)
    }
    fn chart_records(&mut self, i: usize) {
        let kind = GROUPS[i].1;
        let s = &mut self.setup;
        s.category = i;
        s.start("Master records");
        let mut records = std::collections::BTreeMap::<String, String>::new();
        let mut put = |a: &str, b: &str| {
            if !a.is_empty() {
                records.insert(a.into(), b.into());
            }
        };
        match kind {
            "Group" => {
                for g in &s.groups {
                    put(
                        val(&g["name"]),
                        s.groups
                            .iter()
                            .find(|p| p["id"] == g["parent_id"])
                            .map_or("Primary", |p| val(&p["name"])),
                    )
                }
            }
            "Ledger" => {
                for l in &self.ledgers {
                    put(val(&l["name"]), val(&l["group"]))
                }
            }
            "Voucher Type" => {
                for (k, key) in VK {
                    put(k, key)
                }
                if s.alter {
                    for k in &OTHER[17..] {
                        put(k, parent_kind(k))
                    }
                }
            }
            "Stock Item" | "Unit" | "Godown" => {
                for l in self.extra.book["lots"].as_array().unwrap() {
                    match kind {
                        "Stock Item" => put(val(&l["item"]), val(&l["unit"])),
                        "Godown" => put(val(&l["location"]), "Inventory"),
                        _ => put(val(&l["unit"]), "Inventory"),
                    }
                }
            }
            "Currency" => put("INR", "Base currency"),
            "Scenario" => put("Optional entries", "Scenario effects"),
            _ => {}
        }
        for d in &self.docs {
            for a in d["splits"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|a| a["milli"].is_null())
            {
                match kind {
                    "Cost Category" => put(val(&a["detail"]), ""),
                    "Cost Centre" if d["type"] != "Payroll" => {
                        put(val(&a["label"]), val(&a["detail"]))
                    }
                    "Employee" if d["type"] == "Payroll" => put(val(&a["label"]), "Payroll"),
                    "Pay Head" if d["type"] == "Payroll" => {
                        if let Some(l) = d["lines"]
                            .as_array()
                            .unwrap()
                            .get(a["owner"].as_u64().unwrap_or(0).saturating_sub(1) as usize)
                        {
                            put(val(&l["ledger"]), "Payroll")
                        }
                    }
                    _ => {}
                }
            }
        }
        for m in s.catalog.iter().filter(|m| m["kind"] == kind) {
            put(
                val(&m["name"]),
                m["under"].as_str().unwrap_or(val(&m["unit"])),
            )
        }
        for (a, b) in records {
            s.field(&a, &b)
        }
    }
    pub(super) fn open_type(&mut self,t:&str)->Res<()> {
        if matches!(self.screen,FORM|TRADE){
            if self.screen==FORM && self.editing.is_null() && (matches!(t,"Payment"|"Receipt"|"Journal"|"Contra"|"Sales"|"Purchase"|"Payroll")||other_accounting(t)) {
                self.setup.mode.clear();
                if self.kind!=t {self.kind=t.into();self.choice=0;self.refresh_series(true)?;self.hint="Type changed • Check ledger sides and numbering before saving".into(); if t=="Reversing Journal"{self.reference_box()}}
                return Ok(())
            }
            if !self.editing.is_null() || self.screen==FORM && self.grid_dirty()
                || self.screen == TRADE
                    && (self.extra.form["rows"].as_array().unwrap().len() > 1
                        || self.extra.form["rows"][0]["name"] != ""
                        || self.extra.form["rows"][0]["rate"] != ""
                        || self.extra.form["note"] != ""
                        || self.extra.form["reference"] != "")
            {
                return Err("Esc to leave the draft before switching types".into());
            }
            self.screen = self.back
        }
        self.setup.mode.clear();
        match t {
            "Sales" | "Purchase" | "Payroll" | "Payment" | "Receipt" | "Journal" | "Contra" => {
                self.enter(t, Value::Null);
                if self.back == HOME && t == "Journal" {
                    self.repeat_entry()
                }
                Ok(())
            }
            _ => self.other_open(t, Value::Null, false),
        }
    }
    fn picker_key(&mut self, k: u32) -> Res<()> {
        let s = &mut self.setup;
        let records = s.mode == "Master records";
        if k == 27 {
            if records {
                let alter = s.alter;
                let i = s.category;
                self.chart_picker(alter);
                self.setup.focus(i)
            } else {
                s.mode.clear()
            }
            return Ok(());
        }
        if k == 219 {
            s.mode.clear();
            self.screen = COMPANY;
            return Ok(());
        }
        if matches!(k, 218 | 209) {
            let t = if records {
                GROUPS[s.category].1
            } else {
                "Voucher Type"
            };
            self.master_form(t);
            return Ok(());
        }
        if matches!(k, 38 | 40 | 35 | 36) {
            s.query.clear();
            s.pos = step(s.pos, k, s.rows.len());
            return Ok(());
        }
        if matches!(k,65..=90|48..=57|32|8) {
            if k == 8 {
                s.query.pop();
            } else {
                s.query
                    .push(char::from_u32(k).unwrap().to_ascii_lowercase())
            }
            let find = |q: &str| {
                s.rows
                    .iter()
                    .position(|r| r.0.to_lowercase().starts_with(q))
                    .or_else(|| s.rows.iter().position(|r| r.0.to_lowercase().contains(q)))
            };
            if let Some(i) = find(&s.query) {
                s.pos = i
            } else {
                s.query.pop();
                self.hint = "No matching master or voucher".into()
            }
            return Ok(());
        }
        if s.type_register() && (1100..1124).contains(&k) {
            s.pos = (k - 1100) as usize
        } else if (500..518).contains(&k) {
            s.pos = s.pick_start() + (k - 500) as usize
        } else if !matches!(k, 13 | 200) {
            return Ok(());
        }
        let Some((name, detail, _)) = s.rows.get(s.pos).cloned() else {
            return Ok(());
        };
        if s.mode == PICKER {
            return self.open_type(&name);
        }
        if !records {
            let i = s.pos;
            if i == 1 && !s.alter {
                s.mode.clear();
                self.screen = CHART;
                self.scroll = 0
            } else {
                self.chart_records(i)
            }
            return Ok(());
        }
        match GROUPS[s.category].1 {
            "Voucher Type" => {
                let result=self.db.run(json!({"company":self.db.book.id,"v":1,"op":"proposal","filter":{"kind":name,"date":self.day}}))?;
                let rule = &result["rule"];
                self.master_form("Voucher Type");
                let s = &mut self.setup;
                s.rows[0].1 = name;
                s.rows[1].1 = "Default".into();
                s.rows[4].1 = "0".into();
                if !rule.is_null() {
                    for (i, key) in [
                        "series", "mode", "start", "width", "prefix", "suffix", "reset",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let v = &rule[*key];
                        s.rows[i + 1].1 = v
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| v.to_string())
                    }
                }
                s.from_types = !s.alter;
                s.focus(2);
            }
            "Ledger" => {
                let opts = s
                    .groups
                    .iter()
                    .map(|g| val(&g["name"]).to_owned())
                    .collect();
                s.start("Ledger Alteration");
                s.field("Ledger", &name);
                s.add("Under", &detail, opts);
                s.focus(1)
            }
            "Group" => {
                self.chart_records(1);
                self.setup.rows.retain(|r| r.1 == name);
                self.setup.alter = true
            }
            "Scenario" => self.scenario_register(),
            _ => {
                s.start("Master details");
                s.field("Name", &name);
                s.field("Under / Unit", &detail)
            }
        }
        Ok(())
    }
}
