# OpenTally on Kiri · company 100000

Open http://127.0.0.1:3100/ for the Gateway or /desk for full entry forms. The compose.test.yaml project uses the external opentally-rea100000_labv5 volume and binds its published port to Windows loopback. The test company is REA TEST ONLY 20261217. The reference is ../tally prime REA/save-test-100000/RESULTS.md and the seven associated detail JSON exports.

## V5 workflows

The V5 service uses a checksum-verified copy of the V4 DuckDB database and WAL. To return to the pre-upgrade snapshot, pair image opentally-rea:100000-v4 with external volume opentally-rea100000_labv4. Changes made in V5 stay in labv5.

* In Chart of Accounts → Voucher Types, choose an existing series or create another. Select the series in accounting, invoice or payroll entry. Check the proposed number after changing the date. The last configured series is the default. Counters are scoped to voucher type, series and restart period. Filter the Day Book by series with F4.
* In native sales or purchase entry enable a calculation profile. Supply validity dates, ledger mappings, supplier and place-of-supply codes and reviewed percentages. Domestic mode compares the codes. Override routing for an explicit split or IGST. Check each line's rate and preview the components before acceptance. Purchase TDS reduces the payable and sales TCS increases the receivable under the configured rules.
* Payroll profiles support employee and employer contributions, salary TDS and professional tax. Minimums and ceilings apply to the configured base within the voucher. Use synthetic percentages for testing. No rules are sourced from a live statutory service.
* Display More Reports → Statutory shows components saved with native profiled vouchers. The original seven REA records have no automatic calculation history. Imported voucher edits still require manual reconciliation. The disposable test writes examples only in its temporary container.

## Retained V4 workflows

The V4 image uses a checksum-verified copy of the V3 DuckDB file and WAL. V3 retains its own lab volume and image. The new rule table is created on opening the database.

* From Gateway press H for Chart of Accounts and choose Voucher Types. Each rule controls the series name, automatic numbering, manual numbering or automatic numbering with override. Numeric padding, starting number, prefix and suffix are configurable. Use {FY} for the financial year start, {YYYY} for calendar year and {MM} for month. Restart monthly, in April or never. Existing vouchers and cancelled numbers are counted within their series and period. Renumbering old documents and automatic gap reuse are outside this build.
* From Gateway press M for Display More Reports. Master lists use existing groups, ledger and transaction data. The exception list shows non-posted vouchers and local overrides. It does not read Tally's native exception queue.
* Press K for Day Book. The 1 May 2026 view displays Cash against Sales for 141.60 Dr and REA Basic against Payroll for 10.00 Dr. Alt+F2 changes to a period. F8 adds narration and reference columns. Space selects rows, R temporarily removes a row and U restores it. Export downloads selected voucher records as JSON. Save View stores filters in the local browser.
* Select an imported posted voucher and press Enter. Change amounts, compatible ledgers, date, narration, reference, existing cost splits and stock quantities or values. The posting sides and split structure are fixed. Tax and ledger amounts must be balanced explicitly. Stock values are validated against the direct Sales Accounts or Purchase Accounts postings. Choose Alter, Optional, Duplicate or Cancel. Supply operator and reason and accept with Ctrl+A. Changes are local to OpenTally and never submitted to TallyPrime.
* A changed import retains the original GUID, number, series and source revision. Its local revision and change counter advance. A new import containing that GUID stops before overwriting the local change. To reconcile, open the changed voucher and choose Restore last imported revision. This appends an audited revision and revalidates stock. The previous corrections remain in history. Duplicate creates a new ID and GUID. A cancellation clears current postings while preserving the prior history.

## Voucher and Day Book update

The V3 container uses a checksum-verified copy of both files from the V2 lab. The V2 volume and image are retained. Migration 3 associates each voucher with its source GUID or a generated local UUID. The change counter belongs to OpenTally. Migrated records are ordered by recording time, voucher ID and revision. The source alteration ID is separate. These are behavioral equivalents for the tested workflows, without an assertion about the physical Tally file format.

The test company's numeric Receipt series includes cancelled receipt 2. F6 proposes 3 without a write. Ctrl+Q discards. Enter advances accounting entry fields, Ctrl+A accepts. A correction adds a revision with the same GUID and number. A cancellation leaves no active posting or new lines and keeps the previous history. The disposable test confirmed that 4 is proposed next. Source-linked accounting books use the default numeric series. Standalone books retain their existing prefix numbering. Custom rules in V4 supersede the defaults.

