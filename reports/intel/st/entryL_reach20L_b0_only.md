# wtrain: /tmp/e_reach20L.tsv

Rows 15043: train 7350 (to 1797008162874), validation 609, test 4513 (from 1797012770788, newest 30 %). Purge 3600 s. Features: dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol.

Settings chosen on validation: depth 3, rounds 300, lr 0.1, min_leaf_hess 10 (validation log-loss 0.11668).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4513 / 197 |
| log-loss, no model (train base rate 0.0513) | 0.18001 |
| log-loss, model (calibrated) | 0.09950 |
| log-loss, model (raw) | 0.10109 |
| AUC | 0.945 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 182 | 93 | 51.1 % | 47.2 % |
| 0.5 | 67 | 41 | 61.2 % | 20.8 % |
| 0.6 | 45 | 32 | 71.1 % | 16.2 % |
| 0.7 | 36 | 25 | 69.4 % | 12.7 % |
| 0.8 | 17 | 12 | 70.6 % | 6.1 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.967 |
| AUC on test rows | 0.945 |
| gap (train − test) | 0.022 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 7 | 70.0 % |
| top 25 | 19 | 76.0 % |
| top 50 | 35 | 70.0 % |
| top 100 | 56 | 56.0 % |
| top 200 | 100 | 50.0 % |
| top 500 | 160 | 32.0 % |
