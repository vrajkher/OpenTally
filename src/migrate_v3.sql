CREATE TABLE voucher_identity (
    voucher_id BIGINT PRIMARY KEY REFERENCES book_vouchers(id),
    guid VARCHAR NOT NULL UNIQUE
);
INSERT INTO voucher_identity
SELECT id, coalesce(source_guid, uuid()::VARCHAR) FROM book_vouchers;

CREATE TABLE voucher_events (
    voucher_id BIGINT,
    revision INTEGER,
    change_id BIGINT NOT NULL UNIQUE,
    PRIMARY KEY(voucher_id,revision),
    FOREIGN KEY(voucher_id,revision) REFERENCES voucher_revisions(voucher_id,revision)
);
INSERT INTO voucher_events
SELECT voucher_id,revision,row_number() OVER(ORDER BY recorded_at,voucher_id,revision)
FROM voucher_revisions;
