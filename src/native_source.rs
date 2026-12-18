use super::*;
pub(super) const SOURCE: usize = 15;
#[derive(Default)]
pub(super) struct Correction {
    entries: Vec<(String, String)>,
    pos: usize,
    replace: bool,
    action: String,
}
impl Ui {
    pub(super) fn source_open(&mut self, d: Value, action: &str) {
        let mut entries = vec![("Date (YYYY-MM-DD)".into(), val(&d["date"]).into())];
        for l in d["lines"].as_array().unwrap() {
            entries.push((
                format!(
                    "{}    {}",
                    if l["side"] == "debit" { "Dr" } else { "Cr" },
                    val(&l["ledger"])
                ),
                money(&l["amount"]),
            ))
        }
        for l in d["splits"].as_array().unwrap() {
            if let Some(n) = l["milli"].as_i64() {
                entries.push((
                    format!("Quantity     {}", val(&l["label"])),
                    format!("{}.{:03}", n.unsigned_abs() / 1000, n.unsigned_abs() % 1000),
                ))
            }
            entries.push((
                format!("Allocation     {}", val(&l["label"])),
                money(&l["amount"]),
            ))
        }
        entries.push(("Narration".into(), val(&d["note"]).into()));
        entries.push(("Reason for change".into(), String::new()));
        self.screen = SOURCE;
        self.editing = d;
        self.correction = Correction {
            pos: if action == "alter" {
                1
            } else {
                entries.len() - 1
            },
            entries,
            replace: true,
            action: action.into(),
        };
    }
    pub(super) fn source_type(&mut self, ch: char) {
        let e = &mut self.correction;
        let s = &mut e.entries[e.pos].1;
        if e.replace {
            s.clear();
            e.replace = false
        }
        if ch == '\x08' {
            s.pop();
        } else if s.len() < 480 {
            s.push(ch)
        }
    }
    pub(super) fn source_key(&mut self, k: u32) -> Res<()> {
        let e = &mut self.correction;
        let last = e.entries.len() - 1;
        match k {
            27 => self.screen = DAY,
            200 => {
                let d = &self.editing;
                let mut lines:Vec<Value>=d["lines"].as_array().unwrap().iter().enumerate().map(|(i,l)|json!({"ledger_id":l["ledger_id"],"amount":e.entries[i+1].1,"allocations":[]})).collect();
                let mut i = 1 + lines.len();
                let mut items = vec![];
                for s in d["splits"].as_array().unwrap() {
                    if s["milli"].is_number() {
                        items.push(json!({"qty":e.entries[i].1,"amount":e.entries[i+1].1}));
                        i += 2
                    } else {
                        // The test company's salary and cost journal each allocate one debit.
                        let postings = d["lines"].as_array().unwrap();
                        let idx = s["owner"]
                            .as_u64()
                            .filter(|n| *n > 0 && *n <= postings.len() as u64)
                            .ok_or("Missing allocation owner")?
                            as usize
                            - 1;
                        lines[idx]["allocations"]
                            .as_array_mut()
                            .unwrap()
                            .push(json!(e.entries[i].1));
                        i += 1
                    }
                }
                let r=self.db.run(json!({"v":1,"company":self.db.book.id,"op":"source-change","id":d["id"],"change":{"guid":d["guid"],"expected_revision":d["revision"],"action":e.action,"date":e.entries[0].1,"note":e.entries[last-1].1,"reference":d["reference"],"reason":e.entries[last].1,"lines":lines,"items":items}}))?;
                self.screen = DAY;
                self.reload()?;
                self.day =
                    val(&self.docs.iter().find(|d| d["id"] == r["id"]).unwrap()["date"]).into();
                self.index = self
                    .list()
                    .iter()
                    .position(|d| d["id"] == r["id"])
                    .unwrap_or(0);
                self.hint = format!("Saved source revision {} in OpenTally only", r["revision"]);
            }
            _ if e.action == "alter" && matches!(k, 113 | 38 | 203 | 9 | 13 | 40 | 300..=399) => {
                e.replace = true;
                e.pos = match k {
                    113 => 0,
                    38 | 203 => e.pos.saturating_sub(1),
                    9 | 13 | 40 => (e.pos + 1).min(last),
                    300..=399 => ((k - 300) as usize).min(last),
                    _ => {
                        e.replace = false;
                        e.pos
                    }
                };
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn source_paint(&self, c: &mut Canvas) {
        let e = &self.correction;
        let d = &self.editing;
        c.fill(0, 93, 1252, 672, WARM);
        c.fill(0, 103, 134, 24, BLUE);
        c.text(0, 103, 134, val(&d["type"]), WHITE, 16, true, DT_CENTER);
        c.b(
            149,
            103,
            590,
            &format!(
                "No. {}     •     Revision {}     •     Imported voucher",
                val(&d["code"]),
                d["revision"]
            ),
        );
        c.right(
            775,
            103,
            463,
            match e.action.as_str() {
                "cancel" => "Cancel voucher",
                "restore" => "Restore last imported version",
                _ => "Voucher Alteration",
            },
        );
        c.fill(0, 164, 1252, 25, PANEL);
        c.b(24, 165, 450, "Particulars");
        c.b(487, 165, 523, "Value");
        for (i, (label, s)) in e
            .entries
            .iter()
            .enumerate()
            .skip(e.pos.saturating_sub(12))
            .take(13)
        {
            let y = 205 + (i - e.pos.saturating_sub(12)) as i32 * 37;
            c.t(24, y, 453, label);
            if e.pos == i {
                c.fill(482, y, 740, 25, 0xffe9af)
            }
            c.b(489, y, 721, s);
            c.hit(482, y, 740, 25, 300 + i as u32)
        }
        c.text(24,702,1182,match e.action.as_str(){"restore"=>"Ctrl+A restores the original import and keeps the revisions in history.","cancel"=>"Ctrl+A cancels this voucher. The number remains reserved.",_=>"Enter matching posting and allocation amounts. Tax amounts on imported vouchers are entered manually."},BLUE,15,false,0);
        c.button(142, 794, 204, 200, "Ctrl+A: Confirm")
    }
}
