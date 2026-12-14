# wtrain: /tmp/e_up5L.tsv

Rows 14823: train 7189 (to 1797008308610), validation 629, test 4447 (from 1797012913940, newest 30 %). Purge 3600 s. Features: dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol.

Settings chosen on validation: depth 2, rounds 300, lr 0.05, min_leaf_hess 2 (validation log-loss 0.10858).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4447 / 171 |
| log-loss, no model (train base rate 0.0380) | 0.16300 |
| log-loss, model (calibrated) | 0.16724 |
| log-loss, model (raw) | 0.16102 |
| AUC | 0.601 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 0 | 0 | 0.0 % | 0.0 % |
| 0.5 | 0 | 0 | 0.0 % | 0.0 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.670 |
| AUC on test rows | 0.601 |
| gap (train − test) | 0.069 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 0 | 0.0 % |
| top 25 | 0 | 0.0 % |
| top 50 | 1 | 2.0 % |
| top 100 | 2 | 2.0 % |
| top 200 | 5 | 2.5 % |
| top 500 | 28 | 5.6 % |
