-- Position-guard replay input (owner 14 Dec 2026): every Pump curve trade in the first 10 minutes of each coin that has a
-- decided result (launch_features2), in chain order. Our simulated buy = the block-0 entry price (as in coin_results).
-- Columns: mint, create_ms, ds (slot - create slot), dt_ms (trade time - create time), x (price / dev entry),
--          sol, buy (1/0), role (1 dev, 2 wallet of the dev's ontology person, 0 other), liq (curve SOL), class, liq_ath, person (the dev's ontology person, else the creator)
CREATE TEMP TABLE lf AS SELECT mint, create_ms, class, liq_ath FROM 'data/intel/entity/launch_features2.parquet';
CREATE TEMP TABLE la AS SELECT mint, any_value(creator) creator, min(TRY_CAST(slot AS BIGINT)) cslot
  FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/launches/*.parquet'
  WHERE mint IN (SELECT mint FROM lf) GROUP BY 1;
CREATE TEMP TABLE wp AS SELECT wallet, person FROM read_csv('data/intel/ontology/wallet_person.tsv', delim='\t', header=true);
CREATE TEMP TABLE tr AS
  SELECT t.mint, TRY_CAST(t.slot AS BIGINT) slot, TRY_CAST(t.tx_index AS BIGINT) txi, TRY_CAST(t.recv_ms AS BIGINT) ms,
         t."user" u, (t.is_buy = 'true')::INT buy,
         TRY_CAST(t.price_num AS DOUBLE) / NULLIF(TRY_CAST(t.price_den AS DOUBLE), 0) px,
         TRY_CAST(t.liq_lamports AS DOUBLE) / 1e9 liq, TRY_CAST(t.quote_amount AS DOUBLE) / 1e9 sol
  FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/trades/*.parquet' t
  WHERE t.venue = 'curve' AND t.mint IN (SELECT mint FROM lf);
CREATE TEMP TABLE en AS
  SELECT tr.mint, coalesce(arg_min(px, slot * 100000 + txi) FILTER (WHERE slot = la.cslot), arg_min(px, slot * 100000 + txi)) entry
  FROM tr JOIN la USING (mint) WHERE px > 0 GROUP BY 1;
COPY (
  SELECT tr.mint, lf.create_ms, tr.slot - la.cslot ds, tr.ms - lf.create_ms dt_ms, round(tr.px / en.entry, 5) x,
         round(tr.sol, 5) sol, tr.buy,
         CASE WHEN tr.u = la.creator THEN 1 WHEN pu.person IS NOT NULL AND pu.person = pc.person THEN 2 ELSE 0 END role,
         round(tr.liq, 3) liq, lf.class, lf.liq_ath, coalesce(pc.person, la.creator) person
  FROM tr JOIN la USING (mint) JOIN lf USING (mint) JOIN en USING (mint)
  LEFT JOIN wp pu ON pu.wallet = tr.u LEFT JOIN wp pc ON pc.wallet = la.creator
  WHERE tr.px > 0 AND tr.ms - lf.create_ms <= 600000
  ORDER BY lf.create_ms, tr.mint, tr.slot, tr.txi
) TO 'data/intel/entity/guard_stream.tsv' (DELIMITER '\t', HEADER true);
SELECT count(*) trades, count(DISTINCT mint) coins FROM read_csv('data/intel/entity/guard_stream.tsv', delim='\t', header=true);
