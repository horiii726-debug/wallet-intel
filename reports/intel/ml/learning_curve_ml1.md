# Learning curve ml1: does more training data help?

Test = newest 25 % (never used for training or tuning). Training = the newest part of the older rows.

## ml1: all rows

13203 rows; test 3301 rows (363 positives).

| training rows | learner | test log-loss | vs base rate | AUC |
|--:|---|--:|--:|--:|
| 894 | (skipped: only 0 rows left to fit after the purge gap) | - | - | - |
| 1788 | (skipped: only 0 rows left to fit after the purge gap) | - | - | - |
| 3576 | ours | 0.00696 | -0.00289 | 0.888 |
| 3576 | xgb | 0.00724 | -0.00261 | 0.889 |
| 3576 | base rate | 0.00985 | 0 | 0.500 |
| 7152 | ours | 0.00692 | -0.00311 | 0.919 |
| 7152 | xgb | 0.00684 | -0.00319 | 0.923 |
| 7152 | base rate | 0.01003 | 0 | 0.500 |
