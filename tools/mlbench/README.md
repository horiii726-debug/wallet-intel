# mlbench — our GBDT vs CatBoost vs XGBoost

Compares learners on the exact ML-1 / ML-2 training rows (`autotune export` writes `data/intel/ml/ml1_rows.csv` and `ml2_rows.csv`).
Nested walk-forward: newest 50 % in 5 time blocks, settings chosen on the newest 25 % of each training part, Platt calibration from the same inner slice.

- CatBoost: official CLI v1.2.10 (`/workspace/ml_tools/catboost/catboost`), GPU.
- XGBoost: official v3.4.2 built from source with CUDA (`/workspace/ml_tools/xgboost/xgboost/lib/libxgboost.so`), called through its C API.
- `MLBENCH_WIDE=N`: random search over wide ranges (ours 2N, XGBoost N, CatBoost N/5 settings per fold).

```
cd tools/mlbench && cargo build --release
./target/release/mlbench ml2          # reports/intel/ml/mlbench_ml2.md
MLBENCH_WIDE=500 ./target/release/mlbench ml2   # reports/intel/ml/mlbench_ml2_wide500.md
```
MLBENCH: `./target/release/mlbench curve ml1|ml2` writes reports/intel/ml/learning_curve_{ml1,ml2}.md (does more training data help?)
