# wtrain: /tmp/e_rise2L.tsv

Rows 14823: train 7189 (to 1797008308610), validation 629, test 4447 (from 1797012913940, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.36131).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4447 / 680 |
| log-loss, no model (train base rate 0.1392) | 0.42849 |
| log-loss, model (calibrated) | 0.44331 |
| log-loss, model (raw) | 0.43258 |
| AUC | 0.549 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 228 | 34 | 14.9 % | 5.0 % |
| 0.5 | 4 | 0 | 0.0 % | 0.0 % |
| 0.6 | 2 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.711 |
| AUC on test rows | 0.549 |
| gap (train − test) | 0.162 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 2 | 20.0 % |
| top 25 | 3 | 12.0 % |
| top 50 | 5 | 10.0 % |
| top 100 | 12 | 12.0 % |
| top 200 | 27 | 13.5 % |
| top 500 | 85 | 17.0 % |
