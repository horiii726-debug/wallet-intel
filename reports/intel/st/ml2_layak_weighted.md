# wtrain: data/intel/entity/ml2_layak_w.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.65862).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 1428 |
| log-loss, no model (train base rate 0.2977) | 0.62193 |
| log-loss, model (calibrated) | 0.62039 |
| log-loss, model (raw) | 0.65746 |
| AUC | 0.521 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 4050 | 1307 | 32.3 % | 91.5 % |
| 0.5 | 0 | 0 | 0.0 % | 0.0 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.581 |
| AUC on test rows | 0.521 |
| gap (train − test) | 0.060 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 3 | 30.0 % |
| top 25 | 10 | 40.0 % |
| top 50 | 18 | 36.0 % |
| top 100 | 40 | 40.0 % |
| top 200 | 85 | 42.5 % |
| top 500 | 175 | 35.0 % |
