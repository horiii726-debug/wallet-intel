# wtrain: /tmp/e_y.tsv

Rows 15242: train 7435 (to 1797008163796), validation 639, test 4573 (from 1797012800023, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20.

Settings chosen on validation: depth 4, rounds 100, lr 0.1, min_leaf_hess 2 (validation log-loss 0.40248).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4573 / 822 |
| log-loss, no model (train base rate 0.1661) | 0.47167 |
| log-loss, model (calibrated) | 0.48172 |
| log-loss, model (raw) | 0.48204 |
| AUC | 0.563 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 181 | 51 | 28.2 % | 6.2 % |
| 0.5 | 7 | 3 | 42.9 % | 0.4 % |
| 0.6 | 3 | 2 | 66.7 % | 0.2 % |
| 0.7 | 1 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.737 |
| AUC on test rows | 0.563 |
| gap (train − test) | 0.175 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 11 | 44.0 % |
| top 50 | 15 | 30.0 % |
| top 100 | 34 | 34.0 % |
| top 200 | 58 | 29.0 % |
| top 500 | 119 | 23.8 % |
