# How the system works (12 Dec 2026)

Everything runs non-stop on the VPS. These scripts own the processes:

| Script | What it runs |
|---|---|
| `run_live.sh` | gRPC capture (`live capture 720 detectfull`, restarted 5 s after it exits), `duckload` (hourly files into DuckDB), `run_ftrace.sh` (Algorithm 2) |
| `run_periodic.sh` | Every 30 min: `clean all` → `dq` → `relabel` → `cprofile` → `exitbt` → `execml` → `autotune` → `knowneval` → `knownprofit` → `execcards` → `predeval` → `simreport`, then writes `reports/intel/live/LIVE_STATUS.md` |
| `watchdog.sh` | Cron every minute: restarts anything that died. Never starts a second capture while `run_live.sh` is alive |

## 0. Raw data

| Source | What | Where |
|---|---|---|
| Yellowstone gRPC (paid) | Every relevant Solana transaction: SOL transfers, Pump.fun CREATE, bonding-curve and PumpSwap trades, migrations | DuckDB tables `launches`, `trades`, `early_trades`, `migrations`, `xfer_index`, `transfers_*`, `funding_pos_v2`, `ml_scores`, ... |
| Jito ShredStream | CREATEs seen earlier than gRPC | `data/intel/live/shred_*.tsv` |
| Helius Wallet API (2 keys) | Transfer history of senders and their parent wallets; trade history of their old coins | `data/intel/ftrace/funder_history.tsv`, `funder_coins.tsv`, `create_index.tsv` |

Decoding lives in `intel/src/decode.rs` and `idl.rs`. Program layouts are read from the official Anchor IDL files and decoded with Borsh, with no external crates.

## 1. Algorithm 1 — data intake and noise flags (`intel/src/live_sink.rs`, `f1.rs`)

For every SOL transfer A→B seen on gRPC:

1. **Transaction facts (as-of: nothing from the future).** 44 features, defined in `intel/src/pcreate.rs` (`FEATS`), including:
   - the SOL amount, and whether B is fresh;
   - the number of fresh recipients in the same tx, and the fan-out;
   - compute-unit price, Jito tip, durable nonce, round amount;
   - A's age and A's outgoing transfers in the last 10 min and 1 h;
   - funding-family statistics: hops, number of creators, moons and rugs in the family.
2. **Noise rules.** Since 11 Dec these only **flag** a transfer; they do not drop it (`live_drop_noise = 0`). There is no minimum SOL amount any more (`live_min_sol = 0`, `min_fund_sol = 0`). Only Jito tips are dropped.

   | Rule | Meaning |
   |---|---|
   | `busy_sender` | A sends ≥ 100 transfers per hour (exchange-like) |
   | `busy_recipient` | B receives ≥ 100 per hour |
   | `active_recipient` | B is already very active |
   | `airdrop_fanout` | One tx pays many recipients |
   | `return_flow` | B has sent back to A before |
   | `program_flow` | Transfer made by a program |
   | `above_max` | More than 20 SOL |
   | F1 (`infra_split_fresh`, ...) | Infrastructure patterns |

   The rule that fired is stored with each sampled row, so the ML models learn to separate noise themselves instead of the rules deciding.
3. **Hubs.** A sender with ≥ 20 unique recipients in 24 h and < 20 % creator conversion is treated as a hub. A hub does not pass family links on.
4. **Family trace.** The system walks up (`trace_up`) to `max_hops` through funders seen in RAM and parents found by Algorithm 2.
5. **Memory window (changed 12 Dec).**
   - Transfers are held in RAM for **6 h** (`live_window_s = 21600`, was 1 h), so a new wallet funded hours before its first create is still linked.
   - The capture restarts every 12 h. At the end of a run the held window is written to `data/intel/live/held_window.tsv` (plus the best ML-1 score per wallet) and the next run loads it before its first message, so a restart no longer starts with an empty memory.
   - Every run appends its start time and window length to `data/intel/live/window_history.tsv`; the ML-1 dataset reads it so stored positives and sampled negatives are never counted twice when the window length changes.
