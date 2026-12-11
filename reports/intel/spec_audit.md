# Spec audit — SOLANA_CREATOR_INTELLIGENCE_AND_EXIT_SPEC.md vs the code (1 Dec 2026, step T0)

Readers: the owner and other AI assistants. Read-only audit; no code was changed. Plan: T0–T6
(`C:\Users\horii\.claude\plans\ini-sistem-kerja-sistem-immutable-ripple-of-ed67cc6a-2e37-41f8-b677-d8782c9421ff.md`).
Owner decision 1 Dec (later the same day): the exit part of the spec is IN scope (the earlier "no entry/exit" focus is lifted).

Status: **HAVE** = exists and runs in the current pipeline · **PART** = exists partly or only offline ·
**OLD** = exists in an older offline module that the live pipeline does not use · **NO** = missing.

## Two code generations
- **Live pipeline (in use):** `live_sink.rs` (filter, candidates, simple family `trace_up`/`fam_stats`/`quality_verdict`,
  coin follow), `pcreate.rs` (30 features, logistic), `dataset.rs`, `mltrain`, `pcreval`, `predeval`, `cprofile`,
  `htrace`, `ztrace`, cleaners C1–C6.
- **Older as-of pipeline (offline only, called from `live.rs` analysis report):** `features.rs`, `evidence.rs`
  (evidence edges E1–E7, join = 1 strong + 2 independent groups), `graph.rs` (time-respecting backtrace), `uf.rs`
  (union-find families), `famcheck.rs` (giant-component alarm, bridge nodes), `reputation.rs`, `qualify.rs`,
  `markov.rs`. Unused anywhere: `roles.rs`, `classes.rs`, `hist.rs`, `hyp.rs`, `snapshot.rs`, `replay.rs`,
  `calib.rs`, `catboost.rs`, `measure.rs`.
- **Reuse rule for T2–T6:** take the tested older modules (evidence, graph, uf, survival, hazard, calib) into the live
  path instead of writing new ones.

## Audit table

