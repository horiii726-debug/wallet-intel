# mlbench ml1: our GBDT vs CatBoost vs XGBoost (same rows, same time folds, same tuning)

Nested walk-forward: the newest 50 % is cut into 5 blocks, each tested once by a model trained only on older rows; settings are chosen on the newest 25 % of each training part. CatBoost task type: GPU. XGBoost: CUDA.

## ml1: all rows

13203 rows, 6602 tested out-of-fold (770 positives).

| learner | fold | train rows | chosen setting | inner val log-loss | fold test log-loss |
|---|--:|--:|---|--:|--:|
| base | 1 | 5106 | 0.01916 | base rate (Platt a 1.000, b +0.000) | 0.02226 / calibrated 0.02226 |
| base | 2 | 5292 | 0.01798 | base rate (Platt a 1.000, b +0.000) | 0.02133 / calibrated 0.02133 |
| base | 3 | 6683 | 0.00914 | base rate (Platt a 1.000, b +0.000) | 0.00925 / calibrated 0.00925 |
| base | 4 | 7759 | 0.01776 | base rate (Platt a 1.000, b +0.000) | 0.00997 / calibrated 0.00997 |
| base | 5 | 8537 | 0.02451 | base rate (Platt a 1.000, b +0.000) | 0.00995 / calibrated 0.00995 |
| ours | 1 | 5106 | 0.01358 | ours depth 4, 300 trees, lr 0.1, min_leaf 5, lambda 1 (Platt a 0.976, b +0.243) | 0.01885 / calibrated 0.01825 |
| ours | 2 | 5292 | 0.01214 | ours depth 4, 300 trees, lr 0.1, min_leaf 5, lambda 1 (Platt a 1.117, b +0.866) | 0.01798 / calibrated 0.01778 |
| ours | 3 | 6683 | 0.00568 | ours depth 3, 100 trees, lr 0.1, min_leaf 5, lambda 1 (Platt a 1.443, b +2.549) | 0.00577 / calibrated 0.00663 |
| ours | 4 | 7759 | 0.01402 | ours depth 4, 300 trees, lr 0.05, min_leaf 5, lambda 1 (Platt a 0.888, b -0.010) | 0.00595 / calibrated 0.00617 |
| ours | 5 | 8537 | 0.02017 | ours depth 4, 300 trees, lr 0.1, min_leaf 5, lambda 1 (Platt a 0.741, b -0.556) | 0.00973 / calibrated 0.00882 |
| cat | 1 | 5106 | 0.01363 | CatBoost depth 8, lr 0.1, l2 1, 92 trees (Platt a 1.223, b +1.812) | 0.01752 / calibrated 0.01786 |
| cat | 2 | 5292 | 0.01332 | CatBoost depth 8, lr 0.03, l2 1, 154 trees (Platt a 1.367, b +2.489) | 0.01711 / calibrated 0.01640 |
| cat | 3 | 6683 | 0.00507 | CatBoost depth 8, lr 0.1, l2 1, 118 trees (Platt a 1.258, b +1.315) | 0.00548 / calibrated 0.00645 |
| cat | 4 | 7759 | 0.01281 | CatBoost depth 8, lr 0.1, l2 1, 23 trees (Platt a 1.366, b +2.136) | 0.00675 / calibrated 0.00744 |
| cat | 5 | 8537 | 0.01875 | CatBoost depth 8, lr 0.03, l2 1, 46 trees (Platt a 1.725, b +4.369) | 0.00672 / calibrated 0.01077 |
| xgb | 1 | 5106 | 0.01144 | XGBoost depth 7, eta 0.15, min_child_weight 1, lambda 1, 110 trees (Platt a 1.102, b +0.546) | 0.01528 / calibrated 0.01574 |
| xgb | 2 | 5292 | 0.01062 | XGBoost depth 7, eta 0.15, min_child_weight 10, lambda 10, 830 trees (Platt a 1.230, b +0.876) | 0.01757 / calibrated 0.01857 |
| xgb | 3 | 6683 | 0.00507 | XGBoost depth 7, eta 0.05, min_child_weight 1, lambda 1, 170 trees (Platt a 1.216, b +1.643) | 0.00550 / calibrated 0.00733 |
| xgb | 4 | 7759 | 0.01277 | XGBoost depth 7, eta 0.15, min_child_weight 1, lambda 10, 70 trees (Platt a 1.068, b +1.093) | 0.00691 / calibrated 0.00784 |
| xgb | 5 | 8537 | 0.01705 | XGBoost depth 5, eta 0.05, min_child_weight 1, lambda 1, 430 trees (Platt a 0.793, b -0.470) | 0.01072 / calibrated 0.00890 |

| learner | log-loss | AUC | PR-AUC | accuracy (p >= 0.5) | change vs base rate [95 %, Bonferroni k=6] | change vs our GBDT [95 %] |
|---|--:|--:|--:|--:|---|---|
| base rate (no model) | 0.01447 | 0.626 | 0.003 | 99.8 % | - | - |
| our GBDT | 0.01158 | 0.812 | 0.131 | 99.8 % | [-0.00676, +0.00097] | - |
| our GBDT + Platt | 0.01146 | 0.795 | 0.149 | 99.8 % | [-0.00724, +0.00110] | [-0.00089, +0.00101] |
| CatBoost | 0.01064 | 0.824 | 0.154 | 99.8 % | [-0.00726, -0.00067] | [-0.00211, +0.00017] |
| CatBoost + Platt | 0.01172 | 0.835 | 0.125 | 99.7 % | [-0.00719, +0.00123] | [-0.00132, +0.00196] |
| XGBoost | 0.01114 | 0.874 | 0.138 | 99.7 % | [-0.00778, +0.00074] | [-0.00170, +0.00101] |
| XGBoost + Platt | 0.01162 | 0.838 | 0.153 | 99.7 % | [-0.00765, +0.00218] | [-0.00171, +0.00235] |

| learner | right among top 10 % | right among top 25 % | right among p >= 0.5 (count) |
|---|--:|--:|--:|
| base rate (no model) | 0.5 % | 0.3 % | - |
| our GBDT | 3.1 % | 0.8 % | 14.0 % (52) |
| our GBDT + Platt | 3.2 % | 0.8 % | 28.1 % (80) |
| CatBoost | 5.2 % | 0.8 % | 10.7 % (13) |
| CatBoost + Platt | 5.0 % | 0.8 % | 19.5 % (153) |
| XGBoost | 5.0 % | 0.9 % | 20.0 % (109) |
| XGBoost + Platt | 4.8 % | 0.9 % | 26.2 % (193) |
