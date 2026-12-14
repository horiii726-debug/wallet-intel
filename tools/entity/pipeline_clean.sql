-- Pipeline step 2-3: check every source, quarantine bad rows (never delete), compare sources.
-- Run from wallet_intel/ by `pipeline` (Windows DuckDB). Rules are fixed and explicit, no AI.
-- Output: data/intel/clean/<source>.parquet, data/intel/quarantine/<source>.parquet (row + reason),
--         data/intel/clean/dq_summary.tsv, data/intel/clean/dq_hours.tsv
CREATE MACRO addr_ok(x) AS x IS NOT NULL AND regexp_full_match(x, '[1-9A-HJ-NP-Za-km-z]{32,44}');
CREATE MACRO sig_ok(x) AS x IS NOT NULL AND regexp_full_match(x, '[1-9A-HJ-NP-Za-km-z]{64,90}');
CREATE MACRO ms_ok(x) AS x IS NOT NULL AND x BETWEEN 1795000000000 AND epoch_ms(now()) + 86400000;
SET VARIABLE grpc = 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet';

-- 1. CryptoHouse creates (sig, ms, mint, user, creator); duplicate = same sig seen again (a window pulled twice)
CREATE TEMP TABLE ch_raw AS
  SELECT *, row_number() OVER (PARTITION BY sig ORDER BY filename) k FROM read_csv('data/intel/cryptohouse/creates/*.tsv',
    delim='\t', header=false, quote='', escape='', null_padding=true, all_varchar=true, filename=true,
    columns={'sig':'VARCHAR','ms':'VARCHAR','mint':'VARCHAR','user':'VARCHAR','creator':'VARCHAR'});
CREATE TEMP TABLE ch AS SELECT *, CASE
    WHEN sig LIKE '%Exception%' OR sig LIKE '__exception__%' OR sig LIKE 'Code:%' THEN 'service error text in file'
    WHEN NOT sig_ok(sig) THEN 'bad signature'
    WHEN NOT ms_ok(TRY_CAST(ms AS BIGINT)) THEN 'bad time'
    WHEN NOT addr_ok(mint) OR NOT addr_ok(user) OR NOT addr_ok(creator) THEN 'bad address'
    WHEN k > 1 THEN 'duplicate'
  END reason FROM ch_raw;
COPY (SELECT sig, ms::BIGINT ms, mint, user, creator FROM ch WHERE reason IS NULL) TO 'data/intel/clean/cryptohouse_creates.parquet';
COPY (SELECT * FROM ch WHERE reason IS NOT NULL) TO 'data/intel/quarantine/cryptohouse_creates.parquet';

-- 2. Chained first funding (child, sig, ms, funder, balance, hop); keep the newest funding per child, the rest = duplicate
CREATE TEMP TABLE ed_raw AS
  SELECT *, row_number() OVER (PARTITION BY column0 ORDER BY TRY_CAST(column2 AS BIGINT) DESC) k FROM read_csv('data/intel/roots/edges.tsv',
    delim='\t', header=false, quote='', escape='', null_padding=true, all_varchar=true);
CREATE TEMP TABLE ed AS SELECT *, CASE
    WHEN NOT addr_ok(column0) OR NOT addr_ok(column3) THEN 'bad address'
    WHEN column0 = column3 THEN 'funds itself'
    WHEN NOT sig_ok(column1) THEN 'bad signature'
    WHEN NOT ms_ok(TRY_CAST(column2 AS BIGINT)) THEN 'bad time'
    WHEN k > 1 THEN 'duplicate'
  END reason FROM ed_raw;
COPY (SELECT column0 child, column1 sig, column2::BIGINT ms, column3 funder, column4 balance, TRY_CAST(column5 AS INT) hop FROM ed WHERE reason IS NULL) TO 'data/intel/clean/chain_funding.parquet';
COPY (SELECT * FROM ed WHERE reason IS NOT NULL) TO 'data/intel/quarantine/chain_funding.parquet';

-- 3. Helius traces: funder -> recipient who created a coin
CREATE TEMP TABLE hc_raw AS
  SELECT *, row_number() OVER (PARTITION BY funder, recipient, mint ORDER BY checked_at DESC) k FROM read_csv('data/intel/ftrace/funder_coins.tsv',
    delim='\t', header=true, all_varchar=true, quote='', escape='', null_padding=true, strict_mode=false);
CREATE TEMP TABLE hc AS SELECT *, CASE
    WHEN NOT addr_ok(funder) OR NOT addr_ok(recipient) THEN 'bad address'
    WHEN NOT ms_ok(TRY_CAST(create_bt AS BIGINT) * 1000) THEN 'bad time'
    WHEN k > 1 THEN 'duplicate'
  END reason FROM hc_raw;
COPY (SELECT funder, recipient, mint, (TRY_CAST(create_bt AS BIGINT) - coalesce(TRY_CAST(fund_to_create_s AS BIGINT), 0)) * 1000 ms, class FROM hc WHERE reason IS NULL) TO 'data/intel/clean/helius_funding.parquet';
COPY (SELECT * FROM hc WHERE reason IS NOT NULL) TO 'data/intel/quarantine/helius_funding.parquet';

-- 4. gRPC launches
CREATE TEMP TABLE la_raw AS
  SELECT *, row_number() OVER (PARTITION BY sig ORDER BY recv_ms) k FROM read_parquet(getvariable('grpc') || '/launches/*.parquet');
