# Learning curve ml2: does more training data help?

Test = newest 25 % (never used for training or tuning). Training = the newest part of the older rows.

## ml2: all coins

849 rows; test 213 rows (86 positives).

| training rows | learner | test log-loss | vs base rate | AUC |
|--:|---|--:|--:|--:|
| 61 | (skipped: only 0 rows left to fit after the purge gap) | - | - | - |
| 122 | (skipped: only 0 rows left to fit after the purge gap) | - | - | - |
| 244 | ours | 0.69254 | +0.00517 | 0.446 |
| 244 | xgb | 0.70239 | +0.01501 | 0.465 |
| 244 | base rate | 0.68737 | 0 | 0.500 |
| 489 | ours | 0.69636 | +0.01789 | 0.451 |
| 489 | xgb | 0.68688 | +0.00841 | 0.452 |
| 489 | base rate | 0.67847 | 0 | 0.500 |

## ml2: coins whose sender has a track record

226 rows; test 57 rows (29 positives).

| training rows | learner | test log-loss | vs base rate | AUC |
|--:|---|--:|--:|--:|
| 15 | (skipped: only 0 rows left to fit after the purge gap) | - | - | - |
| 30 | (skipped: only 0 rows left to fit after the purge gap) | - | - | - |
| 61 | (skipped: only 23 rows left to fit after the purge gap) | - | - | - |
| 123 | ours | 0.72175 | +0.00000 | 0.500 |
| 123 | xgb | 0.76550 | +0.04374 | 0.550 |
| 123 | base rate | 0.72175 | 0 | 0.500 |
