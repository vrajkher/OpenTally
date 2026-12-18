const COST: &str = "Cost Allocations";
const ACCEPT: &str = "Accept?";
impl Setup {
    pub(super) fn confirm_journal(&mut self) {
        self.start(ACCEPT)
    }
    pub(super) fn cost_popup(
        &mut self,
        name: &str,
        amount: &str,
        debit: bool,
        names: Vec<String>,
        prior: &[Value],
    ) {
        self.start(COST);
        self.field(
            &format!("{}   {}", name, if debit { "Dr" } else { "Cr" }),
            amount,
        );
        for a in prior {
            self.add("Name of Cost Centre", val(&a["centre"]), names.clone());
            self.field("Amount", val(&a["amount"]));
        }
        if prior.is_empty() {
            self.add("Name of Cost Centre", "", names);
            self.field("Amount", amount)
        }
        self.focus(1)
    }
    fn paint_cost(&self, c: &mut Canvas) {
        c.hits.clear();
        if self.mode == ACCEPT {
            c.panel(1042, 658, 208, 103, ACCEPT);
            c.button(1052, 708, 84, 13, "Yes");
            c.button(1142, 708, 90, 27, "No");
            return;
        }
        c.panel(376, 131, 500, 544, COST);
        c.b(389, 170, 310, &self.rows[0].0);
        c.right(700, 170, 162, &format!("Up to  {}", self.get(0)));
        c.t(389, 205, 300, "Name of Cost Centre");
        c.right(708, 205, 150, "Amount");
        let first = ((self.pos - 1) / 2).saturating_sub(13);
        for (j, pair) in self.rows[1..]
            .chunks_exact(2)
            .skip(first)
            .take(14)
            .enumerate()
        {
            let y = 235 + j as i32 * 27;
            let n = 1 + (first + j) * 2;
            if self.pos == n || self.pos == n + 1 {
                c.fill(378, y, 496, 24, 0xffefc8);
                if self.pos == n {
                    c.fill(380, y, 310, 24, YELLOW)
                } else {
                    c.fill(690, y, 182, 24, YELLOW)
                }
            }
            c.b(389, y, 300, &pair[0].1);
            c.right(696, y, 163, &pair[1].1);
            c.hit(380, y, 310, 24, 1000 + n as u32);
            c.hit(690, y, 182, 24, 1001 + n as u32);
        }
        if self.pos % 2 == 1 {
            c.panel(880, 131, 364, 420, "List of Cost Centres");
            let skip = self.choice.saturating_sub(12);
            for (j, n) in self.options().iter().skip(skip).take(13).enumerate() {
                let y = 173 + 26 * j as i32;
                if skip + j == self.choice {
                    c.fill(882, y, 359, 25, YELLOW)
                }
                c.t(891, y, 348, n);
                c.hit(882, y, 359, 25, 600 + j as u32)
            }
        }
        c.t(
            387,
            638,
            475,
            "Enter  Next       Shift+Tab  Back       Esc  Return",
        );
    }
}
impl Ui {
    fn cost_key(&mut self, k: u32) -> Res<()> {
        let s = &mut self.setup;
        if k == 27 {
            s.mode.clear();
            return Ok(());
        }
        if s.mode == ACCEPT {
            if matches!(k, 13 | 89 | 200) {
                s.mode.clear();
                self.save(false)?
            } else if k == 78 {
                s.mode.clear()
            }
            return Ok(());
        }
        let p = s.pos;
        if k > 1000 && ((k - 1000) as usize) < s.rows.len() {
            s.focus((k - 1000) as usize);
            return Ok(());
        }
        if k == 203 {
            s.focus(p.saturating_sub(1).max(1));
            return Ok(());
        }
        let opts = s.options();
        if matches!(k, 38 | 40) {
            s.choice = step(s.choice, k, opts.len());
            return Ok(());
        }
        if (600..613).contains(&k) {
            s.choice = s.choice.saturating_sub(12) + (k - 600) as usize
        } else if !matches!(k, 9 | 13 | 200) {
            return Ok(());
        }
        if p % 2 == 1 {
            let name = opts.get(s.choice).ok_or("Choose a cost centre")?.clone();
            if (1..p).step_by(2).any(|i| s.get(i) == name) {
                return Err("Cost centre already selected".into());
            }
            s.rows[p].1 = name;
            s.focus(p + 1);
            return Ok(());
        }
        let mut left = line_paise(s.get(0))?;
        let mut costs = vec![];
        for i in (1..p).step_by(2) {
            let amount = line_paise(s.get(i + 1))?;
            if amount > left {
                return Err("Allocation exceeds the remaining amount".into());
            }
            left -= amount;
            costs.push(
                json!({"category":"Primary Cost Category","centre":s.get(i),"amount":s.get(i+1)}),
            );
        }
        if left == 0 {
            s.mode.clear();
            return self.finish_costs(costs);
        }
        if p + 1 == s.rows.len() {
            let names = s.rows[1].2.clone();
            if names.len() <= costs.len() {
                return Err("Allocate the full balance to the remaining centre".into());
            }
            s.add("Name of Cost Centre", "", names);
            s.field("Amount", "");
        }
        s.rows[p + 2].1 = money(&json!(left));
        s.focus(p + 1);
        Ok(())
    }
}
