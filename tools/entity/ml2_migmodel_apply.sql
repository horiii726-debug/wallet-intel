-- Same features for EVERY coin (no label-coverage filter), only to score coins with the trained 7-day model.
-- 7-day dev model (owner 14 Dec 2026): "will this dev's new coin migrate?" from every coin birth 4-11 Dec
-- (gRPC + every CryptoHouse create file pulled so far) and every migration (gRPC + CryptoHouse CompleteEvent).
-- ~15x more examples than the 1.5 days with price paths. Everything as-of the coin's create time: the dev's
-- (ontology person's) earlier creates, and earlier migrations counted at the migration's own time.
-- Label y = the coin migrated within 48 h (only coins whose 48 h are covered by the migration pull).
CREATE TEMP TABLE wp AS SELECT wallet, person FROM read_csv('data/intel/ontology/wallet_person.tsv', delim='\t', header=true);
CREATE TEMP TABLE cr AS SELECT mint, min(ms) ms, arg_min(creator, ms) creator, arg_min(payer, ms) payer FROM (
  SELECT mint, ms, creator, payer FROM 'data/intel/entity/all_creates.parquet' WHERE ms IS NOT NULL
  UNION ALL SELECT column2, column1::BIGINT, column4, column3
  FROM read_csv('data/intel/cryptohouse/creates/*.tsv', delim='\t', header=false, columns={'column0':'VARCHAR','column1':'VARCHAR','column2':'VARCHAR','column3':'VARCHAR','column4':'VARCHAR'})
  WHERE TRY_CAST(column1 AS BIGINT) IS NOT NULL
) GROUP BY mint;
CREATE TEMP TABLE c AS SELECT cr.*, coalesce(wp.person, cr.creator) person FROM cr LEFT JOIN wp ON wp.wallet = cr.creator;
CREATE TEMP TABLE mg AS SELECT mint, min(ms) mms FROM (
  SELECT mint, TRY_CAST(recv_ms AS BIGINT) ms FROM 'data/grpc_helius_12dec/grpc_duckdb_parquet/migrations/*.parquet' WHERE event = 'CompleteEvent'
  UNION ALL SELECT column2, column1::BIGINT FROM read_csv('data/intel/cryptohouse/complete/*.tsv', delim='\t', header=false, columns={'column0':'VARCHAR','column1':'VARCHAR','column2':'VARCHAR','column3':'VARCHAR'})
) WHERE ms IS NOT NULL GROUP BY 1;
CREATE TEMP TABLE mig_cover AS SELECT max(mms) last_mig_ms FROM mg;
-- person event streams for as-of counts
CREATE TEMP TABLE pc AS SELECT person, ms, row_number() OVER (PARTITION BY person ORDER BY ms, mint) n FROM c;
CREATE TEMP TABLE pm AS SELECT c.person, mg.mms ms, row_number() OVER (PARTITION BY c.person ORDER BY mg.mms) n FROM c JOIN mg USING (mint);
CREATE TEMP TABLE cw AS SELECT creator, ms, row_number() OVER (PARTITION BY creator ORDER BY ms, mint) n FROM c;
CREATE TEMP TABLE pw AS SELECT person, ms, row_number() OVER (PARTITION BY person ORDER BY ms) n FROM (SELECT person, creator, min(ms) ms FROM c GROUP BY 1, 2);
CREATE TEMP TABLE f AS
SELECT c.mint key, c.ms, c.person,
  (mg.mms IS NOT NULL AND mg.mms <= c.ms + 172800000)::INT y,
  coalesce(a.n, 0) m_dev_coins, coalesce(m.n, 0) m_dev_migrated,
  coalesce(m.n, 0) / greatest(coalesce(a.n, 0), 1) m_dev_mig_share,
  (c.ms - a.ms) / 60000.0 m_min_since_last_coin, (c.ms - m.ms) / 60000.0 m_min_since_last_mig,
  coalesce(w.n, 0) m_wallet_coins, coalesce(pwn.n, 0) m_dev_wallets,
  (c.creator <> c.payer)::INT m_paid_by_other, ((c.ms // 3600000) % 24) m_hour
FROM c
ASOF LEFT JOIN pc a ON a.person = c.person AND a.ms < c.ms
ASOF LEFT JOIN pm m ON m.person = c.person AND m.ms < c.ms
ASOF LEFT JOIN cw w ON w.creator = c.creator AND w.ms < c.ms
ASOF LEFT JOIN pw pwn ON pwn.person = c.person AND pwn.ms <= c.ms
LEFT JOIN mg USING (mint), mig_cover
WHERE c.ms >= 1796342400000;
-- activity windows (coins in the last 1 h / 24 h) via the as-of counter at ms - window
CREATE TEMP TABLE f2 AS
SELECT f.*, f.m_dev_coins - coalesce(a1.n, 0) m_dev_coins_1h, f.m_dev_coins - coalesce(a24.n, 0) m_dev_coins_24h,
       f.m_dev_migrated - coalesce(m24.n, 0) m_dev_mig_24h
FROM f
ASOF LEFT JOIN pc a1 ON a1.person = f.person AND a1.ms < f.ms - 3600000
ASOF LEFT JOIN pc a24 ON a24.person = f.person AND a24.ms < f.ms - 86400000
ASOF LEFT JOIN pm m24 ON m24.person = f.person AND m24.ms < f.ms - 86400000;
COPY (SELECT * FROM f2 ORDER BY ms) TO 'data/intel/entity/mig7d_all.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
SELECT count(*) coins, sum(y) migrated, round(100.0 * avg(y), 2) pct, strftime(make_timestamp(min(ms) * 1000), '%m-%d %H:%M') first, strftime(make_timestamp(max(ms) * 1000), '%m-%d %H:%M') last
FROM read_csv('data/intel/entity/mig7d_all.tsv', delim='\t', header=true, nullstr='');
