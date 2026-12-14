# wtrain: data/intel/entity/ml2r_rise_d11.tsv

Rows 15250: train 7438 (to 1797008164455), validation 639, test 4575 (from 1797012800195, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, ath_med, ath_best.

Settings chosen on validation: depth 4, rounds 100, lr 0.1, min_leaf_hess 2 (validation log-loss 0.40653).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4575 / 826 |
| log-loss, no model (train base rate 0.1664) | 0.47292 |
| log-loss, model (calibrated) | 0.48613 |
| log-loss, model (raw) | 0.48633 |
| AUC | 0.533 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 135 | 36 | 26.7 % | 4.4 % |
| 0.5 | 7 | 4 | 57.1 % | 0.5 % |
| 0.6 | 1 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.712 |
| AUC on test rows | 0.533 |
| gap (train − test) | 0.178 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 10 | 40.0 % |
| top 50 | 19 | 38.0 % |
| top 100 | 27 | 27.0 % |
| top 200 | 53 | 26.5 % |
| top 500 | 113 | 22.6 % |
