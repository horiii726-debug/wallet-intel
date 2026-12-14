# wtrain: /tmp/rugq.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, d_all_coins, d_coins_1h, d_coins_24h, d_res, d_up2_liq, d_up5_liq, d_rug, d_mig_res, d_liqath_med, d_liqath_max, d_maxliq_med, d_sell_med, d_sell_lt30, d_up2_recent, d_rug_recent, d_last5_up, d_last5_rug, d_mig_share_7d, p_mig7d, m_dev_coins, m_dev_migrated, m_dev_mig_share, m_dev_coins_24h, m_dev_mig_24h, m_min_since_last_mig, gap_vs_habit, n_prev_seen, hour_utc, q_res, q_share, q_or_rug_share, q_share_recent, q_last5, q_red_flag.

Settings chosen on validation: depth 4, rounds 100, lr 0.1, min_leaf_hess 10 (validation log-loss 0.50947).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 1406 |
| log-loss, no model (train base rate 0.2564) | 0.62427 |
| log-loss, model (calibrated) | 0.54173 |
| log-loss, model (raw) | 0.55551 |
| AUC | 0.717 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2449 | 1082 | 44.2 % | 77.0 % |
| 0.5 | 326 | 185 | 56.7 % | 13.2 % |
| 0.6 | 11 | 4 | 36.4 % | 0.3 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.827 |
| AUC on test rows | 0.717 |
| gap (train − test) | 0.109 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 8 | 32.0 % |
| top 50 | 25 | 50.0 % |
| top 100 | 58 | 58.0 % |
| top 200 | 111 | 55.5 % |
| top 500 | 264 | 52.8 % |

**Test rows whose `person` never appears in train:** 2352 rows, 637 positives, AUC 0.715.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 8 | 32.0 % |
| top 50 | 21 | 42.0 % |
| top 100 | 48 | 48.0 % |
| top 200 | 81 | 40.5 % |
| top 500 | 208 | 41.6 % |
