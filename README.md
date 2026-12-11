# wallet_intel — Solana meme-coin (Pump.fun) prediction engine

wallet_intel watches SOL transfers on Solana in real time and tries to answer two questions **before** a coin exists:

1. **ML-1:** will the wallet that just received SOL create a Pump.fun coin?
2. **ML-2:** if it does, will our fast trade (buy in the first block, sell quickly) be profitable?

Wallets that pass both checks are kept in RAM. When one of them creates a coin, the system buys in the first block.

- Written in Rust, standard library only. No Python.
- Everything runs on one Vast.ai VPS.
- **No real buy orders.** All trading is simulated (paper trading).

## Documents

| File | Content |
|---|---|
| [docs/HOW_IT_WORKS.md](docs/HOW_IT_WORKS.md) | Every stage, what it computes, the formulas |
| [docs/RESULTS.md](docs/RESULTS.md) | Accuracy and test results so far (12 Dec 2026) |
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

## Build and run (on the VPS)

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
