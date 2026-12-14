# wtrain: data/intel/entity/ml2r_rise_d11.tsv

Rows 15250: train 7438 (to 1797008164455), validation 639, test 4575 (from 1797012800195, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, rug_bayes, good_bayes, rug_wilson_lo, good_wilson_lo.

Settings chosen on validation: depth 4, rounds 300, lr 0.1, min_leaf_hess 2 (validation log-loss 0.40096).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4575 / 826 |
| log-loss, no model (train base rate 0.1664) | 0.47292 |
| log-loss, model (calibrated) | 0.48537 |
| log-loss, model (raw) | 0.50010 |
| AUC | 0.560 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 323 | 79 | 24.5 % | 9.6 % |
| 0.5 | 14 | 8 | 57.1 % | 1.0 % |
| 0.6 | 6 | 3 | 50.0 % | 0.4 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.781 |
| AUC on test rows | 0.560 |
| gap (train − test) | 0.220 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 12 | 48.0 % |
| top 50 | 20 | 40.0 % |
| top 100 | 31 | 31.0 % |
| top 200 | 51 | 25.5 % |
| top 500 | 115 | 23.0 % |
