# wtrain: data/intel/entity/ml1n_train2.tsv

Rows 1225597: train 534300 (to 1797003263105), validation 105175, test 367684 (from 1797011221442, newest 30 %). Purge 3600 s. Features: sol, sol_round01, sol_round1, s_out_10m, s_out_1h, s_same_amt_1h, s_out_before, s_in_before, s_kids_created, s_last_kid_create_min, s_paid_for_others, s_own_creates, r_in_before, r_out_before, r_first_seen_min, s_first_seen_min, s_has_parent, hour_utc, p_kids_created, p_paid_for_others, s_pagerank, p_pagerank, s_kids_train_graph.

Settings chosen on validation: depth 4, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.01078).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 367684 / 927 |
| log-loss, no model (train base rate 0.0011) | 0.01829 |
| log-loss, model (calibrated) | 0.01571 |
| log-loss, model (raw) | 0.01563 |
| AUC | 0.836 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 102 | 31 | 30.4 % | 3.3 % |
| 0.5 | 54 | 8 | 14.8 % | 0.9 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.932 |
| AUC on test rows | 0.836 |
| gap (train − test) | 0.096 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 5 | 50.0 % |
| top 25 | 6 | 24.0 % |
| top 50 | 8 | 16.0 % |
| top 100 | 29 | 29.0 % |
| top 200 | 43 | 21.5 % |
| top 500 | 53 | 10.6 % |

**Test rows whose `f` never appears in train:** 233237 rows, 721 positives, AUC 0.787.

| Unseen f, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 1 | 10.0 % |
| top 25 | 4 | 16.0 % |
| top 50 | 17 | 34.0 % |
| top 100 | 17 | 17.0 % |
| top 200 | 21 | 10.5 % |
| top 500 | 23 | 4.6 % |
