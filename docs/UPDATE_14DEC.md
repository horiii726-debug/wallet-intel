# Update 12–14 Dec 2026: offline retraining after the VPS was shut down

All numbers below are **held-out**. Each model was trained on older data and tested on the newest 30% of the timeline, which it never saw. A 1-hour gap sits between the parts so labels cannot leak.

Indonesian reports with more detail:
- [reports/intel/hasil_latih_14des_ID.md](../reports/intel/hasil_latih_14des_ID.md): retraining results and launch patterns.
- [reports/intel/fase1_batas_akurasi_ID.md](../reports/intel/fase1_batas_akurasi_ID.md): Phase 1 accuracy ceilings, steps 1–6.
- [reports/intel/mutu_data.md](../reports/intel/mutu_data.md): data-quality report.

## 1. Challenges

| # | Challenge | What it caused |
|---|---|---|
| 1 | **The VPS and the gRPC stream are gone** (13 Dec). | Everything now runs offline on a Windows PC: 8.27 M saved trades, 1.24 M transfers, 36,701 launches, Helius free tier (2 keys), and CryptoHouse (free public ClickHouse SQL). |
| 2 | **The gRPC capture had a gap.** The transfer subscription excluded transactions that touch Token, Token-2022, Pump, PumpSwap or Jito tips, and transfers inside Pump trades were not kept. | gRPC saw only ~33% of system transfers ≥ 0.01 SOL and 61.7% of fundings of new creators. It also missed 13–40% of coin births between 13:00 and 16:59 UTC on 11 Dec. |
| 3 | **Wrong labels.** "Did this wallet create a coin?" came from gRPC only. | 108 of 1,523 positives (7.1%) were really positives labelled negative. **Fixed:** labels now come from the union of gRPC and CryptoHouse. Training on hours flagged incomplete is no longer allowed. |
| 4 | **Most coin creators are new or throwaway wallets.** | Their own history is empty. The real track record sits with the wallet that funded them, often several hops back. |
| 5 | **Coin outcomes for 4–10 Dec were never pulled** from CryptoHouse. | ML-2 has fewer examples and a market shift: the base rate of coins reaching 2x was 7.6% on 30 Nov and 16.7% on 11 Dec. |
| 6 | **Free-tier limits.** CryptoHouse allows 60 s per query, 2,000 rows and 120 queries per hour. Helius is the free tier. | Pulls were split into small resumable windows with automatic retry. |

## 2. What was built

| Part | File | What it does |
|---|---|---|
| Data pipeline | `tools/entity/src/bin/pipeline.rs`, `pipeline_clean.sql` | Checks every source (address and signature format, time range, duplicates, links). Bad rows go to quarantine and are **never dropped**. Compares gRPC with CryptoHouse hour by hour and writes `reports/intel/mutu_data.md`. |
| Ontology | `tools/entity/src/bin/ontology.rs`, `ontology_inputs.sql` | Objects are WALLET, PERSON (all wallets of one dev), COIN and HUB (exchange or bot). Links are FUNDED, PAID_FOR and CREATED, each with a time. Writes a GMGN-style dev report: coins, rugs, migrations, ATH, best ATH. |
| As-of person grouping | `tools/entity/src/main.rs` | Union-find in time order, so training sees only what was known at that moment. Payer and creator are always joined. A transfer pulls in only a lone wallet; the hub limit is 50. "merge" mode was rejected because it chains 100k+ strangers into one group. |
| Chained funder trace | `tools/entity/trace_roots.sh` | Follows first funders backwards on CryptoHouse (0 → >0 balance changes), up to 8 hops and a 3-day lookback, until it reaches the dev's main wallet. A funder of more than 30 traced wallets counts as a hub. |
| Coin births from CryptoHouse | `cryptohouse_creates.sql`, `pull_creates.sh` | Decodes Pump CreateEvent in 30-minute windows. Windows split on timeout or the row limit. |
| Coin results | `coin_results.sql` | Per coin: entry price, ATH, ATH with liquidity ≥ 1 SOL, last price, seconds to ATH, seconds to dev sell, migrated. Class is migrated, moon, rug, dead, flat or unknown. |
| Launch features | `launch_features.sql` | Per coin: dev buy SOL, block-0 buyers, buyers linked to the dev's person, first-10-s and first-60-s crowd, SOL in and out, dev first sell, dev rebuys, price at 10 s. |
| Walk-forward trainer | `intel/src/bin/wtrain.rs` | Split: oldest 50% train, 20% validation, newest 30% test, with a 1-hour purge between parts. GBDT grid search, Platt calibration, log-loss vs base rate, AUC, precision and recall at thresholds. |

