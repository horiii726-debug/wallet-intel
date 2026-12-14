-- Per-coin results from every gRPC trade (Pump curve), one row per coin we saw launch.
-- Run from wallet_intel/: tools/duckdb/duckdb.exe -c ".read tools/entity/coin_results.sql"
-- entry   = first trade price in the create slot (our block-0 buy), else the first trade
-- ath_x   = highest trade price / entry; liq_ath_x = same, only trades with >= 1 SOL curve liquidity
-- last_x  = last trade price / entry; dev_sell_s = creator's first sell, seconds after create
-- watched_s = seconds the capture kept running after the create (censoring: short = unknown)
-- class: migrated / moon (liq_ath >= 2) / rug (dev sold < 300 s and last < 0.5) / dead (last < 0.5) / flat; unknown if watched < 3600 s and not migrated
CREATE TEMP TABLE la AS
  SELECT mint, creator, TRY_CAST(slot AS BIGINT) cslot,
         coalesce(TRY_CAST(recv_ms AS BIGINT), TRY_CAST(block_time AS BIGINT)*1000) cms
  FROM 'data/grpc_helius_12dec/grpc_duckdb_parquet/launches/*.parquet';
CREATE TEMP TABLE tr AS
  SELECT t.mint, TRY_CAST(t.slot AS BIGINT) slot, TRY_CAST(t.tx_index AS BIGINT) txi, TRY_CAST(t.recv_ms AS BIGINT) ms,
         t."user" u, t.is_buy = 'true' buy,
         TRY_CAST(t.price_num AS DOUBLE) / NULLIF(TRY_CAST(t.price_den AS DOUBLE), 0) px,
         TRY_CAST(t.liq_lamports AS DOUBLE) / 1e9 liq, TRY_CAST(t.quote_amount AS DOUBLE) / 1e9 sol
  FROM 'data/grpc_helius_12dec/grpc_duckdb_parquet/trades/*.parquet' t
  WHERE t.venue = 'curve' AND t.mint IN (SELECT mint FROM la);
CREATE TEMP TABLE en AS
  SELECT tr.mint, arg_min(px, slot * 100000 + txi) FILTER (WHERE slot = la.cslot) e0, arg_min(px, slot * 100000 + txi) e1
  FROM tr JOIN la USING (mint) WHERE px > 0 GROUP BY 1;
CREATE TEMP TABLE ev AS
  SELECT ms FROM tr UNION ALL SELECT cms FROM la WHERE cms IS NOT NULL;
CREATE TEMP TABLE seg AS
  WITH g AS (SELECT ms, ms - lag(ms) OVER (ORDER BY ms) d, lead(ms) OVER (ORDER BY ms) n FROM ev),
       st AS (SELECT ms s, row_number() OVER (ORDER BY ms) i FROM g WHERE d IS NULL OR d > 120000),
       nd AS (SELECT ms e, row_number() OVER (ORDER BY ms) i FROM g WHERE n IS NULL OR n - ms > 120000)
  SELECT s, e FROM st JOIN nd USING (i);
CREATE TEMP TABLE mg AS
  SELECT mint, min(TRY_CAST(recv_ms AS BIGINT)) mms FROM 'data/grpc_helius_12dec/grpc_duckdb_parquet/migrations/*.parquet'
  WHERE event = 'CompleteEvent' GROUP BY 1;
CREATE TEMP TABLE agg AS
  SELECT tr.mint, count(*) n_trades, sum(sol) volume_sol, max(px) pmax, max(px) FILTER (WHERE liq >= 1) pmax_liq,
         arg_max(px, slot * 100000 + txi) plast, arg_max(ms, px) ms_ath, max(liq) max_liq,
         min(ms) FILTER (WHERE NOT buy AND u = la.creator) dev_sell_ms
  FROM tr JOIN la USING (mint) GROUP BY 1;
CREATE TEMP TABLE coin_results AS
  SELECT la.mint, la.creator, la.cms create_ms, coalesce(en.e0, en.e1) entry, en.e0 IS NOT NULL entry_block0,
         a.n_trades, round(a.volume_sol, 3) volume_sol, round(a.max_liq, 3) max_liq,
         round(a.pmax / coalesce(en.e0, en.e1), 3) ath_x, round(a.pmax_liq / coalesce(en.e0, en.e1), 3) liq_ath_x,
         round(a.plast / coalesce(en.e0, en.e1), 3) last_x, round((a.ms_ath - la.cms) / 1000.0, 1) ath_s,
         round((a.dev_sell_ms - la.cms) / 1000.0, 1) dev_sell_s,
         mg.mms IS NOT NULL migrated, round((mg.mms - la.cms) / 1000.0, 1) migrate_s,
         round(((SELECT e FROM seg WHERE la.cms BETWEEN s AND e) - la.cms) / 1000.0, 0) watched_s
  FROM la LEFT JOIN en USING (mint) LEFT JOIN agg a USING (mint) LEFT JOIN mg USING (mint);
CREATE TEMP TABLE coin_results2 AS
  SELECT *, CASE
    WHEN migrated THEN 'migrated'
    WHEN entry IS NULL THEN 'no_trades'
    WHEN coalesce(liq_ath_x, 0) >= 2 THEN 'moon'
    WHEN coalesce(watched_s, 0) < 3600 THEN 'unknown'
    WHEN dev_sell_s IS NOT NULL AND dev_sell_s < 300 AND last_x < 0.5 THEN 'rug'
    WHEN last_x < 0.5 THEN 'dead'
    ELSE 'flat' END class
  FROM coin_results;
