-- Deep dev record for ML-2 "worth keeping in RAM" (owner 14 Dec 2026). Fixes and additions to the old record:
-- 1. ATH / "rose" only count while the curve holds >= 1 SOL (liq_ath_x), so a price jump on an empty curve is not
--    a fake 3x; liquidity reached (max_liq) is its own feature.
-- 2. Seven days instead of 1.5: every create of the dev's ontology person since 4 Dec (gRPC + CryptoHouse) and every
--    migration (gRPC + CryptoHouse CompleteEvent), each known from its own time (create ms / migration ms).
-- 3. Recency: results weighted by exp(-age / 6 h); last 5 results; activity in the last 1 h / 24 h.
-- As-of rule: a coin result is known 1 h after its create; a create / migration from its own timestamp.
CREATE TEMP TABLE wp AS SELECT wallet, person FROM read_csv('data/intel/ontology/wallet_person.tsv', delim='\t', header=true);
CREATE TEMP TABLE ac AS
  SELECT c.mint, min(c.ms) ms, coalesce(any_value(wp.person), any_value(c.creator)) person
  FROM 'data/intel/entity/all_creates.parquet' c LEFT JOIN wp ON wp.wallet = c.creator WHERE c.ms IS NOT NULL GROUP BY c.mint;
CREATE TEMP TABLE mg AS SELECT mint, min(ms) mms FROM (
  SELECT mint, TRY_CAST(recv_ms AS BIGINT) ms FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/migrations/*.parquet' WHERE event = 'CompleteEvent'
  UNION ALL SELECT column2, column1::BIGINT FROM read_csv('data/intel/cryptohouse/complete/*.tsv', delim='\t', header=false, columns={'column0':'VARCHAR','column1':'BIGINT','column2':'VARCHAR','column3':'VARCHAR'})
) WHERE ms IS NOT NULL GROUP BY 1;
CREATE TEMP TABLE cr AS SELECT r.*, ac.person FROM 'data/intel/clean/coin_results.parquet' r JOIN ac USING (mint)
  WHERE r.class IN ('moon', 'migrated', 'rug', 'dead', 'flat');
CREATE TEMP TABLE tg AS SELECT t.key mint, t.ms, ac.person FROM read_csv('data/intel/entity/ml2_layak.tsv', delim='\t', header=true, nullstr='') t JOIN ac ON ac.mint = t.key;
-- A: every create and migration of the person (7 days)
CREATE TEMP TABLE fa AS
  SELECT tg.mint, count(p.mint) d_all_coins,
         count(p.mint) FILTER (WHERE p.ms >= tg.ms - 3600000) d_coins_1h,
         count(p.mint) FILTER (WHERE p.ms >= tg.ms - 86400000) d_coins_24h,
         count(mg.mint) FILTER (WHERE mg.mms < tg.ms) d_all_migrated
  FROM tg LEFT JOIN ac p ON p.person = tg.person AND p.ms < tg.ms LEFT JOIN mg ON mg.mint = p.mint GROUP BY tg.mint;
-- B: results with liquidity (known 1 h after create)
CREATE TEMP TABLE fb AS
  SELECT tg.mint, count(r.mint) d_res,
    avg((coalesce(r.liq_ath_x, 1) >= 2 OR r.class = 'migrated')::INT) d_up2_liq,
    avg((coalesce(r.liq_ath_x, 1) >= 5 OR r.class = 'migrated')::INT) d_up5_liq,
    avg((coalesce(r.liq_ath_x, 1) >= 10)::INT) d_up10_liq,
    avg((r.class = 'rug')::INT) d_rug, avg((r.class = 'migrated')::INT) d_mig_res,
    median(coalesce(r.liq_ath_x, 1)) d_liqath_med, max(coalesce(r.liq_ath_x, 1)) d_liqath_max,
    median(r.max_liq) d_maxliq_med, max(r.max_liq) d_maxliq_max, avg(r.volume_sol) d_vol_mean,
    median(r.dev_sell_s) d_sell_med, avg(r.dev_sell_s) d_sell_mean, avg((r.dev_sell_s < 30)::INT) d_sell_lt30,
    median(r.ath_s) FILTER (WHERE coalesce(r.liq_ath_x, 1) >= 2) d_ath_s_med,
    sum(exp(-(tg.ms - r.create_ms) / 21600000.0) * (coalesce(r.liq_ath_x, 1) >= 2 OR r.class = 'migrated')::INT)
      / nullif(sum(exp(-(tg.ms - r.create_ms) / 21600000.0)), 0) d_up2_recent,
    sum(exp(-(tg.ms - r.create_ms) / 21600000.0) * (r.class = 'rug')::INT)
      / nullif(sum(exp(-(tg.ms - r.create_ms) / 21600000.0)), 0) d_rug_recent
  FROM tg LEFT JOIN cr r ON r.person = tg.person AND r.create_ms + 3600000 <= tg.ms GROUP BY tg.mint;
CREATE TEMP TABLE l5 AS
  SELECT mint, avg(up) d_last5_up, avg(rg) d_last5_rug FROM (
    SELECT tg.mint, (coalesce(r.liq_ath_x, 1) >= 2 OR r.class = 'migrated')::INT up, (r.class = 'rug')::INT rg,
           row_number() OVER (PARTITION BY tg.mint ORDER BY r.create_ms DESC) k
    FROM tg JOIN cr r ON r.person = tg.person AND r.create_ms + 3600000 <= tg.ms) WHERE k <= 5 GROUP BY mint;
COPY (
  SELECT t.*, fa.* EXCLUDE (mint), fb.* EXCLUDE (mint), l5.* EXCLUDE (mint),
         fa.d_all_migrated / nullif(fa.d_all_coins, 0) d_mig_share_7d
  FROM read_csv('data/intel/entity/ml2_layak.tsv', delim='\t', header=true, nullstr='') t
  LEFT JOIN fa ON fa.mint = t.key LEFT JOIN fb ON fb.mint = t.key LEFT JOIN l5 ON l5.mint = t.key ORDER BY t.ms
) TO 'data/intel/entity/ml2_layak_deep.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
SELECT count(*) coins, round(avg(d_all_coins), 1) avg_dev_coins_7d, round(avg(d_res), 1) avg_dev_results,
       sum((d_all_migrated > 0)::INT) coins_whose_dev_migrated_before
FROM read_csv('data/intel/entity/ml2_layak_deep.tsv', delim='\t', header=true, nullstr='');
