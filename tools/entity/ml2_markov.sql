-- ML-2 Markov test (owner 14 Dec 2026): is a dev's coin outcome a Markov chain (does the last result change the next)?
-- State per coin: R = rose (2x with liquidity, or migrated), G = rug, D = dead / flat. Person = ontology person.
-- As-of: a coin's result is known 1 h after its create, so a coin only sees earlier coins of the dev with
-- create + 1 h <= its own create. Features per coin: the dev's last known state, the streak length in that state,
-- and the dev's own transition shares from that state (Beta-smoothed toward the global matrix, worth 3 pairs).
CREATE TEMP TABLE c AS
  SELECT g.mint, g.person, l.create_ms ms,
         CASE WHEN l.class = 'migrated' OR l.liq_ath >= 2 THEN 'R' WHEN l.class = 'rug' THEN 'G' ELSE 'D' END s
  FROM (SELECT DISTINCT mint, person FROM read_csv('data/intel/entity/guard_stream.tsv', delim='\t', header=true)) g
  JOIN 'data/intel/entity/launch_features2.parquet' l USING (mint);
CREATE TEMP TABLE seq AS
  SELECT *, lag(s) OVER (PARTITION BY person ORDER BY ms) prev_s FROM c;
.mode markdown
-- 1) global transition matrix (oldest half only): does the previous state change the next?
SELECT prev_s AS from_state, count(*) pairs,
       round(100.0 * avg((s = 'R')::INT), 1) AS to_rise_pct,
       round(100.0 * avg((s = 'G')::INT), 1) AS to_rug_pct,
       round(100.0 * avg((s = 'D')::INT), 1) AS to_dead_pct
FROM seq WHERE prev_s IS NOT NULL AND ms < (SELECT quantile_disc(ms, 0.5) FROM c)
GROUP BY 1 ORDER BY 1;
CREATE TEMP TABLE gm AS
  SELECT prev_s, avg((s = 'R')::INT) pr, avg((s = 'G')::INT) pg FROM seq
  WHERE prev_s IS NOT NULL AND ms < (SELECT quantile_disc(ms, 0.5) FROM c) GROUP BY 1;
-- 2) per-coin as-of features
CREATE TEMP TABLE lastk AS
  SELECT t.mint, arg_max(p.s, p.ms) last_s, max(p.ms) last_ms
  FROM c t JOIN c p ON p.person = t.person AND p.ms + 3600000 <= t.ms GROUP BY t.mint;
CREATE TEMP TABLE streak AS
  SELECT t.mint, count(*) FILTER (WHERE p.ms > coalesce((SELECT max(q.ms) FROM c q WHERE q.person = t.person AND q.ms + 3600000 <= t.ms AND q.s <> lk.last_s), 0)) streak_n
  FROM c t JOIN lastk lk USING (mint) JOIN c p ON p.person = t.person AND p.ms + 3600000 <= t.ms GROUP BY t.mint;
CREATE TEMP TABLE tr AS
  SELECT t.mint, count(*) n_from, sum((q.s = 'R')::INT) n_r, sum((q.s = 'G')::INT) n_g
  FROM c t JOIN lastk lk USING (mint)
  JOIN seq q ON q.person = t.person AND q.ms + 3600000 <= t.ms AND q.prev_s = lk.last_s GROUP BY t.mint;
CREATE TEMP TABLE mk AS
  SELECT c.mint, CASE lk.last_s WHEN 'R' THEN 2 WHEN 'D' THEN 1 WHEN 'G' THEN 0 END mk_last_state,
         st.streak_n mk_streak, (c.ms - lk.last_ms) / 60000.0 mk_gap_min,
         (coalesce(tr.n_r, 0) + 3 * g.pr) / (coalesce(tr.n_from, 0) + 3) mk_p_rise_next,
         (coalesce(tr.n_g, 0) + 3 * g.pg) / (coalesce(tr.n_from, 0) + 3) mk_p_rug_next
  FROM c LEFT JOIN lastk lk USING (mint) LEFT JOIN streak st USING (mint) LEFT JOIN tr USING (mint)
  LEFT JOIN gm g ON g.prev_s = lk.last_s;
COPY (SELECT d.*, mk.* EXCLUDE (mint) FROM read_csv('data/intel/entity/ml2r_rise_d11.tsv', delim='\t', header=true, nullstr='') d LEFT JOIN mk ON mk.mint = d.key ORDER BY d.ms)
  TO 'data/intel/entity/ml2r_rise_mk.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
COPY (SELECT d.*, mk.* EXCLUDE (mint) FROM read_csv('data/intel/entity/ml2r_rug_d11.tsv', delim='\t', header=true, nullstr='') d LEFT JOIN mk ON mk.mint = d.key ORDER BY d.ms)
  TO 'data/intel/entity/ml2r_rug_mk.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
SELECT count(*) coins, count(mk_last_state) with_history FROM mk;
