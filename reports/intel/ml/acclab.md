# acclab — what beats the installed predictors on unseen data?

Lower log-loss / Brier is better; a 95 % interval entirely below 0 means better than the installed method.

## A. Known creator: will this wallet create again within H?

21120 creates, 5378 wallets; 327.1 h of wall time, 6 capture gaps. Train = oldest 60 %, test = newest 40 % (8448 creates).

### H = 60 min (main) 

Test 7184 labelled, 83.3 % positive. GBDT setting chosen on train: depth 2, 50 trees.

| model | log-loss | Brier | AUC | PR-AUC | log-loss change vs installed (95 %) | AUC wallets unseen in train |
|---|--:|--:|--:|--:|---|--:|
| bucket table (installed) | 0.3231 | 0.0996 | 0.857 | 0.954 | - | 0.847 (5070 rows) |
| logistic | 0.3116 | 0.0972 | 0.874 | 0.967 | [-0.0162, -0.0067] | 0.855 (5070 rows) |
| GBDT | 0.3140 | 0.0971 | 0.875 | 0.967 | [-0.0136, -0.0045] | 0.857 (5070 rows) |
| logistic + GBDT | 0.3119 | 0.0969 | 0.875 | 0.967 | [-0.0156, -0.0065] | 0.856 (5070 rows) |

| model | target precision | threshold (from train) | test precision | test alerts | test creates warned |
|---|--:|--:|--:|--:|--:|
| bucket table (installed) | 90 % | 0.774 | 95.7 % | 4729 | 54.1 % |
| bucket table (installed) | 95 % | 0.960 | 0.0 % | 0 | 0.0 % |
| bucket table (installed) | 98 % | not reachable | - | - | - |
| logistic | 90 % | 0.528 | 92.8 % | 5829 | 64.8 % |
| logistic | 95 % | 0.849 | 96.6 % | 4415 | 50.9 % |
| logistic | 98 % | 0.954 | 98.4 % | 2527 | 29.6 % |
| GBDT | 90 % | 0.607 | 93.6 % | 5647 | 63.2 % |
| GBDT | 95 % | 0.878 | 97.1 % | 4211 | 48.7 % |
| GBDT | 98 % | 0.946 | 98.5 % | 2280 | 26.7 % |
| logistic + GBDT | 90 % | 0.601 | 93.3 % | 5762 | 64.3 % |
| logistic + GBDT | 95 % | 0.875 | 97.1 % | 4120 | 47.7 % |
| logistic + GBDT | 98 % | 0.947 | 98.4 % | 2531 | 29.6 % |

### H = 10 min (short) 

Test 7970 labelled, 65.8 % positive. GBDT setting chosen on train: depth 2, 120 trees.

| model | log-loss | Brier | AUC | PR-AUC | log-loss change vs installed (95 %) | AUC wallets unseen in train |
|---|--:|--:|--:|--:|---|--:|
| bucket table (installed) | 0.4881 | 0.1576 | 0.806 | 0.848 | - | 0.827 (5728 rows) |
| logistic | 0.4349 | 0.1394 | 0.860 | 0.916 | [-0.0636, -0.0427] | 0.854 (5728 rows) |
| GBDT | 0.4338 | 0.1392 | 0.860 | 0.917 | [-0.0645, -0.0437] | 0.855 (5728 rows) |
| logistic + GBDT | 0.4327 | 0.1387 | 0.861 | 0.917 | [-0.0656, -0.0447] | 0.855 (5728 rows) |

| model | target precision | threshold (from train) | test precision | test alerts | test creates warned |
|---|--:|--:|--:|--:|--:|
| bucket table (installed) | 90 % | not reachable | - | - | - |
| bucket table (installed) | 95 % | not reachable | - | - | - |
| bucket table (installed) | 98 % | not reachable | - | - | - |
| logistic | 90 % | 0.690 | 89.7 % | 4353 | 46.4 % |
| logistic | 95 % | 0.857 | 93.8 % | 2903 | 32.3 % |
| logistic | 98 % | 0.942 | 97.3 % | 1387 | 16.0 % |
| GBDT | 90 % | 0.692 | 90.0 % | 4201 | 44.9 % |
| GBDT | 95 % | 0.847 | 93.5 % | 2949 | 32.8 % |
| GBDT | 98 % | 0.934 | 97.1 % | 1683 | 19.4 % |
| logistic + GBDT | 90 % | 0.695 | 89.7 % | 4305 | 45.9 % |
| logistic + GBDT | 95 % | 0.850 | 93.4 % | 2976 | 33.0 % |
| logistic + GBDT | 98 % | 0.936 | 97.3 % | 1611 | 18.6 % |

