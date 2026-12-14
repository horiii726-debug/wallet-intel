# wtrain: data/intel/entity/ml2r_rug_d11.tsv

Rows 15250: train 7438 (to 1797008164455), validation 639, test 4575 (from 1797012800195, newest 30 %). Purge 3600 s. Features: wallet_creates_prior.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.54519).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4575 / 1400 |
| log-loss, no model (train base rate 0.2560) | 0.62219 |
| log-loss, model (calibrated) | 0.57658 |
| log-loss, model (raw) | 0.57483 |
| AUC | 0.669 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2610 | 1084 | 41.5 % | 77.4 % |
| 0.5 | 0 | 0 | 0.0 % | 0.0 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.671 |
| AUC on test rows | 0.669 |
| gap (train − test) | 0.002 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 12 | 48.0 % |
| top 50 | 28 | 56.0 % |
| top 100 | 55 | 55.0 % |
| top 200 | 109 | 54.5 % |
| top 500 | 261 | 52.2 % |
