# wtrain: data/intel/entity/ml2r_rug_b.tsv

Rows 22901: train 10278 (to 1796994995070), validation 3713, test 6871 (from 1797009358151, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, rug_bayes, good_bayes, rug_wilson_lo, good_wilson_lo.

Settings chosen on validation: depth 3, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.53479).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 6871 / 2093 |
| log-loss, no model (train base rate 0.0866) | 0.80823 |
| log-loss, model (calibrated) | 0.56873 |
| log-loss, model (raw) | 0.61073 |
| AUC | 0.702 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2493 | 1111 | 44.6 % | 53.1 % |
| 0.5 | 159 | 59 | 37.1 % | 2.8 % |
| 0.6 | 51 | 21 | 41.2 % | 1.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.841 |
| AUC on test rows | 0.702 |
| gap (train − test) | 0.140 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 3 | 30.0 % |
| top 25 | 10 | 40.0 % |
| top 50 | 21 | 42.0 % |
| top 100 | 40 | 40.0 % |
| top 200 | 77 | 38.5 % |
| top 500 | 234 | 46.8 % |
