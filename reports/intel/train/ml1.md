# wtrain: data/intel/entity/ml1_train.tsv

Rows 48943: train 15789 (to 1797010986357), validation 1561, test 14683 (from 1797015364163, newest 30 %). Purge 3600 s. Features: p_old, sol, r_prior_all, r_last1h_all, gap_min_all, s_chain_kids, s_kids_offline_helius, r_person_creates, r_person_gap_min, r_person_size, s_person_creates, s_person_gap_min, s_person_size, r_person_good, r_person_known, r_person_rug, r_person_good_share, r_person_rug_share, hour_utc.

Settings chosen on validation: depth 3, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.07442).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 14683 / 821 |
| log-loss, no model (train base rate 0.0114) | 0.26099 |
| log-loss, model (calibrated) | 0.11702 |
| log-loss, model (raw) | 0.09349 |
| AUC | 0.969 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 619 | 433 | 70.0 % | 52.7 % |
| 0.5 | 213 | 128 | 60.1 % | 15.6 % |
| 0.6 | 94 | 64 | 68.1 % | 7.8 % |
| 0.7 | 15 | 9 | 60.0 % | 1.1 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |
