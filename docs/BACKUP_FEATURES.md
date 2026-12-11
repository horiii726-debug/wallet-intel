# Known-creator watch (Algorithm 1 path B)

**Status (12 Dec 2026, latest): ON, prediction only.** Earlier the same day it was set aside as a backup; the owner
then switched it on again so the 79 % of creates made by repeat creators are not missed. Its rows go to the
`known_watch` table and are measured, but they **never enter the RAM buy list**, because our fast trade on those
coins averages about 0 % (below). The buy side still focuses on **new wallets** found through transfers.

## 1. Known-creator watch

**What it predicts:** a wallet that has already created coins — will it create another one within the next hour?

**How it works:**
1. At every coin create, the creating wallet's history is counted as-of that moment:
   - k = the number of coins it has created so far;
   - the timing of its earlier creates;
   - facts of the create transaction.
2. Two models give P(next create within 1 hour):
   - a table per k bucket (`intel/src/known.rs`);
   - a logistic model on the full history (`intel/src/kfeat.rs`).
3. Labels are censored when the hour reaches a capture gap or the end of the data, so they are never counted as "no".

**Code:**

| Part | Where |
|---|---|
| Live switch | `KNOWN_WATCH_ON` in `intel/src/live_sink.rs` (now `true`: writes `known_watch` rows, never RAM) |
| Models | `data/intel/models/known_CURRENT.tsv`, `known_logit_CURRENT.tsv` |
| Accuracy test | `intel/src/bin/knowneval.rs` → `reports/intel/alg1/known_watch.md` (windows 10 min, 1 h, 6 h, 1 day) |
| Profit and ATH test | `intel/src/bin/knownprofit.rs` → `reports/intel/alg1/known_profit.md` |

### Test results on the gRPC data of 12 Dec 2026

The data is 34,420 creates from 7,455 wallets. The models are trained on the first 60 % and tested on the newest 40 %.

**Accuracy of "creates again within 1 hour"** (all gates pass):

| Threshold | Precision | Creates warned before birth | Median lead |
|--:|--:|--:|--:|
| p ≥ 0.5 | 91 % | 74 % | 64 s |
| p ≥ 0.7 | 93 % | 71 % | 64 s |
| p ≥ 0.8 | 95 % | 66 % | 62 s |

- The logistic model beats the table: log-loss 0.290 vs 0.313, 95 % interval of the difference [−0.027, −0.020].
- The 1-day window cannot be measured honestly yet. The longest unbroken capture is 10.6 h, so every "no" lands in a gap
  and is censored. Precision then reads 100 %, but it is really between about 81 % and 100 %.

**Our fast-trade profit** (newest 40 %, net after costs, 95 % interval by bootstrap over wallets):

| Group | Coins | Mean return | 95 % interval |
|---|--:|--:|--:|
| New wallet (first coin) | 322 | **+46.4 %** | [+23.4 %, +76.5 %] |
| Known creator (k ≥ 2) | 1,438 | −1.7 % | [−5.3 %, +2.1 %] |
| Known creator, k ≥ 10 | 1,006 | −3.0 % | [−8.1 %, +1.2 %] |

**ATH** (highest price / our block-0 entry, all 6,470 coins with a price path):

| Group | ATH ≥ 2x | ATH ≥ 5x | ATH ≥ 10x | Sellable ≥ 2x (≥ 1 SOL liquidity) |
|---|--:|--:|--:|--:|
| New wallet | 22.8 % | 6.5 % | 2.4 % | **21.5 %** |
| Known creator | 24.1 % | 4.7 % | 1.4 % | 13.8 % |

The median time to ATH is 5 s after the create.

### Why it does not enter the RAM buy list

- It predicts **who** creates very well.
- But coins from repeat creators do **not** make money on our fast trade (about 0 %).
- New-wallet coins do (+29 % on all data, +46 % on the newest 40 %). Only the transfer path (Algorithm 1 → ML-1 → Algorithm 2 → ML-2) can find new wallets.

### Ideas kept for later

- A known creator whose earlier coin reached 2x has a better next coin (2x: 28.0 % vs 18.3 %). This could become an ML-2 feature.
- Re-test the 1-day window after at least 2 days of unbroken capture.
