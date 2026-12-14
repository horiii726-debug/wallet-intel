# wtrain: data/intel/entity/ml2r_rug_d11.tsv

Rows 15250: train 7438 (to 1797008164455), validation 639, test 4575 (from 1797012800195, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, rug_bayes, good_bayes, rug_wilson_lo, good_wilson_lo.

Settings chosen on validation: depth 4, rounds 300, lr 0.05, min_leaf_hess 2 (validation log-loss 0.49314).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4575 / 1400 |
| log-loss, no model (train base rate 0.2560) | 0.62219 |
| log-loss, model (calibrated) | 0.56494 |
| log-loss, model (raw) | 0.57060 |
| AUC | 0.695 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2132 | 912 | 42.8 % | 65.1 % |
| 0.5 | 384 | 187 | 48.7 % | 13.4 % |
| 0.6 | 67 | 42 | 62.7 % | 3.0 % |
| 0.7 | 7 | 4 | 57.1 % | 0.3 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.818 |
| AUC on test rows | 0.695 |
| gap (train − test) | 0.123 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 14 | 56.0 % |
| top 50 | 29 | 58.0 % |
| top 100 | 57 | 57.0 % |
| top 200 | 104 | 52.0 % |
| top 500 | 245 | 49.0 % |
