use super::*;
include!("native_chart.rs");
include!("native_numbering.rs");
include!("native_cost_popup.rs");
include!("native_other.rs");
include!("native_splits.rs");
const TYPES: [&str; 21] = [
    "Group",
    "Ledger",
    "Voucher Type",
    "Unit",
    "Godown",
    "Stock Item",
    "Employee",
    "Pay Head",
    "Sales profile",
    "Purchase profile",
    "Payroll profile",
    "Cost Category",
    "Cost Centre",
    "Currency",
    "Budget",
    "Scenario",
    "Stock Group",
    "Stock Category",
    "Employee Category",
    "Employee Group",
    "Attendance/Production Type",
];
const KINDS: [&str; 7] = [
    "Payment", "Receipt", "Contra", "Journal", "Sales", "Purchase", "Payroll",
];
const CHARGES: [&str; 6] = [
    "Employee PF",
    "Employee ESI",
    "Employer PF",
    "Employer ESI",
    "Salary TDS",
    "Professional tax",
];
#[derive(Default)]
pub(super) struct Setup {
    pub mode: String,
    from_types: bool,
    query: String,
    category: usize,
    alter: bool,
    cancel_other: bool,
    pub catalog: Vec<Value>,
    pub groups: Vec<Value>,
    rows: Vec<(String, String, Vec<String>)>,
    pos: usize,
    typed: bool,
    choice: usize,
    pub series: String,
    pub number: String,
    pub suggested: String,
    pub method: String,
    pub names: Vec<String>,
}
fn words(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}
impl Setup {
    fn add(&mut self, label: &str, value: &str, opts: Vec<String>) {
        self.rows.push((label.into(), value.into(), opts))
    }
    fn field(&mut self, label: &str, value: &str) {
        self.add(label, value, vec![])
    }
    fn get(&self, i: usize) -> &str {
        self.rows[i].1.trim()
    }
    pub(super) fn start(&mut self, title: &str) {
        self.query.clear();
        self.from_types = false;
        self.mode = title.into();
        self.rows.clear();
        self.focus(0)
    }
    fn focus(&mut self, pos: usize) {
        self.pos = pos;
        self.typed = false;
        self.choice = 0
    }
    fn options(&self) -> Vec<String> {
        let Some((_, s, opts)) = self.rows.get(self.pos) else {
            return vec![];
        };
        let mut result = opts.clone();
        if self.typed {
            result.retain(|n| n.to_lowercase().contains(&s.to_lowercase()))
        } else if let Some(i) = result.iter().position(|n| n == s) {
            result.rotate_left(i)
        }
        result
    }
    pub fn input(&mut self, ch: char) {
        if (self.from_types && self.pos == 0)
            || self.mode == "Review postings"
            || self.mode == ACCEPT
            || self.picker()
            || self.list()
            || (self.mode == "Ledger Alteration" && self.pos == 0)
        {
            return;
        }
        let s = &mut self.rows[self.pos].1;
        if !self.typed {
            s.clear();
            self.typed = true
        }
        if ch == '\x08' {
            s.pop();
        } else if s.len() < 100 {
            s.push(ch)
        }
        self.choice = 0
    }
    fn list(&self) -> bool {
        matches!(
            self.mode.as_str(),
            "Master details"
                | "Scenario effects"
                | PICKER
                | "Create Master"
                | "Statutory Register"
                | "Master List"
        )
    }
    pub fn display<'a>(&'a self, fallback: &'a str) -> &'a str {
        if !self.number.is_empty() {
            &self.number
        } else if self.method == "manual" {
            "Manual"
        } else if !self.suggested.is_empty() {
            &self.suggested
        } else {
            fallback
        }
    }
}
impl Ui {
    pub(super) fn refresh_series(&mut self, reset: bool) -> Res<()> {
        if reset {
            self.setup.series.clear();
            self.setup.number.clear();
            self.setup.method.clear();
            self.setup.suggested.clear();
            self.setup.names.clear()
        }
        if !self.editing.is_null() {
            self.setup.series = val(&self.editing["series"]).into();
            return Ok(());
        }
        let date = if self.screen == TRADE {
            val(&self.extra.form["date"])
        } else {
            &self.fields[4]
        };
        if date.len() != 10 {
            return Ok(());
        }
        let p=self.db.run(json!({"company":self.db.book.id,"v":1,"op":"proposal","filter":{"kind":self.kind,"date":date,"series":self.setup.series}}))?;
        let s = &mut self.setup;
        s.names = p["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| val(n).to_owned())
            .collect();
        s.series = val(&p["rule"]["series"]).into();
        s.method = val(&p["rule"]["mode"]).into();
        s.suggested = val(&p["number"]).into();
        Ok(())
    }
    pub(super) fn bind_series(&self, f: &mut Value) -> Res<()> {
        if self.editing.is_null() && !self.setup.series.is_empty() {
            if self.setup.method == "manual" && self.setup.number.is_empty() {
                return Err("Ctrl+F10 • enter a voucher number".into());
            }
            f["series"] = json!(self.setup.series);
            if !self.setup.number.is_empty() {
                f["number"] = json!(self.setup.number)
            }
        }
        Ok(())
    }
    fn masters_menu(&mut self) {
        self.setup.start("Create Master");
        for t in TYPES {
            self.setup.field(t, "")
        }
    }
    fn master_form(&mut self, t: &str) {
        let general: Vec<String> = self
            .ledgers
            .iter()
            .filter(|l| l["kind"] == "general")
            .map(|l| val(&l["name"]).into())
            .collect();
        let s = &mut self.setup;
        let groups = s.groups.iter().map(|l| val(&l["name"]).into()).collect();
        s.start(t);
        if t == "Voucher Type" {
            s.add(
                "Voucher type",
                "Payment",
                words(&[KINDS.as_slice(), OTHER.as_slice()].concat()),
            );
            s.field("Series name", "");
            s.add(
                "Method",
                "automatic",
                words(&["automatic", "override", "manual"]),
            );
            s.field("Starting number", "1");
            s.field("Numerical width", "3");
            s.field("Prefix", "");
            s.field("Suffix", "");
            s.add("Restart", "year", words(&["year", "month", "never"]));
            return;
        }
        s.field("Name", "");
        match t {
            "Group" | "Ledger" | "Pay Head" => {
                s.add(
                    "Under",
                    if t == "Pay Head" {
                        "Direct Expenses"
                    } else {
                        "Indirect Expenses"
                    },
                    groups,
                );
                if t == "Ledger" {
                    s.add("Type", "general", words(&["general", "bank", "cash"]))
                }
            }
            "Stock Item" => {
                for (label, kind, default) in [
                    ("Unit", "Unit", "REApc"),
                    ("Godown", "Godown", "Main Location"),
                ] {
                    let mut choices = vec![default.into()];
                    choices.extend(
                        s.catalog
                            .iter()
                            .filter(|r| r["kind"] == kind)
                            .map(|r| val(&r["name"]).to_string()),
                    );
                    s.add(label, default, choices)
                }
                s.field("Item GST % (optional)", "")
            }
            "Employee" => s.field("Under", "Primary"),
            "Unit" | "Godown" => {}
            k if GROUPS.iter().any(|a| a.1 == k) => s.field("Under / Description", "Primary"),
            _ => {
                s.field("Effective from", &self.db.from);
                s.field("Through", &self.db.to);
                if t == "Payroll profile" {
                    for category in CHARGES {
                        s.field(&format!("{category}  %"), "");
                        s.add("Liability ledger", "", general.clone());
                        s.field("Minimum per employee", "0");
                        s.field("Maximum basis", "0");
                        if category.starts_with("Employer") {
                            s.add("Employer expense", "", general.clone())
                        }
                    }
                } else {
                    s.field("Default GST %", "0");
                    s.add("Route", "domestic", words(&["domestic", "igst", "split"]));
                    s.field("Supplier code", "");
                    s.field("Place of supply code", "");
                    for label in ["IGST ledger", "CGST ledger", "SGST / UTGST ledger"] {
                        s.add(label, "", general.clone())
                    }
                    s.field(
                        if t == "Sales profile" {
                            "TCS %"
                        } else {
                            "TDS %"
                        },
                        "",
                    );
                    s.add("Tax ledger", "", general);
                    s.field("Minimum per voucher", "0");
                    s.field("Maximum basis", "0")
                }
            }
        }
    }
    fn profile_master(&self) -> Res<Value> {
        let s = &self.setup;
        let lookup = |i| -> Res<Value> {
            let n = s.get(i);
            if n.is_empty() {
                return Ok(Value::Null);
            }
            self.ledgers
                .iter()
                .find(|l| l["name"] == n)
                .map(|l| l["id"].clone())
                .ok_or(format!("Unknown ledger {n}"))
        };
        let mut p = json!({"name":s.get(0),"effective":s.get(1),"through":s.get(2),"supplier":"","destination":"","route":"domestic","rules":[]});
        let kind = s.mode.split_whitespace().next().unwrap();
        let pay = kind == "Payroll";
        if !pay {
            p["route"] = json!(s.get(4));
            p["supplier"] = json!(s.get(5));
            p["destination"] = json!(s.get(6));
            p["igst"] = lookup(7)?;
            p["cgst"] = lookup(8)?;
            p["local"] = lookup(9)?
        }
        let mut i = if pay { 3 } else { 10 };
        let cats = if pay {
            CHARGES.to_vec()
        } else if kind == "Sales" {
            vec!["TCS"]
        } else {
            vec!["TDS"]
        };
        for cat in cats {
            let employer = cat.starts_with("Employer");
            if !matches!(s.get(i), "" | "0" | "0.00") {
                let expense = if employer {
                    lookup(i + 4)?
                } else {
                    Value::Null
                };
                p["rules"].as_array_mut().unwrap().push(json!({"category":cat,"rate":s.get(i),"ledger":lookup(i+1)?,"threshold":s.get(i+2),"ceiling":s.get(i+3),"expense":expense}))
            }
            i += if employer { 5 } else { 4 };
        }
        if pay && p["rules"] == json!([]) {
            return Err("Add a payroll percentage and ledger".into());
        }
        Ok(
            json!({"kind":"Profile","voucher":kind,"profile":p,"name":s.get(0),"percent":if pay{"0"}else{s.get(3)}}),
        )
    }
    fn apply_profile(&mut self) -> Res<()> {
        let name = self.setup.get(0);
        let mut profile = Value::Null;
        let mut rate = "0".to_string();
        if !name.is_empty() {
            let r = self
                .setup
                .catalog
                .iter()
                .find(|v| v["kind"] == "Profile" && v["voucher"] == self.kind && v["name"] == name)
                .ok_or("Select an existing profile for this voucher type")?;
            profile = r["profile"].clone();
            rate = val(&r["percent"]).into();
            if self.kind != "Payroll" {
                profile["destination"] = json!(self.setup.get(1));
            }
        }
        let f = &mut self.extra.form;
        f["profile"] = profile;
        f["tax"] = json!("");
        f["percent"] = json!(rate);
        for row in f["rows"].as_array_mut().unwrap() {
            let item = self
                .setup
                .catalog
                .iter()
                .find(|v| v["kind"] == "Stock Item" && v["name"] == row["name"]);
            row["gst"] = if name.is_empty() || self.kind == "Payroll" {
                json!("")
            } else {
                item.map_or(json!(""), |v| v["gst"].clone())
            };
        }
        self.extra.preview = Value::Null;
        Ok(())
    }
    fn save_setup(&mut self) -> Res<()> {
        let s = &self.setup;
        let mode = s.mode.clone();
        if mode == "Create Company" {
            let year = s.get(1).parse().map_err(|_| "Enter a four digit year")?;
            let mut next = Ui::with_book(Lab::create_company(s.get(0), year)?)?;
            next.screen = HOME;
            *self = next;
            return Ok(());
        }
        if mode == "Financial Year" {
            let year = s.get(0).parse().map_err(|_| "Enter a four digit year")?;
            let old = self.db.from[..4].parse().unwrap();
            self.db.set_year(year)?;
            if let Err(e) = self.reload() {
                self.db.set_year(old)?;
                self.reload()?;
                return Err(e);
            }
            self.day = self
                .docs
                .last()
                .map(|d| val(&d["date"]).to_owned())
                .unwrap_or_else(|| self.db.from.clone());
            self.selected.clear();
            self.whole = false;
            self.index = 0;
            self.scroll = 0;
            self.screen = HOME;
            self.setup.mode.clear();
            return Ok(());
        }
        if mode == "Select Company" {
            let list = companies()?;
            let b = list
                .iter()
                .find(|b| format!("{}  {}", b.id, b.name) == s.get(0))
                .ok_or("Choose a listed company")?;
            if b.id != self.db.book.id {
                *self = Ui::with_book(Lab::select_company(&b.id)?)?;
            }
            self.setup.mode.clear();
            self.screen = HOME;
            return Ok(());
        }
        if mode == "Ledger Alteration" {
            let name = s.get(0);
            let ledger = self
                .ledgers
                .iter()
                .find(|l| l["name"] == name)
                .ok_or("Select a ledger")?;
            self.db.run(json!({"company":self.db.book.id,"v":1,"op":"regroup","id":ledger["id"],"under":s.get(1),"previous":ledger["group"]}))?;
            self.reload()?;
            self.chart_records(1);
            self.hint = "Ledger group updated".into();
            return Ok(());
        }
        if s.split_width() > 0 {
            return self.accept_splits();
        }
        if OTHER.contains(&mode.as_str()) {
            return self.other_accept();
        }
        if mode == "Voucher reference" {
            self.reference = s.get(0).to_owned();
        } else if mode == "Select series" {
            let name = s.get(0).to_string();
            let n = s.get(1).to_string();
            if !s.names.contains(&name) {
                return Err("Select a series".into());
            }
            let old = s.series.clone();
            self.setup.series = name;
            if let Err(e) = self.refresh_series(false) {
                self.setup.series = old;
                return Err(e);
            }
            if self.setup.method == "automatic" && !n.is_empty() {
                self.setup.series = old;
                self.refresh_series(false)?;
                return Err("Automatic numbering requires a blank override".into());
            }
            self.setup.number = n;
            self.extra.preview = Value::Null;
        } else if mode == "Apply statutory profile" {
            self.apply_profile()?
        } else if mode == "Voucher Type" {
            let rule = json!({"kind":s.get(0),"series":s.get(1),"mode":s.get(2),"start":s.get(3).parse::<u32>().map_err(|_|"Invalid start")?,"width":s.get(4).parse::<usize>().map_err(|_|"Invalid width")?,"prefix":s.get(5),"suffix":s.get(6),"reset":s.get(7)});
            self.db
                .run(json!({"company":self.db.book.id,"v":1,"op":"series","rule":rule}))?;
        } else {
            let mut m = json!({"name":s.get(0),"kind":mode});
            match mode.as_str() {
                "Group" | "Pay Head" | "Employee" => m["under"] = json!(s.get(1)),
                "Ledger" => {
                    m["under"] = json!(s.get(1));
                    m["class"] = json!(s.get(2))
                }
                "Stock Item" => {
                    m["unit"] = json!(s.get(1));
                    m["location"] = json!(s.get(2));
                    m["gst"] = json!(s.get(3))
                }
                "Unit" | "Godown" => {}
                k if GROUPS.iter().any(|a| a.1 == k) => m["under"] = json!(s.get(1)),
                _ => m = self.profile_master()?,
            }
            self.db
                .run(json!({"company":self.db.book.id,"v":1,"op":"master","master":m}))?;
            self.reload()?;
        }
        if self.setup.from_types {
            self.chart_records(2)
        } else {
            self.setup.mode.clear();
        }
        self.hint = format!("{mode} saved");
        Ok(())
    }

    pub(super) fn setup_command(&mut self, k: u32) -> Res<bool> {
        if self.setup.mode == "Review postings" {
            match k {
                27 => {
                    self.setup.mode.clear();
                    self.hint.clear()
                }
                200 => {
                    self.setup.mode.clear();
                    self.resolve_trade(true, false)?
                }
                36 | 35 | 38 | 40 => {
                    self.setup.pos = step(
                        self.setup.pos,
                        k,
                        self.extra.preview["postings"].as_array().unwrap().len(),
                    )
                }
                _ => {}
            }
            return Ok(true);
        }
        if matches!(self.setup.mode.as_str(), COST | ACCEPT) {
            self.hint.clear();
            self.cost_key(k)?;
            return Ok(true);
        }
        if self.setup.picker() {
            self.hint.clear();
            self.picker_key(k)?;
            return Ok(true);
        }
        if !self.setup.mode.is_empty() {
            self.hint.clear();
            self.modal_key(k)?;
            return Ok(true);
        }
        match (self.screen, k) {
            (COMPANY, 67 | 209) => {
                self.setup.start("Create Company");
                self.setup.field("Company name", "");
                self.setup
                    .field("Financial year starts April", &self.db.from[..4])
            }
            (COMPANY, 76 | 114) => {
                self.setup.start("Select Company");
                self.setup.add(
                    "Select company",
                    "",
                    companies()?
                        .into_iter()
                        .map(|b| format!("{}  {}", b.id, b.name))
                        .collect(),
                );
            }
            (COMPANY | HOME, 201) => {
                self.setup.start("Financial Year");
                self.setup
                    .field("Financial year starts April", &self.db.from[..4])
            }
            (HOME | DAY, 215) => self.scenario_register(),
            (HOME, 72) => self.chart_picker(false),
            (HOME, 65) => self.chart_picker(true),
            (HOME | FORM | TRADE, 121) | (HOME | DAY, 213) => self.other_picker(),
            (HOME | DAY | FORM | TRADE, 230..=239) => self.open_type(
                [
                    "Debit Note",
                    "Credit Note",
                    "Stock Journal",
                    "Delivery Note",
                    "Receipt Note",
                    "Rejections Out",
                    "Rejections In",
                    "Physical Stock",
                    "Sales Order",
                    "Purchase Order",
                ][(k - 230) as usize],
            )?,
            (FORM, 212) => self.reference_box(),
            (DAY, 216) => self.edit_splits()?,
            (DAY, 214) => {
                let d = self.active().ok_or("Choose an imported voucher")?;
                if d["imported"] != true || d["status"] != "posted" {
                    return Err("Choose a posted imported voucher".into());
                }
                let kind = val(&d["type"]).to_string();
                self.enter(&kind, d);
            }
            (HOME | CHART, 67) | (FORM | TRADE | CHART | HOME, 209) => self.masters_menu(),
            (HOME | CHART, 78) => self.master_form("Voucher Type"),
            (HOME, 74) => {
                self.setup.start("Statutory Register");
                for d in &self.docs {
                    if d["status"] != "posted" {
                        continue;
                    }
                    if let Some(raw) = d["calculation"].as_str() {
                        let values: Vec<Value> =
                            serde_json::from_str(raw).map_err(|_| "Invalid calculation history")?;
                        for v in values {
                            let total = money(&v["amount"]);
                            let amount = if v["component"] == "CGST + local GST" {
                                let half = val(&v["second"]).parse::<i64>().unwrap_or(0);
                                let first = val(&v["amount"]).parse::<i64>().unwrap_or(0) - half;
                                format!(
                                    "{} + {}",
                                    money(&json!(first.to_string())),
                                    money(&v["second"])
                                )
                            } else {
                                total
                            };
                            self.setup.field(
                                &format!(
                                    "{}  {}  {}   {}",
                                    date(val(&d["date"])),
                                    val(&d["type"]),
                                    val(&d["code"]),
                                    val(&v["component"])
                                ),
                                &format!(
                                    "{}  ×  {}%    =    {}",
                                    money(&v["basis"]),
                                    money(&v["bps"]),
                                    amount
                                ),
                            )
                        }
                    }
                }
                if self.setup.rows.is_empty() {
                    self.setup.field("No posted profile calculations", "")
                }
            }
            (HOME | CHART, 77) => {
                self.setup.start("Master List");
                for g in &self.setup.groups {
                    let parent = self
                        .setup
                        .groups
                        .iter()
                        .find(|p| p["id"] == g["parent_id"])
                        .map_or("Primary", |p| val(&p["name"]));
                    self.setup.rows.push((
                        format!("Group    {}", val(&g["name"])),
                        parent.into(),
                        vec![],
                    ))
                }
                for m in &self.setup.catalog {
                    self.setup.rows.push((
                        format!("{}    {}", val(&m["kind"]), val(&m["name"])),
                        format!(
                            "{} {} {} {}",
                            val(&m["under"]),
                            val(&m["unit"]),
                            val(&m["location"]),
                            val(&m["voucher"])
                        ),
                        vec![],
                    ))
                }
                for t in KINDS.into_iter().chain(OTHER) {
                    let r=self.db.run(json!({"company":self.db.book.id,"v":1,"op":"proposal","filter":{"kind":t,"date":self.day}}))?;
                    for name in r["names"].as_array().unwrap() {
                        self.setup.field(t, val(name))
                    }
                }
            }
            (TRADE | FORM, 217) => {
                if !self.editing.is_null() {
                    return Err("Existing vouchers retain the original series and number".into());
                }
                self.refresh_series(false)?;
                let s = &mut self.setup;
                if s.names.is_empty() {
                    return Err("Use N at Gateway to configure a numbering series".into());
                }
                s.start("Select series");
                s.add("Series", &s.series.clone(), s.names.clone());
                s.field("Manual / override number", &s.number.clone());
            }
            (TRADE, 122) => {
                let s = &mut self.setup;
                let opts = s
                    .catalog
                    .iter()
                    .filter(|r| r["kind"] == "Profile" && r["voucher"] == self.kind)
                    .map(|r| val(&r["name"]).to_string())
                    .collect::<Vec<_>>();
                if opts.is_empty() {
                    return Err("Create a matching statutory profile from Gateway with C".into());
                }
                let p = &self.extra.form["profile"];
                s.start("Apply statutory profile");
                s.add("Profile", val(&p["name"]), opts);
                if self.kind != "Payroll" {
                    s.field("Place of supply code", val(&p["destination"]))
                }
            }
            _ => return Ok(false),
        }
        self.hint.clear();
        Ok(true)
    }
    fn modal_key(&mut self, k: u32) -> Res<()> {
        if self.setup.from_types {
            if k == 27 {
                self.chart_records(2);
                return Ok(());
            }
            if self.setup.pos == 1 && matches!(k, 203 | 38) {
                return Ok(());
            }
        }
        let s = &mut self.setup;
        if s.mode == "Ledger Alteration" && s.pos == 0 {
            s.focus(1)
        }
        if k == 27 {
            s.mode.clear();
            return Ok(());
        }
        if s.split_width() > 0 && matches!(k, 45 | 46) {
            let width = s.split_width();
            let start = 1 + s.pos.saturating_sub(1) / width * width;
            if k == 45 {
                let at = s.rows.len();
                let mut fields = s.rows[start..start + width].to_vec();
                fields[width - 1].1.clear();
                if width == 6 {
                    fields[4].1.clear()
                }
                s.rows.extend(fields);
                s.focus(at + 2)
            } else {
                if s.pos == 0 || s.rows.len() <= 1 + width {
                    return Err("Select an allocation and keep one row".into());
                }
                s.rows.drain(start..start + width);
                s.focus(start.min(s.rows.len() - 1))
            }
            return Ok(());
        }
        if OTHER.contains(&s.mode.as_str()) {
            let width = row_size(&self.kind);
            if k == 45 {
                let n = s.rows.len();

                self.append_other(&Value::Null);
                self.setup.focus(n);
                return Ok(());
            }
            if k == 46 && s.pos >= 6 {
                if s.rows.len() == 6 + width {
                    return Err("Keep at least one row".into());
                }
                let start = 6 + (s.pos - 6) / width * width;
                s.rows.drain(start..start + width);
                s.focus(start.min(s.rows.len() - 1));
                return Ok(());
            }
            if k == 113 {
                s.focus(0);
                return Ok(());
            }
        }
        if s.list() {
            let i = if (500..600).contains(&k) {
                (k - 500) as usize
                    + if s.mode == PICKER {
                        0
                    } else {
                        s.pos.saturating_sub(15)
                    }
            } else {
                s.pos
            };
            if (k == 13 || (500..600).contains(&k)) && s.mode == PICKER && i < OTHER.len() {
                return self.other_open(OTHER[i], Value::Null, false);
            }
            if (k == 13 || (500..600).contains(&k)) && s.mode == "Create Master" {
                self.master_form(TYPES[i]);
                return Ok(());
            }
            if matches!(k, 38 | 40 | 35 | 36) {
                s.pos = step(s.pos, k, s.rows.len())
            }
            return Ok(());
        }
        let opts = s.options();
        let pos = s.pos;
        match k {
            200 => return self.save_setup(),
            500..=515 => {
                let n = pos.saturating_sub(15) + (k - 500) as usize;
                if n < s.rows.len() {
                    s.focus(n)
                }
            }
            600..=615 => {
                s.choice = s.choice.saturating_sub(12) + (k - 600) as usize;
                return self.modal_key(13);
            }
            38 | 40 if !opts.is_empty() => s.choice = step(s.choice, k, opts.len()),
            38 | 203 => s.focus(pos.saturating_sub(1)),
            9 | 13 | 40 => {
                if k == 13 && !opts.is_empty() {
                    s.rows[pos].1 = opts[s.choice.min(opts.len() - 1)].clone()
                }
                if matches!(
                    s.mode.as_str(),
                    "Select Company" | "Create Company" | "Financial Year"
                ) && pos + 1 == s.rows.len()
                    && k == 13
                {
                    return self.save_setup();
                }
                if s.mode == "Apply statutory profile" && pos == 0 && s.rows.len() > 1 {
                    if let Some(m) = s
                        .catalog
                        .iter()
                        .find(|r| r["kind"] == "Profile" && r["name"] == s.get(0))
                    {
                        s.rows[1].1 = val(&m["profile"]["destination"]).to_owned()
                    }
                }
                if pos + 1 < s.rows.len() {
                    s.focus(pos + 1)
                } else {
                    self.hint = "Ctrl+A to accept".into()
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn setup_paint(&self, c: &mut Canvas) {
        let s = &self.setup;
        if s.mode == "Review postings" {
            c.hits.clear();
            c.fill(0, 94, 1400, 726, WARM);
            c.fill(0, 100, 200, 26, BLUE);
            c.text(8, 100, 180, &self.kind, WHITE, 17, true, 0);
            c.b(
                225,
                100,
                520,
                &format!(
                    "No. {}     •     Review postings",
                    val(&self.extra.preview["code"])
                ),
            );
            c.right(980, 100, 250, &date(val(&self.extra.form["date"])));
            c.b(60, 151, 480, "Particulars");
            c.right(867, 151, 178, "Debit");
            c.right(1059, 151, 178, "Credit");
            c.fill(0, 178, 1252, 1, LINE);
            let lines = self.extra.preview["postings"].as_array().unwrap();
            let start = s.pos.saturating_sub(18);
            for (i, p) in lines.iter().enumerate().skip(start).take(19) {
                let y = 185 + 26 * (i - start) as i32;
                if i == s.pos {
                    c.fill(0, y, 1252, 25, YELLOW)
                }
                let dr = p["side"] == "debit";
                c.t(8, y, 46, if dr { "Dr" } else { "Cr" });
                c.b(
                    60,
                    y,
                    790,
                    self.ledgers
                        .iter()
                        .find(|l| l["id"] == p["id"])
                        .map(|l| val(&l["name"]))
                        .unwrap_or("Unknown ledger"),
                );
                c.right(if dr { 867 } else { 1059 }, y, 178, &money(&p["amount"]));
            }
            c.fill(861, 685, 387, 1, LINE);
            c.b(
                60,
                691,
                600,
                &format!("Total     •     {} lines", lines.len()),
            );
            c.right(867, 691, 178, &side_total(lines, "debit"));
            c.right(1059, 691, 178, &side_total(lines, "credit"));
            c.button(5, 794, 220, 27, "Esc: Edit details");
            c.button(305, 794, 220, 200, "Ctrl+A: Save");
            return;
        }
        if matches!(s.mode.as_str(), COST | ACCEPT) {
            s.paint_cost(c);
            return;
        }
        if s.type_register() {
            s.paint_types(c);
            return;
        }
        if s.from_types {
            s.paint_rule(c, &self.db.from);
            return;
        }
        if s.picker() {
            s.paint_picker(c);
            return;
        }
        if s.mode.is_empty() {
            if matches!(self.screen, HOME | DAY) {
                c.button(1256, 540, 141, 215, "Scenario effects")
            }
            if self.screen == HOME {
                c.button(1256, 570, 142, 201, "Alt+F2: Year");
                c.button(1256, 363, 141, 121, "F10: Other Vch")
            }
            if self.screen == DAY {
                c.button(1256, 363, 141, 213, "Other Vouchers");
                c.button(786, 794, 214, 214, "Alter Import Ledgers");
                c.button(1004, 794, 244, 216, "Alter Allocations")
            }
            if matches!(self.screen, HOME | CHART) {
                c.button(1256, 401, 141, 67, "C: Create");
                c.button(1256, 430, 141, 78, "N: Numbering");
                c.button(1256, 459, 141, 77, "M: Masters");
                if self.screen == HOME {
                    c.button(1256, 488, 141, 74, "J: Statutory")
                }
            }

            if matches!(self.screen, FORM | TRADE) {
                c.button(1256, 407, 141, 209, "Alt+C: Create");
                if self.editing.is_null() {
                    c.button(1256, 437, 141, 217, "Series");
                    c.button(1256, 245, 141, 121, "F10: Other Vch")
                }
                if !s.series.is_empty() {
                    c.text(
                        492,
                        103,
                        245,
                        &format!("Series   {}", s.series),
                        BLUE,
                        15,
                        true,
                        0,
                    )
                }
                if self.screen == TRADE {
                    c.button(1256, 467, 141, 122, "F11: Statutory");
                    if let Some(n) = self.extra.form["profile"]["name"].as_str() {
                        c.fill(10, 430, 690, 175, WARM);
                        c.b(
                            14,
                            437,
                            660,
                            &format!("Profile    {n}      •     F11 to change"),
                        );
                        let a = &self.extra.preview["breakdown"];
                        if let Some(items) = a.as_array() {
                            for (i, r) in items.iter().take(6).enumerate() {
                                let y = 465 + i as i32 * 22;
                                c.t(
                                    14,
                                    y,
                                    340,
                                    &format!("{}   {}", val(&r["component"]), val(&r["name"])),
                                );
                                c.right(
                                    360,
                                    y,
                                    260,
                                    &format!("{}%      {}", money(&r["bps"]), money(&r["amount"])),
                                )
                            }
                        } else {
                            c.t(14, 468, 670, "F12 to preview the calculated amounts")
                        }
                    }
                }
            }
            return;
        }
        c.hits.clear();
        if s.split_width() > 0 {
            c.button(1256, 148, 141, 45, "Ins: Add Split");
            c.button(1256, 176, 141, 46, "Del: Remove");
            c.b(70,719,1150,if s.mode==SPLIT_STOCK{"Keep the quantity and value of each item. Use Day Book → Enter to change totals."}else{"Keep each posting and category total. Insert copies a row. Enter a new centre and amount."})
        }
        let other = OTHER.contains(&s.mode.as_str());
        c.fill(0, 93, 1252, 672, if other { WARM } else { 0xb5bec3 });
        if other {
            c.button(1256, 110, 141, 113, "F2: Date");
            c.button(1256, 148, 141, 45, "Ins: Add Line");
            c.button(1256, 176, 141, 46, "Del: Remove");
            c.b(69,719,1135,if s.cancel_other{"Cancellation • Supply a reason and press Ctrl+A to cancel"}else if self.editing.is_null(){"Creation • Insert adds a line. Enter selects a match. Tab keeps the typed value."}else{"Alteration • Provide a reason. The series and number stay fixed."});
        }
        c.fill(1253, 75, 147, 744, PANEL);
        let x = if s.list() { 252 } else { 60 };
        c.panel(x, 112, 750, 602, &s.mode);
        if other {
            c.fill(x + 1, 145, 748, 567, WARM)
        }
        let offset = if s.mode == PICKER {
            0
        } else {
            s.pos.saturating_sub(15)
        };
        for (i, (key, v, _)) in s
            .rows
            .iter()
            .skip(offset)
            .take(if s.mode == PICKER { 17 } else { 16 })
            .enumerate()
        {
            let y = 164 + i as i32 * if s.mode == PICKER { 28 } else { 29 };
            if offset + i == s.pos {
                c.fill(
                    if s.list() { x } else { x + 311 },
                    y,
                    if s.list() { 750 } else { 425 },
                    25,
                    if s.list() { YELLOW } else { 0xffe9af },
                )
            }
            c.t(
                x + 13,
                y,
                if v.is_empty() && s.list() {
                    705
                } else if s.list() {
                    395
                } else {
                    298
                },
                key,
            );
            if s.list() {
                c.b(x + 418, y, 327, v)
            } else {
                c.b(x + 319, y, 410, v);
            }
            c.hit(x, y, 750, 26, 500 + i as u32)
        }
        let tip = match s.mode.as_str() {
            "Scenario effects" => "Optional movements only. Use F2 at Gateway to change the date.",
            PICKER => "Choose a voucher type with the arrow keys and press Enter.",
            "Voucher Type" => {
                "Use {FY}, {YYYY} or {MM}. Saving an existing series updates its rule."
            }
            "Create Master" => "↑ ↓    Choose a master     •     Enter to open",
            "Select series" => "Leave number blank for automatic numbering.",
            "Apply statutory profile" => {
                "Tab skips a field. Clear the profile name and accept to return to manual mode."
            }
            "Statutory Register" => {
                "Posted profile calculations only    •    Basis × rate = component amount"
            }
            "Master List" => "Groups and their parents, additional masters and numbering series",
            _ => "Enter selects a match. Tab keeps the typed value. Shift+Tab goes back.",
        };
        c.text(x + 12, 656, 730, tip, BLUE, 14, false, 0);
        c.text(
            x + 12,
            682,
            713,
            &format!("{} / {}", s.pos + 1, s.rows.len()),
            BLUE,
            13,
            false,
            DT_RIGHT,
        );
        let opts = s.options();
        if !opts.is_empty() {
            c.panel(826, 112, 412, 602, "List of options");
            let skip = s.choice.saturating_sub(12);
            for (i, n) in opts.iter().skip(skip).take(13).enumerate() {
                let y = 163 + i as i32 * 30;
                if s.choice == i + skip {
                    c.fill(826, y, 412, 25, YELLOW)
                }
                c.t(838, y, 385, n);
                c.hit(826, y, 412, 25, 600 + i as u32)
            }
        }
        c.fill(0, 792, 1252, 28, SKY);
        c.button(3, 794, 136, 27, "Esc: Back");
        if !s.list() {
            c.button(144, 794, 175, 13, "Enter: Next");
            c.button(327, 794, 183, 200, "Ctrl+A: Accept")
        }
    }
}
