const assert = require("node:assert/strict");
const fs = require("node:fs");
const url = "http://127.0.0.1:3100";
const period = "?from=2026-04-01&to=2027-03-31";
async function get(path) {
  const r = await fetch(url + "/api/" + path);
  assert.ok(r.ok, await r.clone().text());
  return r.json();
}
async function preview(data) {
  return fetch(url + "/api/import", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      format: "json",
      content: JSON.stringify(data),
      commit: false,
    }),
  });
}
async function run() {
  const name = "REA TEST ONLY 20261217";
  const company = await get("settings");
  assert.equal(company.company_name, name);
  assert.equal(company.source_company, name);
  const data = JSON.parse(
    fs
      .readFileSync("fixtures/book100000.json", "utf8")
      .replace(/^\uFEFF/, ""),
  );
  assert.equal(data.company, name);
  const wb = await get("workbook" + period);
  assert.equal(wb.docs.length, 7);
  assert.equal(wb.docs.filter((d) => d.status === "cancelled").length, 1);
  assert.equal(wb.docs.flatMap((d) => d.lines).length, 15);
  assert.deepEqual(
    wb.docs.find((d) => d.type === "Journal").splits.map((s) => s.amount),
    ["3000", "2000"],
  );
  assert.equal(
    wb.docs.find((d) => d.type === "Payroll").splits[0].label,
    "REA TEST EMPLOYEE",
  );
  assert.deepEqual(wb.stock, [
    {
      item: "REA Widget",
      qty: 8,
      unit: "REApc",
      average: "4800",
      fifo: "5600",
    },
  ]);
  const may = await get("workbook" + period.replace("04-01", "05-01"));
  assert.equal(may.opening_stock[0].average, "12000");
  const tb = await get("reports/trial-balance" + period);
  for (const side of ["debit", "credit"]) {
    assert.equal(tb[side + "_paise"], "57776");
    assert.equal(tb["closing_" + side + "_paise"], "40456");
  }
  assert.equal((await (await preview(data)).json()).duplicates, 7);
  const sale = data.vouchers.find((d) => d.type_name === "Sales");
  sale.inventory[0].qty = -21;
  assert.match(await (await preview(data)).text(), /Conflicting inventory/);
  sale.source_revision++;
  assert.match(await (await preview(data)).text(), /exceeds available/);
  assert.deepEqual(await get("workbook" + period), wb);
  console.log(
    "PASS test company, postings, allocation, stock, opening, trial balance, duplicate and conflict checks, overdraw and rollback",
  );
  if (!process.argv.includes("--ui")) return;
  const browser =
    await require("../.kiri-cache/node_modules/playwright-core").chromium.launch(
      { channel: "chrome", headless: true },
    );
  try {
    const p = await browser.newPage({ viewport: { width: 1366, height: 768 } });
    p.setDefaultTimeout(4500);
    const errors = [];
    p.on("pageerror", (e) => {
      console.error(e);
      errors.push(e.message);
    });
    if (process.argv.includes("--local"))
      await p.route(url + "/", (r) =>
        r.fulfill({ path: "web/gateway.html", contentType: "text/html" }),
      );
    await p.goto(url);
    const key = (k) => p.keyboard.press(k);
    const check = async (s) => {
      await p
        .locator("main")
        .getByText(s, { exact: true })
        .first()
        .waitFor({ timeout: 3000 });
    };
    await check(name);
    await p.screenshot({ path: ".kiri-cache/gateway.png" });
    await key("F2");
    await p.fill("#from", "2026-04-01");
    await p.fill("#to", "2027-03-31");
    await p.click("form button");
    await check(name);
    await key("k");
    await check("REA Basic");
    await check("141.60");
    const rows = p.locator("main tr[data-i]");
    assert.equal(await rows.count(), 2);
    assert.equal(await rows.nth(1).locator("td").nth(4).innerText(), "10.00");
    await p.screenshot({ path: ".kiri-cache/day-may.png" });
    await key("Space");
    await key("r");
    assert.equal(await rows.count(), 1);
    await key("u");
    assert.equal(await rows.count(), 2);
    await key("F8");
    await check("Reference");
    await key("F8");
    await key("Alt+F2");
    await p.click("dialog[open] form button");
    await check("Cancelled");
    await key("F4");
    await p.selectOption("#vtype", "Purchase");
    await p.click("#options .active");
    assert.equal(await p.locator("main tr[data-i]").count(), 2);
    await key("F2");
    await p.fill("#oneDate", "2026-04-02");
    await p.click("#options .active");
    assert.equal(await p.locator("main tr[data-i]").count(), 1);
    await key("F4");
    await p.click("#options [value=reset]");
    assert.equal(await p.locator("main tr[data-i]").count(), 7);
    await p.screenshot({ path: ".kiri-cache/daybook.png" });
    await key("Alt+F5");
    await check("REA IGST");
    await key("Enter");
    await p.waitForSelector("#change", { timeout: 3000 });
    assert.equal(
      await p.locator(".changeLine .value").first().inputValue(),
      "234.56",
    );
    await key("Escape");
    await key("Escape");
    for (const [k, s] of Object.entries({
      d: "21.60",
      w: "REA TEST EMPLOYEE",
      t: "404.56",
      p: "12.00",
      b: "272.56",
      c: "REA TEST EMPLOYEE",
      l: "Indirect Expenses › REA Costs",
      s: "48.00",
    })) {
      console.log("Checking", k, s);
      await key(k);
      await check(s);
      await key("Escape");
    }
    await key("m");
    await check("Trial Balance");
    await p.screenshot({ path: ".kiri-cache/reports.png" });
    await key("Escape");
    await key("h");
    await p.waitForSelector("#lookup");
    await p.screenshot({ path: ".kiri-cache/chart.png" });
    await p.click("[data-route=series]");
    await p.waitForSelector("#rules");
    await key("Escape");
    await key("Alt+g");
    await p.fill("#find", "trial");
    await key("Enter");
    await check("404.56");
    await key("Escape");
    await key("s");
    await key("F8");
    await check("56.00");
    await key("Enter");
    await check("Main Location");
    await key("Escape");
    await key("Escape");
    await key("p");
    await check("12.00");
    await key("F7");
    await p.waitForURL("**/desk?kind=journal#entry", { timeout: 4000 });
    await p.waitForSelector("#voucher-form[data-entry=lines]", {
      timeout: 3000,
    });
    for (const section of ["data", "bank", "reports", "register", "entry"]) {
      await p.goto(url + "/desk#" + section);
      await p.waitForSelector(".content > #" + section);
      assert.equal(await p.locator(".content > section:visible").count(), 1);
      await p
        .locator("#book-name")
        .getByText(name, { exact: true })
        .waitFor({ timeout: 3000 });
    }
    await key("F6");
    await p
      .locator("#voucher-form-title")
      .getByText(/Receipt · No. 3/)
      .waitFor({ timeout: 3000 });
    await key("Control+q");
    await check(name);
    assert.deepEqual(await get("workbook" + period), wb);
    assert.deepEqual(errors, []);
    console.log(
      "PASS Gateway keyboard, Day Book, detail, reports, alternate valuation, journal entry navigation",
    );
  } finally {
    await browser.close();
  }
}
run().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
