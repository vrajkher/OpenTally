use super::*;
include!("native_journal.rs");
#[derive(Default)]
pub(super) struct Grid {
    rows: Vec<Line>,
    at: usize,
    auto: bool,
}
#[derive(Default)]
struct Line {
    costs: Vec<Value>,
    name: String,
    amount: String,
    debit: bool,
    note: String,
    owner: usize,
}
fn decimal(n: i128) -> String {
    format!("{}.{:02}", n / 100, n % 100)
}
pub(super) fn side_total(lines: &[Value], side: &str) -> String {
    decimal(
        lines
            .iter()
            .filter(|l| l["side"] == side)
            .map(|l| val(&l["amount"]).parse::<i128>().unwrap_or_default())
            .sum(),
    )
}
impl Grid {
    fn start(&self) -> usize {
        self.at.saturating_sub(14)
    }
    fn totals(&self, skip: Option<usize>) -> (i128, i128) {
        let (mut dr, mut cr) = (0, 0);
        for (i, r) in self.rows.iter().enumerate() {
            if skip == Some(i) {
                continue;
            }
            let v = line_paise(&r.amount).unwrap_or_default() as i128;
            if r.debit { dr += v } else { cr += v }
        }
        (dr, cr)
    }
    fn balance(&mut self, i: usize) {
        let (d, c) = self.totals(Some(i));
        let r = &mut self.rows[i];
        r.amount = if (c > d) == r.debit && c != d {
            decimal((d - c).abs())
        } else {
            String::new()
        };
    }
}
impl Ui {
    pub(super) fn grid_on(&self) -> bool {
        !self.grid.rows.is_empty()
    }
    pub(super) fn repeat_entry(&mut self) {
        self.continuous = true;
    }
    pub(super) fn grid_dirty(&self) -> bool {
        self.grid
            .rows
            .iter()
            .any(|r| !r.name.is_empty() || !r.amount.is_empty())
            || !self.search.is_empty()
            || !self.reference.is_empty()
            || !self.fields[3].is_empty()
    }
    pub(super) fn open_grid(&mut self) {
        let rows = if self.editing.is_null() {
            vec![
                Line {
                    debit: true,
                    ..Default::default()
                },
                Line::default(),
            ]
        } else {
            self.editing["lines"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, l)| Line {
                    costs: vec![],
                    owner: i + 1,
                    name: val(&l["ledger"]).into(),
                    amount: money(&l["amount"]),
                    debit: l["side"] == "debit",
                    note: val(&l["note"]).into(),
                })
                .collect()
        };
        self.grid = Grid {
            rows,
            at: 0,
            ..Default::default()
        };
        self.cell(0, 1);
    }
    fn cell(&mut self, i: usize, f: usize) {
        self.grid.at = i;
        self.fields[1] = self.grid.rows[i].name.clone();
        self.focus(f)
    }
    fn grid_pick(&mut self) -> Res<()> {
        self.pick()?;
        let row = &mut self.grid.rows[self.grid.at];
        if row.name != self.fields[1] {
            row.costs.clear()
        }
        row.name = self.fields[1].clone();
        self.search.clear();
        Ok(())
    }
    pub(super) fn grid_input(&mut self, ch: char) {
        let i = self.grid.at;
        if i == 0 {
            self.grid.auto = false
        }
        let s = &mut self.grid.rows[i].amount;
        if self.replace {
            s.clear();
            self.replace = false
        }
        if ch == '\x08' {
            s.pop();
        } else if s.len() < 24 {
            s.push(ch)
        }
        if self.grid.auto {
            self.grid.balance(0)
        }
    }
    pub(super) fn grid_voucher(&mut self) -> Res<Value> {
        if self.field == 1 && !self.search.is_empty() {
            self.grid_pick()?
        }
        let mut postings = Vec::with_capacity(self.grid.rows.len());
        let mut cost_flags = std::collections::HashMap::new();
        let ids: std::collections::HashMap<_, _> = self
            .ledgers
            .iter()
            .map(|l| (val(&l["name"]), &l["id"]))
            .collect();
        for (i, r) in self.grid.rows.iter().enumerate() {
            if i + 1 == self.grid.rows.len() && i > 1 && r.name.is_empty() && r.amount.is_empty() {
                continue;
            }
            let id = ids
                .get(r.name.as_str())
                .ok_or_else(|| format!("Select ledger on line {}", i + 1))?;
            line_paise(&r.amount).map_err(|e| format!("Line {} • {e}", i + 1))?;
            if self.journal_mode()
                && *cost_flags
                    .entry(r.name.as_str())
                    .or_insert_with(|| self.journal_costs(&r.name).0)
                && (r.costs.is_empty()
                    || r.costs
                        .iter()
                        .map(|a| line_paise(val(&a["amount"])).unwrap_or_default() as i128)
                        .sum::<i128>()
                        != line_paise(&r.amount)? as i128)
            {
                return Err(format!(
                    "Press Enter on line {} amount to complete cost allocations",
                    i + 1
                ));
            }
            let allocations:Vec<_>=self.editing["splits"].as_array().into_iter().flatten().filter(|s|r.owner>0 && s["owner"]==r.owner).map(|s|json!({"category":s["detail"],"centre":s["label"],"amount":money(&s["amount"])})).collect();
            let allocations = if r.costs.is_empty() {
                allocations
            } else {
                r.costs.clone()
            };
            postings.push(json!({"ledger_id":id,"amount":r.amount,"side":if r.debit{"debit"}else{"credit"},"narration":r.note,"allocations":allocations}));
        }
        let (d, c) = self.grid.totals(None);
        if d != c {
            return Err(
                "Debits and credits must match. Select a line and use F12 to balance it.".into(),
            );
        }
        if postings
            .iter()
            .all(|p| p["ledger_id"] == postings[0]["ledger_id"])
        {
            return Err("Choose at least two distinct ledgers".into());
        }
        Ok(
            json!({"kind":self.kind.to_lowercase(),"date":self.fields[4],"narration":self.fields[3],"reference":val(&self.editing["reference"]),"postings":postings}),
        )
    }
    pub(super) fn grid_key(&mut self, k: u32) -> Res<()> {
        let i = self.grid.at;
        let n = self.grid.rows.len();
        if self.field == 1
            && !self.search.is_empty()
            && matches!(
                k,
                33 | 34 | 35 | 36 | 45 | 113 | 123 | 210 | 211 | 300..=399
            )
        {
            self.grid_pick()?
        }
        if matches!(k, 220 | 221) {
            if i == 0 {
                self.grid.auto = false;
            }
            self.grid.rows[i].debit = k == 220;
            if self.grid.auto {
                self.grid.balance(0);
            }
            if self.field != 1 || self.search.is_empty() {
                self.cell(
                    i,
                    if self.grid.rows[i].name.is_empty() {
                        1
                    } else {
                        2
                    },
                )
            }
            return Ok(());
        }
        match k {
            222 if self.editing.is_null()
                && matches!(self.kind.as_str(), "Sales" | "Purchase" | "Payroll") =>
            {
                if self.grid_dirty() {
                    return Err("Open details before entering ledger lines".into());
                }
                let t = self.kind.clone();
                let date = self.fields[4].clone();
                self.screen = self.back;
                self.start_trade(&t, Value::Null)?;
                self.extra.form["date"] = json!(date);
                self.refresh_series(true)?
            }
            200 => self.save(false)?,
            202 if !self.editing.is_null() => {
                self.screen = CANCEL;
                self.focus(5)
            }
            45 => {
                let debit = parent_kind(&self.kind) != "Receipt";
                self.grid.rows.push(Line {
                    debit,
                    ..Default::default()
                });
                self.cell(n, 1)
            }
            46 if self.field <= 2 => {
                if n <= 2 {
                    return Err("Keep at least two lines".into());
                }
                if self.editing["splits"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|s| s["owner"] == self.grid.rows[i].owner && self.grid.rows[i].owner > 0)
                {
                    return Err("Cannot remove a cost allocation owner".into());
                }
                self.grid.rows.remove(i);
                if i == 0 {
                    self.grid.auto = false
                }
                if self.grid.auto {
                    self.grid.balance(0)
                }
                self.cell(i.min(n - 2), 1)
            }
            210 => {
                self.grid.rows[i].debit = !self.grid.rows[i].debit;
                if i == 0 {
                    self.grid.auto = false
                }
                if self.grid.auto {
                    self.grid.balance(0)
                }
                if self.grid.rows[i].name.is_empty() {
                    self.cell(i, 1)
                } else {
                    self.cell(i, 2)
                }
            }
            211 => {
                self.grid.auto = !self.grid.auto;
                if self.grid.auto {
                    self.grid.balance(0)
                }
            }
            123 => {
                self.grid.auto = false;
                let (d, c) = self.grid.totals(Some(i));
                if d == c {
                    return Err("Other lines already balance".into());
                }
                self.grid.rows[i].debit = c > d;
                self.grid.balance(i);
                self.cell(i, 2)
            }
            F2 => self.focus(4),
            303..=305 => self.focus((k - 300) as usize),
            320..=379 => {
                let a = (k - 320) as usize;
                let j = self.grid.start() + a / 3;
                if j < n {
                    if a % 3 != 0 {
                        self.grid.rows[j].debit = a % 3 == 1;
                        if j == 0 {
                            self.grid.auto = false
                        }
                        if self.grid.auto {
                            self.grid.balance(0)
                        }
                    }
                    self.cell(j, if a % 3 == 0 { 1 } else { 2 })
                }
            }
            400..=410 if self.field == 1 => {
                self.choice = self.choice.saturating_sub(10) + (k - 400) as usize;
                self.grid_key(9)?
            }
            38 | 40 if self.field == 1 => self.choice = step(self.choice, k, self.options().len()),
            36 | 35 => self.cell(step(i, k, n), 1),
            33 | 34 | 38 | 40 => self.cell(step(i, if k == 33 || k == 38 { 38 } else { 40 }, n), 1),
            203 => match self.field {
                1 => self.cell(i.saturating_sub(1), 2),
                5 => self.focus(3),
                3 => self.cell(n - 1, 2),
                _ => self.cell(i, 1),
            },
            13 | 9 => match self.field {
                1 => {
                    self.grid_pick()?;
                    if self.editing.is_null() && self.grid.rows[i].amount.is_empty() {
                        self.grid.balance(i)
                    }
                    if self.grid.auto && i == 0 {
                        self.cell(1, 1)
                    } else {
                        self.cell(i, 2)
                    }
                }
                2 => {
                    line_paise(&self.grid.rows[i].amount)?;
                    if self.journal_mode() {
                        return self.journal_amount();
                    }
                    if self.editing.is_null() {
                        return self.journal_next();
                    } else if i + 1 < n {
                        self.cell(i + 1, 1)
                    } else {
                        self.focus(3)
                    }
                }
                4 => self.cell(i, 1),
                3 if self.editing.is_null() && k == 13 => self.setup.confirm_journal(),
                3 if !self.editing.is_null() => self.focus(5),
                _ => self.hint = "Ctrl+A to accept".into(),
            },
            115..=120 | 207 => return Err("Esc to discard before changing type".into()),
            _ => {}
        }
        Ok(())
    }
    fn running_balance(&self, name: &str) -> String {
        let mut n = self.tb["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["ledger"] == name)
            .and_then(|r| val(&r["opening_paise"]).parse::<i128>().ok())
            .unwrap_or_default();
        for d in &self.docs {
            if d["status"] == "posted" && val(&d["date"]) <= self.fields[4].as_str() {
                for p in d["lines"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|l| l["ledger"] == name)
                {
                    let v = val(&p["amount"]).parse::<i128>().unwrap_or_default();
                    n += if p["side"] == "debit" { v } else { -v }
                }
            }
        }
        for row in self.grid.rows.iter().filter(|r| r.name == name) {
            let v = line_paise(&row.amount).unwrap_or_default() as i128;
            n += if row.debit { v } else { -v }
        }
        format!("{} {}", decimal(n.abs()), if n < 0 { "Cr" } else { "Dr" })
    }
    pub(super) fn grid_paint(&self, c: &mut Canvas) {
        let g = &self.grid;
        c.fill(
            0,
            93,
            1252,
            675,
            if self.journal_mode() { 0xf8f5ff } else { WARM },
        );
        c.fill(0, 103, 172, 23, BLUE);
        c.text(0, 102, 172, &self.kind, WHITE, 16, true, DT_CENTER);
        c.t(180, 103, 42, "No.");
        c.b(
            229,
            103,
            300,
            if self.editing.is_null() {
                self.setup
                    .display(val(&self.numbers[self.kind.to_lowercase()]))
            } else {
                val(&self.editing["code"])
            },
        );
        c.button(1256, 552, 141, 220, "Set Debit");
        c.button(1256, 582, 141, 221, "Set Credit");
        c.button(1256, 614, 141, 36, "Home: First");
        c.button(1256, 644, 141, 35, "End: Last");
        if self.editing.is_null() && matches!(self.kind.as_str(), "Sales" | "Purchase" | "Payroll")
        {
            c.button(
                1256,
                676,
                141,
                222,
                if self.kind == "Payroll" {
                    "Pay details"
                } else {
                    "Item details"
                },
            );
        }
        c.text(12,142,800,if g.auto{"First account balances automatically   •   Type an amount there to switch to manual"}else{"Ctrl+Left  Debit     Ctrl+Right  Credit     •     PgUp / PgDn  Move"},BLUE,15,false,0);
        c.right(
            970,
            142,
            267,
            &format!("Line {} of {}", g.at + 1, g.rows.len()),
        );
        c.fill(0, 171, 1252, 1, LINE);
        c.b(60, 174, 400, "Particulars");
        c.right(867, 174, 178, "Debit");
        c.right(1059, 174, 178, "Credit");
        c.fill(0, 200, 1252, 1, LINE);
        if self.journal_mode() {
            self.journal_rows(c)
        } else {
            for (i, r) in g.rows.iter().enumerate().skip(g.start()).take(15) {
                let y = 204 + 27 * (i - g.start()) as i32;
                let key = 320 + 3 * (i - g.start()) as u32;
                let x = if r.debit { 867 } else { 1059 };
                let active = i == g.at && self.field <= 2;
                if active {
                    c.fill(0, y, 1252, 25, 0xfff1cc);
                    c.fill(
                        if self.field == 1 { 58 } else { x },
                        y,
                        if self.field == 1 { 766 } else { 180 },
                        25,
                        YELLOW,
                    )
                }
                c.b(12, y, 45, if r.debit { "Dr" } else { "Cr" });
                c.b(
                    62,
                    y,
                    750,
                    if active && self.field == 1 && !self.search.is_empty() {
                        &self.search
                    } else {
                        &r.name
                    },
                );
                c.right(x, y, 178, &r.amount);
                c.hit(0, y, 855, 25, key);
                c.hit(855, y, 199, 25, key + 1);
                c.hit(1054, y, 197, 25, key + 2);
            }
        }
        let (d, cr) = g.totals(None);
        c.fill(861, 616, 387, 1, LINE);
        c.right(867, 620, 178, &decimal(d));
        c.right(1059, 620, 178, &decimal(cr));
        c.fill(861, 646, 387, 2, LINE);
        if d != cr {
            c.b(
                480,
                620,
                365,
                &format!(
                    "Difference   {} {}",
                    decimal((d - cr).abs()),
                    if d > cr { "Dr" } else { "Cr" }
                ),
            )
        }
        for (f, x, y, w) in [
            (3, 132, 666, 1080),
            (4, 1040, 103, 202),
            (5, 132, 708, 1080),
        ] {
            if f == 5 && self.editing.is_null() {
                continue;
            }
            if f != 4 {
                c.t(10, y, 120, if f == 3 { "Narration" } else { "Reason" })
            }
            if f == self.field {
                c.fill(x, y, w, 24, 0xffe9af)
            }
            if f == 4 && self.field != 4 {
                c.right(x, y, w, &date(&self.fields[f]))
            } else {
                c.b(x, y, w, &self.fields[f])
            }
            c.hit(x, y, w, 24, 300 + f as u32)
        }
        if self.field == 1 {
            let (lx, lw) = if self.journal_mode() {
                (859, 390)
            } else {
                (374, 474)
            };
            c.panel(lx, 202, lw, 396, "List of Ledger Accounts");
            let start = self.choice.saturating_sub(10);
            for (i, s) in self.options().iter().skip(start).take(11).enumerate() {
                let y = 265 + 24 * i as i32;
                if i + start == self.choice {
                    c.fill(lx + 1, y, lw - 2, 24, YELLOW)
                }
                c.t(lx + 10, y, lw - 20, s);
                c.hit(lx + 1, y, lw - 2, 24, 400 + i as u32)
            }
        }
        c.button(
            1256,
            509,
            141,
            212,
            if self.kind == "Reversing Journal" {
                "Valid until"
            } else {
                "Reference"
            },
        );
        c.button(1256, 365, 141, 210, "Alt+H: Dr / Cr");
        c.button(
            1256,
            474,
            141,
            211,
            if g.auto {
                "Auto total: On"
            } else {
                "Auto total: Off"
            },
        );
        c.button(1256, 794, 141, 123, "F12: Balance");
        c.button(142, 794, 170, 45, "Ins: Add Ledger");
        c.button(316, 794, 170, 46, "Del: Remove Line");
        c.button(490, 794, 170, 200, "Ctrl+A: Accept");
        c.button(664, 794, 170, 303, "Narration");
        if !self.editing.is_null() {
            c.button(838, 794, 165, 305, "Reason");
            c.button(1007, 794, 215, 202, "Alt+X: Cancel Vch")
        }
    }
}
