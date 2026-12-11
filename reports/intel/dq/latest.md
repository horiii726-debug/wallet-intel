# Pipeline data-quality audit (program `dq`, run at 1797024028583)

| stage | check | result | measured |
|---|---|---|---|
| 1 gRPC | capture process running (exactly 1) | PASS | 1 capture process(es) |
| 1 gRPC | stream alive (last minute line < 3 min old) | PASS | last line 17 s ago (capture_detect_live_stdout.txt) |
| 1 gRPC | stream lag now <= 30 s | PASS | lag 0 s |
| 1 gRPC | protobuf decode errors = 0 | PASS | 0 |
| 1 gRPC | unrecovered slot gaps (meta/gaps.tsv) | PASS | 0 gap rows, marked in meta/gaps.tsv (C1: never silent) |
| 1 DuckDB | staging files older than 1 closed hour (not loaded) | PASS | 0 [] |
| 1 DuckDB | duckload LOAD FAILED in 24 h | PASS | 0 (files are kept, never lost) |
| 1 DuckDB | staging rows with more columns than the header | PASS | 0 rows |
| clean | clean c1_capture — PASS | PASS | report age 0.0 h  |
| clean | clean c2_filter — PASS | PASS | report age 0.0 h  |
| clean | clean c3_ftrace — FAIL | FAIL | report age 0.0 h - FAIL: 296 wallets 'no history' without any provider call |
| clean | clean c4_labels — PASS | PASS | report age 0.0 h  |
| clean | clean c5_dataset — PASS | PASS | report age 0.9 h  |
| clean | clean c6_load — PASS | PASS | report age 0.2 h  |
| 1 DuckDB | duplicates launches (natural key, table + staging) | PASS | 0 of 37606 rows |
| 1 DuckDB | duplicates funding_pos_v2 (natural key, table + staging) | PASS | 0 of 26317 rows |
| 1 DuckDB | duplicates transfers_neg_v2 (natural key, table + staging) | PASS | 0 of 18275 rows |
| 1 DuckDB | duplicates scores (natural key, table + staging) | PASS | 0 of 2941 rows |
| 1 DuckDB | duplicates trades (natural key, table + staging) | PASS | 0 of 8579639 rows |
| 1 DuckDB | duplicates family_links (natural key, table + staging) | PASS | 0 of 7894 rows |
| 1 DuckDB | duplicates coin_outcome (natural key, table + staging) | PASS | 0 of 36010 rows |
| 1 DuckDB | duplicates funder_queue (natural key, table + staging) | PASS | 0 of 568929 rows |
| 1 DuckDB | duplicates transfers_sample (natural key, table + staging) | PASS | 0 of 18965 rows |
| 1 DuckDB | duplicates ml_scores (natural key, table + staging) | PASS | 0 of 51668 rows |
| 1 DuckDB | duplicates sim_trades (natural key, table + staging) | PASS | 0 of 2535 rows |
| 1 DuckDB | duplicates ml_decision_log (natural key, table + staging) | PASS | 0 of 81095 rows |
| 1 DuckDB | funding_pos_v2 invalid lamports / address / time (keep rows) | PASS | lamports 0 address 0 keep-time 0 |
| 1 DuckDB | rule-dropped fundings without time (rows before the 30 Nov 15:15 fix) | WARN | 4010 |
| 1->2 hand-over | queued funders (24 h) traced by ftrace | WARN | 2765/468485 = 0.01; median wait 1249 s (G4 target: completion >= arrival) |
| 2 ftrace | identical duplicate history rows | PASS | 0 |
| 2 ftrace | provider errors < 1 % of traces (they are retried, never 'none') | FAIL | 37/3672; states {"BUSY_LIMITED": 206, "COMPLETE": 1950, "NO_RELEVANT_HISTORY_FOUND": 645, "PARTIAL": 732, "PROVIDER_ERROR": 37, "RECHECK": 102} |
| 2 ftrace | OPEN coins overdue for recheck (> 1 h past the 2 h point) | WARN | 410 overdue of 1346 open, 1891 coins |
| 2->3 ML | dataset C5 reconciles (in = examples + dropped + quarantined) | PASS | in 33179 = 15186 + 17993 + 0; {"BOTH_POS_AND_NEG": 45, "CENSORED": 2930, "CENSORED_GAP": 549, "DUPLICATE_KEY": 10602, "NEG_RECIPIENT_CREATED": 6, "SAME_EPISODE": 3861} |
| 2->3 ML | one example per funding episode, never both positive and negative | PASS | 2485 positive + 12701 negative episodes, hash 559b50a4cc40f8aa |
| 3 ML | latest model gate | PASS | verdict: PASS (CURRENT updated) |

FAIL 2 / WARN 3 (WARN = measured, needs attention, not a data error)
