# Status live Fri Dec 11 20:50:26 UTC 2026

# Pipeline data-quality audit (program `dq`, run at 1797019018034)

| stage | check | result | measured |
|---|---|---|---|
| 1 gRPC | capture process running (exactly 1) | PASS | 1 capture process(es) |
| 1 gRPC | stream alive (last minute line < 3 min old) | PASS | last line 53 s ago (capture_detect_live_stdout.txt) |
| 1 gRPC | stream lag now <= 30 s | PASS | lag 1 s |
| 1 gRPC | protobuf decode errors = 0 | PASS | 0 |
| 1 gRPC | unrecovered slot gaps (meta/gaps.tsv) | PASS | 0 gap rows, marked in meta/gaps.tsv (C1: never silent) |
| 1 DuckDB | staging files older than 1 closed hour (not loaded) | PASS | 0 [] |
| 1 DuckDB | duckload LOAD FAILED in 24 h | PASS | 0 (files are kept, never lost) |
| 1 DuckDB | staging rows with more columns than the header | PASS | 0 rows |
| clean | clean c1_capture — PASS | PASS | report age 0.0 h  |
| clean | clean c2_filter — PASS | PASS | report age 0.0 h  |
| clean | clean c3_ftrace — FAIL | FAIL | report age 0.0 h - FAIL: 228 wallets 'no history' without any provider call |
| clean | clean c4_labels — PASS | PASS | report age 0.0 h  |
| clean | clean c5_dataset — PASS | PASS | report age 0.4 h  |
| clean | clean c6_load — PASS | PASS | report age 0.8 h  |
| 1 DuckDB | duplicates launches (natural key, table + staging) | PASS | 0 of 34308 rows |
| 1 DuckDB | duplicates funding_pos_v2 (natural key, table + staging) | PASS | 0 of 22706 rows |
| 1 DuckDB | duplicates transfers_neg_v2 (natural key, table + staging) | PASS | 0 of 14344 rows |
| 1 DuckDB | duplicates scores (natural key, table + staging) | PASS | 0 of 2598 rows |
| 1 DuckDB | duplicates trades (natural key, table + staging) | PASS | 0 of 7331107 rows |
| 1 DuckDB | duplicates family_links (natural key, table + staging) | PASS | 0 of 6390 rows |
| 1 DuckDB | duplicates coin_outcome (natural key, table + staging) | PASS | 0 of 27192 rows |
| 1 DuckDB | duplicates funder_queue (natural key, table + staging) | PASS | 0 of 479992 rows |
| 1 DuckDB | duplicates transfers_sample (natural key, table + staging) | PASS | 0 of 17076 rows |
| 1 DuckDB | duplicates ml_scores (natural key, table + staging) | PASS | 0 of 42026 rows |
| 1 DuckDB | duplicates sim_trades (natural key, table + staging) | PASS | 0 of 881 rows |
| 1 DuckDB | duplicates ml_decision_log (natural key, table + staging) | PASS | 0 of 65299 rows |
| 1 DuckDB | funding_pos_v2 invalid lamports / address / time (keep rows) | PASS | lamports 0 address 0 keep-time 0 |
| 1 DuckDB | rule-dropped fundings without time (rows before the 30 Nov 15:15 fix) | WARN | 4010 |
| 1->2 hand-over | queued funders (24 h) traced by ftrace | WARN | 2191/381419 = 0.01; median wait 1020 s (G4 target: completion >= arrival) |
| 2 ftrace | identical duplicate history rows | PASS | 0 |
| 2 ftrace | provider errors < 1 % of traces (they are retried, never 'none') | PASS | 27/3014; states {"BUSY_LIMITED": 185, "COMPLETE": 1609, "NO_RELEVANT_HISTORY_FOUND": 472, "PARTIAL": 640, "PROVIDER_ERROR": 27, "RECHECK": 81} |
| 2 ftrace | OPEN coins overdue for recheck (> 1 h past the 2 h point) | WARN | 98 overdue of 985 open, 1444 coins |
| 2->3 ML | dataset C5 reconciles (in = examples + dropped + quarantined) | PASS | in 25633 = 11585 + 14048 + 0; {"BOTH_POS_AND_NEG": 36, "CENSORED": 2789, "CENSORED_GAP": 549, "DUPLICATE_KEY": 8061, "NEG_RECIPIENT_CREATED": 4, "SAME_EPISODE": 2609} |
| 2->3 ML | one example per funding episode, never both positive and negative | PASS | 1988 positive + 9597 negative episodes, hash 476eb7eadce36334 |
| 3 ML | latest model gate | PASS | verdict: PASS (CURRENT updated) |

FAIL 1 / WARN 3 (WARN = measured, needs attention, not a data error)

# autotune 1797020958: the system trains, tests and installs by itself

Flow: transfer A -> B (Algorithm 1) -> report card of sender A (Algorithm 2) -> ML -> list in RAM -> create on ShredStream (Algorithm 4).

## ML-1 (Algorithm 1): will wallet B that received SOL create a coin? (no 60-minute limit)

Target horizon: **no time limit** (`ml1_horizon_s` in config/intel.toml). A horizon the captured data cannot check is not used.

| horizon | rows | created (from sampled transfers, after 60 min) | did not create | test: created / not | usable |
|---|--:|--:|--:|--:|---|
| no time limit | 15711 | 2183 (12) | 13528 | 581 / 4133 | yes |

### Data drift alarm (feature PSI, training data vs newest data)

