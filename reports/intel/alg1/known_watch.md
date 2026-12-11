# Known-creator watch — held-out test (step T2)

Program `knowneval` (rules in its header). Creates 15638, wallets 4147, capture gaps > 10 min: 11 (total 3032 min).
Train = first 9382 creates (labels censored at the split), test = last 6256.

## Horizon 60 min

Test: 5117 labelled examples (1139 censored), 4314 positives. Brier 0.0825 vs constant baseline 0.1416 (train rate 0.746).

| k (creates so far) | train n | predicted p | test n | test actual | |diff| |
|---|--:|--:|--:|--:|--:|
| 1 | 2136 | 0.345 | 841 | 0.350 | 0.005 |
| 2 | 779 | 0.662 | 301 | 0.754 | 0.092 |
| 3-4 | 963 | 0.778 | 394 | 0.881 | 0.102 |
| 5-9 | 1270 | 0.882 | 617 | 0.895 | 0.013 |
| 10+ | 3312 | 0.963 | 2964 | 0.976 | 0.013 |

| τ | alerts (test) | precision | test creates warned (recall) | median lead s |
|--:|--:|--:|--:|--:|
| 0.0 | 5117 | 0.843 | 4382 of 6256 = 70.0 % | 74 |
| 0.3 | 5117 | 0.843 | 4382 of 6256 = 70.0 % | 74 |
| 0.5 | 4276 | 0.940 | 4073 of 6256 = 65.1 % | 70 |
| 0.7 | 3975 | 0.954 | 3841 of 6256 = 61.4 % | 66 |
| 0.8 | 3581 | 0.962 | 3489 of 6256 = 55.8 % | 62 |

Gates: positives ≥ 30 true · Brier < baseline true · calibration ≤ 0.10 false → **FAIL**

## Horizon 10 min

Test: 5709 labelled examples (547 censored), 3775 positives. Brier 0.1384 vs constant baseline 0.2289 (train rate 0.591).

| k (creates so far) | train n | predicted p | test n | test actual | |diff| |
|---|--:|--:|--:|--:|--:|
| 1 | 2398 | 0.212 | 1263 | 0.170 | 0.042 |
| 2 | 836 | 0.440 | 367 | 0.460 | 0.020 |
| 3-4 | 999 | 0.571 | 439 | 0.592 | 0.021 |
| 5-9 | 1316 | 0.691 | 661 | 0.667 | 0.024 |
| 10+ | 3346 | 0.867 | 2979 | 0.903 | 0.036 |

| τ | alerts (test) | precision | test creates warned (recall) | median lead s |
|--:|--:|--:|--:|--:|
| 0.0 | 5709 | 0.661 | 3796 of 6256 = 60.7 % | 59 |
| 0.3 | 4446 | 0.801 | 3579 of 6256 = 57.2 % | 57 |
| 0.5 | 4079 | 0.831 | 3408 of 6256 = 54.5 % | 55 |
| 0.7 | 2979 | 0.903 | 2704 of 6256 = 43.2 % | 50 |
| 0.8 | 2979 | 0.903 | 2704 of 6256 = 43.2 % | 50 |

Gates: positives ≥ 30 true · Brier < baseline true · calibration ≤ 0.10 true → **PASS**

Reference (reports/intel/alg1/recall.md): the funding path caught 11.6 % of all creates with a clean funding; its candidates hold about 0.25 creators per 100.

NOT installed: the 1 h gates failed.
## Logistic model on the wallet's create history + create-transaction facts (`intel::kfeat`), horizon 60 min

Same train / test split. Test 5455 rows. Log-loss: logistic 0.2923 vs bucket table 0.3247; difference 95 % interval [-0.0395, -0.0256]; worst calibration gap per k bucket 0.043 (limit 0.10) → **PASS**

Installed: data/intel/models/known_logit_CURRENT.tsv (refitted on all data).

