# wtrain: data/intel/entity/ml2r_rug_b.tsv

Rows 22901: train 10278 (to 1796994995070), validation 3713, test 6871 (from 1797009358151, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.54154).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 6871 / 2093 |
| log-loss, no model (train base rate 0.0866) | 0.80823 |
| log-loss, model (calibrated) | 0.57295 |
| log-loss, model (raw) | 0.60781 |
| AUC | 0.708 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2075 | 975 | 47.0 % | 46.6 % |
| 0.5 | 258 | 129 | 50.0 % | 6.2 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.813 |
| AUC on test rows | 0.708 |
| gap (train − test) | 0.105 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 8 | 32.0 % |
| top 50 | 14 | 28.0 % |
| top 100 | 48 | 48.0 % |
| top 200 | 98 | 49.0 % |
| top 500 | 197 | 39.4 % |
