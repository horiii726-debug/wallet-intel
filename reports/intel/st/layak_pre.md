# wtrain: data/intel/entity/ml2_layak_p.tsv

Rows 15211: train 7426 (to 1797008160881), validation 628, test 4564 (from 1797012779012, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.61317).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4564 / 1428 |
| log-loss, no model (train base rate 0.2977) | 0.62193 |
| log-loss, model (calibrated) | 0.61396 |
| log-loss, model (raw) | 0.61372 |
| AUC | 0.576 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2893 | 1023 | 35.4 % | 71.6 % |
| 0.5 | 58 | 23 | 39.7 % | 1.6 % |
| 0.6 | 3 | 2 | 66.7 % | 0.1 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.660 |
| AUC on test rows | 0.576 |
| gap (train − test) | 0.084 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 13 | 52.0 % |
| top 50 | 21 | 42.0 % |
| top 100 | 34 | 34.0 % |
| top 200 | 69 | 34.5 % |
| top 500 | 165 | 33.0 % |

**Test rows whose `person` never appears in train:** 2352 rows, 685 positives, AUC 0.596.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 6 | 60.0 % |
| top 25 | 12 | 48.0 % |
| top 50 | 20 | 40.0 % |
| top 100 | 41 | 41.0 % |
| top 200 | 77 | 38.5 % |
| top 500 | 177 | 35.4 % |
