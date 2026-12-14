-- Stage 6, ML-2 (owner 14 Dec 2026): split-conformal "only act when sure" test for the pre-launch rug model.
-- Scores p = P(rug) for every coin come from wtrain (trained on the oldest 50 %, WTRAIN_APPLY on the whole table).
-- On the middle 20 % (calibration) pick the highest limit L such that coins with p < L rug at most ALPHA
-- (upper 95 % bound, so the promise holds with margin); then on the newest 30 % report how many coins pass
-- (coverage) and how many of them really rug. Coins above L are "not sure": the system skips them.
-- Usage: set variable file, e.g. SET VARIABLE scores = 'reports/intel/train/st6/rug_b.apply.tsv'
CREATE TEMP TABLE s AS
  SELECT t.ms, t.y, a.p FROM read_csv('data/intel/entity/ml2r_rug_b.tsv', delim='\t', header=true, nullstr='') t
  JOIN read_csv(getvariable('scores'), delim='\t', header=true) a ON a.key = t.key;
CREATE TEMP TABLE q AS SELECT quantile_disc(ms, 0.5) a, quantile_disc(ms, 0.7) b FROM s;
CREATE TEMP TABLE cal AS SELECT s.* FROM s, q WHERE s.ms >= q.a AND s.ms < q.b - 3600000;
CREATE TEMP TABLE tst AS SELECT s.* FROM s, q WHERE s.ms >= q.b;
CREATE TEMP TABLE lim AS
  SELECT alpha, max(L) L FROM (SELECT unnest([0.05, 0.10, 0.15]) alpha) a,
    (SELECT DISTINCT round(p, 3) L FROM cal) c
  WHERE (SELECT count(*) FROM cal WHERE p < c.L) >= 30
    AND (SELECT avg(y) + 1.96 * sqrt(avg(y) * (1 - avg(y)) / count(*)) FROM cal WHERE p < c.L) <= alpha
  GROUP BY alpha;
.mode markdown
SELECT alpha AS promised_max_rug, round(L, 3) AS limit_p,
  (SELECT count(*) FROM tst WHERE p < L) AS test_coins_bought,
  round(100.0 * (SELECT count(*) FROM tst WHERE p < L) / (SELECT count(*) FROM tst), 1) AS coverage_pct,
  round(100.0 * (SELECT avg(y) FROM tst WHERE p < L), 1) AS test_rug_pct,
  round(100.0 * (SELECT avg(y) FROM tst), 1) AS base_rug_pct
FROM lim ORDER BY alpha;
