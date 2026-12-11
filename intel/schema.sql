-- DuckDB schema for data/intel/wallet_intel.duckdb (decision D2). Same columns as the std file
-- backend in src/store.rs. Applied once the duckdb crate can be built on the capture machine.
CREATE SCHEMA IF NOT EXISTS raw;
CREATE SCHEMA IF NOT EXISTS staging;
CREATE SCHEMA IF NOT EXISTS intel;

-- raw: full transactions, kept ≤ 48 h and only deleted after the hour reconciles (G3)
CREATE TABLE IF NOT EXISTS raw.tx (
  sig VARCHAR PRIMARY KEY, slot UBIGINT NOT NULL, tx_index UBIGINT NOT NULL,
  recv_ms UBIGINT NOT NULL, block_time BIGINT, body BLOB NOT NULL  -- TxView::to_bytes
);

CREATE TABLE IF NOT EXISTS staging.launches (
  sig VARCHAR, slot UBIGINT, tx_index UBIGINT, top UINTEGER, inner UINTEGER, block_time BIGINT, recv_ms UBIGINT,
  mint VARCHAR, bonding_curve VARCHAR, "user" VARCHAR, creator VARCHAR, fee_payer VARCHAR, signers VARCHAR,
  variant VARCHAR, mayhem BOOLEAN, quote_mint VARCHAR, non_sol_quote BOOLEAN, total_supply UBIGINT, parser_version UINTEGER,
  PRIMARY KEY (sig, top, inner)
);
CREATE TABLE IF NOT EXISTS staging.trades (
  sig VARCHAR, slot UBIGINT, tx_index UBIGINT, top UINTEGER, inner UINTEGER, block_time BIGINT, recv_ms UBIGINT,
  venue VARCHAR, mint VARCHAR, pool VARCHAR, "user" VARCHAR, is_buy BOOLEAN, quote_amount UBIGINT, base_amount UBIGINT,
  price_num HUGEINT, price_den HUGEINT, liq_lamports UBIGINT, truncated BOOLEAN,
  PRIMARY KEY (sig, top, inner)
);
CREATE TABLE IF NOT EXISTS staging.transfers (
  sig VARCHAR, slot UBIGINT, tx_index UBIGINT, top UINTEGER, inner UINTEGER, block_time BIGINT, recv_ms UBIGINT,
  "from" VARCHAR, "to" VARCHAR, lamports UBIGINT, kind VARCHAR,
  PRIMARY KEY (sig, top, inner)
);
CREATE TABLE IF NOT EXISTS staging.migrations (
  sig VARCHAR, slot UBIGINT, tx_index UBIGINT, top UINTEGER, inner UINTEGER, block_time BIGINT, recv_ms UBIGINT,
  mint VARCHAR, pool VARCHAR, event VARCHAR
);
CREATE TABLE IF NOT EXISTS staging.program_accounts (sig VARCHAR, slot UBIGINT, address VARCHAR);
CREATE TABLE IF NOT EXISTS staging.candidates (
  sig VARCHAR, slot UBIGINT, recipient VARCHAR, family VARCHAR, p_create DOUBLE, model_version VARCHAR, expires_ms UBIGINT
);
CREATE TABLE IF NOT EXISTS staging.rejects (tbl VARCHAR, reason VARCHAR, line VARCHAR);
CREATE TABLE IF NOT EXISTS staging.families_watch (family_key VARCHAR, status VARCHAR, reason VARCHAR, as_of_slot UBIGINT);

-- intel: QUALIFIED only, versioned; provenance columns are NOT NULL (spec §9)
CREATE TABLE IF NOT EXISTS intel.families (
  snapshot VARCHAR NOT NULL, family_key VARCHAR NOT NULL, verdict VARCHAR NOT NULL, n_closed UINTEGER NOT NULL,
  good_lb DOUBLE NOT NULL, rug_lb DOUBLE NOT NULL, exit_budget_ms DOUBLE, members VARCHAR NOT NULL,
  evidence_ids VARCHAR NOT NULL, as_of_slot UBIGINT NOT NULL, data_version VARCHAR NOT NULL,
  label_version VARCHAR NOT NULL, model_version VARCHAR NOT NULL,
  PRIMARY KEY (snapshot, family_key)
);

-- meta logs
CREATE TABLE IF NOT EXISTS staging.deletions (tbl VARCHAR, hour UBIGINT, rows UBIGINT, pinned_kept UBIGINT, min_slot UBIGINT, max_slot UBIGINT, deleted_at_ms UBIGINT);
CREATE TABLE IF NOT EXISTS staging.gaps (from_slot UBIGINT, to_slot UBIGINT, status VARCHAR);
