# mlbench ml1: our GBDT vs CatBoost vs XGBoost (same rows, same time folds, same tuning)

Nested walk-forward: the newest 50 % is cut into 5 blocks, each tested once by a model trained only on older rows; settings are chosen on the newest 25 % of each training part. CatBoost task type: GPU. XGBoost: CUDA.

## ml1: all rows

13203 rows, 6602 tested out-of-fold (770 positives).

| learner | fold | train rows | chosen setting | inner val log-loss | fold test log-loss |
|---|--:|--:|---|--:|--:|
| base | 1 | 5106 | 0.01916 | base rate | 0.02226 |
| base | 2 | 5292 | 0.01798 | base rate | 0.02133 |
| base | 3 | 6683 | 0.00914 | base rate | 0.00925 |
| base | 4 | 7759 | 0.01776 | base rate | 0.00997 |
| base | 5 | 8537 | 0.02451 | base rate | 0.00995 |
| ours | 1 | 5106 | 0.01358 | ours depth 4, 300 trees, lr 0.1, min_leaf 5, lambda 1 | 0.01885 |
| ours | 2 | 5292 | 0.01214 | ours depth 4, 300 trees, lr 0.1, min_leaf 5, lambda 1 | 0.01798 |
| ours | 3 | 6683 | 0.00568 | ours depth 3, 100 trees, lr 0.1, min_leaf 5, lambda 1 | 0.00577 |
| ours | 4 | 7759 | 0.01402 | ours depth 4, 300 trees, lr 0.05, min_leaf 5, lambda 1 | 0.00595 |
| ours | 5 | 8537 | 0.02017 | ours depth 4, 300 trees, lr 0.1, min_leaf 5, lambda 1 | 0.00973 |
| cat | 1 | 5106 | 0.01363 | CatBoost depth 8, lr 0.1, l2 1, 92 trees | 0.01752 |
| cat | 2 | 5292 | 0.01332 | CatBoost depth 8, lr 0.03, l2 1, 154 trees | 0.01711 |
| cat | 3 | 6683 | 0.00509 | CatBoost depth 6, lr 0.1, l2 1, 88 trees | 0.00523 |
| cat | 4 | 7759 | 0.01281 | CatBoost depth 8, lr 0.1, l2 1, 23 trees | 0.00675 |
| cat | 5 | 8537 | 0.01875 | CatBoost depth 8, lr 0.03, l2 1, 46 trees | 0.00672 |
| xgb | 1 | 5106 | 0.01144 | XGBoost depth 7, eta 0.15, min_child_weight 1, lambda 1, 110 trees | 0.01528 |
| xgb | 2 | 5292 | 0.01062 | XGBoost depth 7, eta 0.15, min_child_weight 10, lambda 10, 830 trees | 0.01757 |
| xgb | 3 | 6683 | 0.00507 | XGBoost depth 7, eta 0.05, min_child_weight 1, lambda 1, 170 trees | 0.00550 |
| xgb | 4 | 7759 | 0.01277 | XGBoost depth 7, eta 0.15, min_child_weight 1, lambda 10, 70 trees | 0.00691 |
| xgb | 5 | 8537 | 0.01705 | XGBoost depth 5, eta 0.05, min_child_weight 1, lambda 1, 430 trees | 0.01072 |

| learner | log-loss | AUC | PR-AUC | accuracy (p >= 0.5) | change vs base rate [95 %, Bonferroni k=3] | change vs our GBDT [95 %] |
|---|--:|--:|--:|--:|---|---|
| base rate (no model) | 0.01447 | 0.626 | 0.003 | 99.8 % | - | - |
| our GBDT | 0.01158 | 0.812 | 0.131 | 99.8 % | [-0.00650, +0.00066] | - |
| CatBoost | 0.01059 | 0.821 | 0.147 | 99.8 % | [-0.00698, -0.00102] | [-0.00197, -0.00009] |
| XGBoost | 0.01114 | 0.874 | 0.138 | 99.7 % | [-0.00732, +0.00031] | [-0.00156, +0.00078] |

| learner | right among top 10 % | right among top 25 % | right among p >= 0.5 (count) |
|---|--:|--:|--:|
| base rate (no model) | 0.5 % | 0.3 % | - |
| our GBDT | 3.1 % | 0.8 % | 14.0 % (52) |
| CatBoost | 5.3 % | 0.8 % | 100.0 % (1) |
| XGBoost | 5.0 % | 0.9 % | 20.0 % (109) |
