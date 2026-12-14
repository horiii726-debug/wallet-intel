-- ML-1 for NEW wallets (owner 14 Dec 2026): one row per gRPC transfer A->B on 11 Dec where B has never created a coin
-- before the transfer (gRPC + CryptoHouse coin births since 4 Dec). y = B creates a coin within 1 h after the transfer.
-- Every feature is as-of the transfer time: only events strictly before the row's ms are counted (ASOF joins on
-- cumulative counts), so the model never sees the future. Funding links = gRPC transfers + CryptoHouse chained first
-- funding + gRPC first funding + Helius traces (the ontology FUNDED links).
-- Output: data/intel/entity/ml1n_train.tsv (columns: ms, y, f = sender kept as the group for the unseen-sender check).
SET threads TO 8;
CREATE TEMP TABLE x AS
  SELECT DISTINCT "from" f, "to" t, recv_ms::BIGINT ms, lamports::BIGINT lam
  FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/xfer_index/*.parquet'
  WHERE "from" <> "to";
CREATE TEMP TABLE c AS SELECT mint, min(ms) ms, any_value(creator) creator, any_value(payer) payer
  FROM 'data/intel/entity/all_creates.parquet' WHERE ms IS NOT NULL GROUP BY mint;
CREATE TEMP TABLE cfirst AS SELECT creator w, min(ms) ms FROM c GROUP BY 1;

-- funding links (ontology FUNDED), first time per pair
CREATE TEMP TABLE l AS SELECT f, kid, min(ms) ms FROM (
  SELECT f, t kid, ms FROM x
  UNION ALL SELECT funder, child, ms FROM 'data/intel/clean/chain_funding.parquet' WHERE ms IS NOT NULL
  UNION ALL SELECT funder, child, ms FROM 'data/intel/clean/grpc_first_funding.parquet' WHERE ms IS NOT NULL
  UNION ALL SELECT funder, recipient, ms FROM 'data/intel/clean/helius_funding.parquet' WHERE ms IS NOT NULL
) WHERE f IS NOT NULL AND kid IS NOT NULL AND f <> kid GROUP BY 1, 2;
COPY l TO 'data/intel/entity/fund_links.tsv' (DELIMITER '\t', HEADER true);

-- a funder "learns" that a kid created a coin at the kid's first create after the funding
CREATE TEMP TABLE kc AS
  SELECT l.f, min(c.ms) ev FROM l JOIN c ON c.creator = l.kid AND c.ms > l.ms GROUP BY l.f, l.kid;
CREATE TEMP TABLE kc_cum AS SELECT f, ev, row_number() OVER (PARTITION BY f ORDER BY ev) n FROM kc;
-- payer of other wallets' coins (payer watch), and own coins
CREATE TEMP TABLE pay_cum AS SELECT payer w, ms, row_number() OVER (PARTITION BY payer ORDER BY ms) n FROM c WHERE payer <> creator;
CREATE TEMP TABLE own_cum AS SELECT creator w, ms, row_number() OVER (PARTITION BY creator ORDER BY ms) n FROM c;
-- transfer activity per address
CREATE TEMP TABLE in_cum AS SELECT t w, ms, row_number() OVER (PARTITION BY t ORDER BY ms) n FROM x;
CREATE TEMP TABLE out_cum AS SELECT f w, ms, row_number() OVER (PARTITION BY f ORDER BY ms) n FROM x;
CREATE TEMP TABLE seen AS SELECT w, min(ms) ms FROM (SELECT f w, ms FROM x UNION ALL SELECT t, ms FROM x) GROUP BY 1;
-- first known funder (parent) of each wallet
CREATE TEMP TABLE par AS SELECT kid, arg_min(f, ms) parent, min(ms) ms FROM l GROUP BY kid;

-- rows: transfers to wallets with no own coin before the transfer
CREATE TEMP TABLE r AS
  SELECT row_number() OVER (ORDER BY x.ms, x.f, x.t) rid, x.*
  FROM x LEFT JOIN cfirst cf ON cf.w = x.t
  WHERE cf.ms IS NULL OR cf.ms >= x.ms;

-- sender windows: transfers sent in the last 10 min / 1 h, and how many of them had exactly this amount
CREATE TEMP TABLE sw AS SELECT rid,
  count(*) OVER (PARTITION BY f ORDER BY ms RANGE BETWEEN 600000 PRECEDING AND 1 PRECEDING) s_out_10m,
  count(*) OVER (PARTITION BY f ORDER BY ms RANGE BETWEEN 3600000 PRECEDING AND 1 PRECEDING) s_out_1h,
  count(*) OVER (PARTITION BY f, lam ORDER BY ms RANGE BETWEEN 3600000 PRECEDING AND 1 PRECEDING) s_same_amt_1h
  FROM r;

CREATE TEMP TABLE feat AS
SELECT r.rid, r.ms, r.f,
  EXISTS (SELECT 1 FROM c WHERE c.creator = r.t AND c.ms > r.ms AND c.ms <= r.ms + 3600000)::INT y,
  r.lam / 1e9 sol,
  (r.lam % 100000000 = 0)::INT sol_round01,
  (r.lam % 1000000000 = 0)::INT sol_round1,
  sw.s_out_10m, sw.s_out_1h, sw.s_same_amt_1h,
  coalesce(so.n, 0) s_out_before, coalesce(si.n, 0) s_in_before,
  coalesce(skc.n, 0) s_kids_created, (r.ms - skc.ev) / 60000.0 s_last_kid_create_min,
  coalesce(sp.n, 0) s_paid_for_others, coalesce(sc.n, 0) s_own_creates,
  coalesce(ri.n, 0) r_in_before, coalesce(ro.n, 0) r_out_before,
  CASE WHEN rs.ms < r.ms THEN (r.ms - rs.ms) / 60000.0 END r_first_seen_min,
  CASE WHEN ss.ms < r.ms THEN (r.ms - ss.ms) / 60000.0 END s_first_seen_min,
  CASE WHEN pa.ms < r.ms THEN 1 ELSE 0 END s_has_parent,
  ((r.ms // 3600000) % 24) hour_utc
FROM r JOIN sw USING (rid)
LEFT JOIN seen rs ON rs.w = r.t
LEFT JOIN seen ss ON ss.w = r.f
LEFT JOIN par pa ON pa.kid = r.f
ASOF LEFT JOIN out_cum so ON so.w = r.f AND so.ms < r.ms
ASOF LEFT JOIN in_cum si ON si.w = r.f AND si.ms < r.ms
ASOF LEFT JOIN kc_cum skc ON skc.f = r.f AND skc.ev < r.ms
ASOF LEFT JOIN pay_cum sp ON sp.w = r.f AND sp.ms < r.ms
ASOF LEFT JOIN own_cum sc ON sc.w = r.f AND sc.ms < r.ms
ASOF LEFT JOIN in_cum ri ON ri.w = r.t AND ri.ms < r.ms
ASOF LEFT JOIN out_cum ro ON ro.w = r.t AND ro.ms < r.ms;

-- parent of the sender: its funded wallets that created coins, as-of (only when the parent link is already known)
CREATE TEMP TABLE pf AS
SELECT r.rid, coalesce(pk.n, 0) p_kids_created, coalesce(pp.n, 0) p_paid_for_others
FROM r JOIN par pa ON pa.kid = r.f AND pa.ms < r.ms
ASOF LEFT JOIN kc_cum pk ON pk.f = pa.parent AND pk.ev < r.ms
ASOF LEFT JOIN pay_cum pp ON pp.w = pa.parent AND pp.ms < r.ms;

COPY (
  SELECT feat.* EXCLUDE (rid), coalesce(pf.p_kids_created, 0) p_kids_created, coalesce(pf.p_paid_for_others, 0) p_paid_for_others
  FROM feat LEFT JOIN pf USING (rid) ORDER BY ms
) TO 'data/intel/entity/ml1n_train.tsv' (DELIMITER '\t', HEADER true);
SELECT count(*) rows, sum(y) pos, round(100.0 * avg(y), 3) pct, count(DISTINCT f) senders FROM read_csv('data/intel/entity/ml1n_train.tsv', delim='\t', header=true);
