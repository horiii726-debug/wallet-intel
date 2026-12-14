# wtrain: /tmp/e_y_reach20.tsv

Rows 15242: train 7435 (to 1797008163796), validation 639, test 4573 (from 1797012800023, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.18405).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4573 / 251 |
| log-loss, no model (train base rate 0.0611) | 0.21301 |
| log-loss, model (calibrated) | 0.15338 |
| log-loss, model (raw) | 0.15285 |
| AUC | 0.893 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 197 | 62 | 31.5 % | 24.7 % |
| 0.5 | 35 | 16 | 45.7 % | 6.4 % |
| 0.6 | 20 | 7 | 35.0 % | 2.8 % |
| 0.7 | 10 | 3 | 30.0 % | 1.2 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.894 |
| AUC on test rows | 0.893 |
| gap (train − test) | 0.002 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 3 | 30.0 % |
| top 25 | 11 | 44.0 % |
| top 50 | 23 | 46.0 % |
| top 100 | 35 | 35.0 % |
| top 200 | 63 | 31.5 % |
| top 500 | 146 | 29.2 % |
