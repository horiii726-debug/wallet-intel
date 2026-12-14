-- Hierarchical (within-dev) features for the sniper model (owner 14 Dec 2026). We buy IN block 0, so at our buy we know
-- the dev's record and the create transaction (the dev's initial buy), NOT the other block-0 buyers.
-- Finding: 75 % of risers come from devs whose other coins fail, and inside one dev the record is the same for
-- every coin; the coin-level difference is the dev's buy vs its own habit (risers 1.70 SOL, failures 0.87 SOL).
-- So: the dev's usual buy (median of its previous 20 coins), this buy relative to it, fresh wallet, and the gap /
-- hour relative to the dev's habit. Labels from the block-0 (dev) price: up2 / up5 / up10 with curve >= 1 SOL.
CREATE TEMP TABLE t AS SELECT f.*, lf.liq_ath, lf.class FROM read_csv('data/intel/entity/ml2_full.tsv', delim='\t', header=true, nullstr='') f
  JOIN 'data/intel/entity/launch_features2.parquet' lf ON lf.mint = f.key;
CREATE TEMP TABLE h AS SELECT *,
  median(dev_buy_sol) OVER w20 dev_buy_usual,
  avg(person_gap_min) OVER w20 gap_usual,
  count(*) OVER w20 n_prev_seen
  FROM t WINDOW w20 AS (PARTITION BY person ORDER BY ms ROWS BETWEEN 20 PRECEDING AND 1 PRECEDING);
COPY (
  SELECT key, ms, (class = 'migrated' OR coalesce(liq_ath, 1) >= 2)::INT y,
    (class = 'migrated' OR coalesce(liq_ath, 1) >= 5)::INT y5, (coalesce(liq_ath, 1) >= 10)::INT y10, (class = 'rug')::INT yrug,
    person, h.* EXCLUDE (key, ms, y, person, liq_ath, class, y_rise2L, r_trail, r_hold),
    dev_buy_usual, ln((dev_buy_sol + 0.01) / (coalesce(dev_buy_usual, 0) + 0.01)) dev_buy_rel_log,
    (dev_buy_sol > coalesce(dev_buy_usual, 0) * 1.5)::INT dev_buy_above_habit,
    person_gap_min - gap_usual gap_vs_habit, n_prev_seen
  FROM h ORDER BY ms
) TO 'data/intel/entity/ml2_sniper.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
SELECT count(*) coins, round(100 * avg(y), 1) up2_pct, round(100 * avg(y5), 1) up5_pct, round(100 * avg(y10), 2) up10_pct,
  round(100 * avg(y) FILTER (WHERE dev_buy_above_habit = 1), 1) up2_when_buy_above_habit,
  round(100 * avg(y) FILTER (WHERE dev_buy_above_habit = 0), 1) up2_otherwise
FROM read_csv('data/intel/entity/ml2_sniper.tsv', delim='\t', header=true, nullstr='');