## B. p_create (funding -> create within 1 h)

3646 rows (848 positive), negatives weighted 100. Dataset hash 05b225a27394f88d.

| fold | model | log-loss | PR-AUC | AUC | top-100: creators found | top-100 precision (corrected) | log-loss change vs logistic (95 %) |
|---|---|--:|--:|--:|--:|--:|---|
| walk 1 (130 pos) | logistic (installed family) | 0.01715 | 0.1212 | 0.767 | 55 | 1.2 % | - |
| walk 1 (130 pos) | GBDT | 0.01225 | 0.3018 | 0.908 | 80 | 3.8 % | [-0.00559, -0.00419] |
| walk 1 (130 pos) | logistic + GBDT | 0.01333 | 0.1521 | 0.868 | 72 | 2.5 % | [-0.00423, -0.00340] |
| walk 2 (168 pos) | logistic (installed family) | 0.01586 | 0.2169 | 0.852 | 83 | 4.7 % | - |
| walk 2 (168 pos) | GBDT | 0.01505 | 0.1817 | 0.911 | 78 | 3.4 % | [-0.00189, +0.00046] |
| walk 2 (168 pos) | logistic + GBDT | 0.01458 | 0.2659 | 0.912 | 85 | 5.4 % | [-0.00177, -0.00078] |
| walk 3 (173 pos) | logistic (installed family) | 0.02024 | 0.0892 | 0.851 | 66 | 1.9 % | - |
| walk 3 (173 pos) | GBDT | 0.01812 | 0.1212 | 0.833 | 60 | 1.5 % | [-0.00665, +0.00034] |
| walk 3 (173 pos) | logistic + GBDT | 0.01841 | 0.0936 | 0.855 | 63 | 1.7 % | [-0.00489, -0.00024] |
| main (newest 30 %) (224 pos) | logistic (installed family) | 0.02180 | 0.0842 | 0.865 | 79 | 3.6 % | - |
| main (newest 30 %) (224 pos) | GBDT | 0.01831 | 0.1730 | 0.877 | 70 | 2.3 % | [-0.00925, +0.00021] |
| main (newest 30 %) (224 pos) | logistic + GBDT | 0.01864 | 0.1036 | 0.889 | 73 | 2.6 % | [-0.00662, -0.00111] |

Settings chosen inside train:
- walk 1: logistic 300 steps; GBDT prior-corrected depth 3 trees 40 lambda 1
- walk 2: logistic 5000 steps; GBDT prior-corrected depth 3 trees 200 lambda 1
- walk 3: logistic 5000 steps; GBDT weighted depth 2 trees 200 lambda 1
- main (newest 30 %): logistic 5000 steps; GBDT weighted depth 3 trees 200 lambda 1

## C. Is the GBDT gain real?

Features GBDT leans on (main split). `non-zero` = share of rows where the column is not 0, per class.

| feature | log-loss rise when shuffled | non-zero in positives | non-zero in negatives |
|---|--:|--:|--:|
| net_recip_launches_before | +0.00383 | 15.9 % | 0.0 % |
| round_001 | +0.00241 | 29.8 % | 29.8 % |
| net_funder_own_launches | +0.00216 | 12.6 % | 0.8 % |
| log_cu_limit | +0.00166 | 64.3 % | 55.3 % |
| log_cu_price | +0.00152 | 70.8 % | 57.5 % |
| log_a_since_prev | +0.00118 | 95.2 % | 82.5 % |
| log_b_pre | +0.00080 | 36.4 % | 49.6 % |
| net_funder_serial_max | +0.00079 | 34.7 % | 7.3 % |
| cu_limit_missing | +0.00061 | 35.7 % | 44.7 % |
| cu_price_missing | +0.00058 | 28.5 % | 41.9 % |

Same comparison with feature groups removed (main split, test = newest 30 %):

| removed | logistic log-loss | logistic AUC | GBDT log-loss | GBDT AUC |
|---|--:|--:|--:|--:|
| nothing | 0.02180 | 0.865 | 0.01553 | 0.903 |
| time of day and missing flags | 0.01650 | 0.842 | 0.01376 | 0.905 |
| compute-unit price / limit | 0.02166 | 0.853 | 0.01792 | 0.853 |
| all 14 network features | 0.02000 | 0.755 | 0.01940 | 0.852 |
