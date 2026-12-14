# wtrain: data/intel/entity/ml2r_rug_mk.tsv

Rows 15250: train 7438 (to 1797008164455), validation 639, test 4575 (from 1797012800195, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.49900).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4575 / 1400 |
| log-loss, no model (train base rate 0.2560) | 0.62219 |
| log-loss, model (calibrated) | 0.55284 |
| log-loss, model (raw) | 0.55164 |
| AUC | 0.707 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2514 | 1103 | 43.9 % | 78.8 % |
| 0.5 | 308 | 144 | 46.8 % | 10.3 % |
| 0.6 | 16 | 7 | 43.8 % | 0.5 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.794 |
| AUC on test rows | 0.707 |
| gap (train − test) | 0.087 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 11 | 44.0 % |
| top 50 | 30 | 60.0 % |
| top 100 | 57 | 57.0 % |
| top 200 | 95 | 47.5 % |
| top 500 | 240 | 48.0 % |
