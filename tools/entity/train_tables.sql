-- Retraining step C (14 Dec 2026): ML-1 and ML-2 tables, every feature as-of (entity runs on events_all.tsv).
-- ML-1 row = a scored transfer; y = recipient creates a coin within 1 h (fixed label, gRPC + CryptoHouse).
-- ML-2 row = a coin with a decided result (gRPC trades); y = good (sellable ATH >= 2x or migrated).
CREATE TEMP TABLE r AS SELECT * FROM 'data/intel/entity/ml1_eval_feat2_rows.parquet';
CREATE TEMP TABLE lf AS SELECT * FROM 'data/intel/entity/ml1_labels_fixed.parquet';
CREATE TEMP TABLE qg AS SELECT * FROM read_csv('data/intel/entity/dev_all_good.tsv.queries', delim='\t', header=true, nullstr='-');
CREATE TEMP TABLE qr AS SELECT row, r_person_good AS r_person_rug, r_person_known AS r_person_known_rug FROM read_csv('data/intel/entity/dev_all_rug.tsv.queries', delim='\t', header=true, nullstr='-');
CREATE TEMP TABLE sc AS SELECT "from" f, "to" t, recv_ms::BIGINT ms, TRY_CAST(lamports AS DOUBLE) / 1e9 sol FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/ml_scores/*.parquet';

COPY (
  SELECT r.ms, lf.y_fixed::INT AS y,
         r.p AS p_old,
         (SELECT max(sol) FROM sc WHERE sc.f = r.f AND sc.t = r.t AND sc.ms = r.ms) AS sol,
         lf.r_prior_all, lf.r_last1h_all, lf.gap_min_all, lf.s_chain_kids, r.s_kids AS s_kids_offline_helius,
         qg.r_person_creates, (r.ms - qg.r_person_last_ms) / 60000.0 AS r_person_gap_min, qg.r_person_size,
         qg.s_person_creates, (r.ms - qg.s_person_last_ms) / 60000.0 AS s_person_gap_min, qg.s_person_size,
         qg.r_person_good, qg.r_person_known, qr.r_person_rug,
         CASE WHEN qg.r_person_known > 0 THEN qg.r_person_good / qg.r_person_known END AS r_person_good_share,
         CASE WHEN qr.r_person_known_rug > 0 THEN qr.r_person_rug / qr.r_person_known_rug END AS r_person_rug_share,
         ((r.ms // 3600000) % 24) AS hour_utc
  FROM r JOIN lf USING (row) LEFT JOIN qg USING (row) LEFT JOIN qr USING (row)
) TO 'data/intel/entity/ml1_train.tsv' (DELIMITER '\t', HEADER true);

-- ML-2
CREATE TEMP TABLE g AS SELECT * FROM read_csv('data/intel/entity/dev_all_good.tsv', delim='\t', header=true, all_varchar=true);
CREATE TEMP TABLE rg AS SELECT mint, entity_good AS entity_rug, entity_known AS entity_known_rug, wallet_good AS wallet_rug, wallet_known AS wallet_known_rug FROM read_csv('data/intel/entity/dev_all_rug.tsv', delim='\t', header=true, all_varchar=true);
CREATE TEMP TABLE c AS SELECT * FROM 'data/intel/clean/coin_results.parquet' WHERE class IN ('moon', 'migrated', 'rug', 'dead', 'flat');
COPY (
  SELECT g.ms::BIGINT AS ms, (c.class IN ('moon', 'migrated'))::INT AS y,
         g.wallet_prior::INT wallet_prior, g.entity_prior::INT person_coins, g.entity_size::INT person_wallets,
         g.entity_known::INT person_results, g.entity_good::INT person_good, rg.entity_rug::INT person_rug, g.entity_migrated::INT person_migrated,
         CASE WHEN g.entity_known::INT > 0 THEN g.entity_good::DOUBLE / g.entity_known::INT END AS person_good_share,
         CASE WHEN rg.entity_known_rug::INT > 0 THEN rg.entity_rug::DOUBLE / rg.entity_known_rug::INT END AS person_rug_share,
         CASE WHEN g.entity_prior::INT > 0 THEN g.entity_migrated::DOUBLE / g.entity_prior::INT END AS person_migrated_share,
         CASE WHEN g.wallet_known::INT > 0 THEN g.wallet_good::DOUBLE / g.wallet_known::INT END AS wallet_good_share,
         (g.ms::BIGINT - TRY_CAST(g.entity_last_ms AS BIGINT)) / 60000.0 AS person_gap_min,
         (g.creator <> g.payer)::INT AS paid_by_other,
         ((g.ms::BIGINT // 3600000) % 24) AS hour_utc
  FROM g JOIN c USING (mint) JOIN rg USING (mint)
) TO 'data/intel/entity/ml2_train.tsv' (DELIMITER '\t', HEADER true);