| Spec § | Requirement | Status | Where / note |
|---|---|---|---|
| 0.1, 4.3 | Alg 1 must not drop a candidate on one arbitrary threshold; shadow-evaluate filters | **NO** | `live_sink.rs:820-841` hard drop: below_min 0.4, above_max 20, busy, active_recipient, airdrop, return_flow. `transfers_sample` (0.5 %) keeps the rule per transfer → offline shadow eval possible (T1) |
| 3.1 | Parse signature, slot, tx index, signers, balances, transfers, program ids | **HAVE** | `decode.rs`, `txview.rs`; parser version on launches |
| 3.1 | Funding via non-System transfers (inner, program flow) | **PART** | `program_flow` rule exists, stored as dropped |
| 4.1 | Funding episodes per recipient, configurable window | **PART** | `dataset.rs` episode ≤ 600 s (offline, for ML only); live decides per transfer |
| 4.2, 5.1 | total/mean/median/max/min, span, rate | **NO** | live has single-transfer `lamports` only |
| 5.2 | Pre-balance, funding-to-prebalance | **PART** | `b_pre` in features; ratio missing |
| 5.3 | Unique funders, HHI | **NO** | |
| 5.4 | Inter-arrival CV, burst ratio | **NO** | `a_out_10m/1h` are funder-side counts, not recipient bursts |
| 5.5 | Recipient age / prior activity | **PART** | `b_fresh`, `b_creates_before`; age only from capture window |
| 5.6 | Counterparty diversity | **NO** | |
| 5.7 | Post-funding first action, outflow ratio | **NO** | needs new capture (deferred) |
| 5.8 | Preparation events (ATA, token account) | **NO** | needs new capture (deferred) |
| 5.9 | Output with evidence, coverage, parser warnings, feature version | **PART** | rows have rule + features; no feature version / coverage |
| 6 | Candidate tracker with states, dedup, queue, rescoring | **PART** | `funder_queue`, `ml_by_to`, `unknown_funders` in RAM; no state table; lost on restart |
| 6.3 | No full history on every tick | **HAVE** | history runs in `history_loop.ps1` |
| 8.1 | Directed time-aware edge store | **PART** | `xfer_index` (new build, never ran live); `graph.rs` (OLD) |
| 8.2 | Relationship evidence classes | **OLD** | `evidence.rs` E1–E7 strong/weak; live uses plain parent chain |
| 8.2 | Exchange / service source class | **PART** | `is_hub` + hubs from ftrace (1,010); `cex_list` empty |
| 8.3 | Multi-hop with budget, path confidence, stop reason | **PART** | `trace_up` + `parent_of` up to `max_hops`; no confidence, no stop reason |
| 8.4 | Shared-funder count / Jaccard | **NO** | |
| 9.1 | Wallet history features per candidate AND related wallets | **PART** | `htrace`/`ztrace` per funder only; 7,366 of 67,708 queued funders traced (~11 %) |
| 9.2 | Historical launch discovery with confidence + reason | **PART** | `launches` (fee payer); `create_index.tsv` 277 k rows; no confidence |
| 9.3 | Launch-history features (7d, 30d, interval median, recency) | **PART** | `creator_profile_v2`: launches, max per 24 h; no interval / recency features in the model |
| 10.1 | Outcome categories incl. UNKNOWN | **HAVE** | `label.rs` L3 (rug / quiet / down / moon / flat / unlabelled) |
| 10.2 | Historical ATH as reputation only | **HAVE** | `cprofile` liq_ath_x (liquid ATH) |
| 10.3 | Creator-NETWORK sell behaviour | **PART** | per fee-payer wallet only, not per network |
| 11.1 | Sell delay from t_tradeable | **HAVE (Pump.fun)** | curve is tradable at create; `cprofile` uses slot × 0.4 s (chain time, not receive time) |
| 11.2 | Transfer ≠ sell | **HAVE** | only curve sells by the dev count |
| 11.3 | Right-censoring of no-sell launches | **PART** | `NO_SELL` style; not used as censored in a model |
| 11.4 | % sold, time to 25/50/80 % | **PART** | `dev_sold_frac` (of the dev's own buys); no 25/50/80 % times |
| 11.5 | Early sell buckets | **NO** | |
| 11.6 | Staged vs one-shot, top sale share | **PART** | `sell_style`; no top_sale_share |
| 11.7–11.8 | Per-creator p10/p25/median/p75/p90, n, censored count, CV | **PART** | median only |
| 12 | Creator-propensity model, no addresses, label horizon, censoring | **HAVE** | `pcreate.rs`, `dataset.rs` |
| 12.2 | Network / creator-character features in the model | **PART** | in `pcreval` only, not in live `mltrain` |
| 12.5 | Calibrated probability + coverage score | **PART** | `calib.rs` (isotonic / Platt) exists, unused |
| 13 | Exit-timing hazard model with censoring | **OLD** | `hazard.rs` (discrete-time, Newton, ridge) built for create timing; `survival.rs` KM + `time_quantile` |
| 13.5 | Small-sample blending | **PART** | `stats.rs` shrinkage + Wilson |
| 14.2 | Exit deadline = Q_α − latency − buffer | **OLD** | `features.rs:584` `exit_budget_ms = Q10(first_mat_ms) − exit_margin_ms` (offline) |
| 14.3 | Live early-exit on creator sell | **NO** | needs gRPC (deferred) |
| 15.3 | History coverage fields | **NO** | `funder_history.tsv` has `status`, `n_sigs`, `txs_read` only |
| 16 | DuckDB tables | **PART** | 18 tables; missing episodes, candidate states, edges, network members, sell events, exit decisions |
| 17 | PR-AUC, Brier, calibration, top-K precision, ablation, unseen networks | **PART** | `stats.rs` has Brier/AUC/ECE; `pcreval` reports AUC + top-50 only |
| 17 | Recall over ALL creates | **NO** | AUC is over creates WITH a visible funding (36 %) |
| 18 | Exit model metrics, early_exit_coverage | **NO** | |
| 19 | Mandatory pipeline tests | **PART** | 104 tests; no tests for episodes, HHI, cycles, 8+ wallets |
| 21 | Every drop has a reason | **HAVE** | `filter_rule` on every positive; counts per rule |

## Measured gaps that drive the plan (DuckDB, 30 Nov funding window, 12,382 creates)
- Creates with any visible funding (≤ 1 h RAM window): 35.8 %; with a clean (`keep`) funding: **11.6 %**.
- Creates by a wallet that had created before: **75 %** — the funding path cannot see them; a known-creator path can.
- Creator fundings by rule: below_min 69.4 %, keep 17.9 %, active_recipient 5.7 %.
- Funding → create delay of the visible fundings: median 831 s, p90 2,669 s, max 3,599 s — flat up to the 1 h edge,
  so fundings older than 1 h are cut off (window too short).
- Dev first sell (641 fully followed coins, chain time): p10 2.4 s, p25 7.6 s, median 45.6 s.