Largest PSI: hour_sin 5.61, log_sol 1.43, log_cu_limit 0.45, n_same_in_tx 0.43, fam_hops 0.42. Alarm limit 0.25: **ALARM, 7 features changed: hour_sin 5.61, log_sol 1.43, log_cu_limit 0.45, n_same_in_tx 0.43, fam_hops 0.42, fan_out 0.40, log_cu_price 0.27**

## ML-1 at horizon no time limit (A: 44 features)

2133 settings tried. Best on validation: **logistik 300 langkah** (validation log-loss -0.00000); calibration from validation: a 1.000, b +0.000.

| test data (2357 rows, 311 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| terpasang sekarang | 0.00877 | 0.862 | 0.180 |
| tuned | 0.01160 | 0.819 | 0.285 |

Log-loss change (95 %): [-0.00056, +0.00886] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.425 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.00088, not enough data, -0.00217 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

## ML-1 feature test B: + Isolation Forest (feature-lab winner)

2133 settings tried. Best on validation: **logistik 300 langkah** (validation log-loss -0.00000); calibration from validation: a 1.000, b +0.000.

| test data (2357 rows, 311 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: 44 features | 0.01160 | 0.819 | 0.285 |
| tuned | 0.01166 | 0.818 | 0.282 |

Log-loss change (95 %): [+0.00000, +0.00013] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.428 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.00100, not enough data, -0.00213 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

- **Isolation Forest passes** (B better than A on test data): **NO -> not used**

### Training rules from papers (A/B on the same test data)

| rule | test log-loss | test AUC | test PR-AUC | change vs chosen model (95 %, Bonferroni-corrected) | result |
|---|--:|--:|--:|---|---|
| chosen model (no new rule) | 0.01160 | 0.819 | 0.285 | - | - |
| newer data weighted more (tau 12 h; Gama 2014) | 0.01373 | 0.803 | 0.275 | [+0.00026, +0.00494] | kalah / sama -> dibuang |
| newer data weighted more (tau 48 h; Gama 2014) | 0.01355 | 0.804 | 0.274 | [+0.00024, +0.00465] | kalah / sama -> dibuang |
| drop 33 negatives that may be mislabelled (Frenay 2014) | 0.01475 | 0.816 | 0.262 | [+0.00122, +0.00580] | kalah / sama -> dibuang |

| target precision | precision on test | events caught |
|--:|--:|--:|
| 50 % | not reached | - |
| 90 % | not reached | - |
| 95 % | not reached | - |

Previously installed file: data/intel/models/p_create_gbdt_1797010419.txt (horizon no time limit)
- final holdout (newest 15 %, 2357 rows, 270 events, used once): log-loss 0.01230 vs old 0.00698, AUC 0.895 -> **NOT passed**
Decision: **NOT installed** (the old one stays).

ML-2 label = **our fast trade is profitable** (buy in block 0, right after the dev's buy; TP 3.6x if liquidity allows, sell 25 % at TP, trail the rest until 20 % below the peak or the dev sells; before TP exit as soon as the dev sells: true; delay 5 s; wallets with no sell history held max 300 s; stop-loss 0; costs 2 %; setting: exitbt simulation result): 7155 coins fully watched, 4398 tradable, 1534 profitable (34.9 %).

## RAM guard (Algorithm 2): track record = profit of our trades on the sender's old coins

1138 training coins. With a track record (old coins already finished): **344** (without parent-wallet history: 320); with our trade results: 298. Chosen on old data (796 coins), checked on new data (342).

| guard | new data: passed | mean passed [95 %] | rejected | mean rejected [95 %] |
|---|--:|--:|--:|--:|
| default: >= 2 old trades, mean <= +0 % | 285 | +42.5 % [+13.5, +71.5] | 57 | -3.5 % [-14.3, +7.3] |
| search result: >= 5 old trades, mean <= +0 % | 291 | +42.3 % [+13.9, +70.7] | 51 | -7.8 % [-16.5, +0.8] |

**Guard: >= 5 old trades with mean <= +0 % -> ACTIVE: blocking (passed the new-data check)**

Coins REJECTED by this guard (all data, time order; for evaluation):

| sender | recipient | coin | old coins finished | rose >= 2x | rug without rise | old trades | mean old trade | our trade on this coin |
|---|---|---|--:|--:|--:|--:|--:|--:|
| 8DfH..m8hU | 3b57..P334 | JECR..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.5 % |
| 8DfH..m8hU | HyiL..yxHp | pZpH..pump | 7 | 0 | 5 | 7 | -14.1 % | -10.1 % |
| 8DfH..m8hU | J8t4..7THY | CCA4..pump | 7 | 0 | 5 | 7 | -14.1 % | -8.3 % |
| 8DfH..m8hU | Has9..4z2E | B7LN..pump | 7 | 0 | 5 | 7 | -14.1 % | -8.3 % |
| 8DfH..m8hU | HHap..1sdP | dQ93..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.5 % |
| 8DfH..m8hU | 2ycf..L34r | bWPU..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| 8DfH..m8hU | HTun..K4yw | GeH3..pump | 7 | 0 | 5 | 7 | -14.1 % | +5.2 % |
| 8DfH..m8hU | Gef6..Fg9c | CrsW..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.8 % |
| 8DfH..m8hU | Get9..sQXh | 8QP6..pump | 7 | 0 | 5 | 7 | -14.1 % | +3.4 % |
| 8DfH..m8hU | 12kq..PwNL | EDat..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.7 % |
| 8DfH..m8hU | HVz6..MRSA | 2qJX..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| 8DfH..m8hU | 2p3X..E1CK | HpiV..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| 8DfH..m8hU | BYze..iFZa | 8zjE..pump | 8 | 0 | 5 | 8 | -12.6 % | -2.0 % |
| iGdF..Sdwu | Cs5o..eeKr | CpNH..pump | 6 | 0 | 3 | 6 | -0.2 % | +43.2 % |
| Cc3b..TCu6 | x72C..nSNK | BGWD..pump | 35 | 9 | 10 | 29 | -3.0 % | -2.0 % |
| iGdF..Sdwu | 97ne..knVW | Hi6S..pump | 18 | 0 | 5 | 17 | -1.1 % | -2.0 % |
| AobV..SyrS | BoW7..7a5e | 7i1f..pump | 16 | 4 | 0 | 16 | -42.3 % | -9.7 % |
| 8DfH..m8hU | 8J9c..Naey | o349..pump | 20 | 0 | 7 | 20 | -6.6 % | -2.0 % |
| 5F1s..xUq1 | 63f3..4Jo2 | Gbwt..pump | 62 | 4 | 46 | 57 | -9.0 % | -2.0 % |
| iGdF..Sdwu | 4oWG..ZpxL | 7cWU..pump | 19 | 0 | 5 | 18 | -1.2 % | -1.5 % |
| 8DfH..m8hU | YE4p..VkHX | Gfhs..pump | 21 | 0 | 7 | 21 | -6.4 % | -1.4 % |
| iGdF..Sdwu | C2R8..jA3V | 7oaB..pump | 19 | 0 | 5 | 18 | -1.2 % | +143.3 % |
| Cc3b..TCu6 | 6DA5..H3N5 | BZWc..pump | 53 | 10 | 14 | 37 | -6.3 % | -0.7 % |
| Cc3b..TCu6 | Cxt7..Phqb | GA17..pump | 53 | 10 | 14 | 37 | -6.3 % | +6.1 % |
| 5F1s..xUq1 | Bnio..2hK1 | HN7D..pump | 65 | 4 | 48 | 60 | -11.3 % | -7.4 % |
| 5F1s..xUq1 | BCE2..z5dM | 5nk7..pump | 65 | 4 | 48 | 60 | -11.3 % | +26.6 % |
| Cc3b..TCu6 | 73X4..rZrT | 6PVi..pump | 54 | 10 | 15 | 38 | -6.2 % | -2.0 % |
| Cc3b..TCu6 | 3v2L..WeJ9 | 6sUL..pump | 54 | 10 | 15 | 38 | -6.2 % | -2.0 % |
| 5F1s..xUq1 | CqMY..6W6M | 6aQ9..pump | 65 | 4 | 48 | 60 | -11.3 % | -18.2 % |
| 49tk..F9Zc | 7C8B..Zywk | 5D3i..pump | 17 | 5 | 12 | 17 | -23.9 % | +57.3 % |
| 5F1s..xUq1 | 6Vcg..An4G | 5Run..pump | 66 | 5 | 48 | 61 | -11.3 % | -38.5 % |
| 8DfH..m8hU | A8oA..ztVh | AXZ8..pump | 58 | 6 | 24 | 58 | -3.4 % | -2.0 % |
| 337Y..C9aA | 5Nmy..mLU8 | 5p66..pump | 6 | 0 | 6 | 6 | -74.1 % | -5.1 % |
| 4kCv..MrH3 | E24S..Dia4 | 4J64..pump | 37 | 2 | 34 | 37 | -6.4 % | +36.4 % |
| 5F1s..xUq1 | AyhR..Kkt5 | DZqK..pump | 94 | 15 | 54 | 89 | -2.9 % | -1.8 % |
| 5F1s..xUq1 | 8vYp..xzx6 | FWMt..pump | 96 | 15 | 54 | 91 | -2.6 % | -66.1 % |
| AobV..SyrS | 7ijL..7Jk5 | 6Ssb..pump | 21 | 5 | 3 | 21 | -17.9 % | -51.3 % |
| Cc3b..TCu6 | BDZv..xC9o | DJqW..pump | 64 | 11 | 18 | 48 | -10.1 % | -2.0 % |
| 4vBN..NMMR | 8WZw..9iLV | 32ua..pump | 11 | 2 | 3 | 8 | -22.5 % | -12.6 % |
| 8DfH..m8hU | J6Q9..Fjeg | 8pF2..pump | 77 | 11 | 24 | 77 | -7.1 % | -21.3 % |
| 337Y..C9aA | 5Nmy..mLU8 | 6bNZ..pump | 7 | 0 | 6 | 7 | -72.8 % | -62.4 % |
| 8DfH..m8hU | DdBW..YdMN | GDVt..pump | 79 | 11 | 24 | 77 | -7.1 % | -5.2 % |
| FH8B..GKMp | 22Mj..4Pp6 | 7N6E..pump | 121 | 20 | 51 | 91 | -1.9 % | -2.0 % |
| BQZi..NBfx | FjLa..83e5 | C3wF..2aUr | 17 | 2 | 0 | 17 | -5.0 % | -2.0 % |
| HYky..347L | GyGp..ptu5 | FMs2..pump | 9 | 1 | 6 | 8 | -45.4 % | -2.0 % |
| 337Y..C9aA | 5Nmy..mLU8 | BgpX..pump | 7 | 0 | 6 | 7 | -72.8 % | -73.8 % |
| 5F1s..xUq1 | FBgz..mjpz | C8U9..pump | 108 | 19 | 54 | 103 | -2.5 % | -2.0 % |
| 8DfH..m8hU | FccE..GQNq | E4TC..pump | 79 | 11 | 24 | 77 | -7.1 % | -2.0 % |
| EuQP..1fcJ | 7JXZ..MxZs | 2HEu..Veq5 | 50 | 4 | 26 | 50 | -15.2 % | +80.8 % |
| 8DfH..m8hU | 7qMM..h35C | 7Zma..pump | 82 | 11 | 24 | 79 | -6.9 % | +5.7 % |
| 54HL..9Je1 | A6TJ..T9by | 2FJu..pump | 5 | 3 | 0 | 5 | -12.0 % | +19.3 % |
| 6THo..i3UC | DFPJ..GSKz | HL25..pump | 7 | 1 | 0 | 7 | -5.3 % | -2.0 % |
| 23RT..8GHo | DYd3..DSm5 | D2hM..pump | 6 | 0 | 0 | 6 | -1.9 % | -2.1 % |
| 8DfH..m8hU | Hiv4..6zo5 | E6Hw..pump | 84 | 11 | 24 | 81 | -6.8 % | -21.4 % |
| Cc3b..TCu6 | 9h6z..V8UV | 8KyQ..pump | 80 | 11 | 18 | 64 | -10.5 % | +19.6 % |
| H9Dt..WNCN | E24S..Dia4 | DxVk..pump | 50 | 2 | 34 | 50 | -6.1 % | +9.5 % |
| 5F1s..xUq1 | 6g7z..84LQ | FbrA..pump | 111 | 19 | 54 | 106 | -0.6 % | +1.4 % |
| 8DfH..m8hU | HpCS..jMsk | Ho97..pump | 86 | 11 | 24 | 83 | -6.7 % | +10.6 % |
| 8DfH..m8hU | 3W76..gJCc | 673F..YQ4n | 88 | 11 | 24 | 84 | -6.4 % | +40.9 % |
| 8DfH..m8hU | AE2D..4r5w | 8Xyn..pump | 89 | 11 | 24 | 84 | -6.4 % | -0.3 % |
| Cc3b..TCu6 | 9h6z..V8UV | 2ER4..pump | 93 | 11 | 18 | 74 | -9.6 % | +22.6 % |
| G1N2..w9Pr | 8GjT..AArP | GkJj..pump | 17 | 3 | 0 | 16 | -7.6 % | -2.0 % |
| JAaj..41rU | 9DyS..yeCE | Fxng..pump | 20 | 0 | 4 | 10 | -23.4 % | -101.9 % |
| 8DfH..m8hU | 9JDW..MbpT | HDK1..pump | 90 | 11 | 24 | 84 | -6.4 % | -1.4 % |
| A6Sv..2ibk | 2VGm..XrDQ | Cjv9..pump | 18 | 1 | 0 | 18 | -4.3 % | +26.4 % |
| 5njZ..qLWZ | AKCi..tadg | 8YQv..pump | 38 | 0 | 28 | 38 | -13.3 % | -63.3 % |
| 8DfH..m8hU | 8BTD..8exM | 2oH4..pump | 90 | 11 | 24 | 84 | -6.4 % | -2.0 % |
| AobV..SyrS | 7ijL..7Jk5 | Cf6g..pump | 22 | 5 | 3 | 22 | -19.4 % | -82.2 % |
| 8DfH..m8hU | 2Ped..EZVt | 3YV4..pump | 90 | 11 | 24 | 84 | -6.4 % | -2.0 % |
| 8DfH..m8hU | aeEz..3o5t | Byyh..pump | 90 | 11 | 24 | 84 | -6.4 % | -0.7 % |
| 8DfH..m8hU | CTpm..tdEG | EQNz..pump | 90 | 11 | 24 | 84 | -6.4 % | +4.7 % |
| 8DfH..m8hU | CcjK..npJq | 6Wdq..pump | 90 | 11 | 24 | 84 | -6.4 % | -2.0 % |
| 8DfH..m8hU | 21yx..w2v7 | 7bmX..pump | 90 | 11 | 24 | 84 | -6.4 % | +1.6 % |
| 8DfH..m8hU | 3UMr..xXpV | EYfR..pump | 90 | 11 | 24 | 84 | -6.4 % | -2.0 % |
| 8DfH..m8hU | 3Xid..akbw | FgKJ..pump | 90 | 11 | 24 | 84 | -6.4 % | -0.0 % |
| 8DfH..m8hU | 4pS2..U94N | 8DNQ..pump | 90 | 11 | 24 | 84 | -6.4 % | -1.8 % |
| JAaj..41rU | 9DyS..yeCE | DoRG..pump | 20 | 0 | 4 | 10 | -23.4 % | +13.4 % |
| 9gXC..UsH9 | 4ngy..P7eK | 3BvP..pump | 9 | 1 | 6 | 8 | -45.4 % | -2.1 % |
| 8DfH..m8hU | 8T1o..Z6zn | 2LLN..pump | 90 | 11 | 24 | 84 | -6.4 % | -1.4 % |
| 5F1s..xUq1 | DDg5..YZW6 | 7d3S..pump | 114 | 19 | 54 | 109 | -1.2 % | -2.0 % |
| Cc3b..TCu6 | 9h6z..V8UV | Gmvn..pump | 93 | 11 | 18 | 74 | -9.6 % | +66.9 % |
| 2AQd..Picm | HhLB..NoQW | 9jXo..pump | 18 | 0 | 2 | 8 | -6.0 % | +7.6 % |
| JBXk..GxKT | Ec59..NfHQ | Dg4z..pump | 15 | 1 | 5 | 8 | -0.8 % | -8.1 % |
| Cc3b..TCu6 | 7ETW..byvi | EZPx..pump | 95 | 12 | 18 | 76 | -4.1 % | +6.2 % |
| AobV..SyrS | D8na..C7yt | JDEC..pump | 52 | 15 | 4 | 52 | -5.7 % | -36.0 % |
| 4YFH..X3F1 | 7JXZ..MxZs | 55Yh..T8uj | 61 | 5 | 26 | 61 | -12.0 % | -65.6 % |
| 9tik..QiME | p3e7..iqCo | GDTZ..pump | 5 | 0 | 0 | 5 | -4.4 % | -1.8 % |
| 8DfH..m8hU | 4sNG..2qPB | Hy59..pump | 98 | 11 | 24 | 89 | -6.6 % | -2.0 % |
| 8DfH..m8hU | 93oA..P4oo | CP3Y..pump | 94 | 11 | 24 | 85 | -6.6 % | +13.8 % |
| 4YFH..X3F1 | GKrw..8fRm | 3516..pump | 63 | 5 | 26 | 63 | -11.8 % | -44.8 % |
| 4EHE..2jCX | 6CF7..ffxB | 3cyP..pump | 52 | 15 | 4 | 52 | -5.7 % | -2.0 % |
| EB6w..ofHo | CSnQ..tbe5 | 48kW..pump | 39 | 11 | 0 | 26 | -3.1 % | -29.7 % |
| 8DfH..m8hU | BEz4..mVV9 | CwGg..pump | 98 | 11 | 24 | 89 | -6.6 % | +13.4 % |
| 5F1s..xUq1 | H8GJ..P2uQ | DQAo..pump | 115 | 19 | 54 | 110 | -2.0 % | +31.4 % |
| EuQP..1fcJ | Aauh..jb3D | FwwX..pump | 67 | 6 | 28 | 66 | -10.1 % | -2.0 % |
| 8DfH..m8hU | C1mJ..53u9 | CJ46..pump | 99 | 11 | 24 | 90 | -6.6 % | -1.8 % |
| 8DfH..m8hU | 8uMq..F2PC | 8JeY..pump | 99 | 11 | 24 | 90 | -6.6 % | +2.0 % |
| 8DfH..m8hU | 5du2..CAnD | G1ap..pump | 99 | 11 | 24 | 90 | -6.6 % | -61.9 % |
| G9X7..Q3FE | 7ZsA..MVQg | 375n..pump | 30 | 1 | 6 | 18 | -7.4 % | -0.0 % |
| 3L57..JK2u | B9un..PMQf | 8wX4..pump | 12 | 0 | 4 | 12 | -9.8 % | -23.9 % |
| AobV..SyrS | D8na..C7yt | 5XXL..pump | 52 | 15 | 4 | 52 | -5.7 % | -45.4 % |
| Cc3b..TCu6 | 7gwF..dwUd | 4gjm..pump | 102 | 12 | 18 | 82 | -3.9 % | +25.8 % |
| FsKt..1UJS | rYxj..x5sv | 6bDU..pump | 16 | 0 | 13 | 11 | -2.9 % | -2.0 % |
| 8DfH..m8hU | Htiz..YkpJ | BJgC..pump | 103 | 11 | 24 | 94 | -6.7 % | +32.0 % |
| Fnca..ktLj | 45Ad..Y5dE | 9yDY..pump | 8 | 0 | 2 | 8 | -24.3 % | -2.3 % |
| 6LY1..zkzF | GS4R..bJpU | 5sw9..pump | 18 | 3 | 0 | 16 | -7.6 % | -1.3 % |
| AafG..hUvH | AJUp..n5mh | 38TG..pump | 10 | 1 | 3 | 8 | -0.5 % | -1.9 % |
| 8DfH..m8hU | 5riJ..Nmy6 | BqD7..pump | 105 | 11 | 24 | 95 | -6.8 % | -10.0 % |
| Cc3b..TCu6 | 7gwF..dwUd | DhvJ..pump | 102 | 12 | 18 | 82 | -3.9 % | +25.8 % |
| 9EAj..LVKe | 7JXZ..MxZs | 2trw..ezgp | 98 | 8 | 28 | 98 | -5.9 % | -82.2 % |

## ML-2: is our fast trade on a coin from that wallet profitable? (decides RAM; in RAM = buy at once)

1028 tradable coins from wallets that received a transfer (421 profitable). Coins found by the Helius trace go into the sender report card.
Latih 479 / uji 154 coin (urut waktu).

## ML-2 feature test A: report card without trade track record

2128 settings tried. Best on validation: **pohon depth 2, 40 pohon, lr 0.03, min_leaf 3, lambda 1** (validation log-loss -0.00000).

| test data (154 rows, 61 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| no model (old mean) | 0.68006 | 0.500 | 0.396 |
| tuned | 0.69139 | 0.417 | 0.364 |

Log-loss change (95 %): [-0.00138, +0.02478] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.512 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.02177, not enough data, -0.25901 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

## ML-2 feature test B: + our trade track record (sender's and parent wallets' old coins)

2128 settings tried. Best on validation: **pohon depth 2, 40 pohon, lr 0.03, min_leaf 3, lambda 1** (validation log-loss -0.00000).

| test data (154 rows, 61 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: without trade track record | 0.69139 | 0.417 | 0.364 |
| tuned | 0.69296 | 0.409 | 0.359 |

Log-loss change (95 %): [-0.00296, +0.00646] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.497 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.02608, not enough data, -0.24883 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

- **trade track record passes** (B better than A on test data): **NO** -> off (not used by the model)

## ML-2 (Algorithm 2): sender report card -> into RAM (= buy at once) or not

2128 settings tried. Best on validation: **pohon depth 2, 40 pohon, lr 0.03, min_leaf 3, lambda 1** (validation log-loss -0.00000).

| test data (154 rows, 61 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| no model (old mean) | 0.68006 | 0.500 | 0.396 |
| tuned | 0.69139 | 0.417 | 0.364 |

Log-loss change (95 %): [-0.00138, +0.02478] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.512 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.02177, not enough data, -0.25901 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

### Training rules from papers (A/B on the same test data)

| rule | test log-loss | test AUC | test PR-AUC | change vs chosen model (95 %, Bonferroni-corrected) | result |
|---|--:|--:|--:|---|---|
| chosen model (no new rule) | 0.69139 | 0.417 | 0.364 | - | - |
| newer data weighted more (tau 12 h; Gama 2014) | 0.72053 | 0.413 | 0.370 | [+0.00286, +0.05781] | kalah / sama -> dibuang |
| newer data weighted more (tau 48 h; Gama 2014) | 0.74331 | 0.391 | 0.352 | [+0.02020, +0.08818] | kalah / sama -> dibuang |
| weight = size of each coin's win/loss (cost-sensitive, Elkan 2001) | 0.93838 | 0.476 | 0.382 | [+0.12242, +0.37227] | kalah / sama -> dibuang |
| drop 0 negatives that may be mislabelled (Frenay 2014) | 0.69139 | 0.417 | 0.364 | [+0.00000, +0.00000] | kalah / sama -> dibuang |

Profit simulation (fast trade as in the label above; costs 2 %):

| method | buys | mean profit per buy | wins | 95 % |
|---|--:|--:|--:|---|
| buy every test coin | 154 | +32.4 % | 61 | [+15.0 %, +51.8 %] |

- shadow model saved to data/intel/models/ml2_SHADOW.txt (only to watch its predictions; it does not decide RAM)

No threshold is profitable on validation data. Decision: **NOT installed**.

# Funnel: transfer (Alg 1) -> sender history (Alg 2) -> ML-1 -> ML-2 -> RAM (execcards 1797022218995)

Strict order: a new transfer is scored by ML-2 and stored only AFTER Algorithm 2 (Helius history) has finished for its sender.

- Helius in .rpc.env: **yes**
- senders fully traced: 2784
- new senders sent to the Algorithm 2 queue this time: 17

| stage | count |
|---|--:|
| candidate transfers scored by ML-1 (`ml_scores`) | 42438 |
| waiting for Algorithm 2 (Helius history not finished) | 31805 |
| ML-2 has not passed its test | 4564 |
| ML-1: create probability below the limit | 2691 |
| Algorithm 2: bad track record (our trades on its old coins lose) | 1827 |
| already created a coin (card done) | 1551 |
| **wallets in RAM (exec_cards)** | **0** |

- RAM guard (Algorithm 2): reject a sender if >= 5 of our trades on its old coins (including via parent wallets) average <= +0 %; ACTIVE (blocking)
- ML-1 limit (`alg4_min_p_create`): 0.05
- ML-2: has not passed its test (list empty)
- Algorithm 4: a wallet in RAM that creates a coin = BUY at once (no more analysis, no ML-3)
- the rejected ones are only stored in DuckDB `transfer_archive` (training material), not loaded into RAM.
- evaluation log `ml_decision_log` (ALL decisions, good and bad, with the model that decided): 81095 rows, 15796 new this time.
- no buy order is sent by the program yet: `live sniper` records BUY/SKIP decisions in `alg4_hits`.

## ML-2 predictions (shadow): SHADOW 1797020958 (passed test: no)

Probability that the recipient wallet's coin rises >= 2x, from the sender report card (gRPC + Helius). **Prediction only: does not decide RAM** until the model passes its test.

- transfers whose sender finished Algorithm 2: 10330
- threshold (from validation data): 1.000 -> would go into RAM: **0**, not: 10330

| ML-2 probability | ML-1 probability | sender | recipient | creators funded before | their coins | bad coins / finished | shadow decision | status now |
|--:|--:|---|---|--:|--:|--:|---|---|
| 52.6 % | 6.1 % | 69ai..VSM1 | Eft2..DKay | 1 | 10 | 10 / 10 | no | ML-2 has not passed its test |
| 52.5 % | 0.9 % | 9cDD..TTAX | HDLH..oyJB | 3 | 14 | - (none yet) | no | ML-1: create probability below the limit |
| 52.5 % | 2.5 % | BmFd..ymy6 | BJaf..M9CR | 15 | 15 | 7 / 7 | no | ML-1: create probability below the limit |
| 52.5 % | 1.3 % | 9cDD..TTAX | 6nEQ..kS8u | 3 | 14 | - (none yet) | no | ML-1: create probability below the limit |
| 52.5 % | 23.7 % | 5njZ..qLWZ | Hoji..nD9F | 1 | 16 | - (none yet) | no | ML-2 has not passed its test |
| 52.3 % | 6.4 % | 2UPz..Mt4s | 6Rsv..gsSX | 19 | 63 | 8 / 12 | no | ML-2 has not passed its test |
| 52.3 % | 5.3 % | FohL..cLcr | DMZU..V6bb | 10 | 97 | 55 / 61 | no | Algorithm 2: bad track record (our trades on its old coins lose) |
| 51.9 % | 7.2 % | 9jzY..ppnK | 32kd..hfvW | 3 | 25 | 14 / 14 | no | ML-2 has not passed its test |
| 51.9 % | 0.6 % | 8JUE..gxfF | H5Sr..9xxR | 7 | 13 | 1 / 1 | no | ML-1: create probability below the limit |
| 51.7 % | 0.7 % | 6LY1..zkzF | gs79..7f5z | 2 | 13 | - (none yet) | no | ML-1: create probability below the limit |
| 51.7 % | 0.6 % | 6LY1..zkzF | B1aP..svg6 | 2 | 13 | - (none yet) | no | ML-1: create probability below the limit |
| 51.7 % | 22.5 % | CviK..nJUN | DE8L..UVDC | 3 | 14 | 0 / 11 | no | ML-2 has not passed its test |
| 51.7 % | 38.8 % | CviK..nJUN | 8FVi..pump | 3 | 14 | 0 / 11 | no | ML-2 has not passed its test |
| 51.7 % | 34.7 % | CviK..nJUN | 7Ess..pump | 3 | 14 | 0 / 11 | no | ML-2 has not passed its test |
| 51.7 % | 26.5 % | CviK..nJUN | CJZz..pump | 3 | 14 | 0 / 11 | no | ML-2 has not passed its test |
| 51.7 % | 28.1 % | CviK..nJUN | 5J2e..pump | 3 | 14 | 0 / 11 | no | ML-2 has not passed its test |
| 51.7 % | 33.9 % | CviK..nJUN | 8uNS..pump | 3 | 14 | 0 / 11 | no | ML-2 has not passed its test |
| 51.7 % | 19.1 % | CviK..nJUN | BinN..pump | 3 | 14 | 0 / 11 | no | ML-2 has not passed its test |
| 51.7 % | 14.5 % | CviK..nJUN | AVN6..pump | 3 | 14 | 0 / 11 | no | ML-2 has not passed its test |
| 51.7 % | 0.1 % | CviK..nJUN | jiJh..91L7 | 3 | 14 | 0 / 11 | no | ML-1: create probability below the limit |

# Live prediction check (A precision, B lead time, C generalization) — run at 1797022224988

K28 rules: only scores BEFORE the recipient's create; lead time from the FIRST score >= tau; created = within horizon H after that score; recipients whose H has not closed are censored (left out). 36075 scored recipients.

## Horizon H = 1 h

base rate (all scored recipients with a closed horizon, sampling-weighted): 0.32 % of 31855 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 9187 | 572 | 6.2 % [5.8-6.7 %] | 19.7x |
| 0.1 | 4613 | 439 | 9.5 % [8.7-10.4 %] | 30.2x |
| 0.3 | 1217 | 272 | 22.4 % [20.1-24.8 %] | 70.8x |
| 0.5 | 445 | 167 | 37.5 % [33.2-42.1 %] | 118.9x |
| 0.7 | 186 | 93 | 50.0 % [42.9-57.1 %] | 158.4x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 572 | 239 s | 9 s | 2154 s | 550 |
| 0.1 | 439 | 232 s | 9 s | 2238 s | 427 |
| 0.3 | 272 | 201 s | 9 s | 2249 s | 266 |
| 0.5 | 167 | 199 s | 9 s | 1826 s | 164 |
| 0.7 | 93 | 163 s | 9 s | 2183 s | 93 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 2620 | 328 | 12.5 % [11.3-13.8 %] |
| 0.3 | 869 | 226 | 26.0 % [23.2-29.0 %] |
| 0.5 | 346 | 144 | 41.6 % [36.5-46.9 %] |

## Horizon H = 24 h

base rate (all scored recipients with a closed horizon, sampling-weighted): 3.88 % of 8106 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 2293 | 639 | 27.9 % [26.1-29.7 %] | 7.2x |
| 0.1 | 1082 | 489 | 45.2 % [42.3-48.2 %] | 11.7x |
| 0.3 | 354 | 308 | 87.0 % [83.1-90.1 %] | 22.4x |
| 0.5 | 205 | 186 | 90.7 % [86.0-94.0 %] | 23.4x |
| 0.7 | 112 | 104 | 92.9 % [86.5-96.3 %] | 23.9x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 639 | 321 s | 10 s | 3894 s | 617 |
| 0.1 | 489 | 303 s | 11 s | 3648 s | 477 |
| 0.3 | 308 | 332 s | 9 s | 4295 s | 302 |
| 0.5 | 186 | 328 s | 9 s | 3648 s | 183 |
| 0.7 | 104 | 223 s | 9 s | 3648 s | 104 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 363 | 363 | 100.0 % [99.0-100.0 %] |
| 0.3 | 253 | 253 | 100.0 % [98.5-100.0 %] |
| 0.5 | 160 | 160 | 100.0 % [97.7-100.0 %] |

## Horizon H = 72 h (owner horizon)

base rate (all scored recipients with a closed horizon, sampling-weighted): 3.88 % of 8106 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 2293 | 639 | 27.9 % [26.1-29.7 %] | 7.2x |
| 0.1 | 1082 | 489 | 45.2 % [42.3-48.2 %] | 11.7x |
| 0.3 | 354 | 308 | 87.0 % [83.1-90.1 %] | 22.4x |
| 0.5 | 205 | 186 | 90.7 % [86.0-94.0 %] | 23.4x |
| 0.7 | 112 | 104 | 92.9 % [86.5-96.3 %] | 23.9x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 639 | 321 s | 10 s | 3894 s | 617 |
| 0.1 | 489 | 303 s | 11 s | 3648 s | 477 |
| 0.3 | 308 | 332 s | 9 s | 4295 s | 302 |
| 0.5 | 186 | 328 s | 9 s | 3648 s | 183 |
| 0.7 | 104 | 223 s | 9 s | 3648 s | 104 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 363 | 363 | 100.0 % [99.0-100.0 %] |
| 0.3 | 253 | 253 | 100.0 % [98.5-100.0 %] |
| 0.5 | 160 | 160 | 100.0 % [97.7-100.0 %] |

# Paper-trading simulation (live, NO real buy) — 1892 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 1121 | 951 | 99/951 = 10.4 % [CI 8.6-12.5 %] | -54.4 % | -517.68 | 0.13 | {"flat": 8, "moonshot/up": 2, "quiet": 180, "rug": 931} | {"DEV_SOLD": 419, "DRAINED": 61, "NO_ENTRY": 170, "SL": 347, "TIME": 39, "TP": 85} |
| LOW_P | 726 | 595 | 54/595 = 9.1 % [CI 7.0-11.7 %] | -62.0 % | -368.66 | 0.10 | {"down": 1, "flat": 2, "moonshot/up": 4, "quiet": 140, "rug": 579} | {"CREATOR_EARLY": 2, "DEV_SOLD": 208, "DRAINED": 47, "NO_ENTRY": 131, "SL": 233, "TIME": 61, "TP": 44} |
| SKIP_BAD | 45 | 44 | 0/44 = 0.0 % [CI 0.0-8.0 %] | -74.3 % | -32.69 | 0.00 | {"quiet": 4, "rug": 41} | {"CREATOR_EARLY": 17, "DEV_SOLD": 7, "DRAINED": 6, "NO_ENTRY": 1, "SL": 12, "TIME": 2} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 353 | 274 | 17/274 = 6.2 % [CI 3.9-9.7 %] | -56.1 % | -153.68 | 0.06 | {"flat": 3, "moonshot/up": 1, "quiet": 88, "rug": 261} | {"CREATOR_EARLY": 3, "DEV_SOLD": 128, "DRAINED": 31, "NO_ENTRY": 79, "SL": 88, "TIME": 14, "TP": 10} |
| p 0.5-0.7 | 295 | 259 | 30/259 = 11.6 % [CI 8.2-16.1 %] | -54.0 % | -139.94 | 0.15 | {"flat": 3, "quiet": 38, "rug": 254} | {"CREATOR_EARLY": 14, "DEV_SOLD": 115, "DRAINED": 9, "NO_ENTRY": 36, "SL": 90, "TIME": 5, "TP": 26} |
| p 0.3-0.5 | 518 | 462 | 52/462 = 11.3 % [CI 8.7-14.5 %] | -55.6 % | -256.76 | 0.15 | {"flat": 2, "moonshot/up": 1, "quiet": 58, "rug": 457} | {"DEV_SOLD": 183, "DRAINED": 27, "NO_ENTRY": 56, "SL": 181, "TIME": 22, "TP": 49} |
| p 0.1-0.3 | 356 | 299 | 27/299 = 9.0 % [CI 6.3-12.8 %] | -59.5 % | -178.00 | 0.10 | {"down": 1, "flat": 2, "moonshot/up": 1, "quiet": 60, "rug": 292} | {"CREATOR_EARLY": 2, "DEV_SOLD": 110, "DRAINED": 31, "NO_ENTRY": 57, "SL": 125, "TIME": 10, "TP": 21} |
| p 0.05-0.1 | 370 | 296 | 27/296 = 9.1 % [CI 6.3-12.9 %] | -64.4 % | -190.66 | 0.10 | {"moonshot/up": 3, "quiet": 80, "rug": 287} | {"DEV_SOLD": 98, "DRAINED": 16, "NO_ENTRY": 74, "SL": 108, "TIME": 51, "TP": 23} |

## $100 account, 1/4 Kelly (BUY trades in time order; a stake uses only trades closed before it opened, K26)

trades 951, final equity $100.00 (+0.0 %), max drawdown 0.0 %

| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |
|---|---|---|---|---|---|---|---|---|---|
| 1 | BCxyJ7kj | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.47x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 2 | 8HRoiWzu | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 3 | GAq7ZnxL | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.41x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 4 | 7ecE2Zaa | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | DRAINED | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 5 | EeprCCoz | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.47x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 6 | 5gec6j9t | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 7 | EPMRKWti | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.36x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 8 | 2F64B4AV | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 9 | 8qWXmECg | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 10 | Edv4YaEe | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.46x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 11 | HRV8Y4VB | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 12 | 7fThmVS3 | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.47x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 13 | FoTrUT3v | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 14 | 71HeXLHZ | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.38x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 15 | JB93NPH7 | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 16 | FScLQQAa | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TIME | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 17 | AMVg9Xgd | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.44x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 18 | 558tQ6tg | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.36x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 19 | Bej6W4EZ | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 20 | 54trkFu7 | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.46x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 21 | HKppvUAp | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.37x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 22 | 5QTzcU6D | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TIME | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 23 | C54U8fUa | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 24 | Hr8FkTTu | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.43x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 25 | 6JSKDruf | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TIME | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |

