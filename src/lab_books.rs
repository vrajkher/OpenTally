use super::*;
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Book {
    pub id: String,
    pub name: String,
    pub first: i32,
}
impl Book {
    pub fn fixture() -> Self {
        Self {
            id: "100000".into(),
            name: NAME.into(),
            first: 2026,
        }
    }
    fn folder(&self) -> PathBuf {
        root().with_file_name(&self.id)
    }
}
pub fn companies() -> Result<Vec<Book>> {
    let mut books = vec![Book::fixture()];
    let parent = root().parent().unwrap().to_path_buf();
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    for dir in fs::read_dir(parent).map_err(|e| e.to_string())?.flatten() {
        let id = dir.file_name().to_string_lossy().to_string();
        if id.len() != 6 || !id.bytes().all(|b| b.is_ascii_digit()) || id == "100000" {
            continue;
        }
        let Ok(bytes) = fs::read(dir.path().join("company.json")) else {
            continue;
        };
        if let Ok(b) = serde_json::from_slice::<Book>(&bytes) {
            if b.id == id && (1900..=9998).contains(&b.first) {
                books.push(b)
            }
        }
    }
    books.sort_by_key(|b| b.id.clone());
    Ok(books)
}
impl Lab {
    pub fn create_company(name: &str, year: i32) -> Result<Self> {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 60
            || name.chars().any(char::is_control)
            || !(1900..=9998).contains(&year)
        {
            return Err("Enter a name and a four-digit start year".into());
        }
        if companies()?
            .iter()
            .any(|b| b.name.to_lowercase() == name.to_lowercase())
        {
            return Err("Company name already exists".into());
        }
        let mut book = Book {
            id: String::new(),
            name: name.into(),
            first: year,
        };
        for number in 100001..=999999 {
            book.id = number.to_string();
            match fs::create_dir(book.folder()) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && number < 999999 => {
                    continue;
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        let mut lab = Self::connect(book.clone(), true)?;
        for group in [
            "Current Assets",
            "Current Liabilities",
            "Capital Account",
            "Direct Expenses",
            "Indirect Expenses",
            "Direct Incomes",
            "Indirect Incomes",
            "Sales Accounts",
            "Purchase Accounts",
            "Duties & Taxes",
        ] {
            lab.db
                .add_group(decode(json!({"name":group,"parent_id":null}))?)
                .map_err(err)?;
        }
        for (ledger, group) in [("Cash", "Cash-in-Hand"), ("Bank", "Bank Accounts")] {
            let g = masters::create(
                &mut lab.db,
                json!({"kind":"Group","name":group,"under":"Current Assets"}),
                &lab.from,
            )?;
            lab.db
                .connection
                .execute(
                    "INSERT INTO ledger_groups SELECT id,? FROM ledgers WHERE name=?",
                    duckdb::params![g["id"].as_i64().ok_or("Missing group")?, ledger],
                )
                .map_err(|e| e.to_string())?;
            let id = lab
                .db
                .connection
                .query_row("SELECT id FROM ledgers WHERE name=?", [ledger], |r| {
                    r.get::<_, i64>(0)
                })
                .map_err(|e| e.to_string())?;
            lab.db
                .record_opening(
                    id,
                    decode(json!({"date":lab.from,"amount":"0.00","source":"New company"}))?,
                )
                .map_err(err)?;
        }
        for (name, parent) in [
            ("Sales", "Sales Accounts"),
            ("Purchase", "Purchase Accounts"),
            ("Basic", "Direct Expenses"),
        ] {
            masters::create(
                &mut lab.db,
                json!({"kind":"Ledger","class":"general","name":name,"under":parent}),
                &lab.from,
            )?;
        }
        let file = book.folder().join("company.json");
        fs::write(file, serde_json::to_vec(&book).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        Ok(lab)
    }
    pub fn select_company(id: &str) -> Result<Self> {
        let b = companies()?
            .into_iter()
            .find(|b| b.id == id)
            .ok_or("Unknown company")?;
        if id != "100000" && !b.folder().join("rea100000.duckdb").is_file() {
            return Err("Company file missing".into());
        }
        Self::connect(b, false)
    }
    pub fn set_year(&mut self, y: i32) -> Result<()> {
        if !(self.book.first..=9998).contains(&y) {
            return Err(format!("Year must be {} or later", self.book.first));
        }
        self.from = format!("{y}-04-01");
        self.to = format!("{}-03-31", y + 1);
        Ok(())
    }
    pub fn label(&self) -> String {
        format!("1-Apr-{} to 31-Mar-{}", &self.from[..4], &self.to[..4])
    }
}
