# Code map

Every Rust source file, its size and its purpose (first doc-comment line). Library code is in `intel/src/`, programs are in `intel/src/bin/`.

## `intel/src/`

| File | Lines | Purpose |
|---|--:|---|
| `alg4.rs` | 166 | Algorithm 4 (owner 11 Dec): on every Pump.fun create seen on ShredStream, look the creating wallet up in RAM. |
| `bt.rs` | 275 | Backtest protocol helpers (04 §2, §4.5, §5, §6, §7): PR-AUC, Brier skill, equal-count |
| `calib.rs` | 203 | Isotonic regression by pool-adjacent-violators (Zadrozny & Elkan 2002). |
| `capture.rs` | 502 | Capture engine (SOP Step 1), source-agnostic. The Yellowstone client implements `TxSource` |
| `catboost.rs` | 48 | CatBoost hazard path (spec §6.6, §7): export person-period pools for the official CatBoost C++ |
| `classes.rs` | 102 | Wallet classes beyond the curated list (V3 §7), with cut-offs that are MEASURED on training |
| `clean.rs` | 321 | Data cleaner shared by every stage (file 11 §3, 30 Nov 2026). Rules: |
| `codec.rs` | 191 | Encodings without dependencies: base58 (Bitcoin alphabet, as Solana), base64 (standard), SHA-256. |
| `config.rs` | 102 | config/intel.toml: frozen parameters, each with value, reason, step, date and measuring command |
| `dataset.rs` | 438 | ML dataset builder shared by `mltrain`, `mlrise`, `simbt` and `dq` (cleaner C5, K17, file 11 — 30 Nov 2026). |
| `decode.rs` | 574 | TxView → compact rows: launches (CREATE), trades (curve + PumpSwap), migrations, SOL transfers. |
| `devqual.rs` | 152 | Creator ("dev") quality: will THIS coin rise (liquid ATH >= 2x) — from the dev's and its funding family's earlier |
| `evidence.rs` | 279 | Evidence edges and families (spec §4, §6.2; V3 §8.2–8.3 as understood here). |
| `exit.rs` | 199 | Creator exit timing (step T5, 1 Dec 2026; spec §11, §13, §14). Pure functions shared by `exitmodel` (training, |
| `f1.rs` | 169 | F1 noise filter (10_ONCHAIN_DETECTION_MISSION.md §3 F1). One pure function, used on stored history AND on the |
| `famcheck.rs` | 192 | Family quality checks (V3 §9 as described in spec/SOP): giant-component alarm, bridge nodes, |
| `features.rs` | 676 | As-of pipeline: eligible funding events, family state swept in time order, features, |
| `funder.rs` | 201 | 06 FUNDER TRACE (owner decision D9): gRPC funding trigger → funder history check (RPC) → |
| `gates.rs` | 149 | Data gates that the spec names (G1/G2 gaps, G3 reconcile, G8 prices, G10 independent re-fetch), |
| `gbdt.rs` | 219 | Gradient-boosted decision trees for binary labels (Friedman 2001; the XGBoost family used by "Catching the Rug", |
| `graph.rs` | 240 | Temporal funding graph: index, time-respecting backtrace (spec §6.1), earliest-arrival |
| `grpc_live.rs` | 566 | Yellowstone gRPC source (geyser.Geyser/Subscribe) over the std h2c client, and the Jito |
| `h2.rs` | 352 | Minimal HTTP/2 cleartext (h2c, prior knowledge) client for one gRPC call, std only. |
| `hazard.rs` | 239 | Discrete-time hazard model (Singer & Willett 1993). |
| `hist.rs` | 389 | Historical mode (05): H1 replay-depth probe, H2 source choice, H3 resumable backfill (pass A |
| `hyp.rs` | 239 | Hypotheses H1–H7 (spec §8). Every test ends SUPPORTED / REJECTED / INCONCLUSIVE with n and CI. |
| `idl.rs` | 517 | Anchor IDL loader and IDL-driven Borsh decoder. Layouts come only from the official IDL files |
| `iforest.rs` | 186 | Isolation Forest (owner 11 Dec: featlab B winner for ML-1, 3 of 3 time slices). An unsupervised anomaly score of |
| `inflate.rs` | 236 | DEFLATE (RFC 1951) + gzip (RFC 1952) decoder, std only (30 Nov 2026, K14/G9): gRPC message compression lets |
| `json.rs` | 202 | Minimal JSON parser (std only). Numbers keep their source text, so u64 never loses precision. |
| `kfeat.rs` | 302 | As-of features of a creator wallet at one of its CREATEs (Algorithm 1 path B). One implementation for the |
| `killtest.rs` | 123 | SOP Step 3 kill test: do repeat funders convert fresh wallets into creators above base rate? |
| `known.rs` | 167 | Known-creator watch — Algorithm 1 path B (step T2, 1 Dec 2026; spec §9.3 launch history, §12.3 censored labels). |
| `label.rs` | 301 | ONE outcome label for every coin (K7, 30 Nov 2026). Live s3 (`live_sink`), `ftrace` and `cdata coins2` all push |
| `lib.rs` | 64 | Wallet-intel track (spec 01, SOP 02). Standard library only. |
| `linalg.rs` | 56 | Small dense linear algebra: Gaussian elimination with partial pivoting. |
| `live_sink.rs` | 1429 | Live filter + detection sink (owner flow 30 Nov). Same code path for live and for training rows. |
| `loader.rs` | 216 | Staging rows → `World` for the analysis pipeline, with wallet interning and V3-style classes. |
| `markov.rs` | 122 | Absorbing Markov chain baseline (Kemeny & Snell 1960). N = (I − Q)^-1, B = N·R, t = N·1. |
| `measure.rs` | 58 | Measurements that freeze parameters on TRAINING days only (SOP: "measured, then frozen"). |
| `netfeat.rs` | 693 | Local funding-network features (Algorithm 2 without waiting for an external trace; step T3, 1 Dec 2026; |
| `outcome.rs` | 282 | Buyer-side outcomes from a reachable entry (spec §6.4) and dev sell timing (spec §6.5). |
| `pcreate.rs` | 260 | p_create model shared by `mltrain` (training) and the live sink (scoring EVERY candidate in real time, owner |
| `q4.rs` | 389 | Q4 (04 §7): wallet characteristics and patterns, descriptive, before any model. |
| `qualify.rs` | 52 | The single as-of qualification function (spec §9, SOP Step 7 item 6). One implementation. |
| `replay.rs` | 146 | Step 10: historical replay in strict time order. Each event may use only the snapshot that was |
| `reputation.rs` | 46 | Family verdict from as-of, decay-weighted, Wilson-bounded outcome rates (spec §6.3). |
| `rng.rs` | 51 | Deterministic SplitMix64 RNG (seeded; same seed = same output). |
| `roles.rs` | 90 | Rules v1 for wallet roles (spec §5), as-of time `t`, ORDINARY wallets in a family only. |
| `sim.rs` | 360 | Paper-trading position rules (owner 30 Nov; NO real buy). ONE implementation used by the live sink (live |
| `snapshot.rs` | 186 | Step 9: intel layer (QUALIFIED only), provenance test, versioned snapshot with atomic swap, |
| `stats.rs` | 237 | Statistics: Wilson interval, shrinkage, decay, quantiles, ranks, Brier, log loss, AUC, ECE. |
| `store.rs` | 321 | Storage layers raw / staging / intel (spec §9) as hour-partitioned files (std only). |
| `survival.rs` | 62 | Kaplan–Meier (1958) with right censoring. |
| `trade.rs` | 315 | Q3 trading backtest (04 §8). SIMULATION ONLY: no keys, no signing, no sends. |
| `trade_label.rs` | 297 | Our own trade on a followed coin, simulated on its real curve trades — ONE implementation for the exit backtest |
| `txview.rs` | 281 | Source-agnostic transaction view. The Yellowstone converter (Step 1, after the gRPC crates are |
| `types.rs` | 163 | Core records. `ord` is the total order key (real data: slot, tx_index, ix_index packed); |
| `uf.rs` | 63 | Union-find with path halving and union by size (Tarjan 1975). Deterministic tie rule. |

## `intel/src/bin/`

| File | Lines | Purpose |
|---|--:|---|
| `acclab.rs` | 464 | acclab — accuracy lab (11 Dec 2026). Does anything beat the installed predictors on data NOT used for fitting? |
| `alg1eval.rs` | 132 | alg1eval — how many creators does Algorithm 1 (the live funding filter, `live_sink.rs` noise rules) catch? |
| `athscan.rs` | 201 | athscan — ATH (peak) of every stored Pump.fun coin on its bonding curve, from on-chain history (owner yes 30 Nov |
| `autotune.rs` | 820 | autotune: the system trains, tunes, checks and installs its own predictors. Nothing is picked by hand. |
| `cdata.rs` | 2625 | Creator-first dataset from PAST real data (Alchemy Solana RPC; key in .rpc.env, never printed). Run from wallet_intel/. |
| `clean.rs` | 364 | clean — stage cleaners C1-C4 of file 11 §3 (30 Nov 2026). C5 lives in intel::dataset (mltrain / dq call it), |
| `cprofile.rs` | 79 | cprofile — creator BEHAVIOUR after launch, from data we already have (owner 1 Dec, point 3). No RPC, no gRPC. |
| `curvestate.rs` | 110 | curvestate — CURRENT on-chain state of every stored Pump.fun coin's bonding curve (getMultipleAccounts, 100 |
| `devqual.rs` | 354 | devqual — creator quality model: P(this coin reaches liquid ATH >= 2x) from the dev's own earlier coins, its funding |
| `dq.rs` | 248 | dq — pipeline data-quality audit (owner 30 Nov: "data must be clean: no bug, no error, no double"). |
| `duckload.rs` | 262 | duckload — moves the live capture's FILTERED hourly files into DuckDB, then deletes them (owner 30 Nov: |
| `execcards.rs` | 212 | execcards — the RAM list for Algorithm 4 (owner 11 Dec): only wallets that RECEIVED a transfer (Algorithm 1) |
| `execml.rs` | 237 | execml — "is this coin worth executing?": P(OUR trade is profitable after costs) BEFORE the create, from the dev's |
| `exitbt.rs` | 237 | exitbt — exit + take-profit backtest on the followed coins' real curve trades (owner 1 Dec: "TP / exit must be |
| `exitmodel.rs` | 281 | exitmodel — creator exit timing model + conservative exit replay (steps T5 / T6, 1 Dec 2026; spec §11, §13, §14, §18). |
| `f1noise.rs` | 145 | f1noise — F1 noise-filter report (10_ONCHAIN_DETECTION_MISSION.md P3). OFFLINE, 0 RPC calls. |
| `featlab.rs` | 1061 | featlab: every method of SOLANA_WALLET_INTELLIGENCE_FINAL_COMBINED.md that the stored data can test honestly, |
| `ftrace.rs` | 1304 | ftrace — FAST funder track-record investigation (owner 30 Nov). Rust, std only, RPC over curl (prebuilt). |
| `goals.rs` | 298 | goals [out.md]: measures goals G1-G10 of docs/wallet_intel/10_MISSION_GOALS_AND_PLAN.md on the real stored |
| `histfeat.rs` | 126 | histfeat — extra ML training rows from history (owner 30 Nov): for the coins already scanned by athscan |
| `htrace.rs` | 140 | htrace — wallet history from OUR OWN gRPC data, no RPC (owner 30 Nov: "sistem rpc dimatikan", option 1). |
| `knowneval.rs` | 235 | knowneval — honest test of the known-creator watch (`intel::known`, Algorithm 1 path B). Step T2, 1 Dec 2026. |
| `live.rs` | 1490 | REAL data tools (no synthetic data). Run from wallet_intel/. Endpoints/keys come from .rpc.env |
| `mlrise.rs` | 288 | mlrise — P(coin RISES >= 2x with real liquidity) from data known BEFORE the coin is born (owner 30 Nov). |
| `mltrain.rs` | 298 | mltrain — self-training P(recipient creates a coin) model from the live DuckDB data (owner 30 Nov: "ML must learn |
| `nominal.rs` | 138 | Owner's flow (11 Dec): transfer -> did this funder fund creators before, with the SAME amount? -> what happened to |
| `pcreval.rs` | 204 | pcreval — "will this wallet CREATE a coin?" evaluated honestly on the data we have (owner 1 Dec: focus = detect the |
| `pct.rs` | 44 | installed models in plain numbers: of 100 alerts how many are right (threshold chosen on validation only) |
| `predeval.rs` | 144 | predeval — does the live prediction work? (owner 30 Nov; K28 fixed, file 11 R2). Measured on the live tables: |
| `predstore.rs` | 96 | predstore — every ML guess into DuckDB table `ml_predictions` (owner 1 Dec: "store the ML guesses in DuckDB"), |
| `profiles.rs` | 190 | profiles — S2.3 creator profiles from stored real data (no RPC). |
| `ptrain.rs` | 474 | ptrain — OFFLINE model for "will recipient R of a SOL transfer A → R create a Pump.fun coin within 48 h?". |
| `relabel.rs` | 121 | relabel — S1 / K7: recompute the unified L3 label (label.rs) for every stored live coin from the stored |
| `simbt.rs` | 169 | simbt — paper-trading BACKTEST on stored real data with the SAME code as the live simulation (file 11, R2): |
| `simreport.rs` | 168 | simreport — paper-trading report of the live simulation (table `sim_trades`, written by the live sink; NO real |
| `ztrace.rs` | 293 | ztrace — wallet history through the Zerion API instead of per-transaction RPC (owner 30 Nov: "use this so |

## Scripts

| File | Purpose |
|---|---|
| `run_live.sh` | The whole system: nohup setsid ./run_live.sh &   (from /workspace/wallet_intel) |
| `run_capture.sh` | Algorithm 1 (gRPC) backup: started by the watchdog only if capture has been down >= 2 minutes. Never starts 2 captures. |
| `run_ftrace.sh` | Algoritma 2 lewat RPC (Helius): menunggu HELIUS_RPC_URL di .rpc.env, lalu menelusuri antrean funder_queue terus-menerus |
| `run_periodic.sh` | every 30 minutes: data cleaning + coin labels (relabel) + coin fate + ML retraining (autotune, installs only if tests pass) + RAM list + live accuracy + simulation |
| `watchdog.sh` | Watchdog (cron every minute): checks every wallet_intel program; restarts the ones that died. Never kills anything. |
| `tools/export_data.sh` | export every DuckDB table to zstd Parquet, split into files under 80 MB (GitHub limit is 100 MB per file) |
| `tools/replace.sh` | replace.sh FILE OLDFILE NEWFILE: the exact text of OLDFILE (must occur exactly once in FILE) becomes NEWFILE's text |
