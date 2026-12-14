-- RAM cards (14 Dec 2026): ML-2 is trained on coins, with ONLY features that are also known before the coin exists
-- (the person's history from the ontology), so the same model can score a wallet at transfer time.
-- Outputs (data/intel/entity/): ml2r_rise.tsv, ml2r_rug.tsv (training, per coin), ram_apply_ml2.tsv (candidates),
-- ml1_apply.tsv (candidates for ML-1, same columns as ml1_train.tsv), ram_candidates.parquet (row -> wallet, time).
CREATE TEMP TABLE g AS SELECT * FROM read_csv('data/intel/entity/dev_all_good.tsv', delim='\t', header=true, all_varchar=true);
CREATE TEMP TABLE rg AS SELECT mint, entity_good AS rug_n, entity_known AS rug_known FROM read_csv('data/intel/entity/dev_all_rug.tsv', delim='\t', header=true, all_varchar=true);
CREATE TEMP TABLE c AS SELECT * FROM 'data/intel/clean/coin_results.parquet';
CREATE TEMP TABLE pp AS SELECT * FROM 'data/intel/entity/dev_prior_pattern.parquet';

CREATE TEMP TABLE coins AS
  SELECT g.mint AS key, g.ms::BIGINT AS ms, c.class,
         g.wallet_prior::INT AS wallet_creates_prior, g.entity_prior::INT AS person_coins, g.entity_size::INT AS person_wallets,
         g.entity_known::INT AS person_results,
         CASE WHEN g.entity_known::INT > 0 THEN g.entity_good::DOUBLE / g.entity_known::INT END AS person_good_share,
         CASE WHEN rg.rug_known::INT > 0 THEN rg.rug_n::DOUBLE / rg.rug_known::INT END AS person_rug_share,
         (g.ms::BIGINT - TRY_CAST(g.entity_last_ms AS BIGINT)) / 60000.0 AS person_gap_min,
         pp.p_dev_sell_med_s AS dev_sell_med_s, pp.p_dev_sell_lt60_share AS dev_sell_lt60_share,
         pp.p_ath_med AS ath_med, pp.p_ath_best AS ath_best
  FROM g JOIN c USING (mint) JOIN rg USING (mint) LEFT JOIN pp USING (mint)
  WHERE c.class IN ('moon', 'migrated', 'rug', 'dead', 'flat');
COPY (SELECT key, ms, (class IN ('moon', 'migrated'))::INT AS y, * EXCLUDE (key, ms, class) FROM coins) TO 'data/intel/entity/ml2r_rise.tsv' (DELIMITER '\t', HEADER true);
COPY (SELECT key, ms, (class = 'rug')::INT AS y, * EXCLUDE (key, ms, class) FROM coins) TO 'data/intel/entity/ml2r_rug.tsv' (DELIMITER '\t', HEADER true);

-- candidates: every scored transfer in the newest 30 % (ML-1 test part), the recipient = the wallet that would go to RAM
CREATE TEMP TABLE r AS SELECT * FROM 'data/intel/entity/ml1_eval_feat2_rows.parquet' WHERE ms >= 1797015364163;
CREATE TEMP TABLE qg AS SELECT * FROM read_csv('data/intel/entity/dev_all_good.tsv.queries', delim='\t', header=true, nullstr='-');
CREATE TEMP TABLE qr AS SELECT row, r_person_good AS r_rug_n, r_person_known AS r_rug_known FROM read_csv('data/intel/entity/dev_all_rug.tsv.queries', delim='\t', header=true, nullstr='-');
CREATE TEMP TABLE lf AS SELECT * FROM 'data/intel/entity/ml1_labels_fixed.parquet';
CREATE TEMP TABLE hist AS SELECT g."group" AS grp, g.ms::BIGINT AS ms, c.class, c.ath_x, c.dev_sell_s FROM g LEFT JOIN c USING (mint);
CREATE TEMP TABLE cand AS
  SELECT r.row, r.ms, r.t AS wallet, r.f AS sender, r.p AS p_old, lf.y_fixed, lf.r_prior_all, lf.r_last1h_all, lf.gap_min_all,
         lf.s_chain_kids, r.s_kids AS s_kids_offline_helius, qg.*, qr.r_rug_n, qr.r_rug_known
  FROM r JOIN lf USING (row) JOIN qg USING (row) LEFT JOIN qr USING (row);
CREATE TEMP TABLE cpat AS
  SELECT cand.row,
         median(h.dev_sell_s) AS dev_sell_med_s,
         avg((h.dev_sell_s < 60)::INT) FILTER (WHERE h.class IN ('moon','migrated','rug','dead','flat')) AS dev_sell_lt60_share,
         median(h.ath_x) AS ath_med, max(h.ath_x) AS ath_best
  FROM cand LEFT JOIN hist h ON h.grp = cand.r_group AND h.ms < cand.ms - 3600000
  GROUP BY cand.row;
CREATE TEMP TABLE cf AS SELECT cand.*, cpat.* EXCLUDE (row) FROM cand JOIN cpat USING (row);
COPY (SELECT row, ms, wallet, sender, p_old, y_fixed, r_prior_all, r_person_creates, r_person_known, r_person_good, r_rug_n, r_rug_known, r_person_size, (ms - r_person_last_ms) / 60000.0 AS r_person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best FROM cf) TO 'data/intel/entity/ram_candidates.parquet';
COPY (
  SELECT row AS key, r_prior_all AS wallet_creates_prior, r_person_creates AS person_coins, r_person_size AS person_wallets,
         r_person_known AS person_results,
         CASE WHEN r_person_known > 0 THEN r_person_good / r_person_known END AS person_good_share,
         CASE WHEN r_rug_known > 0 THEN r_rug_n / r_rug_known END AS person_rug_share,
         (ms - r_person_last_ms) / 60000.0 AS person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best
  FROM cf
) TO 'data/intel/entity/ram_apply_ml2.tsv' (DELIMITER '\t', HEADER true);
-- ML-1 apply file: the same feature columns as ml1_train.tsv (train_tables.sql), key = row, newest 30 % only
CREATE TEMP TABLE sc AS SELECT "from" f, "to" t, recv_ms::BIGINT ms, TRY_CAST(lamports AS DOUBLE) / 1e9 sol FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/ml_scores/*.parquet';
COPY (
  SELECT r.row AS key, r.ms, lf.y_fixed::INT AS y, r.p AS p_old,
         (SELECT max(sol) FROM sc WHERE sc.f = r.f AND sc.t = r.t AND sc.ms = r.ms) AS sol,
         lf.r_prior_all, lf.r_last1h_all, lf.gap_min_all, lf.s_chain_kids, r.s_kids AS s_kids_offline_helius,
         qg.r_person_creates, (r.ms - qg.r_person_last_ms) / 60000.0 AS r_person_gap_min, qg.r_person_size,
         qg.s_person_creates, (r.ms - qg.s_person_last_ms) / 60000.0 AS s_person_gap_min, qg.s_person_size,
         qg.r_person_good, qg.r_person_known, qr.r_rug_n AS r_person_rug,
         CASE WHEN qg.r_person_known > 0 THEN qg.r_person_good / qg.r_person_known END AS r_person_good_share,
         CASE WHEN qr.r_rug_known > 0 THEN qr.r_rug_n / qr.r_rug_known END AS r_person_rug_share,
         ((r.ms // 3600000) % 24) AS hour_utc
  FROM r JOIN lf USING (row) LEFT JOIN qg USING (row) LEFT JOIN qr USING (row)
) TO 'data/intel/entity/ml1_apply.tsv' (DELIMITER '\t', HEADER true);
