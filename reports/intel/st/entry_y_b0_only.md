# wtrain: /tmp/e_y.tsv

Rows 15242: train 7435 (to 1797008163796), validation 639, test 4573 (from 1797012800023, newest 30 %). Purge 3600 s. Features: dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol.

Settings chosen on validation: depth 2, rounds 300, lr 0.1, min_leaf_hess 2 (validation log-loss 0.36832).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4573 / 822 |
| log-loss, no model (train base rate 0.1661) | 0.47167 |
| log-loss, model (calibrated) | 0.44515 |
| log-loss, model (raw) | 0.44005 |
| AUC | 0.669 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 209 | 121 | 57.9 % | 14.7 % |
| 0.5 | 126 | 83 | 65.9 % | 10.1 % |
| 0.6 | 92 | 62 | 67.4 % | 7.5 % |
| 0.7 | 65 | 52 | 80.0 % | 6.3 % |
| 0.8 | 49 | 47 | 95.9 % | 5.7 % |
| 0.9 | 31 | 31 | 100.0 % | 3.8 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.709 |
| AUC on test rows | 0.669 |
| gap (train − test) | 0.039 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 10 | 100.0 % |
| top 25 | 25 | 100.0 % |
| top 50 | 48 | 96.0 % |
| top 100 | 67 | 67.0 % |
| top 200 | 117 | 58.5 % |
| top 500 | 216 | 43.2 % |
