# wtrain: /tmp/e_rug.tsv

Rows 15242: train 7435 (to 1797008163796), validation 639, test 4573 (from 1797012800023, newest 30 %). Purge 3600 s. Features: dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.51906).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4573 / 1401 |
| log-loss, no model (train base rate 0.2561) | 0.62254 |
| log-loss, model (calibrated) | 0.55076 |
| log-loss, model (raw) | 0.55382 |
| AUC | 0.696 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2413 | 1037 | 43.0 % | 74.0 % |
| 0.5 | 0 | 0 | 0.0 % | 0.0 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.723 |
| AUC on test rows | 0.696 |
| gap (train − test) | 0.027 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 6 | 60.0 % |
| top 25 | 15 | 60.0 % |
| top 50 | 30 | 60.0 % |
| top 100 | 49 | 49.0 % |
| top 200 | 93 | 46.5 % |
| top 500 | 226 | 45.2 % |
