# Wallet-intel — how the system works (state 1 Dec 2026)

Readers: the owner and other AI assistants. Project root `C:\Users\horii\wallet_intel` (Rust, std only, no Python).
Goal: detect wallets that will CREATE a Pump.fun coin BEFORE the create, from funding patterns, the funding network
and the past behaviour of creators. No buying, no trading logic. Results: [REPORT_01DEC2026.md](REPORT_01DEC2026.md).

## 1. Data flow

```
 Solana (Yellowstone gRPC, Allenhark)                       Zerion API (2 demo keys, 300 calls/day each)
        |                                                              |
        v                                                              v
 [1] live.exe capture  ---------------------------------------->  [2b] ztrace.exe
     decode txs, noise filter, candidates,                            1 call = a wallet's last 100 decoded txs;
     live p_create score, follow new coins                            funders of real creators first, then by p_create
        |  hourly TSV files (data/intel/live/staging/<table>/)         |
        v                                                              |
 [C6] duckload.exe  -> DuckDB data/intel/live/intel.duckdb  <----------+  rows in data/intel/ftrace/funder_history.tsv
        |                                                     [2a] htrace.exe: same lookup from OUR xfer_index (no RPC)
        v
 [3] cprofile.exe  creator behaviour per coin / per creator
        |
        v
 [4] intel::dataset (one example per funding episode)  ->  mltrain.exe (model)  /  pcreval.exe (honest evaluation)
        |
        v
 [5] live sink loads the CURRENT model every 10 min and scores every candidate transfer (p_create)
     -> ml_scores, funder_queue (high p first) -> history tracing -> family reputation -> back into [1]
```

## 2. Components

| # | Component | Program / module | What it does | Output |
|---|---|---|---|---|
| 1 | gRPC capture | `bin/live.rs`, `grpc_live.rs`, `h2.rs`, `capture.rs` | Yellowstone stream over a custom HTTP/2 client; reader thread + bounded queue; reconnect with slot replay; Jito tip accounts excluded at the server | raw txs decoded in RAM |
| 1a | Noise filter | `live_sink.rs` (rules) | every plain SOL transfer gets ONE decision: below_min (< 0.4 SOL), above_max (> 20 SOL), busy sender / recipient, active recipient, airdrop fan-out, return flow, program flow, else candidate | `transfers_sample` (0.5 %), `xfer_index` (all ≥ 0.01 SOL, new build) |
| 1b | Candidate + features | `live_sink.rs::feat_row`, `pcreate.rs` | 30 features per funding: amount, fresh wallet, fan-out, compute price, Jito, nonce, round amounts, funder age / activity, family counts, missing-value flags | `funding_pos_v2` (fundings before a create), `transfers_neg_v2` (1 % hash sample of candidates) |
| 1c | Live score | `pcreate.rs::Model` | p_create = logistic model from `data/intel/models/CURRENT` | `ml_scores`, `funder_queue` |
| 1d | Coin follow | `live_sink.rs`, `label.rs` | every new coin linked to a clean funding is followed 2 h: trades, liquidity, dev sells; one label module (L4) | `trades`, `coin_outcome`, `family_links` |
| 2a | History (local) | `bin/htrace.rs` | funder → recipients (xfer_index) → did a recipient create within 48 h → that coin's label; no RPC | `funder_history.tsv` rows |
| 2b | History (Zerion) | `bin/ztrace.rs` | same with Zerion (1 call per wallet), keys used one after the other | `funder_history.tsv`, `funder_coins.tsv`, `ztrace_log.tsv` |
| 2c | History (RPC) | `bin/ftrace.rs` | old RPC tracer, **stopped** on owner request (slow, rate-limited) | — |
| 3 | Creator behaviour | `bin/cprofile.rs` | per coin: liquid ATH, first sell, % sold, one-shot / staged, drained, time to drain; per creator: launches, serial, class mix, rug share, consistency | DuckDB `creator_coin_behavior`, `creator_profile_v2` |
| 4 | ML dataset | `dataset.rs` | one example per funding episode (same recipient, ≤ 600 s); a funding → its first create; negatives without creators / censored / positive overlap; censored at the end of observation | reconciled report `clean/c5_dataset_latest.md` |
| 4a | Training | `bin/mltrain.rs` | logistic regression, time split, gate: ≥ 30 test positives, better than prior, AUC ≤ 0.9 | `data/intel/models/p_create_<ts>.txt` + `CURRENT` |
| 4b | Evaluation | `bin/pcreval.rs` | unseen funders (grouped 5-fold × 20), time split, unseen funders in the time split, label shuffle; transfer features vs + network / creator character (as-of) | [ml/pcreval.md](ml/pcreval.md) |
| 4c | Live check | `bin/predeval.rs` | did wallets scored ≥ τ create within H; lead time; scores after the create ignored | [ml/predeval.md](ml/predeval.md) |
| 5 | Storage | DuckDB + `bin/duckload.rs` | keyed load (no duplicates), bad rows → quarantine, reconciled per pass | `intel.duckdb`, [clean/c6_load_latest.md](clean/c6_load_latest.md) |

## 3. Data cleaning at every stage (never deletes)
`intel::clean` + one cleaner per stage; each writes `reports/intel/clean/<stage>_latest.md` with
rows in = out + dropped + quarantined. Bad rows go to `data/intel/quarantine/<stage>/<date>.tsv`. `dq` reads all
clean reports every 30 min ([dq/latest.md](dq/latest.md)).
C1 capture · C2 filter · C3 history · C4 labels · C5 ML dataset · C6 DuckDB load.

## 4. Rules that protect accuracy
- Features only from data BEFORE the funding / create (as-of); scores after a create are ignored.
- Models learn patterns, never addresses (no address / signature / mint is a feature); tests on unseen funders.
- A number is reported only with ≥ 30 positives on unseen data; otherwise "too few".
- Labels are judged up to the end of observation (newest create seen), not "now".

## 5. Running processes and switches
| Process | Start | Note |
|---|---|---|
| capture supervisor | `tools/capture_supervisor.ps1` | build in `config/capture_exe.txt` (now `target_live25`); paused by `data/intel/live/NO_RESTART`; stop capture only with `data/intel/live/STOP` |
| duckload | `target_live25\release\duckload.exe 10` | loads closed hours every 10 min |
| reports | `tools/report_loop.ps1` | every 30 min: clean, dq, predeval, simreport, goals |
| history | `tools/history_loop.ps1` | htrace every 10 min; ztrace every hour until all Zerion keys are used up |

Secrets: `.rpc.env` (gRPC, RPC and Zerion keys) — never printed or shared.

## 5b. Added 1 Dec (steps T0–T6, [LAPORAN_AKHIR_01DEC2026.md](LAPORAN_AKHIR_01DEC2026.md))
- Alg 1 path B, known-creator watch (`known.rs`, table `known_watch`, model `data/intel/models/known_CURRENT.tsv`, test `knowneval`).
- Local network features, one implementation offline + live (`netfeat.rs`, 14 `net_*` columns; p_create has 44 features).
- Exit timing model (`exit.rs`, `exitmodel`; policy not installed yet, owner decision).
- Data: capture-gap censoring in C5 (`CENSORED_GAP`), DB-lock retry in C6, clean C3 table `funder_history_clean.tsv`.
- Builds: loops use `target_live26` (config/capture_exe.txt); ML horizon 1 h (config, temporary).

## 6. Current state (1 Dec)
gRPC plan ended → capture paused; everything else runs on stored data. Detection works on 12 h of funding data
(AUC 0.87 on unseen funders); proof on a second day is needed. Open items: see [REPORT_01DEC2026.md](REPORT_01DEC2026.md) §5.
