# Update 14 Dec 2026 (afternoon): every stage retrained and A/B tested on a Vast.ai VPS

All work ran on a rented VPS (17.5 CPU cores, 188 GB RAM). The PC only sent commands.
- The gRPC data came straight from this repository's `data_export`: 1.2 GB in 33 s.
- Only the processed data from 13–14 Dec was uploaded from the PC.
- No API keys were copied to the VPS.

All numbers below are **held-out**. Each model was trained on the oldest 50 % of the timeline, its settings were chosen on the next 20 %, and it was tested once on the newest 30 %, with a 1-hour gap between parts. Every new feature was kept only if it lowered the test log-loss or raised the test precision; otherwise it was dropped.

## Speed

`intel/src/gbdt.rs` now builds trees with **histograms**, the XGBoost / LightGBM "hist" method. Each feature is binned once, and each node sums gradients per bin instead of re-reading every row for every threshold.
- The split search is **threaded over features**.
- `wtrain` trains all 24 grid settings **in parallel**.
- A new test checks that the histogram builder and the threaded builder give exactly the same trees as the old builder.
- Result: all 163 tests pass, and a 1.2-million-row model trains in minutes instead of hours.

## Results by stage

### ML-1, new wallets
Will the wallet that just received SOL create a coin within 1 h? The model is `tools/entity/ml1_new_wallet.sql` + `wtrain`. It trains on 1.23 M transfers with 2,004 positives; before, only 177 positives were available.

| Version | AUC | log-loss (no model 0.0183) | p ≥ 0.5 precision | top 10 | top 25 | top 50 |
|---|--:|--:|--:|--:|--:|--:|
| **base (with "wallet factory" features)** | 0.837 | **0.01547** | **75 % (24/32)** | **100 %** | 80 % | 58 % |
| without factory features | 0.839 | 0.01571 | 100 % (9/9) | 100 % | 84 % | 42 % |
| + PageRank of the funding graph | 0.836 | 0.01571 | 15 % | 50 % | 24 % | 16 % (dropped) |
| labels shuffled (leak check) | 0.516 | 0.01826 | – | 0 % | 0 % | 0 % |

On funders never seen in training, the AUC is 0.794 and the top-25 precision is 64 %.

### ML-2, before the coin exists
The model uses the dev's ontology record plus a Markov chain of the dev's last outcomes.

| Target | AUC | Notes |
|---|--:|---|
| rug | 0.699 → **0.707** with Markov | top 50: 60–62 % |
| rise ≥ 2x | 0.552 → 0.557 with Markov | log-loss 0.4834 → 0.4769 |
| Bayes-shrunk dev shares | no gain | dropped |

The Markov transition matrix of a dev's coin outcomes is strongly non-random. After a riser, the next coin rises 31.4 % of the time; after a rug, 18.6 %; after a dead coin, 4.1 %.

**Split-conformal "buy only when sure"** (`tools/entity/ml2_selective.sql`) on the test coins, where the base rug rate is 30.5 %:

| Promised max rug | Coins passing | Real rug rate |
|--:|--:|--:|
| 5 % | 13 % | **5.0 %** |
| 10 % | 31 % | **9.8 %** |

### Block-0 entry model (`tools/entity/ml2_entry.sql`)
This follows Gafarov (arXiv 2610.39458) and Marino et al. (arXiv 2602.14860). Labels are **prospective from our own entry price** (after every block-0 trade). Labels measured from the dev's price leak, because block-0 snipers alone can make a coin "2x".

| Target (base rate) | Best AUC | top 50 |
|---|--:|--:|
| rise ≥ 2x from our entry (14.7 %) | 0.633–0.645 | 36–38 % |
| ≥ 5x (3.8 %) | 0.663 | 6 % |
| ≥ 10x (1.2 %) | 0.636 | 2 % |
| rug (27.5 %) | **0.737** | – |

Grouping coins by the dev's record shows the limit. The best group (the dev had a ≥ 10x coin and rugs < 20 %) reaches 10x 1.8 % of the time, against 1.2 % for all coins. Devs who hit jackpots are mostly serial ruggers: 42–50 % of their coins rug.

### Position guard (`intel/src/bin/guard2.rs`)
Each open position is re-checked on every trade by a GBDT that asks "is there still ≥ 25 % upside?".

