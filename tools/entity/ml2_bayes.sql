-- Stage 6, ML-2 (owner 14 Dec 2026): Bayes-shrunk dev track record (A/B against the raw shares).
-- A dev with 1 rug in 2 coins is not "50 % rug": the share is pulled toward the average dev, more when the dev has
-- few results (Beta prior worth A coins: shrunk = (rugs + A x prior) / (results + A)). The prior comes from the
-- OLDEST half of the coins only. Also the Wilson 95 % lower bound (how sure we are the dev rugs at least this much).
-- Inputs: ml2r_rug.tsv / ml2r_rise.tsv (same features, different label). Outputs: ml2r_rug_b.tsv, ml2r_rise_b.tsv.
CREATE MACRO wilson_lo(p, n) AS CASE WHEN n > 0 THEN
  (p + 1.92 / n - 1.96 * sqrt(p * (1 - p) / n + 0.9604 / (n * n))) / (1 + 3.8416 / n) END;
CREATE TEMP TABLE t AS SELECT * FROM read_csv('data/intel/entity/ml2r_rug.tsv', delim='\t', header=true, nullstr=['', '-']);
CREATE TEMP TABLE pri AS
  SELECT sum(person_rug_share * person_results) / sum(person_results) p_rug,
         sum(person_good_share * person_results) / sum(person_results) p_good
  FROM t WHERE person_results > 0 AND ms < (SELECT quantile_disc(ms, 0.5) FROM t);
CREATE TEMP TABLE b AS
  SELECT key, (coalesce(person_rug_share * person_results, 0) + 5 * p_rug) / (coalesce(person_results, 0) + 5) rug_bayes,
         (coalesce(person_good_share * person_results, 0) + 5 * p_good) / (coalesce(person_results, 0) + 5) good_bayes,
         wilson_lo(person_rug_share, person_results) rug_wilson_lo,
         wilson_lo(person_good_share, person_results) good_wilson_lo
  FROM t, pri;
COPY (SELECT t.*, b.* EXCLUDE (key) FROM t JOIN b USING (key) ORDER BY ms)
  TO 'data/intel/entity/ml2r_rug_b.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
COPY (SELECT r.*, b.* EXCLUDE (key) FROM read_csv('data/intel/entity/ml2r_rise.tsv', delim='\t', header=true, nullstr=['', '-']) r JOIN b USING (key) ORDER BY ms)
  TO 'data/intel/entity/ml2r_rise_b.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
SELECT round(p_rug, 3) prior_rug, round(p_good, 3) prior_good FROM pri;
