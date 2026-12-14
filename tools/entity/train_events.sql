-- Retraining step A (14 Dec 2026): one time-ordered event file from every CLEAN source, plus fixed labels.
-- gRPC + Helius (old and new traces) + CryptoHouse (all coin births, chained first funding).
-- Event file (tools/entity format): ms, ord, kind, a, b, c   ord: 0 links/migrations, 1 queries, 2 creates
CREATE TEMP TABLE la AS SELECT sig, ms, mint, creator, fee_payer payer, 'grpc' src FROM 'data/intel/clean/grpc_launches.parquet';
CREATE TEMP TABLE chc AS SELECT sig, ms, mint, creator, user payer, 'cryptohouse' src FROM 'data/intel/clean/cryptohouse_creates.parquet';
-- every coin once: gRPC row when we have it (it carries our trade results), else CryptoHouse
CREATE TEMP TABLE allc AS SELECT * FROM la UNION ALL SELECT * FROM chc WHERE mint NOT IN (SELECT mint FROM la);
COPY allc TO 'data/intel/entity/all_creates.parquet';

CREATE TEMP TABLE x AS SELECT "from" f, "to" t, recv_ms::BIGINT ms FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/xfer_index/*.parquet';
CREATE TEMP TABLE deg AS SELECT f, count(DISTINCT t) d FROM x GROUP BY 1;
CREATE TEMP TABLE chain AS SELECT * FROM 'data/intel/clean/chain_funding.parquet';
CREATE TEMP TABLE chub AS SELECT funder FROM chain GROUP BY 1 HAVING count(*) > 30;
CREATE TEMP TABLE mg AS SELECT mint, min(TRY_CAST(recv_ms AS BIGINT)) ms FROM 'C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet/migrations/*.parquet' WHERE event = 'CompleteEvent' GROUP BY 1;
CREATE TEMP TABLE q AS SELECT row, ms, t, f FROM 'data/intel/entity/ml1_eval_feat2_rows.parquet';

COPY (SELECT * FROM (
  SELECT x.ms, 0 ord, 'T' k, x.f a, x.t b, deg.d::VARCHAR c FROM x JOIN deg USING (f)
  UNION ALL SELECT ms, 0, 'H', funder, recipient, '0' FROM 'data/intel/clean/helius_funding.parquet' WHERE ms IS NOT NULL
  UNION ALL SELECT ms, 0, 'H', funder, child, '0' FROM chain WHERE funder NOT IN (SELECT funder FROM chub)
  UNION ALL SELECT ms, 0, 'M', mint, '-', '-' FROM mg
  UNION ALL SELECT ms, 1, 'Q', t, f, row::VARCHAR FROM q
  UNION ALL SELECT ms, 2, 'C', creator, payer, mint FROM allc WHERE ms IS NOT NULL
) ORDER BY ms, ord) TO 'data/intel/entity/events_all.tsv' (DELIMITER '\t', HEADER false);

-- fixed ML-1 label: the recipient created a coin (gRPC OR CryptoHouse) within 1 h after the transfer
CREATE TEMP TABLE r AS SELECT * FROM 'data/intel/entity/ml1_eval_feat2_rows.parquet';
COPY (
  SELECT r.row, r.y AS y_old,
         EXISTS (SELECT 1 FROM allc c WHERE c.creator = r.t AND c.ms > r.ms AND c.ms <= r.ms + 3600000) AS y_fixed,
         (SELECT count(*) FROM allc c WHERE c.creator = r.t AND c.ms < r.ms) AS r_prior_all,
         (SELECT count(*) FROM allc c WHERE c.creator = r.t AND c.ms < r.ms AND c.ms >= r.ms - 3600000) AS r_last1h_all,
         (r.ms - (SELECT max(c.ms) FROM allc c WHERE c.creator = r.t AND c.ms < r.ms)) / 60000.0 AS gap_min_all,
         (SELECT count(*) FROM chain WHERE chain.funder = r.f AND chain.ms < r.ms) AS s_chain_kids
  FROM r
) TO 'data/intel/entity/ml1_labels_fixed.parquet';
