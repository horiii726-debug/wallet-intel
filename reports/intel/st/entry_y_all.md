# wtrain: /tmp/e_y.tsv

Rows 15242: train 7435 (to 1797008163796), validation 639, test 4573 (from 1797012800023, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, hour_utc.

Settings chosen on validation: depth 4, rounds 100, lr 0.1, min_leaf_hess 2 (validation log-loss 0.34598).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4573 / 822 |
| log-loss, no model (train base rate 0.1661) | 0.47167 |
| log-loss, model (calibrated) | 0.45810 |
| log-loss, model (raw) | 0.44646 |
| AUC | 0.659 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 396 | 185 | 46.7 % | 22.5 % |
| 0.5 | 157 | 93 | 59.2 % | 11.3 % |
| 0.6 | 114 | 76 | 66.7 % | 9.2 % |
| 0.7 | 85 | 61 | 71.8 % | 7.4 % |
| 0.8 | 60 | 47 | 78.3 % | 5.7 % |
| 0.9 | 31 | 30 | 96.8 % | 3.6 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.802 |
| AUC on test rows | 0.659 |
| gap (train − test) | 0.143 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 10 | 100.0 % |
| top 25 | 24 | 96.0 % |
| top 50 | 42 | 84.0 % |
| top 100 | 70 | 70.0 % |
| top 200 | 113 | 56.5 % |
| top 500 | 209 | 41.8 % |