CREATE TEMP TABLE la AS SELECT *, coalesce(TRY_CAST(recv_ms AS BIGINT), TRY_CAST(block_time AS BIGINT) * 1000) ms, CASE
    WHEN NOT sig_ok(sig) THEN 'bad signature'
    WHEN NOT addr_ok(mint) OR NOT addr_ok(creator) OR NOT addr_ok(fee_payer) THEN 'bad address'
    WHEN NOT ms_ok(coalesce(TRY_CAST(recv_ms AS BIGINT), TRY_CAST(block_time AS BIGINT) * 1000)) THEN 'bad time'
    WHEN k > 1 THEN 'duplicate'
  END reason FROM la_raw;
COPY (SELECT sig, ms, mint, creator, fee_payer FROM la WHERE reason IS NULL) TO 'data/intel/clean/grpc_launches.parquet';
COPY (SELECT * EXCLUDE (k) FROM la WHERE reason IS NOT NULL) TO 'data/intel/quarantine/grpc_launches.parquet';

-- 5. gRPC transfers (first SOL into a wallet, from a non-hub sender: <= 50 recipients, tuned 13 Dec)
CREATE TEMP TABLE x AS SELECT "from" f, "to" t, TRY_CAST(recv_ms AS BIGINT) ms FROM read_parquet(getvariable('grpc') || '/xfer_index/*.parquet');
CREATE TEMP TABLE xq AS SELECT *, CASE WHEN NOT addr_ok(f) OR NOT addr_ok(t) THEN 'bad address' WHEN f = t THEN 'sends to itself' WHEN NOT ms_ok(ms) THEN 'bad time' END reason FROM x;
CREATE TEMP TABLE deg AS SELECT f, count(DISTINCT t) d FROM xq WHERE reason IS NULL GROUP BY 1;
COPY (SELECT f funder, t child, ms FROM (SELECT xq.f, xq.t, xq.ms, row_number() OVER (PARTITION BY xq.t ORDER BY xq.ms) k FROM xq JOIN deg USING (f) WHERE xq.reason IS NULL AND deg.d <= 50) WHERE k = 1)
  TO 'data/intel/clean/grpc_first_funding.parquet';
COPY (SELECT f, t, ms, reason FROM xq WHERE reason IS NOT NULL) TO 'data/intel/quarantine/grpc_transfers.parquet';

-- 6. Coin results (from all gRPC trades); a coin must have been launched, and only once
CREATE TEMP TABLE cr AS SELECT c.*, row_number() OVER (PARTITION BY c.mint ORDER BY c.create_ms) k FROM read_csv('data/intel/entity/coin_results.tsv', delim='\t', header=true) c;
CREATE TEMP TABLE crq AS SELECT *, CASE
    WHEN NOT addr_ok(mint) OR NOT addr_ok(creator) THEN 'bad address'
    WHEN mint NOT IN (SELECT mint FROM la WHERE reason IS NULL) THEN 'no launch row'
    WHEN ath_x IS NOT NULL AND (ath_x < 0 OR ath_x > 100000) THEN 'impossible ATH'
    WHEN k > 1 THEN 'duplicate'
  END reason FROM cr;
COPY (SELECT * EXCLUDE (k, reason) FROM crq WHERE reason IS NULL) TO 'data/intel/clean/coin_results.parquet';
COPY (SELECT * EXCLUDE (k) FROM crq WHERE reason IS NOT NULL) TO 'data/intel/quarantine/coin_results.parquet';

-- 7. Quality summary: rows in, clean, quarantined by reason
COPY (
  SELECT 'cryptohouse_creates' src, coalesce(reason, 'clean') status, count(*) n FROM ch GROUP BY ALL
  UNION ALL SELECT 'chain_funding', coalesce(reason, 'clean'), count(*) FROM ed GROUP BY ALL
  UNION ALL SELECT 'helius_funding', coalesce(reason, 'clean'), count(*) FROM hc GROUP BY ALL
  UNION ALL SELECT 'grpc_launches', coalesce(reason, 'clean'), count(*) FROM la GROUP BY ALL
  UNION ALL SELECT 'grpc_transfers', coalesce(reason, 'clean'), count(*) FROM xq GROUP BY ALL
  UNION ALL SELECT 'coin_results', coalesce(reason, 'clean'), count(*) FROM crq GROUP BY ALL
  ORDER BY 1, 2
) TO 'data/intel/clean/dq_summary.tsv' (DELIMITER '\t', HEADER true);

-- 8. Compare sources per hour: gRPC launches vs CryptoHouse creates (hours present in both pulls)
COPY (
  WITH g AS (SELECT ms // 3600000 h, count(*) n FROM la WHERE reason IS NULL GROUP BY 1),
       c AS (SELECT ms::BIGINT // 3600000 h, count(*) n FROM ch WHERE reason IS NULL GROUP BY 1)
  SELECT strftime(make_timestamp(c.h * 3600000000), '%Y-%m-%d %H:00') hour_utc, coalesce(g.n, 0) grpc, c.n cryptohouse,
         round(coalesce(g.n, 0) / c.n, 3) share,
         CASE WHEN g.n IS NULL THEN 'gRPC off' WHEN g.n < 0.9 * c.n THEN 'gRPC missed > 10%' ELSE 'ok' END flag
  FROM c LEFT JOIN g USING (h) ORDER BY c.h
) TO 'data/intel/clean/dq_hours.tsv' (DELIMITER '\t', HEADER true);
