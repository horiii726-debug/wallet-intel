# wtrain: data/intel/entity/ml2_layak.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, hour_utc.

Settings chosen on validation: depth 4, rounds 100, lr 0.1, min_leaf_hess 10 (validation log-loss 0.61252).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 1428 |
| log-loss, no model (train base rate 0.2977) | 0.62193 |
| log-loss, model (calibrated) | 0.61162 |
| log-loss, model (raw) | 0.61308 |
| AUC | 0.578 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 3123 | 1096 | 35.1 % | 76.8 % |
| 0.5 | 21 | 8 | 38.1 % | 0.6 % |
| 0.6 | 1 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.711 |
| AUC on test rows | 0.578 |
| gap (train − test) | 0.133 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 9 | 36.0 % |
| top 50 | 19 | 38.0 % |
| top 100 | 34 | 34.0 % |
| top 200 | 71 | 35.5 % |
| top 500 | 185 | 37.0 % |
