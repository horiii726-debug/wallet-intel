-- Rise patterns (owner 14 Dec 2026): which launch characteristics separate coins that rise from rugs.
-- Sums over no trades are 0 (not missing); no trade in the first 10 s = price unchanged (1.0x), so no feature is NULL.
-- Input: data/intel/entity/launch_features2.parquet (one row per coin with a decided result, gRPC trades).
-- Per band: medians. Per feature: AUC of the feature alone (rank test), for "rises >= 5x" vs every other coin and
-- for "rise >= 5x" vs "rug" only. AUC 0.5 = no signal; above 0.5 = higher value means the rising side.
-- "when known": the second the feature can be read (0 s, 10 s, 60 s); "whole life" features are description only.
CREATE TEMP TABLE lf AS SELECT * REPLACE (coalesce(dev_buy_sol, 0) AS dev_buy_sol, coalesce(b0_sol, 0) AS b0_sol, coalesce(b0_linked_sol, 0) AS b0_linked_sol, coalesce(buy_sol_10s, 0) AS buy_sol_10s, coalesce(sell_sol_10s, 0) AS sell_sol_10s, coalesce(buy_sol_60s, 0) AS buy_sol_60s, coalesce(dev_sell_sol_60s, 0) AS dev_sell_sol_60s, coalesce(max_x_10s, 1) AS max_x_10s, coalesce(last_x_10s, 1) AS last_x_10s),
  CASE WHEN class = 'migrated' THEN 'h migrated'
       WHEN liq_ath >= 50 THEN 'g 50x+' WHEN liq_ath >= 20 THEN 'f 20-50x' WHEN liq_ath >= 10 THEN 'e 10-20x'
       WHEN liq_ath >= 5 THEN 'd 5-10x' WHEN liq_ath >= 2 THEN 'c 2-5x'
       WHEN class = 'rug' THEN 'a rug' ELSE 'b flat/dead' END band,
  (liq_ath >= 5)::INT up5, (class = 'rug')::INT rug
FROM 'data/intel/entity/launch_features2.parquet';

.mode markdown
SELECT band, count(*) coins,
  round(median(dev_buy_sol), 2) dev_buy, round(median(b0_buyers), 0) b0_buyers, round(median(b0_sol), 2) b0_sol,
  round(median(buyers_10s), 0) buyers10, round(median(buy_sol_10s), 2) sol_in10, round(median(sell_sol_10s), 2) sol_out10,
  round(median(max_x_10s), 2) max_x10, round(median(last_x_10s), 2) last_x10,
  round(median(buyers_60s), 0) buyers60, round(median(buy_sol_60s), 2) sol_in60,
  round(100.0 * avg((dev_sell_sol_60s > 0)::INT), 0) dev_sold60_pct,
  round(median(dev_first_sell_s), 0) dev_first_sell_s, round(100.0 * avg((dev_rebuys > 0)::INT), 0) rebuy_pct
FROM lf GROUP BY band ORDER BY band;

CREATE TEMP TABLE long AS
  UNPIVOT (SELECT mint, up5, rug, dev_buy_sol, b0_buyers::DOUBLE b0_buyers, b0_sol, b0_linked_buyers::DOUBLE b0_linked_buyers,
                  buyers_10s::DOUBLE buyers_10s, buy_sol_10s, sell_sol_10s, max_x_10s, last_x_10s,
                  buyers_60s::DOUBLE buyers_60s, buy_sol_60s, linked_buyers_60s::DOUBLE linked_buyers_60s, dev_sell_sol_60s
           FROM lf)
  ON COLUMNS(* EXCLUDE (mint, up5, rug)) INTO NAME feature VALUE v;
CREATE TEMP TABLE rk AS SELECT feature, up5, rug, v,
  rank() OVER (PARTITION BY feature ORDER BY coalesce(v, -1e9)) + (count(*) OVER (PARTITION BY feature, coalesce(v, -1e9)) - 1) / 2.0 r_all,
  CASE WHEN up5 = 1 OR rug = 1 THEN rank() OVER (PARTITION BY feature, (up5 = 1 OR rug = 1) ORDER BY coalesce(v, -1e9))
       + (count(*) OVER (PARTITION BY feature, (up5 = 1 OR rug = 1), coalesce(v, -1e9)) - 1) / 2.0 END r_ur
FROM long;
SELECT feature,
  CASE WHEN feature IN ('dev_buy_sol', 'b0_buyers', 'b0_sol', 'b0_linked_buyers') THEN '0 s'
       WHEN feature IN ('buyers_10s', 'buy_sol_10s', 'sell_sol_10s', 'max_x_10s', 'last_x_10s') THEN '10 s' ELSE '60 s' END when_known,
  round((sum(r_all) FILTER (WHERE up5 = 1) - sum(up5) * (sum(up5) + 1) / 2.0) / (sum(up5) * (count(*) - sum(up5))), 3) auc_up5_vs_all,
  round((sum(r_ur) FILTER (WHERE up5 = 1) - sum(up5) * (sum(up5) + 1) / 2.0) / (sum(up5) * (count(*) FILTER (WHERE up5 = 1 OR rug = 1) - sum(up5))), 3) auc_up5_vs_rug
FROM rk GROUP BY feature ORDER BY when_known, abs(auc_up5_vs_rug - 0.5) DESC;

-- Dev track record (ontology person, as-of the create) per band. Coins without a dev history count in "no_history".
CREATE TEMP TABLE dh AS SELECT * FROM read_csv('data/intel/entity/ml2r_rise.tsv', delim='\t', header=true, nullstr=['', '-']);
SELECT lf.band, count(*) coins,
  round(100.0 * avg((coalesce(dh.person_coins, 0) = 0)::INT), 0) no_history_pct,
  round(median(dh.person_coins) FILTER (WHERE dh.person_coins > 0), 0) dev_coins_med,
  round(100.0 * median(dh.person_rug_share), 0) dev_rug_pct_med,
  round(100.0 * median(dh.person_good_share), 0) dev_good_pct_med,
  round(median(dh.dev_sell_med_s), 0) dev_sell_s_med,
  round(median(dh.ath_best), 1) dev_best_ath_med
FROM lf LEFT JOIN dh ON dh.key = lf.mint GROUP BY lf.band ORDER BY lf.band;
