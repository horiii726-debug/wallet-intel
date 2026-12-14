# wtrain: data/intel/entity/ml2_full.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, d_all_coins, d_coins_1h, d_coins_24h, d_res, d_maxliq_med, d_liqath_max, s_b0_buyers, s_b0_known, s_b0_bots, s_rep_mean, s_rep_max, s_good_snipers, s_hits_sum, s_n_sum.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.61148).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 1428 |
| log-loss, no model (train base rate 0.2977) | 0.62193 |
| log-loss, model (calibrated) | 0.61131 |
| log-loss, model (raw) | 0.61205 |
| AUC | 0.583 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2965 | 1058 | 35.7 % | 74.1 % |
| 0.5 | 64 | 26 | 40.6 % | 1.8 % |
| 0.6 | 8 | 3 | 37.5 % | 0.2 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.688 |
| AUC on test rows | 0.583 |
| gap (train − test) | 0.105 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 3 | 30.0 % |
| top 25 | 11 | 44.0 % |
| top 50 | 22 | 44.0 % |
| top 100 | 37 | 37.0 % |
| top 200 | 70 | 35.0 % |
| top 500 | 174 | 34.8 % |

**Test rows whose `person` never appears in train:** 2352 rows, 685 positives, AUC 0.602.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 11 | 44.0 % |
| top 50 | 21 | 42.0 % |
| top 100 | 35 | 35.0 % |
| top 200 | 74 | 37.0 % |
| top 500 | 180 | 36.0 % |
