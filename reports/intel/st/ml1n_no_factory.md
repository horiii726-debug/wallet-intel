# wtrain: data/intel/entity/ml1n_train.tsv

Rows 1225597: train 534300 (to 1797003263105), validation 105175, test 367684 (from 1797011221442, newest 30 %). Purge 3600 s. Features: sol, s_out_10m, s_out_1h, s_out_before, s_in_before, s_kids_created, s_last_kid_create_min, s_paid_for_others, s_own_creates, r_in_before, r_out_before, r_first_seen_min, s_first_seen_min, s_has_parent, hour_utc, p_kids_created, p_paid_for_others.

Settings chosen on validation: depth 3, rounds 100, lr 0.1, min_leaf_hess 10 (validation log-loss 0.01040).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 367684 / 927 |
| log-loss, no model (train base rate 0.0011) | 0.01829 |
| log-loss, model (calibrated) | 0.01571 |
| log-loss, model (raw) | 0.01602 |
| AUC | 0.839 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 13 | 13 | 100.0 % | 1.4 % |
| 0.5 | 9 | 9 | 100.0 % | 1.0 % |
| 0.6 | 3 | 3 | 100.0 % | 0.3 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.891 |
| AUC on test rows | 0.839 |
| gap (train − test) | 0.052 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 10 | 100.0 % |
| top 25 | 21 | 84.0 % |
| top 50 | 21 | 42.0 % |
| top 100 | 26 | 26.0 % |
| top 200 | 32 | 16.0 % |
| top 500 | 43 | 8.6 % |

**Test rows whose `f` never appears in train:** 233237 rows, 721 positives, AUC 0.796.

| Unseen f, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 9 | 90.0 % |
| top 25 | 11 | 44.0 % |
| top 50 | 17 | 34.0 % |
| top 100 | 21 | 21.0 % |
| top 200 | 22 | 11.0 % |
| top 500 | 40 | 8.0 % |
