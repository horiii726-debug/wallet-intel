-- Evaluate P(layak) on the NEWEST 30 % of coins only (the wtrain test part): mean realised return of the coins the
-- system would keep in RAM, by score rank, against keeping everything. SET VARIABLE scores before .read.
CREATE TEMP TABLE s AS
  SELECT t.ms, t.r_trail r, a.p FROM read_csv('data/intel/entity/ml2_layak_deep.tsv', delim='\t', header=true, nullstr='') t
  JOIN read_csv(getvariable('scores'), delim='\t', header=true) a ON a.key = t.key
  WHERE t.ms >= (SELECT quantile_disc(ms, 0.7) FROM read_csv('data/intel/entity/ml2_layak_deep.tsv', delim='\t', header=true, nullstr=''));
CREATE TEMP TABLE rk AS SELECT *, row_number() OVER (ORDER BY p DESC) k, count(*) OVER () n FROM s;
.mode markdown
SELECT kept AS keep_in_RAM, count(*) coins, round(100 * avg((r > 0)::INT), 1) win_pct,
       round(100 * avg(r), 2) mean_ret_pct, round(100 * 1.96 * stddev(r) / sqrt(count(*)), 2) pm95
FROM (SELECT *, CASE WHEN k <= 25 THEN 'a top 25' WHEN k <= 100 THEN 'b top 26-100' WHEN k <= n * 0.1 THEN 'c top 10 %'
             WHEN k <= n * 0.3 THEN 'd top 10-30 %' ELSE 'e rest' END kept FROM rk) GROUP BY 1
UNION ALL SELECT 'z all coins', count(*), round(100 * avg((r > 0)::INT), 1), round(100 * avg(r), 2), round(100 * 1.96 * stddev(r) / sqrt(count(*)), 2) FROM s
ORDER BY 1;
