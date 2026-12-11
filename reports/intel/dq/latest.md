# Pipeline data-quality audit (program `dq`, run at 1797013395173)

| stage | check | result | measured |
|---|---|---|---|
| 1 gRPC | capture process running (exactly 1) | PASS | 1 capture process(es) |
| 1 gRPC | stream alive (last minute line < 3 min old) | PASS | last line 17 s ago (capture_detect_live_stdout.txt) |
| 1 gRPC | stream lag now <= 30 s | PASS | lag 1 s |
| 1 gRPC | protobuf decode errors = 0 | PASS | 0 |
| 1 gRPC | unrecovered slot gaps (meta/gaps.tsv) | PASS | 0 gap rows, marked in meta/gaps.tsv (C1: never silent) |
| 1 DuckDB | staging files older than 1 closed hour (not loaded) | PASS | 0 [] |
| 1 DuckDB | duckload LOAD FAILED in 24 h | PASS | 0 (files are kept, never lost) |
| 1 DuckDB | staging rows with more columns than the header | PASS | 0 rows |
| clean | clean c1_capture — PASS | PASS | report age 0.0 h  |
| clean | clean c2_filter — PASS | PASS | report age 0.0 h  |
| clean | clean c3_ftrace — FAIL | FAIL | report age 0.0 h - FAIL: 78 wallets 'no history' without any provider call |
| clean | clean c4_labels — PASS | PASS | report age 0.0 h  |
| clean | clean c5_dataset — PASS | PASS | report age 0.2 h  |
| clean | clean c6_load — PASS | PASS | report age 0.3 h  |
| 1 DuckDB | duplicates launches (natural key, table + staging) | PASS | 0 of 30006 rows |
| 1 DuckDB | duplicates funding_pos_v2 (natural key, table + staging) | PASS | 0 of 16866 rows |
| 1 DuckDB | duplicates transfers_neg_v2 (natural key, table + staging) | PASS | 0 of 9594 rows |
| 1 DuckDB | duplicates scores (natural key, table + staging) | PASS | 0 of 2326 rows |
| 1 DuckDB | duplicates trades (natural key, table + staging) | PASS | 0 of 5965395 rows |
| 1 DuckDB | duplicates family_links (natural key, table + staging) | PASS | 0 of 4377 rows |
| 1 DuckDB | duplicates coin_outcome (natural key, table + staging) | PASS | 0 of 17432 rows |
| 1 DuckDB | duplicates funder_queue (natural key, table + staging) | PASS | 0 of 352967 rows |
| 1 DuckDB | duplicates transfers_sample (natural key, table + staging) | PASS | 0 of 14695 rows |
| 1 DuckDB | duplicates ml_scores (natural key, table + staging) | PASS | 0 of 29930 rows |
| 1 DuckDB | duplicates sim_trades (natural key, table + staging) | PASS | 0 of 233 rows |
| 1 DuckDB | duplicates ml_decision_log (natural key, table + staging) | PASS | 0 of 30589 rows |
| 1 DuckDB | funding_pos_v2 invalid lamports / address / time (keep rows) | PASS | lamports 0 address 0 keep-time 0 |
| 1 DuckDB | rule-dropped fundings without time (rows before the 30 Nov 15:15 fix) | WARN | 4010 |
| 1->2 hand-over | queued funders (24 h) traced by ftrace | WARN | 1287/257768 = 0.00; median wait 822 s (G4 target: completion >= arrival) |
| 2 ftrace | identical duplicate history rows | PASS | 0 |
| 2 ftrace | provider errors < 1 % of traces (they are retried, never 'none') | PASS | 14/2029; states {"BUSY_LIMITED": 149, "COMPLETE": 1158, "NO_RELEVANT_HISTORY_FOUND": 144, "PARTIAL": 508, "PROVIDER_ERROR": 14, "RECHECK": 56} |
| 2 ftrace | OPEN coins overdue for recheck (> 1 h past the 2 h point) | PASS | 0 overdue of 284 open, 581 coins |
| 2->3 ML | dataset C5 reconciles (in = examples + dropped + quarantined) | PASS | in 15044 = 6943 + 8101 + 0; {"BOTH_POS_AND_NEG": 29, "CENSORED": 3147, "CENSORED_GAP": 549, "DUPLICATE_KEY": 3454, "NEG_RECIPIENT_CREATED": 3, "SAME_EPISODE": 919} |
| 2->3 ML | one example per funding episode, never both positive and negative | PASS | 1449 positive + 5494 negative episodes, hash 81d6f7fb6f876ff0 |
| 3 ML | latest model gate | PASS | verdict: PASS (CURRENT updated) |

FAIL 1 / WARN 2 (WARN = measured, needs attention, not a data error)
