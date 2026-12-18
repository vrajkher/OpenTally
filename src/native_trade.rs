use super::*;
pub(super) const TRADE: usize = 8;
pub(super) const STOCK: usize = 9;
pub(super) const PL: usize = 10;
pub(super) const BS: usize = 11;
pub(super) const CHART: usize = 12;
pub(super) const PAY: usize = 13;
pub(super) const LEDGER: usize = 14;
pub(super) const KEYS: [u32; 11] = [67, 65, 72, 86, 75, 66, 80, 83, 84, 87, 81];

#[derive(Default)]
pub(super) struct Extra {
    pub book: Value,
    pub statements: Value,
    pub fifo: bool,
    pub ledger: String,
    pub form: Value,
    row: usize,
    active: usize,
    pub preview: Value,
    typed: bool,
    sel: usize,
}
const FIELDS: [&str; 15] = [
    "party",
    "account",
    "name",
    "qty",
    "rate",
    "divisor",
    "unit",
    "location",
    "batch",
    "percent",
    "tax",
    "reference",
    "note",
    "reason",
    "date",
];
fn signed(v: &Value) -> String {
    if val(v).starts_with('-') {
        format!("({})", money(v))
    } else {
        money(v)
    }
}
fn fresh(pay: bool) -> Value {
    json!({"name":"","qty":if pay{"1"}else{""},"rate":"","unit":if pay{""}else{"REApc"},"location":if pay{""}else{"Main Location"},"batch":"","divisor":"1"})
}
impl Ui {
    pub(super) fn start_trade(&mut self, k: &str, d: Value) -> Res<()> {
        let pay = k == "Payroll";
        let mut f = if d.is_null() {
            json!({"kind":k,"company":self.db.book.name,"date":self.day,"party":"Cash","account":match k{"Sales"=>if self.db.book.id=="100000"{"REA Sales"}else{"Sales"},"Purchase"=>if self.db.book.id=="100000"{"REA Purchase"}else{"Purchase"},_=>if self.db.book.id=="100000"{"REA Basic"}else{"Basic"}},"reference":"","note":"","reason":"","percent":"0","tax":"","rows":[fresh(pay)]})
        } else {
            let mut f: Value =
                serde_json::from_str(val(&d["form"])).map_err(|_| "No editable Windows form")?;
            if !f["second"].is_null() {
                return Err("Use the profile editor for this voucher".into());
            }
            for key in ["party", "account", "tax"] {
                f[key] = self
                    .ledgers
                    .iter()
                    .find(|l| l["id"] == f[key])
                    .map(|l| l["name"].clone())
                    .unwrap_or(json!(""));
            }
            f["reason"] = json!("");
            f
        };
        let base = f["account"].clone();
        for row in f["rows"].as_array_mut().unwrap() {
            row["account"] = if row["account"].is_null() {
                base.clone()
            } else {
                self.ledgers
                    .iter()
                    .find(|l| l["id"] == row["account"])
                    .ok_or("Missing line ledger")?["name"]
                    .clone()
            };
        }
        f["id"] = d["id"].clone();
        f["expected_revision"] = d["revision"].clone();
        self.back = self.screen;
        self.screen = TRADE;
        self.editing = d;
        self.kind = k.into();
        self.extra.form = f;
        self.extra.preview = Value::Null;
        self.extra.row = 0;
        self.trade_focus(if self.editing.is_null() { 0 } else { 3 });
        self.refresh_series(true)?;
        Ok(())
    }
    fn trade_focus(&mut self, i: usize) {
        self.extra.active = i;
        self.extra.typed = false;
        self.extra.sel = 0;
    }
    fn order(&self) -> Vec<usize> {
        let mut v = if self.kind == "Payroll" {
            vec![0, 2, 1, 3, 5, 4]
        } else {
            vec![0, 1, 2, 3, 4, 6, 7, 8]
        };
        if self.extra.form["profile"].is_null() {
            v.extend([9, 10])
        }
        v.extend([11, 12]);
        if !self.editing.is_null() {
            v.push(13)
        }
        v
    }
    fn get(&self, i: usize) -> &str {
        let e = &self.extra;
        let f = if (1..=8).contains(&i) {
            &e.form["rows"][e.row]
        } else {
            &e.form
        };
        val(&f[FIELDS[i]])
    }
    fn set(&mut self, i: usize, s: String) {
        let e = &mut self.extra;
        let f = if (1..=8).contains(&i) {
            &mut e.form["rows"][e.row]
        } else {
            &mut e.form
        };
        f[FIELDS[i]] = json!(s);
        e.preview = Value::Null
    }
    pub(super) fn type_trade(&mut self, ch: char) {
        let i = self.extra.active;
        let mut s = if self.extra.typed {
            self.get(i).to_owned()
        } else {
            String::new()
        };
        if ch == '\x08' {
            s.pop();
        } else if s.len() < 480 {
            s.push(ch)
        }
        self.set(i, s);
        self.extra.typed = true;
        self.extra.sel = 0;
    }
    fn candidates(&self) -> Vec<String> {
        let i = self.extra.active;
        let mut opts: Vec<String> = match i {
            0 | 1 | 10 => self
                .ledgers
                .iter()
                .filter(|l| i == 0 || l["kind"] == "general")
                .map(|l| val(&l["name"]).to_string())
                .collect(),
            2 if self.kind == "Payroll" => self
                .docs
                .iter()
                .filter(|d| d["type"] == "Payroll" && d["status"] == "posted")
                .flat_map(|d| d["splits"].as_array().unwrap())
                .map(|p| val(&p["label"]).to_string())
                .collect(),
            2 => self.extra.book["stock"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| val(&s["item"]).to_string())
                .collect(),
            _ => vec![],
        };
        let kind = match i {
            2 if self.kind == "Payroll" => "Employee",
            2 => "Stock Item",
            6 => "Unit",
            7 => "Godown",
            _ => "",
        };
        opts.extend(
            self.setup
                .catalog
                .iter()
                .filter(|m| m["kind"] == kind)
                .map(|m| val(&m["name"]).to_string()),
        );
        opts.sort();
        opts.dedup();
        if self.extra.typed {
            opts.retain(|s| s.to_lowercase().contains(&self.get(i).to_lowercase()))
        } else if let Some(pos) = opts.iter().position(|s| s == self.get(i)) {
            opts.rotate_left(pos)
        }
        opts
    }
    pub(super) fn resolve_trade(&mut self, commit: bool, cancel: bool) -> Res<()> {
        let mut f = self.extra.form.clone();
        f["account"] = f["rows"][0]["account"].clone();
        let base = f["account"].clone();
        for row in f["rows"].as_array_mut().unwrap() {
            row["account"] = if row["account"] == base {
                Value::Null
            } else {
                self.ledgers
                    .iter()
                    .find(|l| l["name"] == row["account"])
                    .ok_or("Choose a ledger on each line")?["id"]
                    .clone()
            }
        }
        for key in ["party", "account", "tax"] {
            if key == "tax" && f[key] == "" {
                f[key] = Value::Null;
                continue;
            }
            f[key] = self
                .ledgers
                .iter()
                .find(|l| l["name"] == f[key])
                .ok_or(format!("Choose an existing {key} ledger"))?["id"]
                .clone();
        }
        self.bind_series(&mut f)?;
        f["actor"] = json!("REA Windows");
        f["request_id"] = Value::Null;
        f["commit"] = json!(commit);
        f["cancel"] = json!(cancel);
        let result = self
            .db
            .run(json!({"company":self.db.book.id,"v":1,"op":"entry","form":f}))?;
        if !commit {
            self.extra.preview = result;
            self.hint = "Preview only. Ctrl+A accepts this voucher.".into();
            return Ok(());
        }
        self.day = val(&self.extra.form["date"]).into();
        self.screen = DAY;
        self.whole = false;
        self.index = 0;
        self.reload()?;
        self.index = self
            .list()
            .iter()
            .position(|d| d["id"] == result["id"])
            .unwrap_or(0);
        self.hint = format!(
            "{} No. {}    •    {}    •    Revision {}",
            self.kind,
            val(&result["code"]),
            if cancel { "Cancelled" } else { "Saved" },
            result["revision"]
        );
        Ok(())
    }
    pub(super) fn trade_key(&mut self, k: u32) -> Res<()> {
        let i = self.extra.active;
        let opts = self.candidates();
        let order = self.order();
        let p = order.iter().position(|f| *f == i).unwrap_or(0);
        match k {
            27 => self.screen = self.back,
            113 => self.trade_focus(14),
            309 | 310 if !self.extra.form["profile"].is_null() => {}
            300..=314 => self.trade_focus((k - 300) as usize),
            400..=599 => {
                self.extra.sel = self.extra.sel.saturating_sub(8) + (k - 400) as usize;
                return self.trade_key(13);
            }
            38 | 40 if !opts.is_empty() => self.extra.sel = step(self.extra.sel, k, opts.len()),
            203 | 38 => self.trade_focus(order[p.saturating_sub(1)]),
            13 | 9 | 40 => {
                if matches!(i, 0 | 1 | 2 | 10)
                    && !(i == 10
                        && self.get(i).is_empty()
                        && matches!(self.get(9), "0" | "0.00" | ""))
                {
                    if let Some(n) = opts.get(self.extra.sel) {
                        let changed = self.get(i) != n || self.extra.typed;
                        self.set(i, n.clone());
                        if i == 2 && changed && self.kind != "Payroll" {
                            let item = self
                                .setup
                                .catalog
                                .iter()
                                .find(|v| v["kind"] == "Stock Item" && v["name"] == *n)
                                .cloned();
                            let profile = !self.extra.form["profile"].is_null();
                            let row = &mut self.extra.form["rows"][self.extra.row];
                            row["gst"] = json!("");
                            if let Some(m) = item {
                                row["unit"] = m["unit"].clone();
                                row["location"] = m["location"].clone();
                                if profile {
                                    row["gst"] = m["gst"].clone()
                                }
                            }
                        }
                    } else if i != 2 {
                        return Err("No matching ledger".into());
                    }
                }
                if matches!(i, 6 | 7) && self.extra.typed && !opts.is_empty() {
                    self.set(i, opts[self.extra.sel].clone())
                }
                if i == 14 {
                    self.trade_focus(0)
                } else if let Some(next) = order.get(p + 1) {
                    self.trade_focus(*next)
                } else {
                    return self.resolve_trade(false, false);
                }
            }
            204 | 45 => {
                let rows = self.extra.form["rows"].as_array_mut().unwrap();

                let mut row = fresh(self.kind == "Payroll");
                row["account"] = rows[self.extra.row]["account"].clone();
                rows.push(row);
                self.extra.row = rows.len() - 1;
                self.extra.preview = Value::Null;
                self.trade_focus(2)
            }
            205 | 46 => {
                let rows = self.extra.form["rows"].as_array_mut().unwrap();
                if rows.len() == 1 {
                    return Err("At least one row is required".into());
                }
                rows.remove(self.extra.row);
                self.extra.row = self.extra.row.min(rows.len() - 1);
                self.extra.preview = Value::Null;
                self.trade_focus(2)
            }
            33 | 34 => {
                self.extra.row = step(
                    self.extra.row,
                    if k == 33 { 38 } else { 40 },
                    self.extra.form["rows"].as_array().unwrap().len(),
                );
                self.trade_focus(2)
            }
            206 | 123 => return self.resolve_trade(false, false),
            200 => {
                self.resolve_trade(false, false)?;
                self.setup.start("Review postings");
                self.hint = "Check debit and credit lines. Esc to edit, Ctrl+A to save.".into()
            }
            202 if !self.editing.is_null() => {
                if self.extra.form["reason"] == "" {
                    self.trade_focus(13);
                    return Err("Enter a reason and press Alt+X again".into());
                }
                if self.hint == "Confirm cancellation with Alt+X" {
                    return self.resolve_trade(true, true);
                }
                self.hint = "Confirm cancellation with Alt+X".into();
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn trade_paint(&self, c: &mut Canvas) {
        let pay = self.kind == "Payroll";
        let e = &self.extra;
        c.fill(0, 93, 1252, 673, WARM);
        c.fill(0, 103, 129, 23, BLUE);
        c.text(0, 102, 129, &self.kind, WHITE, 16, true, DT_CENTER);
        let no = if self.editing.is_null() {
            self.setup
                .display(val(&self.numbers[self.kind.to_lowercase()]))
        } else {
            val(&self.editing["code"])
        };
        c.b(140, 102, 310, &format!("No.   {no}"));
        c.right(
            750,
            102,
            259,
            if self.editing.is_null() {
                "Creation"
            } else {
                "Alteration"
            },
        );
        let field = |c: &mut Canvas, i: usize, x: i32, y: i32, w: i32| {
            if e.active == i {
                c.fill(x - 1, y - 1, w + 2, 26, SKY);
                c.fill(x, y, w, 24, 0xffe9af)
            }
            c.b(x + 3, y, w - 6, self.get(i));
            c.hit(x, y, w, 24, 300 + i as u32)
        };
        field(c, 14, 1100, 102, 143);
        c.t(8, 148, 162, if pay { "Account" } else { "Party A/c name" });
        field(c, 0, 175, 148, 440);
        c.t(
            8,
            177,
            162,
            if pay { "Line pay head" } else { "Line ledger" },
        );
        field(c, 1, 175, 177, 440);
        c.t(685, 147, 120, "Reference");
        field(c, 11, 816, 147, 409);
        c.fill(0, 222, 1252, 1, LINE);
        c.fill(0, 251, 1252, 1, LINE);
        for (x, s) in [
            (13, if pay { "Employee" } else { "Name of Item" }),
            (437, if pay { "Paid days" } else { "Quantity" }),
            (630, if pay { "Period days" } else { "Unit" }),
            (844, if pay { "Salary" } else { "Rate" }),
            (1080, "Amount"),
        ] {
            c.b(x, 225, 168, s)
        }
        field(c, 2, 12, 262, 409);
        field(c, 3, 437, 262, 150);
        field(c, if pay { 5 } else { 6 }, 630, 262, 168);
        field(c, 4, 844, 262, 180);
        if !pay {
            c.t(15, 308, 95, "Godown");
            field(c, 7, 115, 308, 295);
            c.t(435, 308, 88, "Batch");
            field(c, 8, 530, 308, 202)
        }
        let count = e.form["rows"].as_array().unwrap().len();
        c.text(
            14,
            358,
            654,
            &format!(
                "Line {} of {}      PgUp / PgDn to change lines",
                e.row + 1,
                count
            ),
            BLUE,
            15,
            false,
            0,
        );
        c.t(14, 437, 190, if pay { "Deduction %" } else { "Tax %" });
        field(c, 9, 208, 437, 110);
        c.t(
            14,
            469,
            190,
            if pay {
                "Deduction ledger"
            } else {
                "Tax ledger"
            },
        );
        field(c, 10, 208, 469, 421);
        c.t(14, 639, 147, "Narration");
        field(c, 12, 171, 639, 718);
        if !self.editing.is_null() {
            c.t(14, 681, 147, "Reason");
            field(c, 13, 171, 681, 718)
        }
        if !e.preview.is_null() {
            c.right(
                1030,
                262,
                210,
                &money(&e.preview["details"][e.row]["amount"]),
            );
            for (i, (s, key)) in [
                ("Gross", "gross"),
                (if pay { "Deduction" } else { "Tax" }, "extra"),
                ("Net amount", "net"),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 574 + i as i32 * 30;
                c.b(923, y, 136, s);
                c.right(1060, y, 180, &money(&e.preview[key]))
            }
            c.fill(920, 631, 325, 1, LINE);
        }
        let opts = self.candidates();
        if !opts.is_empty() {
            c.panel(
                779,
                304,
                469,
                257,
                if e.active == 2 {
                    if pay { "Employees" } else { "Stock Items" }
                } else {
                    "List of Ledger Accounts"
                },
            );
            for (n, s) in opts
                .iter()
                .enumerate()
                .skip(e.sel.saturating_sub(8))
                .take(9)
            {
                let y = 335 + (n - e.sel.saturating_sub(8)) as i32 * 24;
                if n == e.sel {
                    c.fill(779, y, 469, 24, YELLOW)
                }
                c.t(791, y, 440, s);
                c.hit(779, y, 469, 24, 400 + (n - e.sel.saturating_sub(8)) as u32)
            }
        }
        c.button(1256, 78, 141, F2, "F2: Date");
        c.button(1256, 159, 141, 206, "F12: Preview");
        c.button(142, 794, 152, 13, "Enter: Next");
        c.button(300, 794, 160, 200, "Ctrl+A: Review");
        c.button(466, 794, 160, 204, "+: Add Line");
        c.button(632, 794, 185, 205, "−: Remove Line");
        c.button(822, 794, 170, 206, "F12: Preview");
        if !self.editing.is_null() {
            c.button(1000, 794, 210, 202, "Alt+X: Cancel Vch")
        }
    }

    pub(super) fn report_key(&mut self, k: u32) -> Res<()> {
        if k == 27 {
            self.screen = if self.screen == LEDGER { CHART } else { HOME };
            self.scroll = 0;
            return Ok(());
        }
        if self.screen == STOCK && k == 119 {
            self.extra.fifo = !self.extra.fifo
        }
        if self.screen == CHART && (700..800).contains(&k) {
            self.scroll = (self.scroll.saturating_sub(19) + (k - 700) as usize)
                .min(self.ledgers.len().saturating_sub(1));
            return self.report_key(13);
        }
        if self.screen == CHART && k == 13 {
            self.extra.ledger = val(&self.ledgers[self.scroll]["name"]).to_owned();
            self.screen = LEDGER;
            self.scroll = 0;
            return Ok(());
        }
        let n = match self.screen {
            CHART => self.ledgers.len(),
            STOCK => self.extra.book["lots"]
                .as_array()
                .unwrap()
                .len()
                .max(self.extra.book["stock"].as_array().unwrap().len())
                .saturating_sub(9),
            PAY | LEDGER => self.detail_rows().len(),
            _ => 0,
        };
        if matches!(k, 38 | 40 | 35 | 36) {
            self.scroll = step(self.scroll, k, n)
        }
        Ok(())
    }
    fn detail_rows(&self) -> Vec<[String; 4]> {
        let mut rows = vec![];
        for d in &self.docs {
            if d["status"] != "posted" {
                continue;
            }
            let id = format!("{}   {}", val(&d["type"]), val(&d["code"]));
            if self.screen == PAY && d["type"] == "Payroll" {
                for s in d["splits"].as_array().unwrap() {
                    rows.push([
                        date(val(&d["date"])),
                        id.clone(),
                        val(&s["label"]).to_string(),
                        money(&s["amount"]),
                    ])
                }
            } else if self.screen == LEDGER {
                for l in d["lines"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|l| l["ledger"] == self.extra.ledger)
                {
                    rows.push([
                        date(val(&d["date"])),
                        id.clone(),
                        val(&d["note"]).into(),
                        format!(
                            "{} {}",
                            money(&l["amount"]),
                            if l["side"] == "debit" { "Dr" } else { "Cr" }
                        ),
                    ])
                }
            }
        }
        rows
    }
    pub(super) fn report_paint(&self, c: &mut Canvas) {
        let e = &self.extra;
        let s = &e.statements;
        c.b(
            15,
            104,
            630,
            if self.screen == LEDGER {
                &e.ledger
            } else {
                TITLES[self.screen]
            },
        );
        c.right(810, 104, 428, &self.db.label());
        c.fill(0, 145, 1252, 27, PANEL);
        match self.screen {
            STOCK => {
                c.b(15, 146, 360, "Stock Item");
                c.b(497, 146, 200, "Quantity");
                c.b(
                    739,
                    146,
                    240,
                    if e.fifo {
                        "Rate • FIFO"
                    } else {
                        "Rate • Moving average"
                    },
                );
                c.right(982, 146, 250, "Closing value");
                c.button(
                    1256,
                    78,
                    141,
                    119,
                    if e.fifo { "F8: Average" } else { "F8: FIFO" },
                );
                for (i, item) in e.book["stock"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .skip(
                        self.scroll
                            .min(e.book["stock"].as_array().unwrap().len().saturating_sub(10)),
                    )
                    .take(10)
                    .enumerate()
                {
                    let y = 186 + i as i32 * 25;
                    let q = item["qty"]
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| item["qty"].to_string());
                    let milli = if let Some(n) = item["qty"].as_i64() {
                        i128::from(n) * 1000
                    } else {
                        q.replace(".", "").parse::<i128>().unwrap_or(0)
                    };
                    if milli > 0 {
                        let total = val(&item[if e.fifo { "fifo" } else { "average" }])
                            .parse::<i128>()
                            .unwrap_or(0);
                        let rate = (total * 1000 + milli / 2) / milli;
                        c.b(739, y, 230, &format!("{}.{:02}", rate / 100, rate % 100));
                    }
                    c.b(15, y, 462, val(&item["item"]));
                    c.t(497, y, 240, &format!("{} {}", q, val(&item["unit"])));
                    c.right(
                        982,
                        y,
                        250,
                        &money(&item[if e.fifo { "fifo" } else { "average" }]),
                    );
                }
                c.fill(0, 450, 1252, 27, PANEL);
                c.b(15, 451, 400, "Stock Item");
                c.b(497, 451, 210, "Godown");
                c.b(739, 451, 180, "Batch");
                c.right(982, 451, 250, "Available");
                for (i, l) in e.book["lots"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .skip(self.scroll)
                    .take(10)
                    .enumerate()
                {
                    let y = 482 + i as i32 * 25;
                    c.t(15, y, 460, val(&l["item"]));
                    c.t(497, y, 230, val(&l["location"]));
                    c.t(739, y, 225, val(&l["batch"]));
                    c.right(982, y, 250, val(&l["qty"]))
                }
                c.t(
                    12,
                    733,
                    1120,
                    "F8 changes this view only. Financial statements use moving average.",
                )
            }
            PL => {
                c.b(15, 146, 400, "Particulars");
                c.right(996, 146, 239, "Amount");
                for (i, l) in s["pl"].as_array().unwrap().iter().enumerate() {
                    let y = 187 + 37 * i as i32;
                    c.b(18, y, 645, val(&l[0]));
                    c.right(980, y, 255, &signed(&l[1]))
                }
                c.fill(0, 469, 1252, 26, YELLOW);
                c.b(
                    18,
                    470,
                    500,
                    if val(&s["net"]).starts_with('-') {
                        "Net loss"
                    } else {
                        "Net profit"
                    },
                );
                c.right(980, 470, 255, &money(&s["net"]))
            }
            BS => {
                c.fill(625, 145, 1, 585, LINE);
                for (x, key, title) in
                    [(0, "liabilities", "Liabilities"), (626, "assets", "Assets")]
                {
                    c.b(x + 14, 146, 400, title);
                    for (i, l) in s[key].as_array().unwrap().iter().enumerate() {
                        let y = 187 + i as i32 * 32;
                        c.b(x + 14, y, 380, val(&l[0]));
                        c.right(x + 399, y, 210, &signed(&l[1]))
                    }
                    c.fill(x, 727, 625, 1, LINE);
                    c.b(x + 14, 730, 390, "Total");
                    c.right(x + 399, 730, 210, &signed(&s["total"]))
                }
            }
            CHART => {
                c.b(14, 146, 425, "Ledger");
                c.b(480, 146, 340, "Under");
                c.right(930, 146, 305, "Closing balance");
                let start = self.scroll.saturating_sub(19);
                for (i, l) in self.ledgers.iter().skip(start).take(20).enumerate() {
                    let y = 185 + i as i32 * 28;
                    if i + start == self.scroll {
                        c.fill(0, y, 1252, 25, YELLOW)
                    }
                    c.b(14, y, 450, val(&l["name"]));
                    c.t(480, y, 390, val(&l["group"]));
                    if let Some(a) = self.tb["rows"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|a| a["ledger_id"] == l["id"])
                    {
                        c.right(
                            930,
                            y,
                            305,
                            &format!(
                                "{} {}",
                                money(&a["closing_paise"]),
                                if val(&a["closing_paise"]).starts_with('-') {
                                    "Cr"
                                } else {
                                    "Dr"
                                }
                            ),
                        )
                    }
                    c.hit(0, y, 1252, 26, 700 + i as u32)
                }
                c.button(143, 794, 214, 13, "Enter: Ledger Vouchers")
            }
            PAY | LEDGER => {
                c.b(15, 146, 180, "Date");
                c.b(230, 146, 200, "Voucher");
                c.b(
                    465,
                    146,
                    439,
                    if self.screen == PAY {
                        "Employee"
                    } else {
                        "Narration"
                    },
                );
                c.right(
                    991,
                    146,
                    245,
                    if self.screen == PAY {
                        "Gross pay"
                    } else {
                        "Amount"
                    },
                );
                for (i, r) in self
                    .detail_rows()
                    .iter()
                    .skip(self.scroll)
                    .take(22)
                    .enumerate()
                {
                    let y = 182 + 25 * i as i32;
                    c.t(15, y, 180, &r[0]);
                    c.b(230, y, 221, &r[1]);
                    c.t(465, y, 510, &r[2]);
                    c.right(991, y, 245, &r[3])
                }
            }
            _ => {}
        }
    }
}
