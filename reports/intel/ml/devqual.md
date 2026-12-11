# Creator quality — will this coin rise >= 2x? (devqual)

Followed coins 923, labelled 734 (143 rose >= 2x = 19.5 %, 570 rugged/drained = 77.7 %), censored 189. Devs 275. Capture gaps 11.

Training weights chosen on TRAIN validation (dev-balanced AUC): plain 0.661 vs one-weight-per-dev 0.635 → **plain**.

## 1. Honest tests (AUC: 0.5 = coin flip, 1.0 = perfect)

| features | devs never seen (5-fold x 10, median) | time split newest 30 % | time split, devs never seen |
|---|--:|--:|--:|
| ALL (13) | 0.748 | 0.549 | 0.490 |
| best single feature: log_dev_buy_sol | - | 0.555 | - |
| without dev buy | 0.706 | 0.539 | 0.515 |
| without launch pattern | 0.742 | 0.550 | 0.486 |
| without dev history | 0.615 | 0.577 | 0.525 |
| without family history | 0.722 | 0.544 | 0.486 |

Controls: shuffled labels AUC 0.490 (must be 0.5 ± 0.1); test positives 30. TEST AUC with every dev weighted equally (one bot cannot dominate the score): 0.681.

Diagnosis: the biggest dev holds 140 of 221 TEST coins; TEST AUC without that one dev 0.720 (not a gate).

Weights (standardized): log_dev_buy_sol +0.12, dev_buy_zero -0.88, log_launches_before +0.09, log_launches_24h +0.09, log_min_since_prev -0.42, no_prev -0.11, log_dev_known -0.65, dev_rise_share +0.76, dev_rug_share +0.36, log_family_known -0.49, family_rise_share +0.40, family_rug_share +0.06, log_funding_sol -0.20

## 2. What execution would get on TEST (thresholds fixed on TRAIN)

| group | coins | rose >= 2x | rugged / drained |
|---|--:|--:|--:|
| all test coins | 221 | 13.6 % | 79.6 % |
| EXECUTE (top 20 % score on TRAIN, p >= 0.337) | 27 | 18.5 % | 92.6 % |
| BLACKLIST (bottom 40 %, p < 0.153) | 95 | 9.5 % | 75.8 % |

Gates: devs never seen >= 0.65 true · time split >= 0.65 false · beats best single feature false · shuffle 0.5 ± 0.1 true · >= 30 test positives true → **FAIL: not installed**
Blacklist-only gate (skip list; rule set after the TEST numbers were seen): 95 test coins >= 30 true · rise 9.5 % <= half of 13.6 % false → **FAIL**

Limits: one day of followed coins; a 'rise' is the liquid ATH (>= 1 SOL liquidity, entry +3 s) while watched; dev = create fee payer.
