# clean c3_ftrace — FAIL

run_ms 1797013393143

| rows in | out | dropped | quarantined | in = out + dropped + quarantined |
|---|---|---|---|---|
| 2029 | 1710 | 305 | 14 | yes |

- dropped SUPERSEDED_BY_RECHECK: 305
- quarantined COLS_FEWER_THAN_HEADER: 14
- clean table data/intel/ftrace/funder_history_clean.tsv: 1710 wallets x 19 columns; trace time known for 1561
- funder_coins.tsv: 706 rows, 582 unique (funder, recipient, mint); 124 older rows superseded by a recheck (latest row wins)
- ftrace.rs: getTransaction param builders 1, with tx version 1: 1 (K1)
- latest state per wallet: [("BUSY_LIMITED", 149), ("COMPLETE", 1137), ("NO_RELEVANT_HISTORY_FOUND", 144), ("PARTIAL", 245), ("RECHECK", 35)]
- FAIL: 78 wallets 'no history' without any provider call
