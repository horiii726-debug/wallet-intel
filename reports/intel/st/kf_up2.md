# wtrain: data/intel/entity/ml2_sepi.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, d_all_coins, d_coins_1h, d_coins_24h, d_res, d_up2_liq, d_up5_liq, d_up10_liq, d_rug, d_mig_res, d_liqath_med, d_liqath_max, d_maxliq_med, d_sell_med, d_sell_lt30, d_up2_recent, d_rug_recent, d_last5_up, d_last5_rug, d_mig_share_7d, p_mig7d, m_dev_coins, m_dev_migrated, m_dev_mig_share, m_dev_coins_24h, m_dev_mig_24h, m_min_since_last_mig, gap_vs_habit, n_prev_seen, hour_utc, q_res, q_share, q_or_rug_share, q_share_recent, q_last5, q_red_flag.

Settings chosen on validation: depth 4, rounds 300, lr 0.05, min_leaf_hess 2 (validation log-loss 0.38349).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 804 |
| log-loss, no model (train base rate 0.1652) | 0.46595 |
| log-loss, model (calibrated) | 0.47091 |
| log-loss, model (raw) | 0.46871 |
| AUC | 0.585 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 248 | 72 | 29.0 % | 9.0 % |
| 0.5 | 22 | 12 | 54.5 % | 1.5 % |
| 0.6 | 10 | 7 | 70.0 % | 0.9 % |
| 0.7 | 3 | 1 | 33.3 % | 0.1 % |
| 0.8 | 1 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.808 |
| AUC on test rows | 0.585 |
| gap (train − test) | 0.224 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 7 | 70.0 % |
| top 25 | 13 | 52.0 % |
| top 50 | 20 | 40.0 % |
| top 100 | 41 | 41.0 % |
| top 200 | 63 | 31.5 % |
| top 500 | 142 | 28.4 % |

**Test rows whose `person` never appears in train:** 2352 rows, 386 positives, AUC 0.547.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 7 | 28.0 % |
| top 50 | 16 | 32.0 % |
| top 100 | 22 | 22.0 % |
| top 200 | 46 | 23.0 % |
| top 500 | 110 | 22.0 % |

**Group 5-fold (shuffled by `person`), every row scored by a model that never saw its group:** rows 15211, AUC 0.652, log-loss 0.42057 vs no model 0.46056.
