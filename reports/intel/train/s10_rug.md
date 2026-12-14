# wtrain: data/intel/entity/lf_rug.tsv

Rows 22892: train 10274 (to 1796994987303), validation 3713, test 6868 (from 1797009358098, newest 30 %). Purge 3600 s. Features: dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, buyers_10s, buy_sol_10s, sell_sol_10s, max_x_10s, last_x_10s, dev_sold_10s.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.33863).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 6868 / 2094 |
| log-loss, no model (train base rate 0.0865) | 0.80906 |
| log-loss, model (calibrated) | 0.39527 |
| log-loss, model (raw) | 0.39544 |
| AUC | 0.877 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2938 | 1755 | 59.7 % | 83.8 % |
| 0.5 | 1882 | 1324 | 70.4 % | 63.2 % |
| 0.6 | 1379 | 1035 | 75.1 % | 49.4 % |
| 0.7 | 913 | 741 | 81.2 % | 35.4 % |
| 0.8 | 507 | 432 | 85.2 % | 20.6 % |
| 0.9 | 9 | 9 | 100.0 % | 0.4 % |