Day Book opens on the last voucher date within the period. Condensed amounts use one side per voucher and are not Trial Balance totals. Alt+F5 expands posting lines, allocations and narration. Enter opens voucher details. Alt+X starts the cancellation flow for a selected local voucher. Imported entries can be revised in the V4 Day Book. Ledger drill-down shows opening, running and closing balances. Alt+G searches destinations. Accounting, banking, report, ledger and import screens share the Gateway navigation.

## Navigation

Use arrows and Enter, Esc to return, K for Day Book, Alt+F5 for individual lines, T for Trial Balance, B for Balance Sheet, P for Profit & Loss, S for Stock Summary and F8 for the FIFO comparison. At the Gateway F2 changes the reporting period. In Day Book use F2 for the date, Alt+F2 for the period and F4 for voucher type, status and text filters. F4 through F7 open Contra, Payment, Receipt and Journal in the Desk. Click the Desk brand to return.

From the Gateway press F8 for Sales, F9 for Purchase and Y for Payroll. The Payroll button works if the browser reserves Ctrl+F4. Enter previews the completed form. Ctrl+A accepts it. A selected invoice or payroll voucher in Day Book opens with Enter. Choose Alter / Cancel, enter the operator and reason and use Ctrl+A to alter or Alt+X to cancel with confirmation. Use Alt+P to print the current report. D opens Duties & Taxes and W opens Payroll Register. In Stock Summary press Enter to see batch and godown quantities.

The new forms use the company name from the active book. Local changes to imported entries are recorded separately from source revisions. A native voucher retains its ID and number across changes. Changes require the current revision, an open period and unmatched postings. A request UUID protects a save retry. Preview rolls back the same validation transaction without consuming a voucher number. A cancellation keeps the original revisions and removes the voucher from active postings and inventory.

## Test results for April 2026 to March 2027

Seven source records include one cancellation. Fifteen postings total 577.76 per side. Closing balances total 404.56 per side. Cash is 224.56 debit. The unused local Bank starter was assigned a zero opening on April 1. The fixture adapter assumes zero openings for the eight mapped ledgers.

The two purchase lots total 120 for 20 units. After selling 12 units, average cost leaves 48 and FIFO leaves 56. The comparison leaves statements on moving average. The net loss is 12 and the balance sheet totals 272.56. The journal splits wages into 30 and 20. Payroll allocates 10 to one employee. Allocations are reported separately from ledger totals.

## Repeat on this machine

The Kiri build requires the local opentally-local:build-cache image with Rust, dependencies and DuckDB. Run from this checkout in PowerShell with Chrome and Node installed.

```powershell
$env:DOCKER_BUILDKIT='0'
docker --context kiri build -f Dockerfile.kiri -t opentally-rea:100000-v5 .
docker --context kiri compose -f compose.test.yaml up -d --pull never
npm.cmd install --prefix .kiri-cache playwright-core --no-audit --no-fund
node scripts/verify100000.cjs --ui
node scripts/save100000.cjs
```

The verifier expects the already seeded lab. It previews imports and verifies rollback. The save test starts a disposable container without a data mount, imports the synthetic fixture, saves a receipt in Chrome, alters it via API, tests stale revision rejection, cancels it, restarts, verifies revision 3 and removes that container.

## Upgrade and rollback

The original lab volume opentally-rea100000_lab100000 is preserved. Both test100000.duckdb and its WAL were copied with the source mounted read-only and checksum-verified. The v2 image applied src/migrate_v2.sql to the copy. The original image remains tagged opentally-rea:100000. For rollback keep v2 data separate, use the original image with its original volume and change the compose file accordingly. The original data has no subsequent v2 changes. The application on port 3000 is separate.

## Scope

The adapter is specific to these exports. DuckDB keeps versioned stock movements. Rust computes moving average and FIFO with paise rounding. New entries support three quantity decimals. Stock sufficiency is checked per item, unit, godown and batch in date order. Valuation pools the item and unit across batches. Legacy imports use whole units in Main Location with no batch. Same-day order uses local voucher IDs then item ordinal. The Gateway derives statements from supported primary groups and assumes inventory from movements with no separate stock ledger. Check group classification and source order before extending to other books. Sales, purchases and payroll in this trace are imported. Without a profile, native invoices support multiple item lines, one combined user-supplied tax rate and either one ledger or a two-ledger split. Payroll prorates a pay head using salary times paid days divided by period days, with one optional user-supplied percentage deduction on the gross. Both round to paise. Rates, employee identity and ledger choices require operator review. The registers do not determine statutory liability. Full GST return preparation, e-invoicing, automatic eligibility, special supply cases, rate determination, cumulative annual thresholds and statutory PF/ESI/TDS compliance, recurring salary masters, manufacturing, expiry tracking, and exhaustive interface parity are unverified or absent. This test deployment is for synthetic data only.