6. **Path B — known-creator watch (on again 12 Dec, prediction only).** 79 % of creates come from wallets that already created a coin; they hold their own SOL and receive no new transfer, so path A cannot see them. At every create the creating wallet gets P(it creates again within 1 h) from its as-of create history (`intel/src/known.rs`, `intel/src/kfeat.rs`). Rows go to the `known_watch` table, **never to the RAM buy list**: our fast trade on those coins averages about 0 % (see [BACKUP_FEATURES.md](BACKUP_FEATURES.md)).
7. **Storage.**

   | Table | What goes in |
   |---|---|
   | `xfer_index` | Every transfer ≥ 0.01 SOL |
   | `transfers_sample` | 0.5 % of all transfers, with the rule that fired |
   | `transfers_neg_v2` | 1 % of candidates (negative examples) |
   | `funding_pos_v2` | Every transfer into a wallet that later created a coin (positive examples) |

## 2. ML-1 — "will wallet B create a coin?" (`intel/src/pcreate.rs`, `intel/src/bin/autotune.rs`)

**Model and loss.** Gradient-boosted decision trees (`intel/src/gbdt.rs`, Friedman 2001), trained on binary log-loss:
`L = −[y·ln p + (1−y)·ln(1−p)]`

**Label.** B creates a coin at any time after the transfer (no time limit). 99.7 % of creates happen within 60 min.

**Rare-event correction.** Negatives are subsampled 1 in 100. The model output is corrected back with a log-odds shift (King & Zeng 2001):
`logit p_true = logit p_model − ln(100)`

**Calibration.** Platt scaling, fitted on validation rows: `p = σ(a · logit q + b)`.

**Time split (never shuffled).**

| Part | Rows |
|---|---|
| Train | 0–70 % (fit 3/4, validation 1/4) |
| Test | 70–85 % |
| Final holdout | 85–100 %, used **once**, only for the install decision |

Rows within 1 h before each cut are removed (purging, López de Prado 2018).

**Search.** About 2,133 combinations of depth, trees, learning rate, min leaf and lambda. The winner is picked on validation.

**Install gates.** A new model is installed only if all of these pass:
1. Test log-loss beats the installed model, and the 95 % bootstrap interval (resampled by sender) is below 0.
2. Leak check: labels shuffled 10 times must give AUC 0.4–0.6.
3. Walk-forward: the model wins at least 2 of 3 time slices.
4. The final holdout is not worse than the old model.

**Live scoring.** Every candidate transfer is scored as it happens. The model file `data/intel/models/CURRENT` is re-read every 10 min.

**Drift alarm.** Every run computes the population stability index of each feature, comparing training rows with the newest rows:
`PSI = Σ (q − p) · ln(q / p)`
If any PSI > 0.25, `reports/intel/ml/drift_alarm.txt` is written.

## 3. Algorithm 2 — sender history trace (`intel/src/bin/ftrace.rs`)

**Data source.** Helius Wallet API `/v1/wallet/{addr}/transfers`, about 4 requests/s per key. Keys rotate (`HELIUS_RPC_URL`, `_2`, ... `_9`), with 10 parallel workers.

**Queue.** Each round takes 60 senders, alternating between two lanes:
- **Fresh lane:** senders from the last 30 min whose recipient has ML-1 p ≥ 0.05.
- **Creator-funder lane:** EVERY sender that ever funded a creator and is not traced yet.

**Parent lane first (12 Dec).** Most senders are one-time pass-through wallets whose history sits in the parent. Parents used to wait behind 3,000+ queued senders (758 of 1,560 known parents were never traced). Now untraced parents take the **first third** of every round, then the two lanes above, then re-checks and the rest of the queue.

**No double work.** A sender with a final status (COMPLETE / NO_RELEVANT_HISTORY_FOUND) is never traced again. Since 12 Dec every closed coin already in `funder_coins.tsv` is also reused by later traces and retries instead of being fetched from Helius again (483 coins at the first run).

**Per sender.**
- Every incoming and outgoing transfer is read.
- Recipients are matched against an index of about 298,000 creates from the last 7 days.
- Parent wallets (senders to the sender) are traced up to `max_hops`.

**Per old coin a recipient created.** Curve trade history is fetched (thinned) and labelled with `intel/src/label.rs`:

