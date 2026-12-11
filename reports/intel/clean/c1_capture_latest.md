# clean c1_capture — PASS

run_ms 1797024026763

| rows in | out | dropped | quarantined | in = out + dropped + quarantined |
|---|---|---|---|---|
| 434610 | 434610 | 0 | 0 | yes |

- time sanity launches: 0 of 36701 rows with receive time > 10 min away from the median of its slot hour
- time sanity funding_pos_v2: 0 of 20958 rows with receive time > 10 min away from the median of its slot hour
- time sanity transfers_neg_v2: 0 of 17054 rows with receive time > 10 min away from the median of its slot hour
- last 2 finished capture runs: protobuf decode errors 0, replayed transactions dropped by (signature) dedupe 0
- slot gaps marked unrecovered (data/intel/live/meta/gaps.tsv, never silent): 0 []
