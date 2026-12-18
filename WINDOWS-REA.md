# OpenTally for Windows x64 · REA milestone 6.6

Open OpenTally.exe. Keep duckdb.dll and book100000.json beside it. The Windows app runs offline. This is a portable unsigned development build. It uses the Microsoft Visual C++ x64 runtime installed on this PC.

## Companies and financial years

Start at Select Company or press F3 from the Gateway. C creates a separate local test book. Enter a unique name and the starting year, for example 2025 for April 2025 through March 2026. Confirm the year with Enter. Each new book has its own numbered folder, a company.json file and a DuckDB database. New companies start with no transactions, zero openings and Cash, Bank, Sales, Purchase and Basic ledgers. Add any other masters the company needs. These are local test books. No company is created in TallyPrime.

F3 then L lists companies. Start typing a name or numeric ID and press Enter to select. The application starts with the original REA fixture. Selecting a different book loads its first year. From Gateway, Alt+F2 selects a year from the company's first year onward. This changes the reporting and entry period, preserves prior transactions and carries forward balances. It does not close a year. Use F2 for a date inside the selected year. From Day Book, Alt+F2 still toggles day and year views.

After closing the desktop window, use ot.exe book 100001 2026 daybook to read the specified book and April–March year. Substitute the actual ID. The original request interface defaults to 100000.

## Change a voucher during creation

Use V for continuous creation. All accounting types start in the Dr/Cr grid. With an unsaved grid open, F4 through F9, Ctrl+F4 or F10 can switch accounting type while keeping the date, ledger rows, amounts, reference and narration. Review the sides and select the new type's series and manual number again. For example, switch Payment to Receipt and change the Cash line to Dr. The program does not reverse the entries for you.

Click the ledger or either amount column to correct a line. Ctrl+A saves a balanced voucher. In continuous creation it opens the next blank voucher. Esc discards an unsaved draft. To change a saved entry, press K at Gateway, choose it, press Enter, make corrections, give a reason and press Ctrl+A. Saved vouchers retain their type and number.

For Sales, Purchase and Payroll, ledger entry posts accounting lines only. To also record stock, statutory details or employee allocations, choose Item details or Pay details on the empty grid before entry. Ctrl+A in details opens the calculated Dr/Cr review. Use the arrows to scroll, Esc to revise details or Ctrl+A again to save. Inventory movements, orders and attendance use quantity or time fields and do not generate artificial cash postings.

## Long vouchers

The editor grows as you enter lines. It has no fixed 100-line or 200-row cap. Available memory, database integer ranges, amount precision and processing time still apply.

For a Journal, use V → F7. Choose Ctrl+Left for Debit or Ctrl+Right for Credit before selecting a ledger, or click Set Debit or Set Credit. The opposite amount is suggested when it balances the other lines. Replace it for a partial amount. Enter continues to the next ledger while unbalanced. When both sides match, Enter advances to Narration. Insert adds another line even after the voucher balances. Home and End jump to the first and last lines. PgUp and PgDn move one line. Ctrl+A checks and saves the voucher.

Payment requires a cash or bank credit. Receipt requires a cash or bank debit. Contra uses cash and bank ledgers on both sides.

Regression tests include scripts/windows-drcr.ps1, scripts/windows-mixed.ps1, scripts/kiri-mixed.cjs, scripts/windows-rows.ps1, scripts/kiri-rows.cjs and scripts/windows-company.ps1.

## Recorded workflows

H → Voucher Types opens the 24 standard types. Type JOU and press Enter to alter Journal numbering. The test example uses Default, automatic, start 1, width 0, prefix SNA and restart year. Ctrl+A saves the rule and returns to the list. A → Voucher Types also includes the eight company-specific types. Numbering changes apply to future vouchers. The example is applied only in disposable tests.

V → F7 opens the continuous Journal grid. Enter advances from ledger to amount. A balancing amount is proposed on the opposite side. Alt+H switches a blank row to another debit. Enter on an amount opens Cost Allocations for ledgers with a previous posted Primary Cost Category allocation. Choose a centre, enter the first amount, and allocate the remainder. Enter on narration opens Accept. Ctrl+A saves directly when all allocations are complete. Gateway F7 also opens this grid.

