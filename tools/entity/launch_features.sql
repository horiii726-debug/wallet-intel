-- Launch patterns per coin (14 Dec 2026), from every gRPC Pump curve trade. Run from wallet_intel/.
-- Entry-time features (known in block 0, when ShredStream sees the create): dev_buy_sol, b0_* (create slot).
-- Early features (after entry, for exits / study): first 10 s / 60 s crowd, dev sell, dev buy-back.
-- Linked = buyer belongs to the creator's person in the ontology (funding / payer links).
CREATE TEMP TABLE la AS SELECT mint, creator, fee_payer, TRY_CAST(slot AS BIGINT) cslot, coalesce(TRY_CAST(recv_ms AS BIGINT), TRY_CAST(block_time AS BIGINT)*1000) cms
  FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/launches/*.parquet';
CREATE TEMP TABLE wp AS SELECT wallet, person FROM read_csv('data/intel/ontology/wallet_person.tsv', delim='\t', header=true);
CREATE TEMP TABLE tr AS
  SELECT t.mint, TRY_CAST(t.slot AS BIGINT) slot, TRY_CAST(t.recv_ms AS BIGINT) ms, t."user" u, t.is_buy = 'true' buy,
         TRY_CAST(t.quote_amount AS DOUBLE) / 1e9 sol
  FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/trades/*.parquet' t
  WHERE t.venue = 'curve' AND t.mint IN (SELECT mint FROM la);
CREATE TEMP TABLE j AS
  SELECT tr.*, la.creator, la.cslot, la.cms, (tr.slot = la.cslot) b0, (tr.ms - la.cms) / 1000.0 dt,
         (tr.u = la.creator) is_dev,
         (pu.person IS NOT NULL AND pu.person = pc.person AND tr.u <> la.creator) linked
  FROM tr JOIN la USING (mint) LEFT JOIN wp pu ON pu.wallet = tr.u LEFT JOIN wp pc ON pc.wallet = la.creator;
CREATE TEMP TABLE f AS
  SELECT mint,
    sum(sol) FILTER (WHERE is_dev AND buy AND b0) dev_buy_sol,
    count(DISTINCT u) FILTER (WHERE buy AND b0 AND NOT is_dev) b0_buyers,
    sum(sol) FILTER (WHERE buy AND b0 AND NOT is_dev) b0_sol,
    count(DISTINCT u) FILTER (WHERE buy AND b0 AND linked) b0_linked_buyers,
    sum(sol) FILTER (WHERE buy AND b0 AND linked) b0_linked_sol,
    count(DISTINCT u) FILTER (WHERE buy AND dt <= 10 AND NOT is_dev) buyers_10s,
    sum(sol) FILTER (WHERE buy AND dt <= 10) buy_sol_10s,
    sum(sol) FILTER (WHERE NOT buy AND dt <= 10) sell_sol_10s,
    count(DISTINCT u) FILTER (WHERE buy AND dt <= 60 AND NOT is_dev) buyers_60s,
    sum(sol) FILTER (WHERE buy AND dt <= 60) buy_sol_60s,
    count(DISTINCT u) FILTER (WHERE buy AND dt <= 60 AND linked) linked_buyers_60s,
    min(dt) FILTER (WHERE is_dev AND NOT buy) dev_first_sell_s,
    sum(sol) FILTER (WHERE is_dev AND NOT buy AND dt <= 60) dev_sell_sol_60s,
    min(dt) FILTER (WHERE NOT buy AND linked) linked_first_sell_s,
    count(*) FILTER (WHERE is_dev AND buy AND NOT b0) dev_rebuys
  FROM j GROUP BY mint;
CREATE TEMP TABLE c AS SELECT * FROM 'data/intel/clean/coin_results.parquet';
COPY (
  SELECT f.*, c.create_ms, c.class, coalesce(c.liq_ath_x, 1) liq_ath, c.ath_x,
    CASE WHEN c.class = 'migrated' THEN 'e migrated'
         WHEN coalesce(c.liq_ath_x, 1) >= 10 THEN 'd 10x+'
         WHEN coalesce(c.liq_ath_x, 1) >= 2 THEN 'c 2-10x'
         WHEN c.class = 'rug' THEN 'a rug'
         ELSE 'b flat/dead' END grp
  FROM f JOIN c USING (mint) WHERE c.class IN ('moon', 'migrated', 'rug', 'dead', 'flat')
) TO 'data/intel/entity/launch_features.parquet';
-- price path in the first 10 s, relative to the block-0 entry (same entry as coin_results)
CREATE TEMP TABLE px AS
  SELECT t.mint, TRY_CAST(t.slot AS BIGINT) slot, TRY_CAST(t.tx_index AS BIGINT) txi, TRY_CAST(t.recv_ms AS BIGINT) ms,
         TRY_CAST(t.price_num AS DOUBLE) / NULLIF(TRY_CAST(t.price_den AS DOUBLE), 0) p
  FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/trades/*.parquet' t
  WHERE t.venue = 'curve' AND t.mint IN (SELECT mint FROM la);
CREATE TEMP TABLE p10 AS
  SELECT px.mint, max(px.p) FILTER (WHERE px.ms - la.cms <= 10000) / any_value(c.entry) max_x_10s,
         arg_max(px.p, px.slot * 100000 + px.txi) FILTER (WHERE px.ms - la.cms <= 10000) / any_value(c.entry) last_x_10s
  FROM px JOIN la USING (mint) JOIN c USING (mint) WHERE c.entry > 0 GROUP BY px.mint;
COPY (SELECT l.*, p10.max_x_10s, p10.last_x_10s FROM 'data/intel/entity/launch_features.parquet' l LEFT JOIN p10 USING (mint))
  TO 'data/intel/entity/launch_features2.parquet';
