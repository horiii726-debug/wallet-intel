# wtrain: /tmp/good.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, d_all_coins, d_coins_1h, d_coins_24h, d_res, d_up2_liq, d_up5_liq, d_rug, d_mig_res, d_liqath_med, d_liqath_max, d_maxliq_med, d_sell_med, d_sell_lt30, d_up2_recent, d_rug_recent, d_last5_up, d_last5_rug, d_mig_share_7d, p_mig7d, m_dev_coins, m_dev_migrated, m_dev_mig_share, m_dev_coins_24h, m_dev_mig_24h, m_min_since_last_mig, gap_vs_habit, n_prev_seen, hour_utc.

Settings chosen on validation: depth 4, rounds 300, lr 0.05, min_leaf_hess 2 (validation log-loss 0.37975).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 804 |
| log-loss, no model (train base rate 0.1652) | 0.46595 |
| log-loss, model (calibrated) | 0.47328 |
| log-loss, model (raw) | 0.46844 |
| AUC | 0.582 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 254 | 86 | 33.9 % | 10.7 % |
| 0.5 | 35 | 14 | 40.0 % | 1.7 % |
| 0.6 | 9 | 6 | 66.7 % | 0.7 % |
| 0.7 | 4 | 3 | 75.0 % | 0.4 % |
| 0.8 | 1 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.808 |
| AUC on test rows | 0.582 |
| gap (train − test) | 0.226 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 6 | 60.0 % |
| top 25 | 13 | 52.0 % |
| top 50 | 18 | 36.0 % |
| top 100 | 34 | 34.0 % |
| top 200 | 69 | 34.5 % |
| top 500 | 157 | 31.4 % |

**Test rows whose `person` never appears in train:** 2352 rows, 386 positives, AUC 0.559.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 3 | 30.0 % |
| top 25 | 7 | 28.0 % |
| top 50 | 13 | 26.0 % |
| top 100 | 26 | 26.0 % |
| top 200 | 55 | 27.5 % |
| top 500 | 118 | 23.6 % |
