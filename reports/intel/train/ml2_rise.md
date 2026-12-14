# wtrain: data/intel/entity/ml2r_rise.tsv

Rows 22901: train 10278 (to 1796994995070), validation 3713, test 6871 (from 1797009358151, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.51693).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 6871 / 1147 |
| log-loss, no model (train base rate 0.0759) | 0.49618 |
| log-loss, model (calibrated) | 0.45189 |
| log-loss, model (raw) | 0.49405 |
| AUC | 0.533 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 0 | 0 | 0.0 % | 0.0 % |
| 0.5 | 0 | 0 | 0.0 % | 0.0 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |
