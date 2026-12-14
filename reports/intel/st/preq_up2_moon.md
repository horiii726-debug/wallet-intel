# wtrain: data/intel/entity/ml2_moon.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, d_all_coins, d_coins_1h, d_coins_24h, d_res, d_up2_liq, d_up5_liq, d_up10_liq, d_rug, d_mig_res, d_liqath_med, d_liqath_max, d_maxliq_med, d_sell_med, d_sell_lt30, d_up2_recent, d_rug_recent, d_last5_up, d_last5_rug, d_mig_share_7d, p_mig7d, m_dev_coins, m_dev_migrated, m_dev_mig_share, m_dev_coins_24h, m_dev_mig_24h, m_min_since_last_mig, gap_vs_habit, n_prev_seen, hour_utc, q_res, q_share, q_or_rug_share, q_share_recent, q_last5, q_red_flag.

Settings chosen on validation: depth 4, rounds 300, lr 0.1, min_leaf_hess 2 (validation log-loss 0.43226).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 804 |
| log-loss, no model (train base rate 0.1652) | 0.46595 |
| log-loss, model (calibrated) | 0.48975 |
| log-loss, model (raw) | 0.51342 |
| AUC | 0.547 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 142 | 49 | 34.5 % | 6.1 % |
| 0.5 | 10 | 6 | 60.0 % | 0.7 % |
| 0.6 | 2 | 1 | 50.0 % | 0.1 % |
| 0.7 | 1 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.880 |
| AUC on test rows | 0.547 |
| gap (train − test) | 0.333 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 6 | 60.0 % |
| top 25 | 12 | 48.0 % |
| top 50 | 18 | 36.0 % |
| top 100 | 37 | 37.0 % |
| top 200 | 60 | 30.0 % |
| top 500 | 124 | 24.8 % |

**Test rows whose `person` never appears in train:** 2352 rows, 386 positives, AUC 0.525.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 9 | 36.0 % |
| top 50 | 22 | 44.0 % |
| top 100 | 30 | 30.0 % |
| top 200 | 45 | 22.5 % |
| top 500 | 103 | 20.6 % |
