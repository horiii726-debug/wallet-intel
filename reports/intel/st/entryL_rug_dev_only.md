# wtrain: /tmp/e_rug.tsv

Rows 15242: train 7435 (to 1797008163796), validation 639, test 4573 (from 1797012800023, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.49893).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4573 / 1401 |
| log-loss, no model (train base rate 0.2561) | 0.62254 |
| log-loss, model (calibrated) | 0.54771 |
| log-loss, model (raw) | 0.54756 |
| AUC | 0.712 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2496 | 1101 | 44.1 % | 78.6 % |
| 0.5 | 330 | 159 | 48.2 % | 11.3 % |
| 0.6 | 9 | 6 | 66.7 % | 0.4 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.791 |
| AUC on test rows | 0.712 |
| gap (train − test) | 0.078 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 7 | 70.0 % |
| top 25 | 15 | 60.0 % |
| top 50 | 26 | 52.0 % |
| top 100 | 55 | 55.0 % |
| top 200 | 99 | 49.5 % |
| top 500 | 252 | 50.4 % |
