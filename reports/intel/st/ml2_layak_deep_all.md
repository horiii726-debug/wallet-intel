# wtrain: data/intel/entity/ml2_layak_deep.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, d_all_coins, d_coins_1h, d_coins_24h, d_all_migrated, d_res, d_up2_liq, d_up5_liq, d_up10_liq, d_rug, d_mig_res, d_liqath_med, d_liqath_max, d_maxliq_med, d_maxliq_max, d_vol_mean, d_sell_med, d_sell_mean, d_sell_lt30, d_ath_s_med, d_up2_recent, d_rug_recent, d_last5_up, d_last5_rug, d_mig_share_7d, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, hour_utc.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.61503).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 1428 |
| log-loss, no model (train base rate 0.2977) | 0.62193 |
| log-loss, model (calibrated) | 0.61227 |
| log-loss, model (raw) | 0.61335 |
| AUC | 0.575 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 3148 | 1108 | 35.2 % | 77.6 % |
| 0.5 | 36 | 13 | 36.1 % | 0.9 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.683 |
| AUC on test rows | 0.575 |
| gap (train − test) | 0.108 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 3 | 30.0 % |
| top 25 | 9 | 36.0 % |
| top 50 | 19 | 38.0 % |
| top 100 | 39 | 39.0 % |
| top 200 | 69 | 34.5 % |
| top 500 | 177 | 35.4 % |
