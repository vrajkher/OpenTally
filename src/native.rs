#![allow(unsafe_op_in_unsafe_fn)]
use opentally::lab::*;
use serde_json::{Value, json};
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::GetKeyState, WindowsAndMessaging::*},
};
type Res<T> = Result<T, String>;
fn val(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn money(v: &Value) -> String {
    let n = v
        .as_i64()
        .or_else(|| val(v).parse().ok())
        .unwrap_or(0)
        .unsigned_abs();
    format!("{}.{:02}", n / 100, n % 100)
}
#[test]
fn statutory_rates_and_paise() {
    assert_eq!(money(&json!(1800)), "18.00");
    assert_eq!(money(&json!("505")), "5.05")
}
fn date(s: &str) -> String {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map(|d| d.format("%-d-%b-%y").to_string())
        .unwrap_or_else(|_| s.into())
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const COMPANY: usize = 0;
const HOME: usize = 1;
const DAY: usize = 2;
const TB: usize = 3;
const FORM: usize = 4;
const DETAIL: usize = 5;
const DATE: usize = 6;
const CANCEL: usize = 7;
#[path = "native_trade.rs"]
mod trade;
use trade::*;
#[path = "native_source.rs"]
mod source;
use source::*;
#[path = "native_masters.rs"]
mod masters;
use masters::*;
const MENU: [&str; 11] = [
    "Create",
    "Alter",
    "Chart of Accounts",
    "Vouchers",
    "Day Book",
    "Balance Sheet",
    "Profit & Loss A/c",
    "Stock Summary",
    "Trial Balance",
    "Payroll Register",
    "Quit",
];
const TITLES: [&str; 16] = [
    "Select Company",
    "Gateway of OpenTally",
    "Day Book",
    "Trial Balance",
    "Accounting Voucher Creation",
    "Voucher Details",
    "Change Date",
    "Cancel Voucher",
    "Voucher Entry",
    "Stock Summary",
    "Profit & Loss A/c",
    "Balance Sheet",
    "Chart of Accounts",
    "Payroll Register",
    "Ledger Vouchers",
    "Imported Voucher",
];
const F2: u32 = 113;
const F3: u32 = 114;
const F5: u32 = 116;
const F6: u32 = 117;
#[path = "native_multi.rs"]
mod multi;
use multi::*;

struct Ui {
    grid: Grid,
    continuous: bool,
    reference: String,
    setup: Setup,
    correction: Correction,
    extra: Extra,
    db: Lab,
    docs: Vec<Value>,
    ledgers: Vec<Value>,
    tb: Value,
    numbers: Value,
    screen: usize,
    back: usize,
    index: usize,
    menu: usize,
    day: String,
    whole: bool,
    fields: [String; 6],
    field: usize,
    replace: bool,
    kind: String,
    editing: Value,
    hint: String,
    datestr: String,
    hits: Vec<(RECT, u32)>,
    choice: usize,
    search: String,
    selected: Vec<i64>,
    scroll: usize,
}
impl Ui {
    fn open() -> Res<Self> {
        Self::with_book(Lab::open()?)
    }
    fn with_book(db: Lab) -> Res<Self> {
        let mut u = Ui {
            grid: Grid::default(),
            continuous: false,
            reference: String::new(),
            setup: Setup::default(),
            correction: Correction::default(),
            extra: Extra::default(),
            db,
            docs: vec![],
            ledgers: vec![],
            tb: Value::Null,
            numbers: Value::Null,
            screen: COMPANY,
            back: HOME,
            index: 0,
            menu: 0,
            day: String::new(),
            whole: false,
            fields: Default::default(),
            field: 0,
            replace: true,
            kind: String::new(),
            editing: Value::Null,
            hint: String::new(),
            datestr: String::new(),
            hits: vec![],
            choice: 0,
            search: String::new(),
            selected: vec![],
            scroll: 0,
        };
        u.reload()?;
        u.day = u
            .docs
            .last()
            .map(|d| val(&d["date"]).to_owned())
            .unwrap_or_else(|| u.db.from.clone());
        Ok(u)
    }
    fn reload(&mut self) -> Res<()> {
        self.setup.groups = self.db.read("groups")?.as_array().unwrap().clone();
        self.setup.catalog = self.db.read("catalog")?.as_array().unwrap().clone();
        self.extra.book = self.db.read("daybook")?;
        self.docs = self.extra.book["docs"].take().as_array().unwrap().clone();
        self.extra.statements = self.db.read("statements")?;
        self.ledgers = self.db.read("ledgers")?.as_array().unwrap().clone();
        self.numbers = self.db.read("numbers")?;
        self.tb = self.db.read("trial-balance")?;
        Ok(())
    }
    fn list(&self) -> Vec<&Value> {
        self.docs
            .iter()
            .filter(|d| self.whole || d["date"] == self.day)
            .collect()
    }
    fn active(&self) -> Option<Value> {
        self.list().get(self.index).map(|d| (*d).clone())
    }
    fn options(&self) -> Vec<String> {
        self.ledgers
            .iter()
            .filter(|l| {
                (parent_kind(&self.kind) == "Journal"
                    || self.grid_on() && self.kind != "Contra"
                    || (l["kind"] == "general") == (self.field == 1 && self.kind != "Contra"))
                    && val(&l["name"])
                        .to_lowercase()
                        .contains(&self.search.to_lowercase())
            })
            .map(|l| val(&l["name"]).to_owned())
            .collect()
    }
    fn focus(&mut self, f: usize) {
        self.field = f;
        self.replace = true;
        self.search.clear();
        self.choice = self
            .options()
            .iter()
            .position(|n| n == &self.fields[f])
            .unwrap_or(0)
    }
    fn enter(&mut self, kind: &str, d: Value) {
        self.kind = kind.into();
        self.editing = d;
        self.back = self.screen;
        self.screen = FORM;
        self.grid = Grid::default();
        self.continuous = false;
        self.reference = val(&self.editing["reference"]).into();
        self.fields = Default::default();
        self.fields[4] = self.day.clone();
        let doc = &self.editing;
        if !doc.is_null() {
            self.fields[4] = val(&doc["date"]).to_owned();
            self.fields[3] = val(&doc["note"]).into();
        }
        self.open_grid();
        if let Err(e) = self.refresh_series(true) {
            self.hint = e
        }
    }
    fn save(&mut self, cancel: bool) -> Res<()> {
        let d = &self.editing;
        let mut q = json!({"company":self.db.book.id,"v":1,"id":d["id"],"revision":d["revision"],"op":if cancel{"cancel"}else{"save"},"reason":self.fields[5]});
        if !cancel {
            q["voucher"] = self.grid_voucher()?;
            self.bind_series(&mut q["voucher"])?;
            q["voucher"]["reference"] = json!(self.reference);
        }
        if self.editing["imported"] != true
            && (OTHER.contains(&self.kind.as_str())
                || matches!(self.kind.as_str(), "Sales" | "Purchase" | "Payroll"))
        {
            q["op"] = json!("other");
            q["kind"] = json!(self.kind);
            q["cancel"] = json!(cancel);
            if cancel {
                q["voucher"] = json!({"date":self.editing["date"],"reference":self.editing["reference"],"narration":self.editing["note"]})
            }
        } else if self.grid_on() && self.editing["imported"] == true {
            let d = &self.editing;
            let items:Vec<_>=d["splits"].as_array().unwrap().iter().filter_map(|s|s["milli"].as_i64().map(|n|json!({"qty":format!("{}.{:03}",n.unsigned_abs()/1000,n.unsigned_abs()%1000),"amount":money(&s["amount"])}))).collect();
            q["op"] = json!("source-change");
            q["change"] = json!({"guid":d["guid"],"expected_revision":d["revision"],"action":if cancel{"cancel"}else{"alter"},"date":if cancel{val(&d["date"])}else{&self.fields[4]},"note":self.fields[3],"reference":self.reference,"reason":self.fields[5],"lines":[],"replacement":q["voucher"]["postings"],"items":items});
        }
        let a = self.db.run(q)?;
        self.day = self.fields[4].clone();
        self.screen = DAY;
        self.whole = false;
        self.index = 0;
        self.reload()?;
        self.index = self
            .list()
            .iter()
            .position(|d| d["id"] == a["id"])
            .unwrap_or(0);
        if self.continuous && !cancel && self.editing.is_null() {
            self.screen = HOME;
            let k = self.kind.clone();
            self.enter(&k, Value::Null);
            self.repeat_entry()
        }
        self.hint = format!(
            "{} No. {}   •   {}   •   Revision {}",
            self.kind,
            val(&a["code"]),
            if cancel { "Cancelled" } else { "Saved" },
            a["revision"]
        );
        Ok(())
    }
    fn pick(&mut self) -> Res<()> {
        self.fields[self.field] = self
            .options()
            .get(self.choice)
            .ok_or("Select a matching ledger")?
            .clone();
        Ok(())
    }
    fn edit_char(&mut self, ch: char) {
        if !self.setup.mode.is_empty() {
            self.setup.input(ch);
            return;
        }
        if self.screen == FORM && self.grid_on() && self.field == 2 {
            self.grid_input(ch);
            return;
        }
        if self.screen == SOURCE {
            self.source_type(ch);
            self.hint.clear();
            return;
        }
        if self.screen == TRADE {
            self.type_trade(ch);
            self.hint.clear();
            return;
        }
        if self.screen == DATE {
            if self.replace {
                self.datestr.clear();
                self.replace = false
            }
            if ch == '\x08' {
                self.datestr.pop();
            } else if self.datestr.len() < 10 {
                self.datestr.push(ch)
            }
            return;
        }
        if self.screen != FORM && self.screen != CANCEL {
            return;
        }
        let s = if self.field < 2 {
            self.choice = 0;
            &mut self.search
        } else {
            &mut self.fields[self.field]
        };
        if self.replace {
            s.clear();
            self.replace = false
        }
        if ch == '\x08' {
            s.pop();
        } else if s.len() < 500 {
            s.push(ch)
        }
    }
    fn key(&mut self, k: u32) -> Res<()> {
        if self.setup_command(k)? {
            return Ok(());
        }
        if matches!(self.screen, FORM | TRADE)
            && matches!(k, 9 | 13 | 200 | 123)
            && (self.screen == TRADE || !self.grid_on() || self.field == 4 || k == 200)
        {
            self.refresh_series(false)?
        }
        if self.screen == TRADE {
            if k != 202 {
                self.hint.clear()
            }
            return self.trade_key(k);
        }
        self.hint.clear();
        if self.screen == SOURCE {
            return self.source_key(k);
        }
        if self.screen >= STOCK {
            return self.report_key(k);
        }
        if matches!(self.screen, HOME | DAY | TB | FORM) && matches!(k, 115..=120 | 207 | 208) {
            return self.open_type(match k {
                207 | 208 => "Payroll",
                _ => [
                    "Contra", "Payment", "Receipt", "Journal", "Sales", "Purchase",
                ][(k - 115) as usize],
            });
        }
        if k == 27 {
            self.screen = match self.screen {
                HOME => COMPANY,
                COMPANY => return Ok(()),
                DATE | FORM => self.back,
                CANCEL => FORM,
                DETAIL => DAY,
                _ => HOME,
            };
            return Ok(());
        }
        if k == F3 && matches!(self.screen, HOME | DAY | TB) {
            self.screen = COMPANY;
            return Ok(());
        }
        if k == F2 && matches!(self.screen, DAY | HOME) {
            self.datestr = self.day.clone();
            self.replace = true;
            self.back = self.screen;
            self.screen = DATE;
            return Ok(());
        }
        match self.screen {
            COMPANY => {
                if k == 13 {
                    self.screen = HOME
                }
            }
            HOME => match k {
                38 => self.menu = (self.menu + 10) % 11,
                40 => self.menu = (self.menu + 1) % 11,
                13 => return self.key(KEYS[self.menu]),
                72 | 66 | 80 | 83 | 87 => {
                    self.scroll = 0;
                    self.extra.fifo = false;
                    self.screen = match k {
                        72 => CHART,
                        66 => BS,
                        80 => PL,
                        83 => STOCK,
                        _ => PAY,
                    }
                }
                86 => {
                    self.enter("Payment", Value::Null);
                    self.continuous = true
                }
                75 => {
                    self.screen = DAY;
                    self.index = 0;
                    self.whole = false
                }
                84 => {
                    self.screen = TB;
                    self.scroll = 0
                }
                81 => self.screen = COMPANY,
                _ => {}
            },
            DATE => {
                if k == 13 {
                    let new = chrono::NaiveDate::parse_from_str(&self.datestr, "%Y-%m-%d")
                        .map_err(|_| "Use YYYY-MM-DD")?
                        .to_string();
                    if new.as_str() < self.db.from.as_str() || new.as_str() > self.db.to.as_str() {
                        return Err("Outside financial year".into());
                    }
                    self.day = new;
                    self.whole = false;
                    self.index = 0;
                    self.screen = self.back
                }
            }
            TB => {
                let n = self.tb["rows"].as_array().unwrap().len();
                self.scroll = step(self.scroll, k, n)
            }
            DAY => match k {
                201 => {
                    self.whole = !self.whole;
                    self.index = 0
                }
                38 | 40 | 36 | 35 => self.index = step(self.index, k, self.list().len()),
                65 => self.enter("Payment", Value::Null),
                13 | 202 | 32 | 121 => {
                    if let Some(d) = self.active() {
                        if k == 32 {
                            let id = d["id"].as_i64().unwrap();
                            if self.selected.contains(&id) {
                                self.selected.retain(|x| *x != id)
                            } else {
                                self.selected.push(id)
                            }
                            return Ok(());
                        }
                        if k == 121 {
                            if d["action"] != "source override" {
                                return Err("Choose a locally altered import".into());
                            }
                            self.source_open(d, "restore");
                            return Ok(());
                        }
                        if d["status"] != "cancelled"
                            && d["imported"] != true
                            && OTHER.contains(&val(&d["type"]))
                        {
                            let kind = val(&d["type"]).to_string();
                            return self.other_open(&kind, d, k == 202);
                        }
                        if d["status"] == "posted"
                            && d["imported"] == true
                            && (!matches!(val(&d["type"]), "Payment" | "Receipt")
                                || d["splits"] != json!([])
                                || d["lines"].as_array().unwrap().len() != 2)
                        {
                            self.source_open(d, if k == 202 { "cancel" } else { "alter" });
                            return Ok(());
                        }
                        if d["status"] == "posted" && d["form"].is_string() {
                            let t = val(&d["type"]).to_string();
                            self.start_trade(&t, d)?;
                            if k == 202 {
                                self.trade_key(202)?
                            }
                            return Ok(());
                        }
                        if (matches!(val(&d["type"]), "Payment" | "Receipt")
                            || d["imported"] == false
                                && matches!(
                                    val(&d["type"]),
                                    "Journal" | "Contra" | "Sales" | "Purchase" | "Payroll"
                                ))
                            && d["status"] == "posted"
                            && d["lines"].as_array().unwrap().len() >= 2
                            && (d["imported"] != true || d["splits"] == json!([]))
                        {
                            let t = val(&d["type"]).to_string();
                            self.enter(&t, d);
                            if k == 202 {
                                self.focus(5);
                                self.screen = CANCEL
                            }
                        } else {
                            self.editing = d;
                            self.screen = DETAIL
                        }
                    }
                }
                _ => {}
            },
            FORM => return self.grid_key(k),
            CANCEL => {
                if k == 200 {
                    self.save(true)?
                }
            }
            _ => {}
        }
        Ok(())
    }
}
fn step(i: usize, k: u32, n: usize) -> usize {
    match k {
        38 => i.saturating_sub(1),
        36 => 0,
        35 => n.saturating_sub(1),
        _ => (i + 1).min(n.saturating_sub(1)),
    }
}

const INK: u32 = 0x101011;
const WHITE: u32 = 0xffffff;
const DARK: u32 = 0x1d3332;
const SKY: u32 = 0x88bfe5;
const BLUE: u32 = 0x2866ad;
const PANEL: u32 = 0xe1f1fc;
const YELLOW: u32 = 0xffc531;
const WARM: u32 = 0xfffaf3;
const LINE: u32 = 0xc2c8cb;
fn rgb(c: u32) -> u32 {
    (c >> 16) | ((c & 255) << 16) | (c & 0xff00)
}
struct Canvas {
    dc: HDC,
    w: i32,
    h: i32,
    hits: Vec<(RECT, u32)>,
}
impl Canvas {
    fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: x * self.w / 1400,
            top: y * self.h / 820,
            right: (x + w) * self.w / 1400,
            bottom: (y + h) * self.h / 820,
        }
    }
    fn fill(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        unsafe {
            let b = CreateSolidBrush(rgb(c));
            FillRect(self.dc, &self.rect(x, y, w, h), b);
            DeleteObject(b);
        }
    }
    fn text(&self, x: i32, y: i32, w: i32, s: &str, c: u32, size: i32, bold: bool, align: u32) {
        unsafe {
            let mut r = self.rect(x, y, w, 24);
            let f = CreateFontW(
                -(size * self.h / 820).min(size * self.w / 1280).max(10),
                0,
                0,
                0,
                if bold { 700 } else { 400 },
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Arial").as_ptr(),
            );
            let old = SelectObject(self.dc, f);
            SetBkMode(self.dc, TRANSPARENT as i32);
            SetTextColor(self.dc, rgb(c));
            DrawTextW(
                self.dc,
                wide(s).as_ptr(),
                -1,
                &mut r,
                DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | align,
            );
            SelectObject(self.dc, old);
            DeleteObject(f);
        }
    }
    fn t(&self, x: i32, y: i32, w: i32, s: &str) {
        self.text(x, y, w, s, INK, 15, false, 0)
    }
    fn b(&self, x: i32, y: i32, w: i32, s: &str) {
        self.text(x, y, w, s, INK, 15, true, 0)
    }
    fn right(&self, x: i32, y: i32, w: i32, s: &str) {
        self.text(x, y, w, s, INK, 15, true, DT_RIGHT)
    }
    fn hit(&mut self, x: i32, y: i32, w: i32, h: i32, key: u32) {
        self.hits.push((self.rect(x, y, w, h), key))
    }
    fn panel(&self, x: i32, y: i32, w: i32, h: i32, title: &str) {
        self.fill(x - 1, y - 1, w + 2, h + 2, SKY);
        self.fill(x, y, w, h, PANEL);
        self.fill(x, y, w, 27, BLUE);
        self.text(x, y + 1, w, title, WHITE, 16, false, DT_CENTER)
    }
    fn button(&mut self, x: i32, y: i32, w: i32, key: u32, label: &str) {
        self.fill(x, y, w, 24, WHITE);
        self.fill(x, y + 24, w, 1, LINE);
        self.hit(x, y, w, 25, key);
        let (k, l) = label.split_once(':').unwrap_or((label, ""));
        let n = (k.len() as i32 * 8) + 7;
        self.text(x + 3, y, n, k, BLUE, 14, true, 0);
        self.text(x + n, y, w - n, l, INK, 14, false, 0)
    }
}
impl Ui {
    fn paint(&self, c: &mut Canvas) {
        let edit = self.screen == FORM;
        let title = if edit && !self.editing.is_null() {
            "Accounting Voucher Alteration"
        } else {
            TITLES[self.screen]
        };
        c.fill(0, 0, 1400, 820, WHITE);
        c.fill(0, 0, 1400, 74, DARK);
        c.fill(0, 74, 1252, 19, SKY);
        c.text(9, 10, 205, "OpenTally", WHITE, 25, true, 0);
        c.text(11, 37, 165, "REA   •   TEST ONLY", 0xa6dfec, 13, true, 0);
        c.fill(365, 5, 552, 30, PANEL);
        c.text(
            376,
            8,
            530,
            &format!("Company {}    /    {}", self.db.book.id, self.db.book.name),
            BLUE,
            16,
            false,
            0,
        );
        for (x, s, k) in [
            (190, "F3: Company", F3),
            (405, "F5: Payment", F5),
            (600, "F6: Receipt", F6),
            (795, "K: Day Book", 75),
            (990, "T: Trial Balance", 84),
            (1245, "Esc: Back", 27),
        ] {
            if self.screen == HOME
                || k == 27
                || (matches!(self.screen, DAY | TB) && matches!(k, F3 | F5 | F6))
            {
                c.text(x, 47, 135, s, WHITE, 15, false, 0);
                c.hit(x, 44, 135, 29, k)
            }
        }
        if edit {
            for (x, k, s) in [
                (190, F2, "F2: Date"),
                (405, 13, "Enter: Next"),
                (600, 203, "Shift+Tab: Back"),
                (795, 200, "Ctrl+A: Accept"),
            ] {
                c.text(x, 47, 155, s, WHITE, 15, false, 0);
                c.hit(x, 44, 155, 29, k)
            }
        }
        c.text(6, 71, 430, title, INK, 14, true, 0);
        c.text(430, 71, 390, &self.db.book.name, INK, 14, true, DT_CENTER);
        c.text(1228, 71, 23, "×", INK, 21, false, DT_CENTER);
        c.hit(1227, 74, 25, 19, 27);
        c.fill(1252, 74, 148, 746, PANEL);
        c.fill(0, 792, 1252, 28, SKY);
        c.button(3, 794, 135, 27, "Esc: Back");
        if matches!(self.screen, HOME | DAY | FORM) {
            c.button(1256, 78, 141, F2, "F2: Date")
        }
        if matches!(self.screen, HOME | DAY | TB) {
            c.button(1256, 106, 141, F3, "F3: Company");
        }
        if matches!(self.screen, HOME | DAY | TB) || edit && self.editing.is_null() {
            c.button(1256, 131, 141, 115, "F4: Contra");
            c.button(1256, 215, 141, 118, "F7: Journal");
            c.button(1256, 159, 141, F5, "F5: Payment");
            c.button(1256, 187, 141, F6, "F6: Receipt")
        }
        if matches!(self.screen, HOME | DAY | TB) || edit && self.editing.is_null() {
            c.button(1256, 277, 141, 119, "F8: Sales");
            c.button(1256, 305, 141, 120, "F9: Purchase");
            c.button(1256, 333, 141, 207, "Ctrl+F4: Payroll")
        }
        match self.screen {
            SOURCE => self.source_paint(c),
            TRADE => self.trade_paint(c),
            STOCK | BS | PL | CHART | LEDGER | PAY => self.report_paint(c),
            HOME | COMPANY => {
                c.fill(625, 93, 1, 699, LINE);
                c.text(24, 131, 215, "CURRENT PERIOD", BLUE, 13, false, 0);
                c.text(355, 131, 245, "CURRENT DATE", BLUE, 13, false, DT_RIGHT);
                c.b(24, 154, 270, &self.db.label());
                c.right(
                    320,
                    154,
                    280,
                    &chrono::NaiveDate::parse_from_str(&self.day, "%Y-%m-%d")
                        .unwrap()
                        .format("%A, %-d-%b-%Y")
                        .to_string(),
                );
                c.fill(0, 196, 625, 1, SKY);
                c.fill(0, 220, 625, 1, SKY);
                c.text(24, 197, 300, "NAME OF COMPANY", BLUE, 13, false, 0);
                c.text(
                    405,
                    197,
                    195,
                    "DATE OF LAST ENTRY",
                    BLUE,
                    13,
                    false,
                    DT_RIGHT,
                );
                c.b(24, 231, 425, &self.db.book.name);
                c.right(
                    413,
                    231,
                    187,
                    &self
                        .docs
                        .last()
                        .map(|d| date(val(&d["date"])))
                        .unwrap_or_else(|| "No vouchers".into()),
                );
                if self.screen == COMPANY {
                    c.panel(710, 179, 453, 342, "Select Company");
                    c.t(728, 226, 300, "Active test company");
                    c.fill(710, 264, 453, 26, YELLOW);
                    c.b(730, 265, 310, &self.db.book.name);
                    c.right(1050, 265, 95, &self.db.book.id);
                    c.t(728, 311, 400, &self.db.label());
                    c.text(
                        728,
                        470,
                        415,
                        "Local test book     •     Enter to open",
                        BLUE,
                        15,
                        false,
                        0,
                    );
                    c.hit(710, 264, 453, 26, 13);
                    c.button(730, 355, 400, 67, "C: Create Company");
                    c.button(730, 389, 400, 76, "L: List of Companies");
                    c.button(730, 423, 400, 201, "Alt+F2: Financial Year");
                } else {
                    c.panel(725, 158, 430, 541, "Gateway of OpenTally");

                    for (y, s) in [(209, "MASTERS"), (313, "TRANSACTIONS"), (402, "REPORTS")] {
                        c.text(860, y, 240, s, BLUE, 13, false, 0)
                    }
                    for (i, y) in [231, 255, 279, 339, 364, 429, 454, 479, 504, 529, 640]
                        .into_iter()
                        .enumerate()
                    {
                        if self.menu == i {
                            c.fill(725, y, 430, 24, YELLOW)
                        }
                        c.t(860, y, 252, MENU[i]);
                        if !matches!(i, 2 | 9) {
                            c.text(860, y, 17, &MENU[i][..1], BLUE, 15, true, 0);
                        } else {
                            c.text(
                                819,
                                y,
                                33,
                                if i == 2 { "H" } else { "W" },
                                BLUE,
                                14,
                                true,
                                0,
                            );
                        }
                        c.hit(725, y, 430, 24, KEYS[i]);
                    }
                }
                c.button(142, 794, 156, 13, "Enter: Select");
            }
            DAY => {
                c.button(1256, 365, 141, 121, "F10: Restore");
                c.b(4, 97, 205, "Day Book");
                c.right(
                    754,
                    97,
                    490,
                    &if self.whole {
                        self.db.label()
                    } else {
                        format!("For {}", date(&self.day))
                    },
                );
                c.fill(0, 137, 1252, 1, LINE);
                c.fill(0, 177, 1252, 1, LINE);
                c.t(27, 137, 80, "Date");
                c.b(115, 137, 400, "Particulars");
                c.t(668, 137, 150, "Vch Type");
                c.t(864, 137, 100, "Vch No.");
                c.right(969, 137, 144, "Debit Amount");
                c.right(1115, 137, 131, "Credit Amount");
                c.text(966, 156, 147, "Inwards Qty", INK, 14, false, DT_RIGHT);
                c.text(1114, 156, 132, "Outwards Qty", INK, 14, false, DT_RIGHT);
                let list = self.list();
                if list.is_empty() {
                    c.t(
                        25,
                        202,
                        800,
                        "No vouchers for this date. Use Alt+F2 to view the financial year.",
                    )
                }
                let start = self.index.saturating_sub(23);
                for (i, d) in list.iter().enumerate().skip(start).take(24) {
                    let y = 193 + ((i - start) as i32) * 23;
                    if self.selected.contains(&d["id"].as_i64().unwrap()) {
                        c.fill(0, y, 1252, 23, PANEL);
                        c.fill(0, y, 5, 23, BLUE)
                    }
                    if i == self.index {
                        c.fill(5, y, 1247, 23, YELLOW)
                    }
                    let ls = d["lines"].as_array().unwrap();
                    let l = ls
                        .iter()
                        .find(|l| {
                            l["side"]
                                == if d["type"] == "Purchase" {
                                    "credit"
                                } else {
                                    "debit"
                                }
                        })
                        .or(ls.first());
                    c.t(11, y, 95, &date(val(&d["date"])));
                    if !val(&d["series"]).is_empty() {
                        c.text(443, y, 218, val(&d["series"]), BLUE, 14, false, 0)
                    }
                    let mut label = l.map_or("(Cancelled)", |p| val(&p["ledger"])).to_owned();
                    if d["status"] == "optional" {
                        label.push_str(" (Optional)")
                    }
                    if l.is_none() && d["status"] != "cancelled" {
                        if let Ok(f) = serde_json::from_str::<Value>(val(&d["form"])) {
                            let row = &f["rows"][0];
                            label = format!("{}  {}", val(&row["name"]), val(&f["reference"]));
                            let movements = d["splits"].as_array().unwrap();
                            if movements.is_empty() {
                                let extra = f["rows"]
                                    .as_array()
                                    .map_or(0, |a| a.len().saturating_sub(1));
                                if extra > 0 {
                                    label.push_str(&format!(" (+{extra})"))
                                }
                                c.right(
                                    965,
                                    y,
                                    278,
                                    &format!("{}  {}", val(&row["qty"]), val(&row["unit"])),
                                );
                            } else {
                                for inward in [true, false] {
                                    let mut list = movements
                                        .iter()
                                        .filter_map(|s| s["milli"].as_i64())
                                        .filter(|q| (*q > 0) == inward);
                                    if let Some(n) = list.next() {
                                        let qty = n.unsigned_abs();
                                        let more = list.count();
                                        let mut amount =
                                            format!("{}.{:03}", qty / 1000, qty % 1000);
                                        if more > 0 {
                                            amount.push_str(&format!(" (+{more})"))
                                        }
                                        c.right(if inward { 970 } else { 1103 }, y, 143, &amount)
                                    }
                                }
                            }
                        }
                    }
                    if let Some(line) = l {
                        let count = ls.iter().filter(|p| p["side"] == line["side"]).count();
                        if count > 1 {
                            label.push_str(&format!("  (+{} lines)", count - 1))
                        }
                    }
                    c.b(107, y, 330, &label);
                    c.b(668, y, 170, val(&d["type"]));
                    c.right(786, y, 167, val(&d["code"]));
                    if let Some(p) = l {
                        c.right(
                            if p["side"] == "debit" { 970 } else { 1103 },
                            y,
                            143,
                            &side_total(ls, val(&p["side"])),
                        )
                    }
                    c.hit(0, y, 1252, 23, 1000 + i as u32);
                }
                c.button(1256, 240, 141, 201, "Alt+F2: Period");
                c.button(1256, 398, 141, 121, "F10: Restore");
                c.button(142, 794, 156, 13, "Enter: Open");
                c.button(302, 794, 149, 32, "Space: Select");
                c.button(455, 794, 150, 65, "A: Add Vch");
                c.button(609, 794, 170, 202, "Alt+X: Cancel Vch");
            }
            TB => {
                c.b(9, 100, 260, "Trial Balance");
                c.right(700, 100, 543, &self.db.label());
                c.fill(0, 138, 1252, 31, PANEL);
                c.b(22, 142, 330, "Particulars");
                c.b(490, 142, 260, "Group");
                c.right(850, 142, 201, "Closing Debit");
                c.right(1051, 142, 186, "Closing Credit");
                for (i, l) in self.tb["rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .skip(self.scroll)
                    .take(23)
                {
                    let y = 176 + (i - self.scroll) as i32 * 24;
                    c.b(22, y, 450, val(&l["ledger"]));
                    c.t(490, y, 352, val(&l["group"]));
                    let a = &l["closing_paise"];
                    if a != "0" {
                        c.right(
                            if val(a).starts_with('-') { 1036 } else { 850 },
                            y,
                            201,
                            &money(a),
                        )
                    }
                }
                c.fill(0, 745, 1252, 1, LINE);
                c.b(22, 747, 360, "Grand Total");
                c.right(850, 747, 201, &money(&self.tb["closing_debit_paise"]));
                c.right(1036, 747, 201, &money(&self.tb["closing_credit_paise"]));
            }
            FORM => self.grid_paint(c),
            DETAIL => {
                let d = &self.editing;
                c.panel(244, 158, 764, 475, "Voucher Details");
                c.b(
                    269,
                    215,
                    620,
                    &format!(
                        "{}     No. {}       •       {}       •       {}",
                        val(&d["type"]),
                        val(&d["code"]),
                        date(val(&d["date"])),
                        val(&d["status"])
                    ),
                );
                for (i, p) in d["lines"].as_array().unwrap().iter().enumerate() {
                    let y = 264 + i as i32 * 26;
                    c.b(269, y, 470, val(&p["ledger"]));
                    c.right(
                        760,
                        y,
                        200,
                        &format!("{}   {}", money(&p["amount"]), val(&p["side"])),
                    )
                }
                for (i, l) in d["splits"].as_array().unwrap().iter().take(3).enumerate() {
                    let y = 401 + i as i32 * 27;
                    c.t(
                        273,
                        y,
                        540,
                        &format!("{}     {}", val(&l["label"]), val(&l["detail"])),
                    );
                    c.right(818, y, 143, &money(&l["amount"]))
                }
                c.t(269, 510, 704, val(&d["note"]));
                c.t(269, 567, 700, "Read only    •    Esc to return to Day Book");
            }
            DATE | CANCEL => {
                c.panel(398, 213, 484, 216, title);
                let cancel = self.screen == CANCEL;
                c.b(
                    418,
                    258,
                    440,
                    if cancel {
                        "Reason for cancellation"
                    } else {
                        "Enter date (YYYY-MM-DD)"
                    },
                );
                c.fill(418, 296, 443, 26, 0xffe9af);
                c.t(
                    421,
                    296,
                    437,
                    if cancel {
                        &self.fields[5]
                    } else {
                        &self.datestr
                    },
                );
                c.button(
                    418,
                    364,
                    282,
                    if cancel { 200 } else { 13 },
                    if cancel {
                        "Ctrl+A: Confirm cancellation"
                    } else {
                        "Enter: Accept"
                    },
                )
            }
            _ => {}
        }
        self.setup_paint(c);
        if !self.hint.is_empty() {
            c.fill(0, 766, 1252, 26, PANEL);
            c.text(12, 767, 1228, &self.hint, BLUE, 15, true, 0)
        }
    }
}

thread_local! {static APP:RefCell<Option<Ui>>=const{RefCell::new(None)};}
fn update(f: impl FnOnce(&mut Ui)) {
    APP.with(|a| {
        if let Some(u) = a.borrow_mut().as_mut() {
            f(u)
        }
    })
}
unsafe fn draw(h: HWND, dc: HDC) {
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    if r.right < 1 || r.bottom < 1 {
        return;
    }
    let mem = CreateCompatibleDC(dc);
    let bitmap = CreateCompatibleBitmap(dc, r.right, r.bottom);
    let prev = SelectObject(mem, bitmap);
    let mut c = Canvas {
        dc: mem,
        w: r.right,
        h: r.bottom,
        hits: vec![],
    };
    update(|u| {
        u.paint(&mut c);
        u.hits = c.hits
    });
    BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
    SelectObject(mem, prev);
    DeleteObject(bitmap);
    DeleteDC(mem);
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            draw(h, dc);
            EndPaint(h, &p);
            0
        }
        WM_PRINTCLIENT => {
            draw(h, w as HDC);
            0
        }
        WM_ERASEBKGND => 1,
        WM_GETMINMAXINFO => {
            let m = &mut *(l as *mut MINMAXINFO);
            m.ptMinTrackSize = POINT { x: 940, y: 610 };
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_CHAR
        | WM_MOUSEWHEEL => {
            let alt = msg == WM_SYSKEYDOWN;
            if matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN)
                && l & (1 << 30) != 0
                && matches!(w, 65 | 88 | 13 | 121)
            {
                return 0;
            }
            if alt && !matches!(w, 113 | 88 | 116..=121 | 67 | 72) {
                return DefWindowProcW(h, msg, w, l);
            }
            let mut exit = false;
            update(|u| {
                if msg == WM_CHAR {
                    if let Some(ch) = char::from_u32(w as u32) {
                        if ch == '\x08' || !ch.is_control() {
                            u.edit_char(ch);
                            u.hint.clear()
                        }
                    }
                    return;
                }
                let mut k = match msg {
                    WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                        let (x, y) = ((l & 65535) as i32, (l >> 16) as i32);
                        u.hits
                            .iter()
                            .rev()
                            .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                            .map_or(0, |a| a.1)
                    }
                    WM_MOUSEWHEEL => {
                        if (w >> 16) as i16 > 0 {
                            38
                        } else {
                            40
                        }
                    }
                    _ if alt && (116..=120).contains(&w) => 230 + w as u32 - 116,
                    _ if GetKeyState(17) < 0 && (116..=120).contains(&w) => 235 + w as u32 - 116,
                    _ if GetKeyState(17) < 0 && w == 121 => 217,
                    _ if alt && w == 113 => 201,
                    _ if alt && w == 88 => 202,
                    _ if alt && w == 72 => 210,
                    _ if GetKeyState(17) < 0 && w == 37 => 220,
                    _ if GetKeyState(17) < 0 && w == 39 => 221,
                    _ if alt && w == 67 => 209,
                    _ if w == 115 && GetKeyState(17) < 0 => 207,
                    _ if w == 65 && GetKeyState(17) < 0 => 200,
                    _ if w == 9 && GetKeyState(16) < 0 => 203,
                    _ => w as u32,
                };
                if k >= 1000 && u.setup.mode.is_empty() {
                    u.index = (k - 1000) as usize;
                    if msg != WM_LBUTTONDBLCLK {
                        return;
                    }
                    k = 13
                }
                if k == 27 && u.screen == COMPANY && u.setup.mode.is_empty()
                    || u.setup.mode.is_empty()
                        && u.screen == HOME
                        && (k == 81 || k == 13 && u.menu == 10)
                {
                    exit = true;
                    return;
                }
                if k != 0 {
                    if let Err(e) = u.key(k) {
                        u.hint = e
                    }
                }
            });
            if exit {
                PostMessageW(h, WM_CLOSE, 0, 0);
            } else {
                InvalidateRect(h, null_mut(), 0);
            }
            0
        }
        WM_CLOSE => {
            let mut editing = false;
            update(|u| {
                editing =
                    !u.setup.mode.is_empty() || matches!(u.screen, FORM | CANCEL | TRADE | SOURCE)
            });
            if !editing
                || MessageBoxW(
                    h,
                    wide("Discard the open voucher and exit?").as_ptr(),
                    wide("OpenTally").as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
            {
                DestroyWindow(h);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}
pub fn launch() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let ui = match Ui::open() {
            Ok(u) => u,
            Err(e) => {
                MessageBoxW(
                    null_mut(),
                    wide(&e).as_ptr(),
                    wide("OpenTally REA").as_ptr(),
                    MB_ICONERROR,
                );
                return;
            }
        };
        APP.with(|a| a.replace(Some(ui)));
        let class = wide("OpenTallyREA100000");
        let instance = GetModuleHandleW(null_mut());
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            lpfnWndProc: Some(proc),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("OpenTally   •   REA Test Books").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1300,
            800,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if h.is_null() {
            return;
        }
        ShowWindow(h, SW_SHOWMAXIMIZED);
        let mut m = MSG::default();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            let mut text = false;
            update(|u| {
                text = !u.setup.mode.is_empty()
                    || matches!(u.screen, FORM | CANCEL | DATE | TRADE | SOURCE)
            });
            if text && m.message == WM_KEYDOWN && GetKeyState(17) >= 0 {
                TranslateMessage(&m);
            }
            DispatchMessageW(&m);
        }
        APP.with(|a| a.take());
    }
}