The recordings show Journal 3 becoming 4, separately from the numbering demonstration. The isolated test combines the two demonstrations so its first new code is SNA1. The seven-record fixture has different opening balances. Historical allocation detection substitutes for the ledger configuration switch. Only one cost category is prompted in this entry mode. All entered categories must each total the posting. The numbering screen supports one rule per named series for the fixture year. Effective-dated schedules, voucher classes and all printing settings are outside this build.

Run scripts/windows-video.ps1 and scripts/kiri-video.cjs for the recorded four-line journal test.

## Working in the test book

Press Enter to open REA TEST ONLY 20261217 (100000). The original fixture begins on 1 April 2026. The Windows copy is independent of Kiri and TallyPrime. First launch seeds seven records using the REA fixture. Data persists in %LOCALAPPDATA%\OpenTally-REA\100000\rea100000.duckdb. Keep the database and WAL together. Close the application before making a backup.

| Key | Operation |
|---|---|
| K | Day Book for the current date. Starts on the last entry date |
| Alt+F2 in Day Book | Toggle single date and entire financial year |
| F2 | Edit the date as YYYY-MM-DD |
| T from Gateway | Trial Balance for the financial year |
| F4 / F5 / F6 / F7 | Contra / Payment / Receipt / Journal |
| Up, Down, Enter | Move, pick an account, or advance through fields |
| Shift+Tab | Go to previous field |
| Ctrl+A | Commit the entry or confirmed cancellation |
| Esc | Discard a draft or go back |
| Alt+X | Start cancellation of an editable voucher |
| F3 | Company selection |

Type part of a ledger name and press Enter to select it. Enter the amount in rupees. Keep a reason for any alteration or cancellation. Ctrl+A posts immediately. Pressing Enter alone leaves edits in the form.

To see the original imported receipt, use K, Alt+F2, Home, Enter. Receipt 1 originally holds 234.56. Receipt 2 is cancelled. A new receipt proposes 3. Changing Receipt 1 retains its source GUID and number. The default May 1 Day Book shows Cash 141.60 and REA Basic 10.00. The original synthetic Bank starter has a zero opening.

## Other Vouchers and imported entries

V starts with Payment. For example, debit Expenses for 4.51, debit another expense for 5.50 and credit Cash for 10.01.

Press H for Chart of Accounts and select one of 18 master categories. Ledgers opens the ledger list. Enter opens postings. Use A at Gateway, Ledgers, then a ledger to change its group. C opens Create. Additional categories such as budgets and currencies store descriptive records only. Their calculation engines are not implemented.

Press F10 at Gateway or in a new accounting voucher to choose a type. Type the beginning of a name or use arrow keys and Enter. Day Book also has an Other Vouchers button. Enter opens a saved row. Supply a reason for changes. Ctrl+A saves the revision. Alt+X from Day Book starts cancellation. The voucher number remains reserved.

| Voucher | What this edition records |
|---|---|
| Credit Note and Debit Note | Balanced ledger lines. Choose the ledgers, amounts and tax manually. Use Reference for the original number. |
| Memorandum and Reversing Journal | Optional entries excluded from posted balances. Scenario effects shows net optional movements on the Gateway date. Enter an inclusive end date for Reversing Journal. |
| Receipt Note, Rejections In, Material In | Inward quantity and entered value by item, location and batch |
| Delivery Note, Rejections Out, Material Out | Outward quantity with availability checks. The inventory report uses its existing costing rules. |
| Stock Journal | Enter Out and In rows with equal total values. Use Insert to add the destination. |
| Physical Stock | Counted quantity by item, unit, location and batch. Enter the value of the difference. Later backdated changes that conflict with a count are rejected. |
| Sales Order, Purchase Order, Job Work In Order, Job Work Out Order | Non-posting order records with reference, quantities and optional line values |
| Attendance | Employee, attendance or production type and quantity. Kept separate from payroll calculations. |

For stock, order and attendance forms, Tab keeps typed values. Insert adds a row and Delete removes one. Use N at Gateway to configure an additional numbering series. Accounting forms use Ctrl+F10 within the voucher for series selection.

