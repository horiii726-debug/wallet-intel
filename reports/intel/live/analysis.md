# Analysis of the captured REAL data

Window: 6.2 min of capture. Wallets 18078, transfers 33579, launches (CREATE) 17, trades 2322, loader rejects 5323, duplicates removed 0.

- G3 PASS: 1 hours reconcile
- G1/G2 PASS: 0 gap ranges logged, 0 unrecovered
- G8 FAIL: 2322 trades, 673 invalid prices, 0 liquid jumps > 1000x

Launch universe: 17 creates (2.8/min); user ≠ creator 2; mayhem 8; non-SOL quote 1; variants {"unknown": 17}.

Creators with a material (≥ 0.1 SOL) funding seen in the window: 1/17 ; funding → CREATE lead p10/p50/p90 = 94.2 / 94.2 / 94.2 s.
Direct funders that funded ≥ 2 creators in the window: 0 (covering 0 creates).

Outcomes (entry ≥ 3 s, 10-min horizon, coins whose horizon closed: 17): labels {"Decline": 1, "Healthy": 1, "RugLike": 10, "Quiet": 5}; peak ≥ 2× from entry 1/17; dev first material sell p10/p50/p90 = 11.0 / 36.2 / 73.0 s.

Pipeline on the window (0.0 s): eligible fresh fundings 1599, evidence edges 10, joins 0, families (size ≥ 2) 0 (largest 0).
Fresh funded wallets that created within 30 min (observed so far): 1/1599 = 0.0006.

Not possible yet in this window: SOP warm-up (48 h), kill test (needs ≥ 4 days after warm-up), reputation, Step 8 model, Q1–Q3 accuracy (04 §2.4: ≥ 10 days, or a deep gRPC replay).