## 3. Results

### Pipeline stages

| Stage | Measure | Before | Now | ≥ 60%? |
|---|---|--:|--:|:--:|
| Algorithm 1 | new-wallet coins caught before birth (11 Dec) | ~25% | **78.2%** (newest half 84.0%) | ✅ |
| ML-1, known wallets | precision / recall at p ≥ 0.3 | 51.6% / 32.8% | **70.0% / 59.5%** (AUC 0.969) | ✅ |
| ML-1, new wallets | precision / recall, old model at p ≥ 0.7 (best) | – | 46.4% / 25.7% | ❌ |
| Algorithm 2 | new-wallet coins with a person history | 0% | **50.1%** | – (traces only, no prediction) |
| ML-2 rise before launch | AUC | 0.533 | 0.566 | ❌ |
| ML-2 rug before launch | AUC; precision and recall at p ≥ 0.3 | – | 0.708; 47% / 47% | ❌ |

What Algorithm 1 catches, by path (shares overlap):

| Path | Share of new-wallet coins |
|---|--:|
| A: gRPC transfer | 23.2% |
| A: chain funding | 22.7% |
| P: person or dev already known | 58.4% |

The active-dev rule (a coin less than 60 minutes ago and ≥ 3 coins in the last hour) is 82.8% / 76.0% precise on the older and newer halves, with 44% recall.

### Launch patterns: rug vs moonshot (14 Dec)

| Band | Coins | Dev buy (median SOL) | Buyers in 60 s | SOL in 60 s | Dev rebuy | Seconds to ATH | Price at 10 s |
|---|--:|--:|--:|--:|--:|--:|--:|
| Rug | 4,363 | 0.10 | 5 | 1.8 | 53% | 3.7 | 0.62x |
| 10–20x | 144 | 0.10 | 9 | 7.7 | 53% | 60 | 1.70x |
| 50x+ | 7 | 0.06 | 8 | 8.9 | 71% | 126 | 1.10x |
| Migrated | 269 | 0.24 | 10 | 10.4 | 35% | 20 | 1.01x |

**Finding:** at block 0, moonshots look like rugs: a small dev buy and few linked buyers. They separate in the first seconds:
- Rugs peak at about 3.7 s and are at 0.62x by second 10.
- Moonshots are still rising at second 10, take in about 8–9 SOL in the first minute, and peak after 1–2 minutes.

### Launch models (6,868 held-out coins)

| Model | AUC | Best result | ≥ 60%? |
|---|--:|---|:--:|
| Second 0: rise ≥ 2x | 0.648 | top 10: 90%; top 50: 68%; top 200: 57% | ✅ for the top few only |
| Second 0: rug | 0.723 | p ≥ 0.5: 53% | ❌ |
| **Second 10: rug** | **0.877** | p ≥ 0.5: **70%** precision, 63% recall; p ≥ 0.7: 81%; p ≥ 0.8: 85% | ✅ |
| Second 10: rise ≥ 5x | 0.805 | top 50: 58% | ≈ |
| Second 10: rise ≥ 10x | 0.791 | top 50: 20% (only 1.4% of coins reach 10x) | ❌ |

**How this would be used** (simulation only):
- At second 0, buy only the highest "rise 2x" scores.
- At second 10, sell at once if the rug score is high, and hold if the 5x score is high.

## 4. Limits and next steps

- High precision holds only for the **top-ranked few coins**. The top 50 catch only about 3% of all risers.
- **10x+ coins cannot yet be predicted** (20% precision).
- The data covers about 2 days. These results must be re-tested on other days before any real money is used. Live use needs an hourly completeness check against CryptoHouse, a kill switch, and paper trading first.
- Next steps:
  - Pull 4–10 Dec coin outcomes from CryptoHouse (TradeEvent and CompleteEvent).
  - Test the combined second-0 buy plus second-10 hold/exit rule end to end on held-out coins.
  - Fix the under-weighted dev rug-share feature.
  - Add funding features for new devs.
- Paused (all resumable): the CryptoHouse create pulls for 4–10 Dec, the chain sweep (stopped at 9 Dec 10:30), and the Helius trace (about 5,149 of 7,372 senders done).
