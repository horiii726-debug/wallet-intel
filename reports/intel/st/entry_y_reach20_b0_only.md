# wtrain: /tmp/e_y_reach20.tsv

Rows 15242: train 7435 (to 1797008163796), validation 639, test 4573 (from 1797012800023, newest 30 %). Purge 3600 s. Features: dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol.

Settings chosen on validation: depth 2, rounds 100, lr 0.1, min_leaf_hess 2 (validation log-loss 0.11902).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4573 / 251 |
| log-loss, no model (train base rate 0.0611) | 0.21301 |
| log-loss, model (calibrated) | 0.09745 |
| log-loss, model (raw) | 0.09743 |
| AUC | 0.956 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 247 | 152 | 61.5 % | 60.6 % |
| 0.5 | 142 | 107 | 75.4 % | 42.6 % |
| 0.6 | 103 | 80 | 77.7 % | 31.9 % |
| 0.7 | 76 | 65 | 85.5 % | 25.9 % |
| 0.8 | 60 | 53 | 88.3 % | 21.1 % |
| 0.9 | 32 | 28 | 87.5 % | 11.2 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.965 |
| AUC on test rows | 0.956 |
| gap (train − test) | 0.009 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 9 | 90.0 % |
| top 25 | 21 | 84.0 % |
| top 50 | 45 | 90.0 % |
| top 100 | 77 | 77.0 % |
| top 200 | 136 | 68.0 % |
| top 500 | 212 | 42.4 % |
