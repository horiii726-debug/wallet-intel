# wtrain: data/intel/entity/mig7d.tsv

Rows 182531: train 90014 (to 1796539026000), validation 34690, test 54760 (from 1796617976000, newest 30 %). Purge 3600 s. Features: m_dev_coins, m_dev_migrated, m_dev_mig_share, m_min_since_last_coin, m_min_since_last_mig, m_wallet_coins, m_dev_wallets, m_paid_by_other, m_hour, m_dev_coins_1h, m_dev_coins_24h, m_dev_mig_24h.

Settings chosen on validation: depth 2, rounds 100, lr 0.1, min_leaf_hess 10 (validation log-loss 0.07839).

| Test (newest 30 %) | value |
|---|--:|
| rows / positives | 54760 / 826 |
| log-loss, no model (train base rate 0.0179) | 0.07846 |
| log-loss, model (calibrated) | 0.06945 |
| log-loss, model (raw) | 0.06961 |
| AUC | 0.751 |

| Threshold p ≥ | flagged | right | precision | recall |
|--:|--:|--:|--:|--:|
| 0.3 | 191 | 71 | 37.2 % | 8.6 % |
| 0.5 | 40 | 14 | 35.0 % | 1.7 % |
| 0.6 | 0 | 0 | 0.0 % | 0.0 % |
| 0.7 | 0 | 0 | 0.0 % | 0.0 % |
| 0.8 | 0 | 0 | 0.0 % | 0.0 % |
| 0.9 | 0 | 0 | 0.0 % | 0.0 % |

| Memorising check | value |
|---|--:|
| labels shuffled before training | no |
| AUC on train rows | 0.710 |
| AUC on test rows | 0.751 |
| gap (train − test) | -0.040 |

| Test ranked by p | right | precision |
|---|--:|--:|
| top 10 | 6 | 60.0 % |
| top 25 | 8 | 32.0 % |
| top 50 | 20 | 40.0 % |
| top 100 | 35 | 35.0 % |
| top 200 | 72 | 36.0 % |
| top 500 | 128 | 25.6 % |

**Test rows whose `person` never appears in train:** 30502 rows, 548 positives, AUC 0.697.

| Unseen person, ranked by p | right | precision |
|---|--:|--:|
| top 10 | 4 | 40.0 % |
| top 25 | 8 | 32.0 % |
| top 50 | 15 | 30.0 % |
| top 100 | 27 | 27.0 % |
| top 200 | 47 | 23.5 % |
| top 500 | 68 | 13.6 % |
