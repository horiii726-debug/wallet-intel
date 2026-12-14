# wtrain: /tmp/e_reach20L.tsv

Rows 15043: train 7350 (to 1797008162874), validation 609, test 4513 (from 1797012770788, newest 30 %). Purge 3600 s. Features: wallet_creates_prior, person_coins, person_wallets, person_results, person_good_share, person_rug_share, person_gap_min, dev_sell_med_s, dev_sell_lt60_share, ath_med, ath_best, mk_last_state, mk_streak, mk_gap_min, mk_p_rise_next, mk_p_rug_next, rep20.

Settings chosen on validation: depth 4, rounds 300, lr 0.05, min_leaf_hess 2 (validation log-loss 0.15995).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 4513 / 197 |
| log-loss, no model (train base rate 0.0513) | 0.18001 |
| log-loss, model (calibrated) | 0.14042 |
| log-loss, model (raw) | 0.14476 |
| AUC | 0.864 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 122 | 29 | 23.8 % | 14.7 % |
| 0.5 | 17 | 4 | 23.5 % | 2.0 % |
| 0.6 | 5 | 3 | 60.0 % | 1.5 % |
| 0.7 | 2 | 2 | 100.0 % | 1.0 % |
| 0.8 | 2 | 2 | 100.0 % | 1.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.918 |
| AUC on test rows | 0.864 |
| gap (train − test) | 0.054 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 4 | 16.0 % |
| top 50 | 10 | 20.0 % |
| top 100 | 23 | 23.0 % |
| top 200 | 47 | 23.5 % |
| top 500 | 108 | 21.6 % |