| Column | Meaning |
|---|---|
| `peak_x` | ATH as a multiple of the entry price |
| `last_x` | Last price as a multiple |
| `class` | moon / rug / quiet / open |
| `dev_first_sell_s` | Seconds until the dev first sold |
| `peak_s` | Seconds until the ATH (new, 12 Dec) |
| `rug_s` | Seconds until the price is ≤ 20 % of the peak (new, 12 Dec) |
| `graduated` | Migrated to the DEX or not |

Coins still `open` are re-checked at +2 h, +6 h and +48 h (at most 3 per round).

**Output.** `funder_history.tsv` (one row per sender) and `funder_coins.tsv` (one row per old coin).

## 4. Sender report card (`intel/src/netfeat.rs`)

This merges gRPC data, Helius data and parent wallets, all as-of the transfer time:

- creators and coins funded, and how many of those coins are finished;
- rug share;
- median seconds to the dev's first sell;
- the longest chain of creators;
- launches by recipients;
- **our own simulated trades** on the sender's old coins: count, mean return, win share.

## 5. ML-2 — "is our fast trade on this coin profitable?" (RAM or not)

**Rows.** One row per coin created by a wallet that received a transfer. Features come from the sender report card.

**Label.** Our simulated trade (`intel/src/trade_label.rs`):
1. Buy in block 0, right after the dev's own buy.
2. Take profit at 4.4×: sell 25 % if liquidity allows.
3. Trail the rest until the price is 20 % below the peak, or until the dev sells.
4. Costs: 2 %.

**Model.** GBDT. The buy threshold is picked on validation by simulated profit.

**Install gates.**
- The same gates as ML-1.
- At least 10 test buys with the lower 95 % bound of profit above 0.
- No loss on the final holdout.

**Training-rule A/B tests**, Bonferroni-corrected:
- recency weights (Gama et al. 2014);
- dropping likely-wrong labels (Frénay & Verleysen 2014);
- weights = size of each coin's win or loss (cost-sensitive learning, Elkan 2001).

**RAM guard (`ram_guard`).** Rejects a sender if ≥ 5 of our simulated trades on its old coins (including via parent wallets) average ≤ 0 %. Active (blocking) since `autotune` confirmed it on newer data.

## 6. Algorithm 4 — execution (`intel/src/alg4.rs`, `intel/src/bin/execcards.rs`)

`execcards` builds the RAM list (`/dev/shm/wallet_intel/exec_cards.tsv`) every 30 min. A transfer's recipient goes into RAM when, in this order:
1. it has not created a coin yet;
2. Algorithm 2 has finished its sender (otherwise the sender is queued for `ftrace`);
3. the RAM guard does not block the sender;
4. ML-1 p ≥ `alg4_min_p_create` (0.05);
5. ML-2 passes its threshold — **or, while no ML-2 has passed its test, every wallet that got this far** (buy-all, owner 12 Dec; buy-all averaged +15.5 % on the ML-2 rows). Reason in the log: `LAYAK: no ML-2 yet (every ML-1 pass)`.

Everything not listed goes to `transfer_archive` with its reason, and every decision is appended to `ml_decision_log`. When ShredStream shows a CREATE by a wallet in the list, the system buys in block 0. This is **simulated** (`sim.rs`, table `sim_trades`); no order is sent.

## 7. Labs and checks

| Program | What it checks |
|---|---|
| `featlab` | Every feature group, as base vs base + group: test log-loss, 95 % interval (Bonferroni), 3 time slices, leak check |
| `acclab`, `alg1eval`, `pcreval`, `predeval` | Accuracy of Algorithm 1 and ML-1, including live predictions vs what really happened |
| `dq`, `clean` | Data quality: duplicates, missing times, capture gaps |
| `exitbt` | Take-profit and exit backtest (postponed, not used for decisions) |
| `knowneval`, `knownprofit` | Known-creator path: accuracy at 10 min / 1 h / 6 h / 1 day windows; our trade profit and coin ATH per creator group |
| `tools/mlbench` | Our GBDT vs CatBoost (GPU) vs XGBoost (CUDA), nested walk-forward, Platt calibration, wide random search, learning curve (`mlbench curve ml1|ml2`) |
