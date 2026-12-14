# wtrain: data/intel/entity/ml2r_rise_d11.tsv

Rows 15250: train 7438 (to 1797008164455), validation 639, test 4575 (from 1797012800195, newest 30 %). Purge 3600 s. Features: wallet_creates_prior.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.42073).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4575 / 826 |
| log-loss, no model (train base rate 0.1664) | 0.47292 |
| log-loss, model (calibrated) | 0.47678 |
| log-loss, model (raw) | 0.47383 |
| AUC | 0.517 |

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
| AUC on train rows | 0.542 |
| AUC on test rows | 0.517 |
| gap (train − test) | 0.025 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 2 | 20.0 % |
| top 25 | 5 | 20.0 % |
| top 50 | 9 | 18.0 % |
| top 100 | 15 | 15.0 % |
| top 200 | 45 | 22.5 % |
| top 500 | 79 | 15.8 % |
