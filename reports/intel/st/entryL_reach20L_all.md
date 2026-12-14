# wtrain: /tmp/e_reach20L.tsv

Rows 15043: train 7350 (to 1797008162874), validation 609, test 4513 (from 1797012770788, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20, dev_buy_sol, b0_buyers, b0_sol, b0_linked_buyers, b0_linked_sol, hour_utc.

Settings chosen on validation: depth 3, rounds 300, lr 0.1, min_leaf_hess 10 (validation log-loss 0.11229).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4513 / 197 |
| log-loss, no model (train base rate 0.0513) | 0.18001 |
| log-loss, model (calibrated) | 0.09867 |
| log-loss, model (raw) | 0.09901 |
| AUC | 0.945 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 182 | 87 | 47.8 % | 44.2 % |
| 0.5 | 92 | 55 | 59.8 % | 27.9 % |
| 0.6 | 59 | 39 | 66.1 % | 19.8 % |
| 0.7 | 37 | 26 | 70.3 % | 13.2 % |
| 0.8 | 18 | 13 | 72.2 % | 6.6 % |
| 0.9 | 1 | 1 | 100.0 % | 0.5 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.979 |
| AUC on test rows | 0.945 |
| gap (train − test) | 0.034 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 8 | 80.0 % |
| top 25 | 17 | 68.0 % |
| top 50 | 33 | 66.0 % |
| top 100 | 56 | 56.0 % |
| top 200 | 92 | 46.0 % |
| top 500 | 166 | 33.2 % |
