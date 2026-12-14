# wallet_intel — Solana meme-coin (Pump.fun) prediction engine

wallet_intel watches SOL transfers on Solana in real time and tries to answer two questions **before** a coin exists:

1. **ML-1:** will the wallet that just received SOL create a Pump.fun coin?
2. **ML-2:** if it does, will our fast trade (buy in the first block, sell quickly) be profitable?

Wallets that pass both checks are kept in RAM. When one of them creates a coin, the system buys in the first block.

- Written in Rust, standard library only. No Python.
- Until 12 Dec it ran on one Vast.ai VPS with a live gRPC stream. Since 13 Dec the VPS and gRPC are gone: work runs offline on a Windows PC from the saved data, plus Helius (free tier) and CryptoHouse (free public SQL). See [docs/UPDATE_14DEC.md](docs/UPDATE_14DEC.md).
- **No real buy orders.** All trading is simulated (paper trading).

## Documents

| File | Content |
|---|---|
| [docs/HOW_IT_WORKS.md](docs/HOW_IT_WORKS.md) | Every stage, what it computes, the formulas |
| [docs/FINDINGS_14DEC.md](docs/FINDINGS_14DEC.md) | **All findings of 14 Dec in one page:** what is precise, the measured limit of "which coin will rise", what reduced misses (80 % RAM gate, quiet-coin record, shuffle-by-dev), what was dropped, the correction system, next steps |
| [docs/UPDATE_14DEC_VPS.md](docs/UPDATE_14DEC_VPS.md) | **Latest (14 Dec 2026, afternoon):** every stage retrained and A/B tested on a VPS: ML-1 new wallets 75 % precision, conformal rug filter, Markov, position guard with Kalman and dev-path matching, honest end-to-end result |
| [docs/UPDATE_14DEC.md](docs/UPDATE_14DEC.md) | 14 Dec 2026 morning: challenges, what was built offline, retrained accuracy, rug vs moonshot launch patterns |
| [docs/RESULTS.md](docs/RESULTS.md) | Accuracy and test results as of 12 Dec 2026 (VPS era) |
| [docs/OPEN_PROBLEMS.md](docs/OPEN_PROBLEMS.md) | Every known weakness and unfinished task |
| [docs/BACKUP_FEATURES.md](docs/BACKUP_FEATURES.md) | Algorithm 1 path B (known-creator watch): on, prediction only; tests and results |
| [docs/RESEARCH.md](docs/RESEARCH.md) | Methods taken from papers: used, tested, rejected, and why |
| [docs/CODE_MAP.md](docs/CODE_MAP.md) | Every source file and what it does |
| [data_export/README.md](data_export/README.md) | The gRPC and Helius data (Parquet), table by table |
| `reports/` | Latest automatic reports written by the system |
| `config/intel.toml` | Every setting, each with a value, reason, date and measuring command |

## Pipeline

```
Yellowstone gRPC  ->  Algorithm 1 path A: every SOL transfer A->B (nothing dropped; noise is only flagged),
                      held 6 h in RAM, saved and reloaded across capture restarts
                  ->  ML-1: P(wallet B creates a coin), scored on every transfer as it happens
                  ->  Algorithm 2 (Helius): trace the history of sender A and its parent wallets (parents first):
                      every wallet it funded, whether their coins rose or rugged, ATH, seconds to dev sell, seconds to rug
                  ->  RAM guard + ML-2: from that track record, is our fast trade profitable? -> keep in RAM or not
                      (until an ML-2 passes its test: every wallet that passed ML-1 goes into RAM)
                  ->  Algorithm 4 (Jito ShredStream): a wallet in RAM creates a coin -> buy in block 0 (SIMULATED)

                      Algorithm 1 path B (prediction only): a wallet that already created coins -> P(it creates again
                      within 1 h) -> table known_watch (79 % of creates come from repeat creators; not bought)
```

## Build and run (VPS era, up to 12 Dec)

```
. $HOME/.cargo/env
cargo clippy --release --manifest-path intel/Cargo.toml --all-targets -- -D warnings
cargo test   --release --manifest-path intel/Cargo.toml
cargo build  --release --manifest-path intel/Cargo.toml
nohup setsid ./run_live.sh &     # gRPC capture + duckload + Algorithm 2 + retraining every 30 min
```

What is **not** in this repo:

- `.rpc.env`, which holds the RPC, gRPC and Helius keys. It is never uploaded.
- `tools/duckdb/duckdb.exe`, the DuckDB 2.0.1 CLI (78 MB). Download it from duckdb.org.
- The live DuckDB file (1.3 GB). The same data is in `data_export/` as Parquet.

## Offline tools (since 13 Dec, on the PC)

The offline pipeline lives in `tools/entity/` (Rust, std only) and in DuckDB SQL files next to it. Run from the repo root:

```
cargo build --release --manifest-path tools/entity/Cargo.toml
tools/entity/target/release/pipeline     # check, clean, quarantine (never delete), ontology, data-quality report
cargo build --release --manifest-path intel/Cargo.toml --bin wtrain
intel/target/release/wtrain FILE PURGE_MS OUT_PREFIX [features]   # walk-forward GBDT: 50 % train, 20 % validation, 30 % newest test
```

Details and results are in [docs/UPDATE_14DEC.md](docs/UPDATE_14DEC.md).
