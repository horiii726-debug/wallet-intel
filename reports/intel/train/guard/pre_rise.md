# wtrain: /tmp/e_rise2L.tsv

Rows 14823: train 7189 (to 1797008308610), validation 629, test 4447 (from 1797012913940, newest 30 %). Purge 3600 s. Features: dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol.

Settings chosen on validation: depth 4, rounds 300, lr 0.05, min_leaf_hess 2 (validation log-loss 0.34370).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4447 / 680 |
| log-loss, no model (train base rate 0.1392) | 0.42849 |
| log-loss, model (calibrated) | 0.42366 |
| log-loss, model (raw) | 0.42098 |
| AUC | 0.633 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 107 | 41 | 38.3 % | 6.0 % |
| 0.5 | 30 | 11 | 36.7 % | 1.6 % |
| 0.6 | 15 | 5 | 33.3 % | 0.7 % |
| 0.7 | 4 | 2 | 50.0 % | 0.3 % |
| 0.8 | 1 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.712 |
| AUC on test rows | 0.633 |
| gap (train − test) | 0.080 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 8 | 32.0 % |
| top 50 | 19 | 38.0 % |
| top 100 | 39 | 39.0 % |
| top 200 | 67 | 33.5 % |
| top 500 | 140 | 28.0 % |
