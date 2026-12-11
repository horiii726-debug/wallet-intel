# clean c3_ftrace — FAIL

run_ms 1797019015037

| rows in | out | dropped | quarantined | in = out + dropped + quarantined |
|---|---|---|---|---|
| 3014 | 2608 | 379 | 27 | yes |

- dropped SUPERSEDED_BY_RECHECK: 379
- quarantined COLS_FEWER_THAN_HEADER: 27
- clean table data/intel/ftrace/funder_history_clean.tsv: 2608 wallets x 19 columns; trace time known for 2423
- funder_coins.tsv: 1688 rows, 1445 unique (funder, recipient, mint); 243 older rows superseded by a recheck (latest row wins)
- ftrace.rs: getTransaction param builders 1, with tx version 1: 1 (K1)
- latest state per wallet: [("BUSY_LIMITED", 185), ("COMPLETE", 1579), ("NO_RELEVANT_HISTORY_FOUND", 472), ("PARTIAL", 325), ("RECHECK", 47)]
- FAIL: 228 wallets 'no history' without any provider call
