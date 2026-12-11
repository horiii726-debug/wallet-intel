# clean c1_capture — PASS

run_ms 1797019015037

| rows in | out | dropped | quarantined | in = out + dropped + quarantined |
|---|---|---|---|---|
| 1099584 | 1099584 | 0 | 0 | yes |

- time sanity launches: 0 of 31652 rows with receive time > 10 min away from the median of its slot hour
- time sanity funding_pos_v2: 0 of 14797 rows with receive time > 10 min away from the median of its slot hour
- time sanity transfers_neg_v2: 0 of 11659 rows with receive time > 10 min away from the median of its slot hour
- last 2 finished capture runs: protobuf decode errors 0, replayed transactions dropped by (signature) dedupe 0
- slot gaps marked unrecovered (data/intel/live/meta/gaps.tsv, never silent): 0 []
