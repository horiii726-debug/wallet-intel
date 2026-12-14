# wtrain: data/intel/entity/ml2_train.tsv

Rows 22901: train 10278 (to 1796994995070), validation 3713, test 6871 (from 1797009358151, newest 30 %). Purge 3600 s. Features: wallet_prior, person_coins, person_wallets, person_results, person_good, person_rug, person_migrated, person_good_share, person_rug_share, person_migrated_share, wallet_good_share, person_gap_min, paid_by_other, hour_utc.

Settings chosen on validation: depth 2, rounds 100, lr 0.05, min_leaf_hess 2 (validation log-loss 0.48482).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 6871 / 1147 |
| log-loss, no model (train base rate 0.0759) | 0.49618 |
| log-loss, model (calibrated) | 0.45092 |
| log-loss, model (raw) | 0.47358 |
| AUC | 0.566 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 595 | 128 | 21.5 % | 11.2 % |
| 0.5 | 0 | 0 | 0.0 % | 0.0 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |
