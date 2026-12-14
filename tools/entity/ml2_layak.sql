-- ML-2 "worth keeping in RAM" (owner 14 Dec 2026): the label is OUR realised trade on the dev's coin, not "did it 2x".
-- Return per coin = buy after every block-0 trade, sell with the trailing stop chosen on the limits coins (rule only,
-- no learned model), fee 1 % per side, sell fills one slot later (guard2 GUARD2_DUMP=1 -> coin_returns.tsv).
-- y = the trade made money (r_trail > 0). Same as-of inputs as the entry model: dev record, Markov, block 0.
COPY (
  SELECT e.key, e.ms, (r.r_trail > 0)::INT y, r.r_trail, r.r_hold,
         e.* EXCLUDE (key, ms, y, y_reach20, y_rug, y_rise2L, y_reach20L, y_up5L, y_up10L, ln_maxL)
  FROM read_csv('data/intel/entity/entry_b0.tsv', delim='\t', header=true, nullstr='') e
  JOIN read_csv('data/intel/entity/coin_returns.tsv', delim='\t', header=true) r ON r.mint = e.key
  ORDER BY e.ms
) TO 'data/intel/entity/ml2_layak.tsv' (DELIMITER '\t', HEADER true, NULLSTR '');
SELECT count(*) coins, round(100 * avg(y), 1) profitable_pct, round(100 * avg(r_trail), 2) mean_ret_pct
FROM read_csv('data/intel/entity/ml2_layak.tsv', delim='\t', header=true, nullstr='');
