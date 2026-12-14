# wtrain: data/intel/entity/ml1n_train.tsv

Rows 1225597: train 534300 (to 1797003263105), validation 105175, test 367684 (from 1797011221442, newest 30 %). Purge 3600 s. Features: sol, sol_round01, sol_round1, s_out_10m, s_out_1h, s_same_amt_1h, s_out_before, s_in_before, s_kids_created, s_last_kid_create_min, s_paid_for_others, s_own_creates, r_in_before, r_out_before, r_first_seen_min, s_first_seen_min, s_has_parent, hour_utc, p_kids_created, p_paid_for_others.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.00885).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 367684 / 927 |
| log-loss, no model (train base rate 0.0013) | 0.01805 |
| log-loss, model (calibrated) | 0.01826 |
| log-loss, model (raw) | 0.01801 |
| AUC | 0.516 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 0 | 0 | 0.0 % | 0.0 % |
| 0.5 | 0 | 0 | 0.0 % | 0.0 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | yes, seed 7 (test AUC must be ≈ 0.5) |
| AUC on train rows | 0.591 |
| AUC on test rows | 0.516 |
| gap (train − test) | 0.076 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 0 | 0.0 % |
| top 25 | 0 | 0.0 % |
| top 50 | 0 | 0.0 % |
| top 100 | 0 | 0.0 % |
| top 200 | 0 | 0.0 % |
| top 500 | 0 | 0.0 % |

**Test rows whose `f` never appears in train:** 233237 rows, 721 positives, AUC 0.538.

| Unseen f, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 0 | 0.0 % |
| top 25 | 0 | 0.0 % |
| top 50 | 0 | 0.0 % |
| top 100 | 0 | 0.0 % |
| top 200 | 0 | 0.0 % |
| top 500 | 0 | 0.0 % |
