# Pipeline data-quality audit (program `dq`, run at 1796040609063)

| stage | check | result | measured |
|---|---|---|---|
| 1 gRPC | capture process running (exactly 1) | FAIL | 0 capture process(es) |
| 1 gRPC | stream alive (last minute line < 3 min old) | PASS | last line 9 s ago (capture_detect25_stdout.txt) |
| 1 gRPC | stream lag now <= 30 s | FAIL | lag 414 s |
| 1 gRPC | protobuf decode errors = 0 | PASS | 0 |
| 1 gRPC | unrecovered slot gaps (meta/gaps.tsv) | FAIL | 1 gap rows |
| 1 DuckDB | staging files older than 1 closed hour (not loaded) | PASS | 0 [] |
| 1 DuckDB | duckload LOAD FAILED in 24 h | WARN | 24 (files are kept, never lost) |
| 1 DuckDB | staging rows with more columns than the header | PASS | 0 rows |
| 1 DuckDB | duplicates launches (natural key, loaded table) | PASS | 0 of 14860 rows |
| 1 DuckDB | duplicates funding_pos_v2 (natural key, loaded table) | PASS | 0 of 8881 rows |
| 1 DuckDB | duplicates transfers_neg_v2 (natural key, loaded table) | PASS | 0 of 2209 rows |
| 1 DuckDB | duplicates scores (natural key, loaded table) | PASS | 0 of 878 rows |
| 1 DuckDB | duplicates trades (natural key, loaded table) | PASS | 0 of 191728 rows |
| 1 DuckDB | duplicates family_links (natural key, loaded table) | PASS | 0 of 1921 rows |
| 1 DuckDB | duplicates coin_outcome (natural key, loaded table) | PASS | 0 of 2650 rows |
| 1 DuckDB | duplicates funder_queue (natural key, loaded table) | PASS | 0 of 67356 rows |
| 1 DuckDB | duplicates transfers_sample (natural key, loaded table) | PASS | 0 of 3778 rows |
| 1 DuckDB | funding_pos_v2 invalid lamports / address / time (keep rows) | PASS | lamports 0 address 0 keep-time 0 |
| 1 DuckDB | rule-dropped fundings without time (rows before the 30 Nov 15:15 fix) | WARN | 4010 |
| 1->2 hand-over | queued funders (24 h) traced by ftrace | WARN | 5737/63365 = 0.09; median wait 1384 s (G4 target: completion >= arrival) |
| 2 ftrace | identical duplicate history rows | PASS | 0 |
| 2 ftrace | provider errors < 1 % of traces (they are retried, never 'none') | PASS | 0/7206; states {"BUSY": 393, "BUSY_LIMITED": 937, "COMPLETE": 2100, "OK": 3280, "PARTIAL": 490, "RECHECK": 6} |
| 2 ftrace | OPEN coins overdue for recheck (> 1 h past the 2 h point) | WARN | 5 overdue of 9 open, 118 coins |
| 2->3 ML | positive training rows unique per funding transfer | PASS | 1571 stored rows (one per coin) -> 640 training rows, 640 unique |
| 2->3 ML | negatives that are really creators / also a positive (mltrain excludes both) | PASS | 12 created within the label horizon, 7 also stored as a positive, of 2218 negatives |
| 3 ML | latest model gate | FAIL | verdict: not run |

FAIL 4 / WARN 4 (WARN = measured, needs attention, not a data error)
