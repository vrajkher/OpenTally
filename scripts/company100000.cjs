// Offline adapter for the isolated REA company. No connection to Tally.
const fs = require("node:fs"),
  assert = require("node:assert/strict"),
  path = require("node:path");
const company = "REA TEST ONLY 20261217",
  guid = "536aa44f-e7a6-49c1-9e15-6539feae0225";
const read = (n) =>
  JSON.parse(
    fs
      .readFileSync(path.join(process.argv[2], n + ".json"), "utf8")
      .replace(/^\uFEFF/, ""),
  );
assert.equal(read("features").guid, guid);
const parents = {
  "Cash-in-Hand": "Current Assets",
  "Duties & Taxes": "Current Liabilities",
  "REA Costs": "Indirect Expenses",
};
const byLedger = {
  Cash: "Cash-in-Hand",
  "REA Test Capital": "Capital Account",
  "REA Basic": "Direct Expenses",
  "REA Wages": "REA Costs",
  "REA Sales": "Sales Accounts",
  "REA Purchase": "Purchase Accounts",
  "REA IGST": "Duties & Taxes",
  "REA Payable": "Current Liabilities",
};
const ledgers = Object.entries(byLedger).map(([name, group]) => ({
  name,
  group,
  opening: "0.00",
}));
const groups = [
  ...new Set([...Object.values(byLedger), ...Object.values(parents)]),
].map((name) => ({ name, parent: parents[name] }));
const abs = (n) => Math.abs(Number(n)).toFixed(2);
const vouchers = Array.from({ length: 7 }, (_, idx) => {
  const v = read("detail-" + (idx + 1));
  assert(v.GUID.startsWith(guid + "-"));
  const items = v.ALLINVENTORYENTRIES || [];
  const inventory = items.map((e) => {
    const [n, unit] = e.ACTUALQTY.trim().split(/\s+/);
    return {
      item: e.STOCKITEMNAME,
      unit,
      qty: Number(n) * (Number(e.AMOUNT) < 0 ? 1 : -1),
      value_paise: Math.round(abs(e.AMOUNT) * 100),
    };
  });
  const lines = v.ALLLEDGERENTRIES?.length
    ? v.ALLLEDGERENTRIES
    : [
        ...(v.LEDGERENTRIES || []),
        ...items.flatMap((e) => e.ACCOUNTINGALLOCATIONS || []),
        ...(v.CATEGORYENTRY || []).flatMap((c) =>
          c.EMPLOYEEENTRIES.flatMap((e) =>
            e.PAYHEADALLOCATIONS.map((p) => ({
              LEDGERNAME: p.PAYHEADNAME,
              AMOUNT: p.AMOUNT,
              allocations: [
                {
                  category: c.CATEGORY,
                  centre: e.EMPLOYEENAME,
                  amount: abs(p.AMOUNT),
                },
              ],
            })),
          ),
        ),
      ];
  const postings = lines.map((l) => ({
    ledger: l.LEDGERNAME,
    amount: abs(l.AMOUNT),
    side: Number(l.AMOUNT) < 0 ? "debit" : "credit",
    narration: l.NARRATION || "",
    allocations:
      l.allocations ||
      (l.CATEGORYALLOCATIONS || []).flatMap((c) =>
        c.COSTCENTREALLOCATIONS.map((a) => ({
          category: c.CATEGORY,
          centre: a.NAME,
          amount: abs(a.AMOUNT),
        })),
      ),
  }));
  return {
    guid: v.GUID,
    source_revision: Number(v.ALTERID),
    type_name: v.VOUCHERTYPENAME,
    code: v.VOUCHERNUMBER,
    date: v.DATE.replace(/^(\d{4})(\d\d)(\d\d)$/, "$1-$2-$3"),
    status: v.ISCANCELLED === "Yes" ? "cancelled" : "posted",
    narration: v.NARRATION || "",
    inventory,
    postings,
  };
});
assert.equal(vouchers.flatMap((v) => v.postings).length, 15);
process.stdout.write(
  JSON.stringify({
    company,
    opening_date: "2026-04-01",
    groups,
    ledgers,
    vouchers,
  }),
);
