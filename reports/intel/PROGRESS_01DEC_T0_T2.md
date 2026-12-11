# Progress 1 Dec 2026 — steps T0–T2: test each component, fix, install only what measured better

Readers: the owner and other AI assistants. Plan: `C:\Users\horii\.claude\plans\ini-sistem-kerja-sistem-immutable-ripple-of-ed67cc6a-2e37-41f8-b677-d8782c9421ff.md`.
Owner rules (1 Dec): exit is in scope; a change is installed only when its measured output is better; data must be clean
at every hand-over (gRPC → Alg 1 → Alg 2 → ML), no duplicates; ML must show its loss going down and be tested without leakage.

## 1. Results

| Component | Test | Before | After | Installed? |
|---|---|---|---|---|
| Alg 1 funding path | `alg1eval` → [alg1/recall.md](alg1/recall.md) | 11.6 % of creates caught (clean funding) | measured only | no change |
| Alg 1 path B: known-creator watch (new, `intel::known`) | `knowneval`, time split 60/40, censored labels, capture gaps censored → [alg1/known_watch.md](alg1/known_watch.md) | — | test: **63 % of creates warned, precision 0.90**, median lead 120 s (1 h horizon, τ 0.3); calibration error ≤ 0.05 per bucket; Brier 0.102 vs 0.176 | **yes**: `data/intel/models/known_CURRENT.tsv`; live sink code writes table `known_watch` (active in the next capture build; capture is paused, gRPC down) |
| C6 DuckDB load | lock error | 5 files / 2,047 rows of hour 498901 quarantined because another process had the DB open; failed "before" count read as 0 | lock = transient, file stays in staging and is retried; rows restored (1,965 loaded + 82 duplicates dropped by key) | **yes** (duckload restarted) |
| C5 ML dataset | capture gaps | negatives inside capture gaps (13 gaps, 11–76 min) counted as "did not create" | `CENSORED_GAP`: 412 such negatives removed | **yes** |
| C5 / mltrain label horizon | 72 h on ~24 h of data | 583 positive / **0 negative** episodes → mltrain "TOO FEW", model never retrained | 1 h (config `ml_label_horizon_h`, reason recorded): 583 / 1,761 | **yes** |
| ML p_create (`mltrain`) | loss curve, shuffled-label control, champion/challenger on the same test rows → [live/mltrain.md](live/mltrain.md) | old model on the newest 30 %: AUC 0.718, log-loss 0.0261 | new: AUC 0.793, log-loss 0.0210; train loss 0.693 → 0.0199, test loss 0.693 → 0.0210 (follows train: no overfit); shuffled labels AUC 0.417 | **yes** (CURRENT = p_create_1796094235) |

## 2. Findings not fixed yet (with the step that handles them)
- Only coins linked to a clean funding are followed (`live_sink.rs` create loop: `let Some(w0) = linked else { continue }`):
  88 % of coins, including known creators', are never followed → little sell data for the exit model. Needs gRPC to test (T2b).
- Lowering the 0.4 SOL minimum doubles first-create recall (15.4 % → 30.4 % at 0.01 SOL, upper bound) but raises candidates
  8.6 k → 35.9 k / h and halves creators per candidate; the ML cannot be tested on the extra candidates offline (no
  features stored for dropped transfers) → shadow mode in the next capture (T2b), not installed.
- 57 % of first creates show no funding at all in the 1 h window (funded earlier, or not by a plain transfer) (T2b / T3).
- Alg 2: 10 % of queued funders traced (dq: 6,895 / 65,745); no coverage fields; no evidence classes in the live path (T3).
- 263 followed coins open and overdue (lost at capture restarts; coins are kept in RAM only) (T2b).
- Correction of [spec_audit.md](spec_audit.md): the funding → create delay is NOT flat to the 1 h edge; it falls (41.7 % in
  the first 10 min, 6.3 % in the last); the 1 h window loses some, not most.

## 3. Checks
`cargo test`: all pass (new: known ×5, dataset capture gap, duckload lock rule, live_sink known_row header).
`cargo clippy --all-targets -D warnings`: clean. `dq`: FAIL 2 = gRPC down only; C5 and C6 PASS.
New programs: `alg1eval`, `knowneval` (built in `target_t/`). duckload replaced in `target_live25/release/` (old copy
`duckload_before_1dec.exe`).
