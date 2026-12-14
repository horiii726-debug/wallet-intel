-- Quiet-coin record of the dev (owner 14 Dec 2026): "a creator who makes many rug / quiet coins must get a red flag,
-- not the same score". Quiet = had a result, did not reach 2x with curve >= 1 SOL, did not migrate, not a rug.
-- As-of: a coin's result is known 1 h after its create. Adds share of quiet coins (all, recency-weighted, last 5),
-- the current quiet streak, and a red flag (>= 10 results and >= 90 % quiet or rug).
CREATE TEMP TABLE wp AS SELECT wallet, person FROM read_csv('data/intel/ontology/wallet_person.tsv', delim='\t', header=true);
CREATE TEMP TABLE cr AS
  SELECT r.mint, r.create_ms, coalesce(wp.person, r.creator) person,
         CASE WHEN r.class = 'migrated' OR coalesce(r.liq_ath_x, 1) >= 2 THEN 'U' WHEN r.class = 'rug' THEN 'G' ELSE 'Q' END st
  FROM 'data/intel/clean/coin_results.parquet' r LEFT JOIN wp ON wp.wallet = r.creator
  WHERE r.class IN ('moon', 'migrated', 'rug', 'dead', 'flat');
CREATE TEMP TABLE tg AS SELECT key, ms, person FROM read_csv('data/intel/entity/ml2_sniper.tsv', delim='\t', header=true, nullstr='');
CREATE TEMP TABLE q AS
  SELECT tg.key, count(r.mint) q_res,
    avg((r.st = 'Q')::INT) q_share, avg((r.st <> 'U')::INT) q_or_rug_share,
    sum(exp(-(tg.ms - r.create_ms) / 21600000.0) * (r.st = 'Q')::INT) / nullif(sum(exp(-(tg.ms - r.create_ms) / 21600000.0)), 0) q_share_recent
  FROM tg LEFT JOIN cr r ON r.person = tg.person AND r.create_ms + 3600000 <= tg.ms GROUP BY tg.key;
CREATE TEMP TABLE l5 AS SELECT key, avg((st = 'Q')::INT) q_last5 FROM (
  SELECT tg.key, r.st, row_number() OVER (PARTITION BY tg.key ORDER BY r.create_ms DESC) k
  FROM tg JOIN cr r ON r.person = tg.person AND r.create_ms + 3600000 <= tg.ms) WHERE k <= 5 GROUP BY key;
COPY (
  SELECT s.*, q.q_res, q.q_share, q.q_or_rug_share, q.q_share_recent, l5.q_last5,
         (coalesce(q.q_res, 0) >= 10 AND q.q_or_rug_share >= 0.9)::INT q_red_flag
  FROM read_csv('data/intel/entity/ml2_sniper.tsv', delim='\t', header=true, nullstr='') s
  LEFT JOIN q USING (key) LEFT JOIN l5 USING (key) ORDER BY s.ms
) TO 'data/intel/entity/ml2_sepi.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
SELECT count(*) coins, sum(q_red_flag) red_flag_coins,
  round(100 * avg(y) FILTER (WHERE q_red_flag = 1), 1) up2_pct_red, round(100 * avg(yrug) FILTER (WHERE q_red_flag = 1), 1) rug_pct_red,
  round(100 * avg(y) FILTER (WHERE q_red_flag = 0), 1) up2_pct_other
FROM read_csv('data/intel/entity/ml2_sepi.tsv', delim='\t', header=true, nullstr='');
