# Data export (Parquet, zstd)

Every table of the live DuckDB file `data/intel/live/intel.duckdb`, exported on 2026-12-11 by `tools/export_data.sh`. Each table is a folder of Parquet files under 80 MB (GitHub allows 100 MB per file). Read with DuckDB: `SELECT * FROM 'data_export/trades/*.parquet'`.

Helius data (Algorithm 2) is in `data/intel/ftrace/` as TSV: `funder_history.tsv` (one row per traced sender), `funder_coins.tsv` (one row per old coin of a sender: ATH, class, dev sell seconds, peak_s, rug_s), `create_index.tsv` (about 298k Pump.fun creates used for matching).

| Table | Rows | Size | What it holds |
|---|--:|--:|---|
| `coin_outcome` | 15526 | 968K | Unified outcome label per coin (moon / rug / quiet / open, peak, last price) |
| `creator_coin_behavior` | 27759 | 1.7M | Creator behaviour per coin after launch (dev sells, timing) |
| `creator_profile_v2` | 6893 | 328K | Creator profiles v2 (history of each creator wallet) |
| `creator_profiles` | 2692 | 120K | Creator profiles v1 (older version) |
| `early_trades` | 30819 | 3.5M | First trades of each coin on the bonding curve (gRPC) |
| `exec_cards` | 0 | 4.0K | Current RAM list for Algorithm 4 (empty until ML-2 passes) |
| `family_links` | 3946 | 524K | Funding-family links between wallets |
| `funder_queue` | 311652 | 21M | Queue of senders for Algorithm 2 (Helius trace) |
| `funding_pos` | 1425 | 212K | Positive examples v1: transfers into wallets that later created a coin |
| `funding_pos_v2` | 16115 | 1.9M | Positive examples v2 (ML-1 training), with filter rule and create time |
| `launches` | 28871 | 6.0M | Every Pump.fun CREATE seen on gRPC |
| `migrations` | 1523 | 156K | Coins that migrated from the curve to PumpSwap |
| `ml_decision_log` | 30589 | 2.3M | Every RAM decision, good and bad, with the model that made it |
| `ml_predictions` | 18664 | 804K | Every stored ML guess (for live accuracy checks) |
| `ml_scores` | 26407 | 3.1M | ML-1 live score of every candidate transfer |
| `scores` | 2292 | 384K | Older score table (family / reputation scores) |
| `sim_trades` | 233 | 20K | Simulated (paper) trades of the live system |
| `slot_times` | 117635 | 1.1M | Solana slot to time map |
| `trades` | 5594898 | 677M | Every bonding-curve and PumpSwap trade seen on gRPC |
| `transfer_archive` | 17064 | 2.1M | Transfers not kept in RAM (training material) |
| `transfers_neg` | 6773 | 856K | Negative examples v1 (sampled transfers whose recipient did not create) |
| `transfers_neg_v2` | 8142 | 1.3M | Negative examples v2 (ML-1 training, 1 % sample) |
| `transfers_sample` | 13965 | 1.7M | 0.5 % sample of ALL transfers with the noise rule that fired |
| `watch_hits` | 44 | 12K | Known-creator watch hits |
| `xfer_index` | 889785 | 48M | Every SOL transfer >= 0.01 SOL (history for features) |
