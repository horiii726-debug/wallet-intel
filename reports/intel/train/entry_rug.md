# wtrain: data/intel/entity/lf_rug.tsv

Rows 22892: train 10274 (to 1796994987303), validation 3713, test 6868 (from 1797009358098, newest 30 %). Purge 3600 s. Features: dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.53614).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 6868 / 2094 |
| log-loss, no model (train base rate 0.0865) | 0.80906 |
| log-loss, model (calibrated) | 0.54346 |
| log-loss, model (raw) | 0.57764 |
| AUC | 0.723 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2669 | 1232 | 46.2 % | 58.8 % |
| 0.5 | 407 | 215 | 52.8 % | 10.3 % |
| 0.6 | 34 | 17 | 50.0 % | 0.8 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |
