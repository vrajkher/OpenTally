// Exercise the write path on a disposable Kiri container without a host data mount.
const { execFileSync } = require("node:child_process");
const assert = require("node:assert/strict");
const { chromium } = require("../.kiri-cache/node_modules/playwright-core");
const docker = (...args) =>
  execFileSync("docker", ["--context", "kiri", ...args], {
    encoding: "utf8",
  }).trim();
async function main() {
  const content = require("node:fs")
    .readFileSync("fixtures/book100000.json", "utf8")
    .replace(/^\uFEFF/, "");
  const data = JSON.parse(content);
  assert.equal(data.company, "REA TEST ONLY 20261217");
  assert.equal(data.vouchers.length, 7);
  assert(
    data.vouchers.every((d) =>
      d.guid.startsWith("536aa44f-e7a6-49c1-9e15-6539feae0225-"),
    ),
  );
  const id = docker(
    "run",

    "-d",
    "--pull",
    "never",
    "-p",
    "127.0.0.1::3000",
    process.argv.includes("--desktop-core") ? "opentally-rea:desktop-core" : process.argv.includes("--trial")
      ? "opentally-rea:trial"
      : "opentally-rea:100000-v5",
  );
  let browser;
  try {
    const host = docker("port", id, "3000/tcp");
    assert.match(host, /^127\.0\.0\.1:\d+$/);
    let url = "http://" + host;
    const api = async (path, body) => {
      const r = await fetch(
        url + "/api/" + path,
        body
          ? {
              method: "POST",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify(body),
            }
          : {},
      );
      const s = await r.text();
      assert(r.ok, s);
      return JSON.parse(s);
    };
    for (let i = 0; i < 40; i++) {
      try {
        await api("settings");
        break;
      } catch {
        await new Promise((r) => setTimeout(r, 250));
      }
    }
    browser = await chromium.launch({ channel: "chrome" });
    const page = await browser.newPage();
    if (process.argv.includes("--local"))
      await page.route(/^http:\/\/127\.0\.0\.1:\d+\/$/, (r) =>
        r.fulfill({ path: "web/gateway.html", contentType: "text/html" }),
      );
    page.setDefaultTimeout(6000);
    page.on("pageerror", (e) => console.error(e));
    const path = "workbook?from=2026-04-01&to=2027-03-31";
    assert.equal((await api(path)).docs.length, 0);
    assert.equal(
      (await api("import", { format: "json", content, commit: true })).inserted,
      7,
    );
    assert.equal((await api("settings")).source_company, data.company);
    const ledgers = await api("ledgers");
    const cash = ledgers.find((l) => l.name === "Cash").id,
      other = ledgers.find((l) => l.name === "REA Test Capital").id;
    await page.goto(url);
    await page.locator(".company").waitFor();
    await page.keyboard.press("F6");
    await page.waitForURL("**/desk?kind=receipt#entry");
    await page.fill("#voucher-form [name=date]", "2026-05-02");
    await page.fill("#voucher-form [name=amount]", "3.21");
    await page.selectOption("[name=cash_ledger_id]", String(cash));
    await page.selectOption("#party-ledger", String(other));
    await page
      .locator("#voucher-form-title")
      .getByText(/Receipt · No. 3/)
      .waitFor();
    await page.focus("#voucher-form [name=amount]");
    await page.keyboard.press("Enter");
    assert.equal((await api(path)).docs.length, 7);
    await page.screenshot({ path: ".kiri-cache/receipt.png" });
    const response = page.waitForResponse(
      (r) =>
        r.url() === url + "/api/vouchers" && r.request().method() === "POST",
    );
    await page.keyboard.press("Control+a");
    const result = await response;
    assert(result.ok(), await result.text());
    const v = await result.json();
    assert.equal(v.code, "3");
    const first = (await api(path)).docs.find((d) => d.id === v.id);
    await page.goto(url + "/#day");
    await page.locator("main tr[data-i]").last().click();
    await page.click("[data-act=edit]");
    await page.locator("#edit-fields").waitFor();
    for (const input of await page
      .locator("#journal-lines [data-journal=amount]")
      .all())
      await input.fill("4.56");
    await page.fill("[name=edit_actor]", "REA operator");
    await page.fill("[name=edit_reason]", "Correct amount");
    await page.keyboard.press("Enter");
    assert.equal((await api(path)).docs.find((d) => d.id === v.id).revision, 1);
    const edited = page.waitForResponse(
      (r) => r.url().endsWith("/changes") && r.request().method() === "POST",
    );
    await page.keyboard.press("Control+a");
    const correction = await edited;
    assert(correction.ok(), await correction.text());
    const second = (await api(path)).docs.find((d) => d.id === v.id);
    assert.equal(second.guid, first.guid);
    assert.equal(second.code, first.code);
    assert(second.change > first.change);
    assert.equal(second.lines[0].amount, "456");
    const route = "vouchers/" + v.id + "/changes";
    const change = {
      actor: "REA test",
      reason: "Save trace",
      expected_revision: 1,
      voucher: {
        request_id: crypto.randomUUID(),
        kind: "receipt",
        date: "2026-05-02",
        cash_ledger_id: cash,
        other_ledger_id: other,
        amount: "4.56",
      },
    };

    await assert.rejects(
      api(route, change),
      /revision|changed|stale|modified/i,
    );
    assert.equal(
      (
        await api(route, {
          actor: "REA test",
          reason: "End save trace",
          expected_revision: 2,
        })
      ).status,
      "cancelled",
    );
    docker("restart", "-t", "2", id);
    url = "http://" + docker("port", id, "3000/tcp");
    for (let i = 0; i < 20; i++) {
      try {
        await api("settings");
        break;
      } catch {
        await new Promise((r) => setTimeout(r, 250));
      }
    }
    const saved = (await api(path)).docs.find((d) => d.id === v.id);
    assert.equal(saved.status, "cancelled");
    assert.equal(saved.revision, 3);
    assert.equal(saved.guid, first.guid);
    assert(saved.change > second.change);
    assert.equal(saved.lines.length, 0);
    assert.equal((await api("next-codes")).receipt, "4");
    assert.equal((await api(route + "/2")).postings[0].amount_paise, "456");
    assert.equal(
      (await api(path.replace("workbook", "reports/trial-balance")))
        .debit_paise,
      "57776",
    );
    console.log(
      "PASS disposable REA company: Chrome F6 receipt, edit, stale edit rejection, cancellation and restart",
    );
    await page.goto(url);
    await page.locator(".company").waitFor();
    const press = (k) => page.keyboard.press(k);
    const fill = (name, value) =>
      page.fill("#entry [name=" + name + "]", value);
    const col = (name, value) =>
      page.fill("#rows [data-col=" + name + "]", value);
    const pick = (name, label) =>
      page.selectOption("#entry [name=" + name + "]", { label });
    const send = async (k) => {
      const wait = page.waitForResponse((r) => r.url() === url + "/api/entry");
      await press(k);
      const response = await wait;
      const body = await response.json();
      assert(response.ok(), JSON.stringify(body));
      if (body.committed)
        await page.locator("#entry").waitFor({ state: "hidden" });
      if (!body.committed)
        await page
          .locator("#review")
          .getByText(/Preview · No/)
          .waitFor();
      return body;
    };
    const start = async (k, qty, rate) => {
      await press(k);
      await fill("date", "2026-05-03");
      await fill("actor", "REA QA");
      await col("name", k === "y" ? "REA TEST EMPLOYEE" : "REA Widget");
      await col("qty", qty);
      await col("rate", rate);
      if (k === "y") {
        await col("divisor", "30");
        await pick("tax", "REA Payable");
        await fill("percent", "10");
      } else {
        await col("unit", "REApc");
        await col("batch", "A1");
        await pick("tax", "REA IGST");
        await fill("percent", "18");
      }
    };
    await start("F9", "2.500", "8");
    assert.equal((await send("Enter")).net, "2360");
    assert.equal((await api(path)).docs.length, 8);
    const purchase = await send("Control+a");
    assert.equal(purchase.code, "3");
    await page.locator("#hint").getByText(/saved/).waitFor();
    const after = await api(path);
    const item = after.docs.find((d) => d.id === purchase.id);
    assert.equal(item.lines.length, 3);
    assert.equal(after.stock[0].qty, "10.500");
    assert.equal(after.lots.find((l) => l.batch === "A1").qty, "2.500");
    const original = JSON.parse(item.form);
    assert((await api("entry", original)).duplicate);
    const multi = {
      ...original,
      request_id: crypto.randomUUID(),
      commit: false,
      rows: [
        original.rows[0],
        { ...original.rows[0], qty: "0.125", location: "Second" },
      ],
      second: ledgers.find((l) => l.name === "REA Payable").id,
    };
    const split = await api("entry", multi);
    assert.equal(split.gross, "2100");
    assert.equal(split.extra, "378");
    assert.equal(split.second, "189");
    assert.deepEqual(await api(path), after);
    await assert.rejects(
      api("entry", { ...multi, company: "Wrong book" }),
      /Company changed/,
    );
    await assert.rejects(
      api("entry", { ...original, note: "Conflict" }),
      /already used/,
    );
    await press("Enter");
    await page.click("[data-act=edit]");
    await fill("reason", "Rate corrected");
    await col("rate", "10");
    assert.equal((await send("Control+a")).revision, 2);
    await page
      .locator("#hint")
      .getByText(/revision 2/)
      .waitFor();
    await press("Escape");
    await start("F8", "1.5", "20");
    assert.equal((await send("Control+a")).net, "3540");
    await page
      .locator("#hint")
      .getByText(/Sales saved/)
      .waitFor();
    const wb = await api(path);
    assert.equal(wb.lots.find((l) => l.batch === "A1").qty, "1.000");
    const cancel = {
      ...original,
      cancel: true,
      id: item.id,
      expected_revision: 2,
      request_id: crypto.randomUUID(),
      reason: "Check stock",
    };
    await assert.rejects(api("entry", cancel), /exceeds available/);
    await assert.rejects(
      api("entry", { ...cancel, expected_revision: 1 }),
      /changed/,
    );
    assert.deepEqual(await api(path), wb);
    await press("Escape");
    await start("y", "15", "100");
    assert.equal((await send("Enter")).net, "4500");
    const pay = await send("Control+a");
    await page
      .locator("#hint")
      .getByText(/Payroll saved/)
      .waitFor();
    const payroll = (await api(path)).docs.find((d) => d.id === pay.id);
    assert.equal(payroll.splits[0].amount, "5000");
    assert.equal(payroll.lines.length, 3);
    await press("Enter");
    await page.click("[data-act=edit]");
    await fill("reason", "Cancel test");
    page.once("dialog", (d) => d.accept());
    await send("Alt+x");
    assert.equal(
      (await api(path)).docs.find((d) => d.id === pay.id).status,
      "cancelled",
    );
    const sourceDocs = (await api(path)).docs.filter((d) => d.imported);
    const origin = sourceDocs.find(
      (d) => d.type === "Receipt" && d.status === "posted",
    );
    const baseChange = {
      company: (await api("settings")).company_name,
      guid: origin.guid,
      expected_revision: origin.revision,
      action: "alter",
      date: origin.date,
      note: "REA local correction",
      reference: "TEST",
      actor: "Tester",
      reason: "Synthetic alteration",
      request_id: crypto.randomUUID(),
      lines: origin.lines.map((l) => ({
        ledger_id: l.ledger_id,
        amount: "235.56",
        allocations: [],
      })),
      items: [],
    };
    const alterPath = "vouchers/" + origin.id + "/alter";
    await page.goto(url + "/#day");
    await page.locator("main tr[data-i]").first().waitFor();
    await press("Alt+F2");
    await page.click("dialog[open] form button");
    await page.getByText("REA Test Capital", { exact: true }).first().waitFor();
    await page.locator("main tr[data-i]").first().click();
    await page.waitForSelector("#change");
    for (const el of await page.locator("#change .changeLine input").all())
      await el.fill("235.56");
    await page.fill("#change [name=actor]", "Tester");
    await page.fill("#change [name=reason]", "Imported receipt");
    const saveReceipt = page.waitForResponse((r) => r.url().endsWith("/alter"));
    await press("Control+a");
    const savedReceipt = await saveReceipt;
    assert(savedReceipt.ok(), await savedReceipt.text());
    const corrected = (await api(path)).docs.find((d) => d.id === origin.id);
    assert.equal(corrected.guid, origin.guid);
    assert.equal(corrected.code, origin.code);
    assert.equal(corrected.lines[0].amount, "23556");
    await assert.rejects(api(alterPath, baseChange), /changed/);
    await assert.rejects(
      api("import", { format: "json", content, commit: true }),
      /override/,
    );
    const adjust = (rev, action) =>
      api(alterPath, {
        ...baseChange,
        expected_revision: rev,
        action,
        request_id: crypto.randomUUID(),
      });
    await adjust(2, "optional");
    await adjust(3, "alter");
    const clone = await adjust(4, "duplicate");
    assert.notEqual(clone.id, origin.id);
    await adjust(4, "cancel");
    await adjust(5, "restore");
    assert.deepEqual(
      (await api(path)).docs.find((x) => x.id === origin.id).lines,
      origin.lines,
    );
    const rule = {
      kind: "Receipt",
      series: "Retail",
      prefix: "RC/{FY}/",
      suffix: "A",
      start: 10,
      width: 4,
      reset: "year",
      mode: "automatic",
    };
    for (const type of ["Journal", "Payroll", "Purchase", "Sales"]) {
      const d = sourceDocs.find((x) => x.type === type);
      const raw = await api("vouchers/" + d.id);
      const amount = (n) => (Number(n) / 100).toFixed(2);
      const correction = {
        ...baseChange,
        guid: d.guid,
        expected_revision: d.revision,
        date: d.date,
        request_id: crypto.randomUUID(),
        lines: raw.postings.map((p) => ({
          ledger_id: p.ledger_id,
          amount: amount(p.amount_paise),
          allocations: p.allocations.map((s) => amount(s.amount_paise)),
        })),
        items: d.splits
          .filter((s) => s.milli != null)
          .map((s) => ({
            qty: String(Math.abs(s.milli) / 1000),
            amount: amount(s.amount),
          })),
      };
      const endpoint = "vouchers/" + d.id + "/alter";
      if (type === "Purchase")
        await assert.rejects(
          api(endpoint, { ...correction, action: "cancel" }),
          /exceeds available/,
        );
      await api(endpoint, correction);
      const result = (await api(path)).docs.find((x) => x.id === d.id);
      assert.deepEqual(result.splits, d.splits);
      assert.deepEqual(result.lines, d.lines);
      await api(endpoint, {
        ...correction,
        action: "restore",
        expected_revision: result.revision,
        request_id: crypto.randomUUID(),
      });
    }
    assert.equal(
      (await api("import", { format: "json", content, commit: false }))
        .duplicates,
      7,
    );
    console.log(
      "PASS restore all imported changes and reimport as seven duplicates",
    );
    console.log(
      "PASS imported receipt UI, stock rollback, sales, purchase, payroll and cost allocations",
    );
    await page.goto(url + "/#series");
    await page.waitForSelector("#rules");
    await page.selectOption("#rules [name=kind]", "Receipt");
    await page.waitForTimeout(250);
    for (const k of ["prefix", "suffix", "start", "width", "series"])
      await page.fill("#rules [name=" + k + "]", String(rule[k]));
    await page.selectOption("#rules [name=reset]", "year");
    const submitRule = page.waitForResponse(
      (r) => r.url().endsWith("/series") && r.request().method() === "POST",
    );
    await page.click("#rules button");
    assert((await submitRule).ok());
    const receipt = (date, number) =>
      api("vouchers", {
        ...change.voucher,
        request_id: crypto.randomUUID(),
        date,
        number,
      });
    assert.equal((await receipt("2026-05-04")).code, "RC/2026/0010A");
    assert.equal((await receipt("2026-06-04")).code, "RC/2026/0011A");
    assert.equal((await receipt("2027-04-01")).code, "RC/2027/0010A");
    await api("series", { ...rule, mode: "manual" });
    await assert.rejects(
      receipt("2026-05-05", "RC/2026/0010A"),
      /already used/,
    );
    assert.equal((await receipt("2026-05-05", "R-ABC")).code, "R-ABC");
    await api("series", {
      ...rule,
      reset: "month",
      mode: "override",
      prefix: "M{MM}-",
    });
    assert.equal((await receipt("2026-05-07")).code, "M05-0010A");
    assert.equal((await receipt("2026-05-08", "Q-5")).code, "Q-5");
    console.log(
      "PASS imported change, replay conflict, optional, duplicate, cancel, manual, override and restart numbering",
    );
    await api("series", {
      ...rule,
      series: "Branch B",
      prefix: "B-",
      reset: "never",
      start: 1,
    });
    const branch = (series) =>
      api("vouchers", {
        ...change.voucher,
        date: "2026-05-10",
        request_id: crypto.randomUUID(),
        series,
      });
    assert.equal((await branch("Retail")).code, "M05-0011A");
    assert.equal((await branch("Branch B")).code, "B-0001A");
    assert.equal((await branch("Retail")).code, "M05-0012A");
    await assert.rejects(branch("unknown"), /rule/);
    const list = await api("series?kind=Receipt&date=2026-05-10&series=Retail");
    assert.equal(list.number, "M05-0013A");
    assert.deepEqual(list.names, ["Branch B", "Retail"]);
    const igst = ledgers.find((x) => x.name === "REA IGST").id;
    const payable = ledgers.find((x) => x.name === "REA Payable").id;
    const expense = ledgers.find((x) => x.name === "REA Wages").id;
    const addLedger = async (name) =>
      (await api("ledgers", { name, kind: "general" })).id;
    const cgst = await addLedger("REA CGST"),
      local = await addLedger("REA SGST");
    const profile = {
      name: "REA synthetic",
      effective: "2026-04-01",
      through: "2027-03-31",
      supplier: "24",
      destination: "24",
      route: "domestic",
      igst,
      cgst,
      local,
      rules: [],
    };
    const charge = (category, rate, ledger, ceiling = "", expense = null) => ({
      category,
      rate,
      ledger,
      threshold: "0",
      ceiling,
      expense,
    });
    const bill = {
      ...original,
      request_id: crypto.randomUUID(),
      tax: null,
      second: null,
      profile,
      commit: false,
      rows: [original.rows[0], { ...original.rows[0], gst: "5" }],
    };
    const splitBill = await api("entry", bill);
    assert.equal(splitBill.net, "4460");
    assert.equal(splitBill.breakdown[0].second, "180");
    const held = await api("entry", {
      ...bill,
      commit: true,
      profile: {
        ...profile,
        destination: "27",
        rules: [charge("TDS", "2", payable)],
      },
    });
    assert.equal(held.net, "4380");
    assert.equal(held.breakdown[0].component, "IGST");
    const payDraft = {
      ...JSON.parse(payroll.form),
      request_id: crypto.randomUUID(),
      commit: true,
      percent: "0",
      tax: null,
      profile: {
        ...profile,
        rules: [
          charge("Employee PF", "10", payable, "40"),
          charge("Employee ESI", "1", payable),
          charge("Employer PF", "12", payable, "40", expense),
        ],
      },
    };
    const calc = await api("entry", payDraft);
    assert.equal(calc.net, "4550");
    assert.equal(calc.breakdown[2].amount, "480");
    await assert.rejects(
      api("entry", {
        ...bill,
        request_id: crypto.randomUUID(),
        date: "2027-05-01",
      }),
      /effective/,
    );
    const calculated = (await api(path)).docs.find((d) => d.id === calc.id);
    assert.equal(calculated.lines.length, 6);
    assert.deepEqual(JSON.parse(calculated.calculation), calc.breakdown);
    console.log(
      "PASS simultaneous series, unknown series rejection, mixed GST, withholding, capped payroll and employer postings",
    );
    await page.goto(url+'/desk?kind=receipt#entry')
    await page.waitForSelector('#account-series select')
    await page.fill('#voucher-form [name=date]','2026-05-10')
    await page.selectOption('#account-series select','Retail')
    await page.locator('#voucher-form-title').getByText(/M05-0013A/).waitFor()
    await page.selectOption('#account-series select','Branch B')
    await page.locator('#voucher-form-title').getByText(/B-0002A/).waitFor()
    await api('series',{...rule,kind:'Purchase',series:'Goods',prefix:'G-',start:1})
    await api('series',{...rule,kind:'Purchase',series:'Retail',prefix:'R-',start:1})
    await page.goto(url)
    await page.locator('.company').waitFor()
    await start('F9','2','10')
    await page.selectOption('#trade-series select','Goods')
    await page.check('#useProfile')
    await page.selectOption('#prior','REA synthetic')
    await page.fill('[data-key=destination]','24')
    await col('gst','5')
    const prepared=await send('Enter')
    assert.equal(prepared.code,'G-0001A')
    assert.equal(prepared.net,'2060')
    assert.equal(prepared.breakdown[0].second,'50')
    await page.screenshot({path:'.kiri-cache/statutory-preview.png'})
    const posted=await send('Control+a')
    assert.equal(posted.net,prepared.net)
    await page.locator('#hint').getByText(/Purchase saved/).waitFor()
    await page.goto(url+'/#statutory')
    await page.getByText('Calculated statutory components',{exact:false}).first().waitFor()
    await page.getByText('Employer PF',{exact:true}).first().waitFor()
    await page.screenshot({path:'.kiri-cache/statutory-report.png'})
    console.log('PASS browser switches accounting and stock series, reuses a profile, previews and commits GST plus TDS')
    const sale = JSON.parse(wb.docs.find(d => d.type === "Sales" && d.form).form);
    const collected = await api("entry", {
      ...sale, request_id: crypto.randomUUID(), commit: false,
      tax: null, second: null,
      rows: [{ ...sale.rows[0], qty: "0.5" }],
      profile: { ...profile, route: "igst", rules: [charge("TCS", "1", payable)] },
    });
    assert.equal(collected.net, "1190");
    const parallel = await Promise.all([branch("Retail"), branch("Retail"), branch("Branch B")]);
    assert.deepEqual(parallel.map(v => v.code).sort(), ["B-0002A", "M05-0013A", "M05-0014A"]);
    console.log("PASS sales TCS preview and concurrent series numbering");
    const finalBook = await api(path);
    docker("restart", "-t", "2", id);
    url = "http://" + docker("port", id, "3000/tcp");
    for (let i = 0; i < 40; i++) {
      try {
        await api("settings");
        break;
      } catch {
        await new Promise((r) => setTimeout(r, 250));
      }
    }
    assert.deepEqual(await api(path), finalBook);
    console.log(
      "PASS multi-line split preview, company guard, request conflict, native voucher and batch restart",
    );
    console.log(
      "PASS F9 purchase preview and commit, retry, edit, F8 sale, batch, rollback, payroll and Alt+X",
    );
  } finally {
    docker("rm", "-f", id);
    await browser?.close();
  }
}
main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
