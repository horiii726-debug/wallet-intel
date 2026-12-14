# wtrain: data/intel/entity/ml1n_train.tsv

Rows 1225597: train 534300 (to 1797003263105), validation 105175, test 367684 (from 1797011221442, newest 30 %). Purge 3600 s. Features: sol, sol_round01, sol_round1, s_out_10m, s_out_1h, s_same_amt_1h, s_out_before, s_in_before, s_kids_created, s_last_kid_create_min, s_paid_for_others, s_own_creates, r_in_before, r_out_before, r_first_seen_min, s_first_seen_min, s_has_parent, hour_utc, p_kids_created, p_paid_for_others.

Settings chosen on validation: depth 4, rounds 300, lr 0.05, min_leaf_hess 10 (validation log-loss 0.00973).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 367684 / 927 |
| log-loss, no model (train base rate 0.0011) | 0.01829 |
| log-loss, model (calibrated) | 0.01547 |
| log-loss, model (raw) | 0.01566 |
| AUC | 0.837 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 53 | 29 | 54.7 % | 3.1 % |
| 0.5 | 32 | 24 | 75.0 % | 2.6 % |
| 0.6 | 13 | 13 | 100.0 % | 1.4 % |
| 0.7 | 5 | 5 | 100.0 % | 0.5 % |
| 0.8 | 1 | 1 | 100.0 % | 0.1 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.918 |
| AUC on test rows | 0.837 |
| gap (train − test) | 0.081 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 10 | 100.0 % |
| top 25 | 20 | 80.0 % |
| top 50 | 29 | 58.0 % |
| top 100 | 37 | 37.0 % |
| top 200 | 44 | 22.0 % |
| top 500 | 90 | 18.0 % |

**Test rows whose `f` never appears in train:** 233237 rows, 721 positives, AUC 0.794.

| Unseen f, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 8 | 80.0 % |
| top 25 | 16 | 64.0 % |
| top 50 | 23 | 46.0 % |
| top 100 | 28 | 28.0 % |
| top 200 | 70 | 35.0 % |
| top 500 | 74 | 14.8 % |
