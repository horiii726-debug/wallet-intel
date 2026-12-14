# wtrain: /tmp/e_rug.tsv

Rows 15242: train 7435 (to 1797008163796), validation 639, test 4573 (from 1797012800023, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, hour_utc.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.48755).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4573 / 1401 |
| log-loss, no model (train base rate 0.2561) | 0.62254 |
| log-loss, model (calibrated) | 0.52708 |
| log-loss, model (raw) | 0.53280 |
| AUC | 0.737 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2552 | 1150 | 45.1 % | 82.1 % |
| 0.5 | 55 | 19 | 34.5 % | 1.4 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.807 |
| AUC on test rows | 0.737 |
| gap (train − test) | 0.069 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 9 | 36.0 % |
| top 50 | 19 | 38.0 % |
| top 100 | 47 | 47.0 % |
| top 200 | 111 | 55.5 % |
| top 500 | 252 | 50.4 % |
