# Known-creator watch — held-out test (step T2)

Program `knowneval` (rules in its header). Creates 34420, wallets 7455, capture gaps > 10 min: 12 (total 18620 min).
Train = first 20652 creates (labels censored at the split), test = last 13768.

## Horizon 60 min

Test: 13125 labelled examples (643 censored), 10814 positives. Brier 0.0955 vs constant baseline 0.1471 (train rate 0.778).

| k (creates so far) | train n | predicted p | test n | test actual | |diff| |
|---|--:|--:|--:|--:|--:|
| 1 | 4032 | 0.348 | 1912 | 0.333 | 0.015 |
| 2 | 1503 | 0.683 | 741 | 0.625 | 0.058 |
| 3-4 | 1877 | 0.795 | 955 | 0.750 | 0.045 |
| 5-9 | 2555 | 0.881 | 1516 | 0.835 | 0.046 |
| 10+ | 8413 | 0.967 | 8001 | 0.967 | 0.001 |

| τ | alerts (test) | precision | test creates warned (recall) | median lead s |
|--:|--:|--:|--:|--:|
| 0.0 | 13125 | 0.824 | 10895 of 13768 = 79.1 % | 66 |
| 0.3 | 13125 | 0.824 | 10895 of 13768 = 79.1 % | 66 |
| 0.5 | 11213 | 0.908 | 10246 of 13768 = 74.4 % | 64 |
| 0.7 | 10472 | 0.928 | 9780 of 13768 = 71.0 % | 64 |
| 0.8 | 9517 | 0.946 | 9056 of 13768 = 65.8 % | 62 |

Gates: positives ≥ 30 true · Brier < baseline true · calibration ≤ 0.10 true → **PASS**

## Horizon 10 min

Test: 13611 labelled examples (157 censored), 9603 positives. Brier 0.1447 vs constant baseline 0.2148 (train rate 0.622).

| k (creates so far) | train n | predicted p | test n | test actual | |diff| |
|---|--:|--:|--:|--:|--:|
| 1 | 4819 | 0.203 | 2114 | 0.215 | 0.012 |
| 2 | 1638 | 0.462 | 807 | 0.429 | 0.033 |
| 3-4 | 1985 | 0.586 | 1019 | 0.557 | 0.028 |
| 5-9 | 2675 | 0.684 | 1574 | 0.668 | 0.016 |
| 10+ | 8487 | 0.879 | 8097 | 0.887 | 0.008 |

| τ | alerts (test) | precision | test creates warned (recall) | median lead s |
|--:|--:|--:|--:|--:|
| 0.0 | 13611 | 0.706 | 9638 of 13768 = 70.0 % | 57 |
| 0.3 | 11497 | 0.796 | 9178 of 13768 = 66.7 % | 56 |
| 0.5 | 10690 | 0.823 | 8832 of 13768 = 64.1 % | 56 |
| 0.7 | 8097 | 0.887 | 7204 of 13768 = 52.3 % | 54 |
| 0.8 | 8097 | 0.887 | 7204 of 13768 = 52.3 % | 54 |

Gates: positives ≥ 30 true · Brier < baseline true · calibration ≤ 0.10 true → **PASS**

Reference (reports/intel/alg1/recall.md): the funding path caught 11.6 % of all creates with a clean funding; its candidates hold about 0.25 creators per 100.

Installed: data/intel/models/known_CURRENT.tsv (1 h table refitted on all data).
## Logistic model on the wallet's create history + create-transaction facts (`intel::kfeat`), horizon 60 min

Same train / test split. Test 13125 rows. Log-loss: logistic 0.2897 vs bucket table 0.3132; difference 95 % interval [-0.0274, -0.0197]; worst calibration gap per k bucket 0.018 (limit 0.10) → **PASS**

Installed: data/intel/models/known_logit_CURRENT.tsv (refitted on all data).

