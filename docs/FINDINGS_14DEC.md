# Findings, 14 Dec 2026: what works, what does not, and why

This page consolidates every test of 14 Dec, run on a Vast.ai VPS.
- Unless marked otherwise, every number is on data the model never trained on.
- The standard split is by time: oldest 50 % train, next 20 % settings, newest 30 % test, with a 1-hour gap.
- "Shuffle by dev" (group 5-fold) means each coin is scored by a model that never saw its dev.

Details for each stage are in [UPDATE_14DEC_VPS.md](UPDATE_14DEC_VPS.md).

## 1. What is precise

| Part | Result | Status |
|---|---|:--:|
| Algorithm 1: new-wallet coins caught before birth | 78 % | ✅ |
| ML-1, known wallets | 70 % precision | ✅ |
| ML-1, new wallets | p ≥ 0.5: 75 % precision, top 10: 100 %; log-loss 0.0155 vs 0.0183; shuffled labels: AUC 0.52 | ✅ |
| ML-2, rug before launch | AUC 0.72; log-loss 13 % better than no model | ✅ |
| Conformal rug filter | promised 5 % rug → real 5.0 % (base 30.5 %) | ✅ |
| 7-day "will this dev's coin migrate" model | AUC 0.751; top 10: 60 %, top 50: 40 % (base 1.5 %); unseen devs AUC 0.70 | ✅ |

## 2. The main limit: "which coin will rise" from the dev's record

- From the dev's record alone, P(rise ≥ 2x) is AUC 0.58–0.61, with log-loss only 0.4 % better than no model under the time split.
- **Root cause, measured:**
  - 75 % of rising coins come from devs whose other coins fail. 51 % come from devs that rise 20–50 % of the time.
  - Inside one dev, rising and failing coins have the same record: gap to the previous coin 1.2 vs 1.1 min, coins per hour 50 vs 48, previous coin rose 33 % vs 31 %.
  - The record says "this dev rugs often" well. It cannot say "this particular coin of the dev will rise".
- Even a red-flag dev (≥ 10 results, ≥ 90 % quiet or rug) still rises 15.2 % of the time, against 17.5 % for others.
- The coin-level difference that exists is the dev's initial buy: 1.70 SOL on risers against 0.87 SOL on failures. It is only known at the create transaction (block 0).

## 3. What reduced misses

| Change | Effect |
|---|---|
| Quiet-coin record of the dev (share quiet: all, recent, last 5; red flag) | P(rise) AUC 0.582 → 0.613; log-loss now below no model; misses 335 → 301 |
| Rank by P(rise) − 0.25 × P(rug) | rugs kept in RAM 721 → 562 at the same number of risers |
| **RAM gate 80 % instead of 50 %** | misses on the time-split test: risers 307 → 119, 5x 81 → 26, 10x 23 → 6; all 50–75x coins kept; rugs in RAM only 25 % → 29 % |
| **Shuffle by dev, 5-fold (80 % of data to train)** | P(rise) AUC 0.652, log-loss 8.7 % better than no model (0.4 % with 50 % train); P(rug) AUC 0.721, 11.7 % better |

Misses at the 80 % gate with shuffle-by-dev scoring, over all 15,211 coins:

| Rise | Missed |
|---|--:|
| ≥ 2x | 329 of 2,631 |
| ≥ 5x | 84 of 688 |
| ≥ 10x | 27 of 236 |
| ≥ 20x | 7 of 46 |

**More training data is the strongest lever.** The shuffle-by-dev numbers mix hours of one day, so they are somewhat optimistic against live use, where only the past can be learned from.

## 4. What did not help, and was dropped

- PageRank of the funding graph (ML-1)
- Bayes-shrunk dev shares
- Cost-weighted ("fear of missing") training, weights = |return| or log2(multiple)
- A deeper 7-day dev record for the "trade profit" label
- The 7-day migration score as an input to "trade profit"
- Block-0 sniper reputation on its own: only 12 % of coins have a known sniper
- Asking the guard about 1.5x or 2x room instead of 1.25x

## 5. Correction system (position guard), built and tested, paused

What the guard does on every trade of a held coin:
- First 5 s: a 20 % trailing stop.
- After that, a per-trade GBDT, P(no 25 % upside left), with these inputs:
  - kNN match of the path against the same dev's best, risen, rug and quiet coins;
  - IMM regime probabilities (pump / flat / dump);
  - Shiryaev–Roberts dump statistic;
  - Kalman level and speed;
  - Hawkes intensity and SOL flow;
  - dev and linked sells.
- A moonshot mode switches to a wide trailing stop after the coin has risen far.

Results on RAM-gate coins:

| Exit | Rug coins | 10x+ coins | Mean |
|---|--:|--:|--:|
| hold | −85 % | — | — |
| guard | −37 % | +485 % | +0.9 % ± 4.8 (not proven) |

The per-trade model is only 1.3 % better than no model. It needs more days of price paths.

## 6. Entry price matters most for profit
- Buying after every block-0 trade, every exit rule sits within about ±2–4 % of zero.
- At the block-0 (dev) price, the same rules make about +3–4 %.
- Gafarov (arXiv 2610.39458) reports followers lose 8.9 % at 1 s latency. We buy as a block-0 sniper.

## 7. Next steps
1. More days of data: live capture or paper trading. Price paths only exist for about 1.5 days.
2. Put the 80 % RAM gate into the live path.
3. Turn the guard back on to remove the rugs that pass the gate.
4. Finish the CryptoHouse pulls (creates 7–10 Dec, migrations 11 Dec) and retrain the 7-day model and ML-2.
5. Before any real money: hourly data-completeness check, kill switch, CUSUM alarm, and paper trading until the edge is proven.
