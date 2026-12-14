# wtrain: /tmp/e_y_reach20.tsv

Rows 15242: train 7435 (to 1797008163796), validation 639, test 4573 (from 1797012800023, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, hour_utc.

Settings chosen on validation: depth 4, rounds 100, lr 0.1, min_leaf_hess 2 (validation log-loss 0.11062).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4573 / 251 |
| log-loss, no model (train base rate 0.0611) | 0.21301 |
| log-loss, model (calibrated) | 0.09728 |
| log-loss, model (raw) | 0.09699 |
| AUC | 0.961 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 251 | 147 | 58.6 % | 58.6 % |
| 0.5 | 157 | 115 | 73.2 % | 45.8 % |
| 0.6 | 132 | 102 | 77.3 % | 40.6 % |
| 0.7 | 112 | 90 | 80.4 % | 35.9 % |
| 0.8 | 77 | 65 | 84.4 % | 25.9 % |
| 0.9 | 39 | 35 | 89.7 % | 13.9 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.983 |
| AUC on test rows | 0.961 |
| gap (train − test) | 0.022 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 9 | 90.0 % |
| top 25 | 22 | 88.0 % |
| top 50 | 45 | 90.0 % |
| top 100 | 82 | 82.0 % |
| top 200 | 130 | 65.0 % |
| top 500 | 216 | 43.2 % |