Select a posted import in Day Book. Enter edits the existing amounts and quantities. Alter Import Ledgers opens the debit and credit grid for changing ledger assignments, adding lines and editing the reference. Preserve stock bases and allocated amounts. Alter Allocations lets you split existing items, batches, locations, employees or cost centres. Insert copies a row. Keep the quantity and value per item and unit, or the amount per posting and category. Use Enter first to change totals. F10 in Day Book restores the original imported version while preserving the revision history. Nothing is sent to TallyPrime.

## Multiple ledgers

Use Insert to add another ledger even when the two sides already balance.

Alt+H switches the selected line between debit and credit. Clicking the debit or credit column also sets that side. Enter advances to the amount or narration. Use PgUp / PgDn to select lines, Delete to remove the selected ledger and F12 to balance that line against the others. Editing the first amount disables automatic balancing. Accept with Ctrl+A. Each posting can use either side subject to the voucher type rules. Correct a local split voucher from Day Book with Enter, supply a reason and check both totals before accepting. Use the dedicated Day Book actions above for imported splits.

Inside Item details or Pay details, use Insert for a new item or employee and Delete to remove a row. Select a line ledger or pay head for each row. New rows inherit the current ledger. PgUp / PgDn moves between rows. F12 previews totals and Ctrl+A opens the Dr/Cr review. Rows sharing a ledger combine into one posting with individual payroll allocations.

## Master and series shortcuts

Use the OpenTally REA desktop shortcut. Close any older REA build first after saving your work. The new build keeps the same local book with an exclusive owner lock. Its new catalog and numbering rules are local to this company.

| Context | Key | Operation |
|---|---|---|
| Gateway | C | Create Master |
| Gateway | M | List groups, catalog entries and series |
| Gateway | N | Configure numbering for an existing voucher type |
| Gateway | J | Posted statutory components with bases, rates and amounts |
| Voucher | Alt+C | Create a master, then return to the draft |
| New voucher | Ctrl+F10 | Select a saved series or provide a manual number |
| Sales, Purchase, Payroll | F11 | Apply a saved calculation profile |
| Sales, Purchase, Payroll | F12 | Preview amounts without posting |

In creation forms use Enter to take the highlighted choice, Tab to preserve the typed value or skip an optional field, and Shift+Tab to go back. Ctrl+A accepts. Use Esc to return without saving. The choices scroll with the arrow keys.

### Masters

Create a group under an existing account group. Create a ledger with an existing parent and a general, cash or bank classification. A new ledger starts at zero. Pay heads create general ledgers. Employee names are available in payroll. Units and godowns are available in stock item creation. Pick a saved item to use its unit and location. Item GST overrides the profile percentage for that line if supplied. No opening stock is generated. An employee's Under value is descriptive. These are limited REA masters, without the full TallyPrime master fields, custom voucher types or master deletion.

### Numbering

N opens the Voucher Type form. Configure Sales, Retail, automatic, start 1, width 3, prefix R-{MM}-, blank suffix, month and accept. Add another series under a distinct name. The most recently saved series is the default. Ctrl+F10 on a new voucher allows choosing another series. The first May number in the example is R-05-001. Restart choices are never, year (April) and month. {FY}, {YYYY} and {MM} are supported. Saving the same type and series updates the configuration. Prior voucher numbers stay intact. Manual requires a value and override accepts one optionally. Cancelled numbers remain reserved. Series, dates and numbering are checked at save.

### Calculation profiles

Create the general ledgers first. Use C to define a Sales, Purchase or Payroll profile with a unique name and effective dates. For domestic mode use two-digit supplier and place-of-supply codes. Equal codes choose a split, different codes choose IGST. Explicit igst and split routing is also available. Choose distinct central and local ledgers for a split. Supply any applicable withholding or collection rate and ledger. Clear the name in F11 and accept to remove a profile. The posted form keeps its profile snapshot. Use a new name for changed rates.

For payroll, leave unused percentages blank. Provide the liability ledger for each configured percentage and an additional expense ledger for employer contributions. Minimums and maximum bases apply within one voucher or to each employee separately. J reports components of posted profile vouchers. Imported manual tax amounts do not acquire calculation history automatically.

These are user-configured test calculations. The REA observations do not establish statutory rates. There is no annual aggregation, automatic eligibility, slab engine, return submission, e-invoice or e-way bill filing. Use synthetic data only.


