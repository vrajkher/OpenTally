CREATE TABLE IF NOT EXISTS inventory_lines(
 voucher_id BIGINT, revision INTEGER, ordinal INTEGER, item VARCHAR NOT NULL, unit VARCHAR NOT NULL,
 qty BIGINT NOT NULL CHECK(qty<>0), value_paise BIGINT NOT NULL CHECK(value_paise>0),
 PRIMARY KEY(voucher_id,revision,ordinal),
 FOREIGN KEY(voucher_id,revision) REFERENCES voucher_revisions(voucher_id,revision));
CREATE TABLE IF NOT EXISTS entry_forms (
 voucher_id BIGINT, revision INTEGER, payload VARCHAR NOT NULL,
 PRIMARY KEY(voucher_id,revision),
 FOREIGN KEY(voucher_id,revision) REFERENCES voucher_revisions(voucher_id,revision)
);
CREATE TABLE IF NOT EXISTS trade_items (
 voucher_id BIGINT, revision INTEGER, ordinal INTEGER,
 item VARCHAR NOT NULL, unit VARCHAR NOT NULL, location_name VARCHAR NOT NULL,
 batch VARCHAR NOT NULL, milli BIGINT NOT NULL CHECK(milli<>0),
 value_paise BIGINT NOT NULL CHECK(value_paise>0),
 PRIMARY KEY(voucher_id,revision,ordinal),
 FOREIGN KEY(voucher_id,revision) REFERENCES voucher_revisions(voucher_id,revision)
);
CREATE OR REPLACE VIEW stock_moves AS
 SELECT voucher_id, revision, ordinal, item, unit, location_name, batch, milli, value_paise FROM trade_items
 UNION ALL
 SELECT voucher_id, revision, ordinal, item, unit, 'Main Location', '', qty * 1000, value_paise FROM inventory_lines;
