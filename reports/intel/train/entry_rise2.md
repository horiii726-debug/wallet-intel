# wtrain: data/intel/entity/lf_rise2.tsv

Rows 22892: train 10274 (to 1796994987303), validation 3713, test 6868 (from 1797009358098, newest 30 %). Purge 3600 s. Features: dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.46728).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 6868 / 1143 |
| log-loss, no model (train base rate 0.0757) | 0.49512 |
| log-loss, model (calibrated) | 0.42972 |
| log-loss, model (raw) | 0.44732 |
| AUC | 0.648 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 941 | 325 | 34.5 % | 28.4 % |
| 0.5 | 87 | 51 | 58.6 % | 4.5 % |
| 0.6 | 16 | 13 | 81.2 % | 1.1 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |
