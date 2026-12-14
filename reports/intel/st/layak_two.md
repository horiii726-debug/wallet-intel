# wtrain: data/intel/entity/ml2_layak_p.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, d_all_coins, d_coins_1h, d_coins_24h, d_res, d_maxliq_med, d_liqath_max.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.61210).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 1428 |
| log-loss, no model (train base rate 0.2977) | 0.62193 |
| log-loss, model (calibrated) | 0.61154 |
| log-loss, model (raw) | 0.61250 |
| AUC | 0.583 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2982 | 1062 | 35.6 % | 74.4 % |
| 0.5 | 74 | 27 | 36.5 % | 1.9 % |
| 0.6 | 10 | 5 | 50.0 % | 0.4 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.681 |
| AUC on test rows | 0.583 |
| gap (train − test) | 0.098 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 13 | 52.0 % |
| top 50 | 19 | 38.0 % |
| top 100 | 30 | 30.0 % |
| top 200 | 68 | 34.0 % |
| top 500 | 177 | 35.4 % |

**Test rows whose `person` never appears in train:** 2352 rows, 685 positives, AUC 0.605.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 8 | 80.0 % |
| top 25 | 12 | 48.0 % |
| top 50 | 19 | 38.0 % |
| top 100 | 33 | 33.0 % |
| top 200 | 74 | 37.0 % |
| top 500 | 179 | 35.8 % |
