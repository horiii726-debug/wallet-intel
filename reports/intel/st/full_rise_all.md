# wtrain: data/intel/entity/ml2_full_rise.tsv

Rows 14823: train 7189 (to 1797008308610), validation 629, test 4447 (from 1797012913940, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, d_all_coins, d_coins_1h, d_coins_24h, d_res, d_maxliq_med, d_liqath_max, s_b0_buyers, s_b0_known, s_b0_bots, s_rep_mean, s_rep_max, s_good_snipers, s_hits_sum, s_n_sum, p_mig7d, m_dev_coins, m_dev_migrated, m_dev_mig_share, m_dev_coins_24h, m_dev_mig_24h, m_min_since_last_mig.

Settings chosen on validation: depth 4, rounds 300, lr 0.05, min_leaf_hess 2 (validation log-loss 0.33408).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4447 / 680 |
| log-loss, no model (train base rate 0.1392) | 0.42849 |
| log-loss, model (calibrated) | 0.41883 |
| log-loss, model (raw) | 0.41601 |
| AUC | 0.658 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 269 | 80 | 29.7 % | 11.8 % |
| 0.5 | 24 | 9 | 37.5 % | 1.3 % |
| 0.6 | 14 | 6 | 42.9 % | 0.9 % |
| 0.7 | 9 | 4 | 44.4 % | 0.6 % |
| 0.8 | 4 | 2 | 50.0 % | 0.3 % |
| 0.9 | 1 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.844 |
| AUC on test rows | 0.658 |
| gap (train − test) | 0.187 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 9 | 36.0 % |
| top 50 | 16 | 32.0 % |
| top 100 | 31 | 31.0 % |
| top 200 | 63 | 31.5 % |
| top 500 | 144 | 28.8 % |

**Test rows whose `person` never appears in train:** 2339 rows, 326 positives, AUC 0.657.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 3 | 30.0 % |
| top 25 | 9 | 36.0 % |
| top 50 | 15 | 30.0 % |
| top 100 | 28 | 28.0 % |
| top 200 | 61 | 30.5 % |
| top 500 | 129 | 25.8 % |
