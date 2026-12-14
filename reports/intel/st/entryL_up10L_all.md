# wtrain: /tmp/e_up10L.tsv

Rows 14823: train 7189 (to 1797008308610), validation 629, test 4447 (from 1797012913940, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, hour_utc.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.03453).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4447 / 49 |
| log-loss, no model (train base rate 0.0120) | 0.06067 |
| log-loss, model (calibrated) | 0.06515 |
| log-loss, model (raw) | 0.05972 |
| AUC | 0.636 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 0 | 0 | 0.0 % | 0.0 % |
| 0.5 | 0 | 0 | 0.0 % | 0.0 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.836 |
| AUC on test rows | 0.636 |
| gap (train − test) | 0.200 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 1 | 10.0 % |
| top 25 | 1 | 4.0 % |
| top 50 | 1 | 2.0 % |
| top 100 | 2 | 2.0 % |
| top 200 | 2 | 1.0 % |
| top 500 | 4 | 0.8 % |
