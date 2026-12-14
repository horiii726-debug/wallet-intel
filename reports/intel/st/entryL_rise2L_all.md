# wtrain: /tmp/e_rise2L.tsv

Rows 14823: train 7189 (to 1797008308610), validation 629, test 4447 (from 1797012913940, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, hour_utc.

Settings chosen on validation: depth 4, rounds 100, lr 0.1, min_leaf_hess 2 (validation log-loss 0.32182).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4447 / 680 |
| log-loss, no model (train base rate 0.1392) | 0.42849 |
| log-loss, model (calibrated) | 0.43193 |
| log-loss, model (raw) | 0.41844 |
| AUC | 0.645 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 400 | 120 | 30.0 % | 17.6 % |
| 0.5 | 88 | 29 | 33.0 % | 4.3 % |
| 0.6 | 28 | 10 | 35.7 % | 1.5 % |
| 0.7 | 10 | 3 | 30.0 % | 0.4 % |
| 0.8 | 2 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.810 |
| AUC on test rows | 0.645 |
| gap (train − test) | 0.165 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 3 | 30.0 % |
| top 25 | 9 | 36.0 % |
| top 50 | 18 | 36.0 % |
| top 100 | 32 | 32.0 % |
| top 200 | 66 | 33.0 % |
| top 500 | 138 | 27.6 % |
