# wtrain: data/intel/entity/ml2r_rug_d11.tsv

Rows 15250: train 7438 (to 1797008164455), validation 639, test 4575 (from 1797012800195, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, ath_med, ath_best.

Settings chosen on validation: depth 4, rounds 100, lr 0.1, min_leaf_hess 2 (validation log-loss 0.49393).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4575 / 1400 |
| log-loss, no model (train base rate 0.2560) | 0.62219 |
| log-loss, model (calibrated) | 0.56582 |
| log-loss, model (raw) | 0.56729 |
| AUC | 0.693 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2085 | 880 | 42.2 % | 62.9 % |
| 0.5 | 285 | 139 | 48.8 % | 9.9 % |
| 0.6 | 57 | 34 | 59.6 % | 2.4 % |
| 0.7 | 2 | 2 | 100.0 % | 0.1 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.801 |
| AUC on test rows | 0.693 |
| gap (train − test) | 0.108 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 13 | 52.0 % |
| top 50 | 30 | 60.0 % |
| top 100 | 49 | 49.0 % |
| top 200 | 103 | 51.5 % |
| top 500 | 239 | 47.8 % |
