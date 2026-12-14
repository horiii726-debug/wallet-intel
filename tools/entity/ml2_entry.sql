-- Block-0 entry model (owner 14 Dec 2026), after Gafarov arXiv 2610.39458 ("creator's initial buy" AUC 0.82,
-- + early snipers 0.88 for "curve reaches 20 SOL") and Marino et al. arXiv 2602.14860 (speed of SOL in).
-- One row per coin of 11 Dec (complete capture). Everything is known when OUR buy lands (after every block-0 trade):
-- the dev's track record (ontology, as-of), the Markov features, the dev's initial buy and the other block-0 buyers.
-- Labels: rise2 (2x with liquidity, or migrated), reach20 (curve real SOL >= 20 within 10 min), rug.
-- Dev reputation is also given with the paper's prior of 20 pseudo-coins (rep20).
CREATE TEMP TABLE mk AS SELECT * FROM read_csv('data/intel/entity/ml2r_rise_mk.tsv', delim='\t', header=true, nullstr='');
CREATE TEMP TABLE lf AS SELECT * FROM 'data/intel/entity/launch_features2.parquet';
CREATE TEMP TABLE liq AS SELECT mint, max(liq) max_liq FROM read_csv('data/intel/entity/guard_stream.tsv', delim='\t', header=true) GROUP BY 1;
-- PROSPECTIVE labels from OUR entry (after every block-0 trade), so block-0 buying cannot fill the label by itself:
-- y_rise2L = best price after block 0 (curve >= 1 SOL) >= 2 x our entry; y_reach20L = curve below 20 SOL at our entry
-- and >= 20 SOL later (else NULL: already there, not a prediction).
CREATE TEMP TABLE gs AS SELECT * FROM read_csv('data/intel/entity/guard_stream.tsv', delim='\t', header=true);
CREATE TEMP TABLE e0 AS SELECT mint, arg_max(x, dt_ms) FILTER (WHERE ds = 0) ex, arg_max(liq, dt_ms) FILTER (WHERE ds = 0) l0 FROM gs GROUP BY 1;
CREATE TEMP TABLE after AS SELECT gs.mint, max(gs.x) FILTER (WHERE gs.liq >= 1) mx, max(gs.liq) ml FROM gs WHERE gs.ds > 0 GROUP BY 1;
CREATE TEMP TABLE pl AS SELECT e0.mint, (coalesce(after.mx, 0) / e0.ex >= 2)::INT y_rise2L, (coalesce(after.mx, 0) / e0.ex >= 5)::INT y_up5L, (coalesce(after.mx, 0) / e0.ex >= 10)::INT y_up10L, ln(greatest(coalesce(after.mx, 0) / e0.ex, 0.01)) ln_maxL,
  CASE WHEN coalesce(e0.l0, 0) < 20 THEN (coalesce(after.ml, 0) >= 20)::INT END y_reach20L FROM e0 LEFT JOIN after USING (mint);
CREATE TEMP TABLE p0 AS SELECT avg(y) p FROM mk WHERE ms < (SELECT quantile_disc(ms, 0.5) FROM mk);
COPY (
  SELECT mk.key, mk.ms, (lf.class = 'migrated' OR lf.liq_ath >= 2)::INT y,
         (coalesce(liq.max_liq, 0) >= 20)::INT y_reach20, (lf.class = 'rug')::INT y_rug, pl.y_rise2L, pl.y_reach20L, pl.y_up5L, pl.y_up10L, pl.ln_maxL,
         mk.* EXCLUDE (key, ms, y),
         (coalesce(mk.person_good_share * mk.person_results, 0) + 20 * p0.p) / (coalesce(mk.person_results, 0) + 20) rep20,
         coalesce(lf.dev_buy_sol, 0) dev_buy_sol, coalesce(lf.b0_buyers, 0) b0_buyers, coalesce(lf.b0_sol, 0) b0_sol,
         coalesce(lf.b0_linked_buyers, 0) b0_linked_buyers, coalesce(lf.b0_linked_sol, 0) b0_linked_sol,
         ((mk.ms // 3600000) % 24) hour_utc
  FROM mk JOIN lf ON lf.mint = mk.key LEFT JOIN liq ON liq.mint = mk.key LEFT JOIN pl ON pl.mint = mk.key, p0
  ORDER BY mk.ms
) TO 'data/intel/entity/entry_b0.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
SELECT count(*) coins, round(100 * avg(y), 1) rise2_pct, round(100 * avg(y_reach20), 1) reach20_pct, round(100 * avg(y_rug), 1) rug_pct, round(100 * avg(y_rise2L), 1) rise2L_pct, round(100 * avg(y_up5L), 2) up5L_pct, round(100 * avg(y_up10L), 2) up10L_pct, round(100 * avg(y_reach20L), 1) reach20L_pct, count(y_reach20L) n_reach20L
FROM read_csv('data/intel/entity/entry_b0.tsv', delim='\t', header=true, nullstr='');
