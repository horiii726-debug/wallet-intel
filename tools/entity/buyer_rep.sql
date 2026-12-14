-- Block-0 buyer reputation (owner 14 Dec 2026; Gafarov arXiv 2610.39458: snipers' entry is the 2nd strongest signal).
-- For every early buy (first 10 s, not the dev) we know afterwards whether the price later reached >= 2x of that
-- buy price (curve >= 1 SOL). A buyer's record = its earlier early buys in coins created >= 1 h before (as-of).
-- Per coin, at OUR entry (after every block-0 trade), the block-0 buyers and their records.
CREATE TEMP TABLE lf AS SELECT mint, create_ms FROM 'data/intel/entity/launch_features2.parquet';
CREATE TEMP TABLE la AS SELECT mint, any_value(creator) creator, min(TRY_CAST(slot AS BIGINT)) cslot
  FROM 'data/grpc_helius_12dec/grpc_duckdb_parquet/launches/*.parquet' GROUP BY 1;
CREATE TEMP TABLE tr AS
  SELECT t.mint, TRY_CAST(t.slot AS BIGINT) slot, TRY_CAST(t.tx_index AS BIGINT) txi, TRY_CAST(t.recv_ms AS BIGINT) ms,
         t."user" u, t.is_buy = 'true' buy, TRY_CAST(t.price_num AS DOUBLE) / NULLIF(TRY_CAST(t.price_den AS DOUBLE), 0) px,
         TRY_CAST(t.liq_lamports AS DOUBLE) / 1e9 liq, TRY_CAST(t.quote_amount AS DOUBLE) / 1e9 sol
  FROM 'data/grpc_helius_12dec/grpc_duckdb_parquet/trades/*.parquet' t WHERE t.venue = 'curve';
CREATE TEMP TABLE tf AS
  SELECT tr.*, max(CASE WHEN liq >= 1 THEN px END) OVER (PARTITION BY mint ORDER BY slot, txi ROWS BETWEEN 1 FOLLOWING AND UNBOUNDED FOLLOWING) fut_max
  FROM tr WHERE px > 0;
CREATE TEMP TABLE eb AS
  SELECT tf.u, tf.mint, lf.create_ms cms, (coalesce(tf.fut_max, 0) / tf.px >= 2)::INT hit, tf.slot = la.cslot b0
  FROM tf JOIN lf USING (mint) JOIN la USING (mint)
  WHERE tf.buy AND tf.u <> la.creator AND tf.ms - lf.create_ms <= 10000;
-- buyer record stream: one event per (buyer, coin), known 1 h after that coin's create
CREATE TEMP TABLE be AS SELECT u, mint, cms + 3600000 known_ms, max(hit) hit FROM eb GROUP BY 1, 2, 3;
CREATE TEMP TABLE bc AS SELECT u, known_ms, sum(hit) OVER w hits, count(*) OVER w n
  FROM be WINDOW w AS (PARTITION BY u ORDER BY known_ms, mint ROWS UNBOUNDED PRECEDING);
-- block-0 buyers of each coin with their as-of record
CREATE TEMP TABLE b0 AS SELECT DISTINCT u, mint, cms FROM eb WHERE b0;
CREATE TEMP TABLE b0r AS SELECT b0.mint, b0.u, coalesce(bc.n, 0) n, coalesce(bc.hits, 0) hits
  FROM b0 ASOF LEFT JOIN bc ON bc.u = b0.u AND bc.known_ms <= b0.cms;
COPY (
  SELECT lf.mint key,
    count(b0r.u) s_b0_buyers,
    count(b0r.u) FILTER (WHERE n >= 3) s_b0_known,
    count(b0r.u) FILTER (WHERE n >= 200) s_b0_bots,
    avg((hits + 0.75) / (n + 5.0)) s_rep_mean,
    max((hits + 0.75) / (n + 5.0)) s_rep_max,
    count(b0r.u) FILTER (WHERE n >= 5 AND (hits + 0.75) / (n + 5.0) >= 0.3) s_good_snipers,
    sum(hits) s_hits_sum, sum(n) s_n_sum
  FROM lf LEFT JOIN b0r ON b0r.mint = lf.mint GROUP BY lf.mint
) TO 'data/intel/entity/buyer_rep.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
SELECT count(*) coins, sum((s_b0_known > 0)::INT) with_known_sniper, sum((s_good_snipers > 0)::INT) with_good_sniper
FROM read_csv('data/intel/entity/buyer_rep.tsv', delim='\t', header=true, nullstr='');
