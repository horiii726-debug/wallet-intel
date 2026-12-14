# wtrain: data/intel/entity/ml2r_rug_d11.tsv

Rows 15250: train 7438 (to 1797008164455), validation 639, test 4575 (from 1797012800195, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best.

Settings chosen on validation: depth 4, rounds 300, lr 0.05, min_leaf_hess 2 (validation log-loss 0.49203).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4575 / 1400 |
| log-loss, no model (train base rate 0.2560) | 0.62219 |
| log-loss, model (calibrated) | 0.56274 |
| log-loss, model (raw) | 0.56444 |
| AUC | 0.699 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 2169 | 940 | 43.3 % | 67.1 % |
| 0.5 | 354 | 186 | 52.5 % | 13.3 % |
| 0.6 | 81 | 45 | 55.6 % | 3.2 % |
| 0.7 | 11 | 7 | 63.6 % | 0.5 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.814 |
| AUC on test rows | 0.699 |
| gap (train − test) | 0.115 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 7 | 70.0 % |
| top 25 | 13 | 52.0 % |
| top 50 | 31 | 62.0 % |
| top 100 | 52 | 52.0 % |
| top 200 | 109 | 54.5 % |
| top 500 | 246 | 49.2 % |