## Inventory, payroll and reports

| Key | Windows workflow |
|---|---|
| H | Chart of Accounts. Select a ledger and press Enter for postings |
| B / P | Balance Sheet / Profit & Loss |
| S | Stock Summary. F8 switches between moving average and FIFO for this view |
| W | Payroll Register with gross employee allocations |
| F8 / F9 | Sales / Purchase |
| Ctrl+F4 | Payroll |
| F12 inside a trade or payroll form | Validate and preview without saving |
| PgUp / PgDn | Navigate multiple item or employee lines |
| F10 in Day Book | Restore a changed imported entry with a reason |

Use the bottom Add Line and Remove Line controls for additional items. Sales and purchases use the selected quantity, unit, rate, godown and batch. Tax defaults to zero. For the synthetic invoice example, use REA Widget, REApc, Main Location, a quantity of 2, a rate of 10, a percentage of 18 and REA IGST. F12 previews 23.60. Ctrl+A shows postings. Press Ctrl+A again to save. Payroll uses salary times paid days divided by period days. Enter the deduction percentage and ledger only when applicable. Manual mode supports one percentage ledger. It does not determine tax eligibility.

Day Book Enter opens the current revision. Imported stock and cost entries preserve their ledgers and split structure. Enter matching debit, credit, stock values and allocation amounts manually, supply a reason, then press Ctrl+A. F10 restores the original import as another revision. Changes are local. Restore does not erase the revision history.

The REA report model assumes zero opening stock, the supplied group structure and moving average valuation for statements. At the original seven-record baseline, the closing inventory values are 48 on average and 56 under FIFO. Cost of sales is 82 including the direct payroll expense. Net loss is 12 and the Balance Sheet total is 272.56.

## CLI

Close the desktop before using CLI on the same company. Both processes use the same Rust library with an exclusive file lock. There is no resident daemon. These commands print JSON. Returned monetary fields in the workbook and trial balance use paise.

```powershell
.\ot.exe company
.\ot.exe ledgers
.\ot.exe groups
.\ot.exe catalog
.\ot.exe statements
.\ot.exe daybook
.\ot.exe numbers
.\ot.exe trial-balance
.\ot.exe history 1
.\ot.exe self-test
```

The self-test creates an isolated scratch book. The request command reads a v1 JSON envelope. Save and cancel write immediately. A read-only example for ot.exe request file.json follows.

```json
{"v":1,"company":"100000","op":"trial-balance"}
```

## Scope and tests

The Windows interface uses Win32 and double-buffered GDI. The desktop lists 24 standard types and eight types found in company 100000. EPF PAYMENT, GJ 360, GJ 60, NONM NHM Payment and SNA use Payment logic. NON NHM Receipt and SNA Receipt use Receipt logic. Reclaim uses Journal logic. Company-specific tax and approval rules are unverified. The new forms do not automate order fulfilment, invoice matching, GST adjustments on returns, manufacturing BOMs or attendance-to-payroll conversion. Imported Payment and Receipt entries without allocations can be edited. The supplied imported stock, journal and payroll entries support controlled edits and restoration. No multi-company import, multi-client service, complete TallyPrime parity, Direct2D renderer, production accounting or statutory submission is included. The shared book snapshot is intended for the small REA fixture.

Windows automation sends messages to an isolated OpenTally window, uses the on-screen Accept control, closes the window and verifies persistence through ot.exe. Kiri runs the Linux backend and CLI. The Windows GUI is exercised on Windows only.

Source references include src/lab.rs, src/native.rs, src/bin/ot.rs and scripts/windows-rea.ps1 and scripts/windows-masters.ps1. Additional regression scripts include scripts/windows-chart.ps1, scripts/kiri-chart.cjs, scripts/windows-other.ps1, scripts/windows-multi.ps1, scripts/kiri-other.cjs and scripts/kiri-multi.cjs. The type list comes from ../tally prime REA/live-20261217/observations.json. Type-specific defaults without saved REA evidence are OpenTally implementation choices. The upstream behaviour record is in ../tally prime REA/save-test-100000/RESULTS.md. Rebuild with scripts/build-rea.ps1 on this development machine. The existing V5 lab stays at http://127.0.0.1:3100/.