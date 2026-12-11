# mlbench ml2: our GBDT vs CatBoost vs XGBoost (same rows, same time folds, same tuning)

Nested walk-forward: the newest 50 % is cut into 5 blocks, each tested once by a model trained only on older rows; settings are chosen on the newest 25 % of each training part. CatBoost task type: GPU. XGBoost: CUDA.

## ml2: all coins

849 rows, 425 tested out-of-fold (168 positives).

| learner | fold | train rows | chosen setting | inner val log-loss | fold test log-loss |
|---|--:|--:|---|--:|--:|
| base | 1 | 317 | 0.66947 | base rate (Platt a 1.000, b +0.000) | 0.71567 / calibrated 0.71567 |
| base | 2 | 388 | 0.68554 | base rate (Platt a 1.000, b +0.000) | 0.64416 / calibrated 0.64416 |
| base | 3 | 475 | 0.72851 | base rate (Platt a 1.000, b +0.000) | 0.66724 / calibrated 0.66724 |
| base | 4 | 498 | 0.73745 | base rate (Platt a 1.000, b +0.000) | 0.68518 / calibrated 0.68518 |
| base | 5 | 508 | 0.72755 | base rate (Platt a 1.000, b +0.000) | 0.66931 / calibrated 0.66931 |
| ours | 1 | 317 | 0.66947 | ours depth 2, 100 trees, lr 0.05, min_leaf 20, lambda 1 (Platt a 1.037, b -0.112) | 0.70120 / calibrated 0.71219 |
| ours | 2 | 388 | 0.67232 | ours depth 2, 300 trees, lr 0.05, min_leaf 20, lambda 1 (Platt a 0.796, b -0.070) | 0.64262 / calibrated 0.64039 |
| ours | 3 | 475 | 0.69880 | ours depth 2, 100 trees, lr 0.05, min_leaf 20, lambda 1 (Platt a 1.437, b +0.648) | 0.68915 / calibrated 0.76177 |
| ours | 4 | 498 | 0.70976 | ours depth 2, 100 trees, lr 0.05, min_leaf 20, lambda 1 (Platt a 1.123, b +0.600) | 0.69906 / calibrated 0.71814 |
| ours | 5 | 508 | 0.70779 | ours depth 2, 100 trees, lr 0.05, min_leaf 20, lambda 1 (Platt a 0.746, b +0.360) | 0.68000 / calibrated 0.71625 |
| cat | 1 | 317 | 0.68501 | CatBoost depth 6, lr 0.03, l2 1, 11 trees (Platt a 0.457, b -0.419) | 0.69047 / calibrated 0.71910 |
| cat | 2 | 388 | 0.68682 | CatBoost depth 6, lr 0.1, l2 10, 7 trees (Platt a 0.543, b -0.210) | 0.67778 / calibrated 0.65401 |
| cat | 3 | 475 | 0.69335 | CatBoost depth 8, lr 0.03, l2 3, 6 trees (Platt a 5.321, b +0.437) | 0.69337 / calibrated 0.77070 |
| cat | 4 | 498 | 0.69356 | CatBoost depth 4, lr 0.03, l2 3, 1 trees (Platt a 7.242, b +0.320) | 0.69237 / calibrated 0.71604 |
| cat | 5 | 508 | 0.69254 | CatBoost depth 8, lr 0.03, l2 1, 2 trees (Platt a 6.996, b +0.306) | 0.69304 / calibrated 0.74142 |
| xgb | 1 | 317 | 0.67180 | XGBoost depth 3, eta 0.05, min_child_weight 10, lambda 10, 10 trees (Platt a -2.780, b -1.372) | 0.70906 / calibrated 0.72639 |
| xgb | 2 | 388 | 0.68377 | XGBoost depth 3, eta 0.05, min_child_weight 10, lambda 10, 10 trees (Platt a 0.688, b -0.044) | 0.64191 / calibrated 0.64942 |
| xgb | 3 | 475 | 0.68924 | XGBoost depth 7, eta 0.15, min_child_weight 1, lambda 1, 10 trees (Platt a 1.090, b +0.480) | 0.67679 / calibrated 0.72934 |
| xgb | 4 | 498 | 0.69475 | XGBoost depth 3, eta 0.15, min_child_weight 10, lambda 1, 260 trees (Platt a 0.750, b +0.475) | 0.71496 / calibrated 0.72223 |
| xgb | 5 | 508 | 0.69747 | XGBoost depth 7, eta 0.15, min_child_weight 1, lambda 1, 10 trees (Platt a 0.770, b +0.336) | 0.69151 / calibrated 0.71195 |

| learner | log-loss | AUC | PR-AUC | accuracy (p >= 0.5) | change vs base rate [95 %, Bonferroni k=6] | change vs our GBDT [95 %] |
|---|--:|--:|--:|--:|---|---|
| base rate (no model) | 0.67631 | 0.482 | 0.397 | 60.5 % | - | - |
| our GBDT | 0.68241 | 0.508 | 0.393 | 54.1 % | [-0.01570, +0.02683] | - |
| our GBDT + Platt | 0.70975 | 0.477 | 0.375 | 49.9 % | [+0.00636, +0.06183] | [+0.00301, +0.05261] |
| CatBoost | 0.68940 | 0.487 | 0.375 | 56.0 % | [-0.00275, +0.02920] | [-0.01848, +0.03257] |
| CatBoost + Platt | 0.72025 | 0.447 | 0.358 | 46.1 % | [+0.02057, +0.06667] | [+0.00528, +0.07343] |
| XGBoost | 0.68685 | 0.480 | 0.401 | 59.5 % | [-0.01117, +0.03272] | [-0.01703, +0.02621] |
| XGBoost + Platt | 0.70786 | 0.460 | 0.389 | 49.9 % | [+0.00794, +0.05504] | [-0.00750, +0.05824] |

| learner | right among top 10 % | right among top 25 % | right among p >= 0.5 (count) |
|---|--:|--:|--:|
| base rate (no model) | 40.5 % | 40.6 % | - |
| our GBDT | 31.0 % | 43.4 % | 31.0 % (71) |
| our GBDT + Platt | 31.0 % | 35.8 % | 36.8 % (171) |
| CatBoost | 31.0 % | 32.1 % | 33.3 % (57) |
| CatBoost + Platt | 26.2 % | 29.2 % | 37.8 % (249) |
| XGBoost | 38.1 % | 38.7 % | 43.3 % (30) |
| XGBoost + Platt | 38.1 % | 34.0 % | 38.3 % (193) |

| learner | buy all: mean return | buy top 50 %: mean | buy top 25 %: mean | buy top 10 %: mean |
|---|--:|--:|--:|--:|
| base rate (no model) | +13.8 % | - | - | - |
| our GBDT | +13.8 % | +4.1 % | +0.1 % | -2.9 % |
| our GBDT + Platt | +13.8 % | +10.4 % | +6.2 % | -0.6 % |
| CatBoost | +13.8 % | +13.0 % | +5.8 % | +5.3 % |
| CatBoost + Platt | +13.8 % | +13.7 % | +0.3 % | +0.2 % |
| XGBoost | +13.8 % | +1.7 % | +3.8 % | +9.7 % |
| XGBoost + Platt | +13.8 % | +16.3 % | +4.1 % | +9.5 % |

## ml2: coins whose sender has a track record

226 rows, 113 tested out-of-fold (48 positives).

| learner | fold | train rows | chosen setting | inner val log-loss | fold test log-loss |
|---|--:|--:|---|--:|--:|
| base | 1 | 88 | 0.90884 | base rate (Platt a 1.000, b +0.000) | 0.90263 / calibrated 0.90263 |
| base | 2 | 114 | 0.82415 | base rate (Platt a 1.000, b +0.000) | 0.52984 / calibrated 0.52984 |
| base | 3 | 120 | 0.83681 | base rate (Platt a 1.000, b +0.000) | 0.63713 / calibrated 0.63713 |
| base | 4 | 123 | 0.82132 | base rate (Platt a 1.000, b +0.000) | 0.68873 / calibrated 0.68873 |
| base | 5 | 125 | 0.85976 | base rate (Platt a 1.000, b +0.000) | 0.74000 / calibrated 0.74000 |
| ours | 1 | 88 | 0.90884 | ours depth 2, 300 trees, lr 0.1, min_leaf 5, lambda 1 (Platt a 0.375, b +0.334) | 1.02980 / calibrated 0.67311 |
| ours | 2 | 114 | 0.82415 | ours depth 2, 300 trees, lr 0.1, min_leaf 20, lambda 1 (Platt a 0.480, b +0.614) | 0.52984 / calibrated 0.84025 |
| ours | 3 | 120 | 0.83681 | ours depth 2, 300 trees, lr 0.1, min_leaf 20, lambda 1 (Platt a 0.450, b +0.649) | 0.63713 / calibrated 0.80045 |
| ours | 4 | 123 | 0.82132 | ours depth 2, 300 trees, lr 0.1, min_leaf 20, lambda 1 (Platt a 0.486, b +0.606) | 0.68873 / calibrated 0.73734 |
| ours | 5 | 125 | 0.85976 | ours depth 2, 300 trees, lr 0.1, min_leaf 20, lambda 1 (Platt a 0.395, b +0.714) | 0.74000 / calibrated 0.69490 |
| cat | 1 | 88 | 0.65693 | CatBoost depth 4, lr 0.03, l2 1, 10 trees (Platt a 3.499, b +1.504) | 0.71660 / calibrated 0.60892 |
| cat | 2 | 114 | 0.69273 | CatBoost depth 4, lr 0.1, l2 1, 2 trees (Platt a 1.349, b +0.344) | 0.66868 / calibrated 0.79716 |
| cat | 3 | 120 | 0.69264 | CatBoost depth 8, lr 0.03, l2 1, 2 trees (Platt a 6.941, b +0.514) | 0.69051 / calibrated 0.79030 |
| cat | 4 | 123 | 0.68597 | CatBoost depth 4, lr 0.1, l2 1, 2 trees (Platt a 1.962, b +0.354) | 0.69856 / calibrated 0.74273 |
| cat | 5 | 125 | 0.68145 | CatBoost depth 4, lr 0.1, l2 1, 2 trees (Platt a 2.810, b +0.609) | 0.69511 / calibrated 0.69784 |
| xgb | 1 | 88 | 0.86097 | XGBoost depth 3, eta 0.15, min_child_weight 1, lambda 1, 600 trees (Platt a 0.420, b +0.343) | 1.66585 / calibrated 0.86711 |
| xgb | 2 | 114 | 0.80318 | XGBoost depth 3, eta 0.15, min_child_weight 10, lambda 1, 600 trees (Platt a 0.533, b +0.613) | 0.43955 / calibrated 0.73741 |
| xgb | 3 | 120 | 0.81455 | XGBoost depth 3, eta 0.15, min_child_weight 10, lambda 1, 600 trees (Platt a 0.504, b +0.652) | 0.60447 / calibrated 0.74576 |
| xgb | 4 | 123 | 0.80064 | XGBoost depth 3, eta 0.15, min_child_weight 10, lambda 1, 600 trees (Platt a 0.540, b +0.605) | 0.68820 / calibrated 0.72611 |
| xgb | 5 | 125 | 0.83515 | XGBoost depth 3, eta 0.15, min_child_weight 10, lambda 1, 600 trees (Platt a 0.451, b +0.722) | 0.85647 / calibrated 0.72263 |

| learner | log-loss | AUC | PR-AUC | accuracy (p >= 0.5) | change vs base rate [95 %, Bonferroni k=6] | change vs our GBDT [95 %] |
|---|--:|--:|--:|--:|---|---|
| base rate (no model) | 0.69842 | 0.497 | 0.465 | 57.5 % | - | - |
| our GBDT | 0.72318 | 0.608 | 0.557 | 60.2 % | [-0.05658, +0.13391] | - |
| our GBDT + Platt | 0.74943 | 0.558 | 0.511 | 41.6 % | [-0.06135, +0.15825] | [-0.11706, +0.15046] |
| CatBoost | 0.69372 | 0.452 | 0.435 | 49.6 % | [-0.07667, +0.05766] | [-0.16315, +0.06978] |
| CatBoost + Platt | 0.72788 | 0.633 | 0.641 | 42.5 % | [-0.12498, +0.16510] | [-0.18886, +0.16856] |
| XGBoost | 0.84588 | 0.591 | 0.632 | 68.1 % | [-0.07380, +0.45810] | [-0.04457, +0.33931] |
| XGBoost + Platt | 0.75898 | 0.581 | 0.613 | 46.0 % | [-0.06815, +0.19499] | [-0.07780, +0.14034] |

| learner | right among top 10 % | right among top 25 % | right among p >= 0.5 (count) |
|---|--:|--:|--:|
| base rate (no model) | 81.8 % | 50.0 % | - |
| our GBDT | 81.8 % | 67.9 % | 80.0 % (5) |
| our GBDT + Platt | 81.8 % | 60.7 % | 41.2 % (102) |
| CatBoost | 54.5 % | 39.3 % | 37.1 % (35) |
| CatBoost + Platt | 81.8 % | 67.9 % | 42.5 % (113) |
| XGBoost | 90.9 % | 64.3 % | 77.3 % (22) |
| XGBoost + Platt | 72.7 % | 67.9 % | 42.0 % (81) |

| learner | buy all: mean return | buy top 50 %: mean | buy top 25 %: mean | buy top 10 %: mean |
|---|--:|--:|--:|--:|
| base rate (no model) | +11.1 % | - | - | - |
| our GBDT | +11.1 % | +0.0 % | +13.7 % | +18.5 % |
| our GBDT + Platt | +11.1 % | -2.7 % | +10.2 % | +16.7 % |
| CatBoost | +11.1 % | +2.7 % | -5.0 % | +11.8 % |
| CatBoost + Platt | +11.1 % | +22.5 % | +52.8 % | +76.3 % |
| XGBoost | +11.1 % | +7.6 % | +15.3 % | +53.9 % |
| XGBoost + Platt | +11.1 % | +6.6 % | +17.3 % | +34.1 % |
