# wtrain: data/intel/entity/ml2_layak_m.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, d_all_coins, d_coins_1h, d_coins_24h, d_res, d_maxliq_med, d_liqath_max, p_mig7d, m_dev_coins, m_dev_migrated, m_dev_mig_share, m_dev_coins_24h, m_dev_mig_24h, m_min_since_last_mig.

Settings chosen on validation: depth 4, rounds 100, lr 0.1, min_leaf_hess 10 (validation log-loss 0.60992).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 1428 |
| log-loss, no model (train base rate 0.2977) | 0.62193 |
| log-loss, model (calibrated) | 0.61247 |
| log-loss, model (raw) | 0.61671 |
| AUC | 0.576 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2817 | 996 | 35.4 % | 69.7 % |
| 0.5 | 93 | 40 | 43.0 % | 2.8 % |
| 0.6 | 14 | 8 | 57.1 % | 0.6 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.724 |
| AUC on test rows | 0.576 |
| gap (train − test) | 0.148 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 13 | 52.0 % |
| top 50 | 22 | 44.0 % |
| top 100 | 41 | 41.0 % |
| top 200 | 72 | 36.0 % |
| top 500 | 162 | 32.4 % |

**Test rows whose `person` never appears in train:** 2352 rows, 685 positives, AUC 0.601.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 6 | 60.0 % |
| top 25 | 13 | 52.0 % |
| top 50 | 17 | 34.0 % |
| top 100 | 35 | 35.0 % |
| top 200 | 74 | 37.0 % |
| top 500 | 184 | 36.8 % |
