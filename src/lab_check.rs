fn check_masters(db: &mut Lab) -> Result<(), String> {
    let run = |db: &mut Lab, op: &str, k: &str, p: Value| {
        let mut q = json!({"company":"100000","v":1,"op":op});
        q[k] = p;
        db.run(q)
    };
    let master = |db: &mut Lab, v: Value| run(db, "master", "master", v);
    master(
        db,
        json!({"kind":"Group","name":"Example expenses","under":"Indirect Expenses"}),
    )?;
    let ledger =
        json!({"kind":"Ledger","class":"general","name":"Test fee","under":"Example expenses"});
    master(db, ledger.clone())?;
    assert!(master(db, ledger).is_err());
    assert_eq!(db.read("trial-balance")?["missing_openings"], 0);
    let cgst = master(
        db,
        json!({"kind":"Ledger","class":"general","name":"CGST","under":"Duties & Taxes"}),
    )?;
    let sgst = master(
        db,
        json!({"kind":"Ledger","class":"general","name":"SGST","under":"Duties & Taxes"}),
    )?;
    let profile = json!({"name":"Local","effective":FROM,"through":TO,"supplier":"24","destination":"24","route":"domestic","cgst":cgst["id"],"local":sgst["id"],"rules":[]});
    master(
        db,
        json!({"kind":"Profile","name":"Local","voucher":"Sales","percent":"18","profile":profile}),
    )?;
    let ledgers = db.read("ledgers")?;
    let id = |n: &str| {
        ledgers
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == n)
            .unwrap()["id"]
            .clone()
    };
    for s in ["Retail", "Online"] {
        run(
            db,
            "series",
            "rule",
            json!({"kind":"Sales","series":s,"mode":"automatic","prefix":format!("{s}-{{MM}}-"),"suffix":"","start":1,"width":3,"reset":"month"}),
        )?;
    }
    for (s, code) in [
        ("Retail", "Retail-05-001"),
        ("Online", "Online-05-001"),
        ("Retail", "Retail-05-002"),
    ] {
        let mut f = json!({"kind":"Sales","company":NAME,"series":s,"profile":profile,"party":id("Cash"),"account":id("REA Sales"),"date":"2026-05-01","actor":"Test","reason":"","reference":"","note":"","commit":false,"cancel":false,"percent":"18","rows":[{"name":"REA Widget","unit":"REApc","location":"Main Location","batch":"","qty":"1","rate":"10","divisor":"1"}]});
        let preview = run(db, "entry", "form", f.clone())?;
        assert_eq!(preview["net"], "1180");
        assert_eq!(preview["breakdown"][0]["second"], "90");
        f["commit"] = json!(true);
        assert_eq!(run(db, "entry", "form", f)?["code"], code);
    }
    assert_eq!(
        run(
            db,
            "proposal",
            "filter",
            json!({"kind":"Sales","date":"2026-06-01","series":"Retail"})
        )?["number"],
        "Retail-06-001"
    );
    db.read("statements")?;
    Ok(())
}
