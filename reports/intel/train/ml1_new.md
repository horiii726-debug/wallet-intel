# wtrain: data/intel/entity/ml1_new_train.tsv

Rows 46189: train 15433 (to 1797010708463), validation 1656, test 13857 (from 1797015045046, newest 30 %). Purge 3600 s. Features: p_old, sol, s_chain_kids, s_kids_offline_helius, r_person_creates, r_person_gap_min, r_person_size, s_person_creates, s_person_gap_min, s_person_size, r_person_good, r_person_known, r_person_rug, r_person_good_share, r_person_rug_share, hour_utc.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 10 (validation log-loss 0.01457).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 13857 / 101 |
| log-loss, no model (train base rate 0.0059) | 0.04329 |
| log-loss, model (calibrated) | 0.04707 |
| log-loss, model (raw) | 0.03337 |
| AUC | 0.905 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 0 | 0 | 0.0 % | 0.0 % |
| 0.5 | 0 | 0 | 0.0 % | 0.0 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |
