-- ML-1 new wallets, graph step (owner 14 Dec 2026): add PageRank of the sender and of the sender's first funder.
-- PageRank is computed by tools/entity pagerank on links BEFORE the training cutoff only (the first half of the
-- rows minus the 1 h purge, the same split wtrain uses), so no row is scored with a graph built from its future.
-- Run: cutoff=$(duckdb -noheader -list -c "<the SELECT below>"); pagerank fund_links.tsv $cutoff pagerank.tsv
-- SELECT quantile_disc(ms, 0.5) - 3600000 FROM read_csv('data/intel/entity/ml1n_train.tsv', delim='\t', header=true);
CREATE TEMP TABLE pr AS SELECT * FROM read_csv('data/intel/entity/pagerank.tsv', delim='\t', header=true);
CREATE TEMP TABLE l AS SELECT * FROM read_csv('data/intel/entity/fund_links.tsv', delim='\t', header=true);
CREATE TEMP TABLE par AS SELECT kid, arg_min(f, ms) parent, min(ms) pms FROM l GROUP BY kid;
COPY (
  SELECT t.*, coalesce(ps.pr, 0) s_pagerank, coalesce(pp.pr, 0) p_pagerank,
         coalesce(ps.kids, 0) s_kids_train_graph
  FROM read_csv('data/intel/entity/ml1n_train.tsv', delim='\t', header=true) t
  LEFT JOIN pr ps ON ps.wallet = t.f
  LEFT JOIN par ON par.kid = t.f AND par.pms < t.ms
  LEFT JOIN pr pp ON pp.wallet = par.parent
  ORDER BY t.ms
) TO 'data/intel/entity/ml1n_train2.tsv' (DELIMITER '\t', HEADER true);
