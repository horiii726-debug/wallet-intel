# clean c3_ftrace — FAIL

run_ms 1797024026763

| rows in | out | dropped | quarantined | in = out + dropped + quarantined |
|---|---|---|---|---|
| 3672 | 3188 | 447 | 37 | yes |

- dropped SUPERSEDED_BY_RECHECK: 447
- quarantined COLS_FEWER_THAN_HEADER: 37
- clean table data/intel/ftrace/funder_history_clean.tsv: 3188 wallets x 19 columns; trace time known for 2982
- funder_coins.tsv: 2227 rows, 1893 unique (funder, recipient, mint); 334 older rows superseded by a recheck (latest row wins)
- ftrace.rs: getTransaction param builders 1, with tx version 1: 1 (K1)
- latest state per wallet: [("BUSY_LIMITED", 206), ("COMPLETE", 1907), ("NO_RELEVANT_HISTORY_FOUND", 645), ("PARTIAL", 370), ("RECHECK", 60)]
- FAIL: 296 wallets 'no history' without any provider call
