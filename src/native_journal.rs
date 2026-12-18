// The test fixture has no cost-centre switch. Infer applicability from earlier allocations.
impl Ui {
    fn journal_mode(&self) -> bool {
        self.kind == "Journal" && self.continuous && self.editing.is_null()
    }
    fn journal_costs(&self, name: &str) -> (bool, Vec<String>) {
        let mut enabled = false;
        let mut centres = std::collections::BTreeSet::new();
        for d in &self.docs {
            if d["status"] != "posted" {
                continue;
            }
            for a in d["splits"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|a| a["milli"].is_null() && a["detail"] == "Primary Cost Category")
            {
                centres.insert(val(&a["label"]).to_owned());
                if let Some(i) = a["owner"].as_u64().and_then(|v| v.checked_sub(1)) {
                    enabled |= d["lines"][i as usize]["ledger"] == name;
                }
            }
        }
        for m in &self.setup.catalog {
            if m["kind"] == "Employee" || m["kind"] == "Cost Centre" {
                centres.insert(val(&m["name"]).to_owned());
            }
        }
        (enabled, centres.into_iter().collect())
    }
    fn journal_next(&mut self) -> Res<()> {
        let i = self.grid.at;
        let (d, c) = self.grid.totals(None);
        if i + 1 < self.grid.rows.len() {
            let next = &mut self.grid.rows[i + 1];
            if next.name.is_empty() {
                next.debit = c > d;
                next.amount.clear();
            }
            self.cell(i + 1, 1);
        } else if d == c {
            self.focus(3)
        } else {
            self.grid.rows.push(Line {
                debit: c > d,
                ..Default::default()
            });
            self.cell(i + 1, 1)
        }
        Ok(())
    }
    pub(super) fn finish_costs(&mut self, costs: Vec<Value>) -> Res<()> {
        self.grid.rows[self.grid.at].costs = costs;
        self.journal_next()
    }
    fn journal_amount(&mut self) -> Res<()> {
        let r = &self.grid.rows[self.grid.at];
        let (enabled, names) = self.journal_costs(&r.name);
        if enabled {
            self.setup
                .cost_popup(&r.name, &r.amount, r.debit, names, &r.costs);
            Ok(())
        } else {
            self.journal_next()
        }
    }
    fn journal_rows(&self, c: &mut Canvas) {
        let g = &self.grid;
        let mut y = 204;
        let height = |r: &Line| 46 + 21 * r.costs.len() as i32;
        let mut start = g.at;
        let mut used = height(&g.rows[start]);
        while start > 0 && used + height(&g.rows[start - 1]) <= 408 {
            start -= 1;
            used += height(&g.rows[start]);
        }
        for (i, r) in g.rows.iter().enumerate().skip(start) {
            if y + 45 > 614 {
                break;
            }
            let active = i == g.at && self.field <= 2;
            let x = if r.debit { 867 } else { 1059 };
            if active {
                c.fill(0, y, 1252, 22, 0xffefc8);
                c.fill(
                    if self.field == 1 { 58 } else { x },
                    y,
                    if self.field == 1 { 540 } else { 178 },
                    22,
                    0xffe9af,
                )
            }
            c.b(10, y, 45, if r.debit { "Dr" } else { "Cr" });
            c.b(
                58,
                y,
                720,
                if active && self.field == 1 && !self.search.is_empty() {
                    &self.search
                } else {
                    &r.name
                },
            );
            let shown = if active && self.field == 2 {
                r.amount.clone()
            } else {
                journal_money(&r.amount)
            };
            c.right(x, y, 178, &shown);
            let key = 320 + 3 * (i - g.start()) as u32;
            c.hit(0, y, 855, 23, key);
            c.hit(855, y, 199, 23, key + 1);
            c.hit(1054, y, 197, 23, key + 2);
            if !r.name.is_empty() {
                c.t(
                    72,
                    y + 22,
                    560,
                    &format!("Cur Bal:   {}", self.running_balance(&r.name)),
                )
            }
            y += 46;
            for a in &r.costs {
                if y > 592 {
                    break;
                }
                c.b(80, y, 360, val(&a["centre"]));
                c.right(
                    448,
                    y,
                    170,
                    &format!(
                        "{} {}",
                        journal_money(val(&a["amount"])),
                        if r.debit { "Dr" } else { "Cr" }
                    ),
                );
                y += 21
            }
        }
    }
}

fn journal_money(raw: &str) -> String {
    let Ok(n) = line_paise(raw) else {
        return raw.to_owned();
    };
    let full = (n / 100).to_string();
    let mut out = String::new();
    for (i, ch) in full.chars().enumerate() {
        let left = full.len() - i;
        if i > 0 && left >= 3 && left % 2 == 1 {
            out.push(',')
        }
        out.push(ch)
    }
    format!("{out}.{:02}", n % 100)
}