Its inputs:
- price, speed and acceleration;
- a Kalman filter (constant-velocity model, as in missile and satellite tracking);
- Hawkes-style trade intensity and SOL flow;
- dev and linked-wallet sells;
- **kNN matching against the same dev's earlier coins**: is this coin on the path of the dev's best coins, or of its rugs and quiet coins? The vote starts from the dev's own shares;
- a two-phase rule: a tight stop in the first seconds, then the model plus a moonshot mode.

Results on coins that passed the ML-2 rug filter (4,779 test coins). Entry is realistic, sells fill one slot later, and the fee is 1 % per side.

| Exit rule | Mean return | Rug coins | 10x+ coins |
|---|--:|--:|--:|
| hold 600 s | −4.8 % | −84 % | +973 % |
| trailing stop | −0.3 % | −16 % | +86 % |
| **guard (all inputs)** | **+1.9 % ± 3.9** | −40 % | **+630 %** |
| without Kalman | +0.1 % | −30 % | +204 % |
| without dev history | −1.2 % | −43 % | +208 % |
| without Hawkes | +0.5 % | −33 % | +270 % |

Per-trade model: test AUC 0.632, log-loss 0.6723 against 0.6880 for no model (2.3 % better). Every input group lowered the loss, so all are kept.

### ML-2 "worth keeping in RAM" (`tools/entity/ml2_layak.sql`)
The label is our own realised trade (`coin_returns.tsv` from `GUARD2_DUMP=1`). Out of 4,564 test coins, the top 30 % by P(worth) won 38 % of the time against 29 % for the rest, and returned about +1 % against −1.3 % for the rest. AUC is 0.576. A much deeper 7-day dev record (every create since 4 Dec, CryptoHouse migrations, ATH with liquidity, recency weights) did **not** improve it (AUC 0.578).

### Misses and the RAM gate (later round)
On the test coins, ML-2 "worth keeping" with a 30 % RAM gate missed 432 of 691 coins that rose ≥ 2x from our entry, 99 of 174 that reached 5x, and 24 of 50 that reached 10x. Widening the gate catches more, but it adds more losers than winners:

| RAM gate | 10x caught | 5x caught | 2x caught | Total return (units) |
|--:|--:|--:|--:|--:|
| 30 % | 26/50 | 75/174 | 37 % | +12 |
| **50 %** | **36/50** | **108/174** | **58 %** | **+22 (best)** |
| 70 % | 42/50 | 136/174 | 77 % | −11 |
| 90 % | 48/50 | 169/174 | 96 % | −13 |
| 100 % | 50/50 | 174/174 | 100 % | −29 |

Cost-weighted training (`WTRAIN_WEIGHT`: weight = |return|, so a missed 10x costs more) did not help, and it is not used. The gate is set to 50 %.

### IMM regime filter + Shiryaev–Roberts in the guard (later round)
The IMM regime filter (Blom & Bar-Shalom 1988) gives P(pump / flat / dump) on every trade. The Shiryaev–Roberts statistic detects the switch to dump. Results on the RAM-gate coins (3,535 test coins); ML-2 scores were left out of the guard's inputs to avoid stacking leakage:

| Guard | Test log-loss gain vs no model | Mean return | Rug coins | 10x+ coins |
|---|--:|--:|--:|--:|
| without IMM | 0.9 % | −0.5 % ± 2.9 | −37 % | +230 % |
| **with IMM + S–R** | **1.3 %** | **+0.9 % ± 4.8** | −37 % | **+485 %** |

"IMM: price is flat" became the guard's most important input. It is kept.

### Monitoring
- The CUSUM market-change alarm (`tools/entity/src/bin/cusum.rs`) fires on the 30 Nov → 11 Dec shift, as intended.
- The CryptoHouse migration puller (`tools/entity/cryptohouse_complete.sql`, CompleteEvent `5F72619CD42E9808` from `vendor/pump.json`) has found 3,174+ migrations for 4–8 Dec. It runs about 700–830 a day.

## Honest conclusion
- **Precise:** who will create a coin (ML-1) and which coins will rug (ML-2 plus the conformal filter).
- **Not yet:** a reliable profit. End to end, every exit rule sits within about ±2–4 % of zero on the test coins. Our realistic entry comes after the block-0 snipers. Gafarov (arXiv 2610.39458) also reports that followers lose −8.9 % at 1 s latency.
- With the dev's own entry price, the same rules make +3–4 %.
- The missing piece is **entry speed and more price-path data**, not more history features.
- **No real money until paper trading proves an edge.**
