# Phase 1: how high can each stage go? (13 Dec 2026, offline, saved data only)

Error = blind spot (the information is not in the data) + model error (in the data, not used) + pure chance.

Data: full transfer stream (`xfer_index`, every plain SOL transfer >= 0.01 SOL) exists only for **11 Dec 09:20-20:59 UTC (11.6 h)**; 30 Nov has samples only. 21,063 creates in that window. Queries: DuckDB on `data_grpc_helius_12dec/grpc_duckdb_parquet`, work files in the session scratchpad `phase1/`.

## Algorithm 1: new creators (first create in our data), 6,027 creates

| Group | Creates | Funding seen (any time) | Predictable another way |
|---|--:|--:|--|
| Self-paid creator | 3,262 (54 %) | 46.6 % | payer seen before: 4.9 % |
| **Paid by another wallet** (fee payer ≠ creator) | **2,765 (46 %)** | **0.2 %** | **payer paid an earlier create: 79.9 %** |

- Creates with ≥ 6 h of unbroken capture before them: only 26.5 % had any SOL transfer to the creator; with < 1 h: 19.4 %. Capture gaps explain only ~7 points; the window (1 h → 6 h) about 4 points.
- **Main blind spot: 46 % of new creators never receive SOL.** Another wallet signs and pays the create. Path A (transfer → recipient) cannot see them by design.
- Same rows by payer: 1,665 payer wallets paid 5,672 creates for other wallets. **Every payer uses a fresh creator wallet each time** (creates = distinct creators for every top payer; the biggest paid 201). No single service dominates: 692 payers paid 2-20 creates, 41 paid more than 20. So many "new wallets" are really serial launchers hiding behind a fresh keypair.
- **Ceiling for new creators: transfer path ≈ 27 % → transfer path + payer watch ≈ 64 %** ((3,262 × 50.1 % + 2,765 × 79.9 %) / 6,027).
- Funding → create delay (seen cases): median 183 s; 75 % within 17 min; 90 % within 68 min; 95 % within 2.4 h.
- Known creators: 0.2 % paid by another wallet; 95 % sent SOL out before (they hold their own SOL).

ATH from `coin_outcome` (partial coverage, so only indicative): new self-paid 10.9-15.4 % reach 2x, new paid-by-repeat-payer 10.4 %, known creators 24.2 %. Our fast-trade profit per payer group is not measured yet.

## Algorithm 2: sender track record (48,702 ML-1 transfers)

| Source | Senders with a record |
|---|--:|
| Helius trace (final status) | 10.7 % |
| Offline: sender funded a creator before (as-of) | 11.4 % |
| Either | **20.1 %** |
| Offline ceiling: sender sent SOL to anyone before (11.6 h only) | 34.0 % |

## ML-1

Learning curve (newest 25 % test): log-loss vs base 0.00261 → 0.00319 (XGBoost) and 0.00289 → 0.00311 (ours) when training rows double (3,576 → 7,152); AUC 0.889 → 0.923. Still rising: data-limited, not model-limited.

## ML-2 (849 rows)

- Mean +15.5 %, median −1.9 %, sd 85.5 %, win 41.5 %, max +875 %.
- Top 5 % of rows = 97.4 % of the total profit; without them the mean is +0.43 %.
- Hill tail index of the gross multiple: α ≈ 2.8 (k = 20), 2.1 (k = 40), 2.3 (k = 80). Variance barely finite, so the mean is very noisy.
- Standard error of the mean: 85.5 / √849 = 2.9 points.
- Rows needed to prove an edge δ of the top 10 %: n_selected = (1.96 · σ / δ)². δ = 10 points → 281 selected → ~2,800 test rows → ~5,600 rows (6.6× today). δ = 20 points → ~1,400 rows.
- Today the top 10 % of a test half is ~42 coins: too few to prove anything.

## What follows

1. Add the **payer watch** to Algorithm 1 (fee payer of creates; biggest gain, offline, no new data).
2. Measure our fast-trade profit per creator group (self-paid / paid by repeat payer / known).
3. ML-1 features: sibling and payer bursts (Hawkes intensity), graph spread from known creators.
4. ML-2: binary target (≥ 2x and sellable), rank evaluation; honest sample-size limit above.

## Literature checked

- MemeTrans / MELT dataset, 41k Solana launches with bundled-account traces: arXiv 2602.13480.
- Coordinated early buyers across 166k launches: arXiv 2607.02795.
- Creator-controlled "rat bots" in the creation block: SBFC 2025 (Sydney).
- Leakage-aware evaluation, TabPFN for small tables: arXiv 2603.11324.
- Early rug prediction on Solana (class imbalance): arXiv 2608.20271.
- Hawkes processes in crypto (order books, block arrivals): arXiv 2312.16190, 2203.16666. None applies them to token creation yet.

# Step 1: wallets grouped into persons (13 Dec 2026)

Tool: `tools/entity` (Rust, std only, union-find, as-of). Input `data/intel/entity/events.tsv` (11 Dec transfers, Helius funder links, all 36,701 creates in time order). Links: payer <-> creator always; transfer sender <-> recipient only if the sender has <= 20 distinct recipients and, in attach mode, only when it pulls a lone wallet into a group (merging two groups chained 100,000+ strangers together). A coin result counts for its person from create + 1 h.

**Coverage: 11 Dec creates by wallets with no earlier create (5,988)**

| Grouping | Person has earlier creates | Median group | Largest group |
|---|--:|--:|--:|
| Wallet only (before) | 0 % | 1 | 1 |
| Payer links only | 40.8 % | 2 | 202 |
| Payer + transfers (attach, hub ≤ 20) | **50.1 %** | 5 | 3,298 |
| Payer + transfers (merge, hub ≤ 20) | 61.3 % | 11 | 129,591 (rejected: chains strangers) |

**Does the person's history predict the next coin?** ATH ≥ 2x from `coin_outcome` (7,126 coins with a result; partial coverage).

| New wallet, person's earlier coins | Coins | Reached 2x |
|---|--:|--:|
| No result yet | 1,315 | 12.5 % |
| 0 earlier 2x | 183 | 8.2 % |
| < 25 % earlier 2x | 88 | 5.7 % |
| ≥ 25 % earlier 2x | 71 | **16.9 %** |

Bad history: 7.4 % (271 coins). Good history: 16.9 % (71 coins). Difference about +9.5 points, rough 95 % CI [+0.3, +18.7]: borderline, small sample. Known wallets show the same pattern (18-19 % vs 29.6 %). Caveats: ATH is not our fast-trade profit, and the outcome table covers only part of the coins.

# Step 2: payer / person watch for Algorithm 1 (13 Dec 2026)

A new-wallet create is **recognised** when its creator or fee payer belongs to a person (step 1 groups, attach, hub ≤ 20) who created a coin within the last W. Recognition happens at the create itself (ShredStream shows creator and fee payer), so a wallet → person map in RAM is enough to buy in block 0.

**11 Dec creates by wallets with no earlier create (5,988)**

| W (person active within) | Path A: transfer within 6 h | Path P: person watch | **A or P** |
|---|--:|--:|--:|
| 1 h | 24.8 % | 40.5 % | 60.1 % |
| **6 h** | 24.8 % | 46.4 % | **64.9 %** |
| 24 h | 24.8 % | 46.8 % | 65.2 % |
| all | 24.8 % | 50.1 % | 68.3 % |

By type (W = 6 h): paid by another wallet 0.2 % → **78.3 %**; self-paid 45.9 % → 53.3 %.

**Watch list (hourly, 11 Dec, all persons)**: W = 1 h: about 383 persons listed, 27.1 % of them create in the next hour. W = 6 h: about 1,724 persons, 8.4 %. A simple rule only; a model can rank the list (the known-creator model reached 91 % at p ≥ 0.5).

Live needs: transfers feed path A and the attach links; payer links need only the create stream (creator + fee payer), so path P works with a create feed alone (40.8 % with payer links only).

# Step 3: dev report per person, GMGN style (13 Dec 2026)

`tools/entity` now also reads curve-complete events (`migrations`, event `CompleteEvent`: 378 coins, 278 of them launched in our data) and keeps, as of every create, per person and per wallet: launched, migrated, coins with a result, coins that reached 2x. Output `data/intel/entity/dev_report.tsv`.

**Does the dev report predict the next coin?** (all 36,701 creates)

| Person's report before this coin | Coins | Migrated | ATH ≥ 2x (where known) |
|---|--:|--:|--:|
| All coins | 36,701 | 0.76 % | 21.9 % |
| First coin of the person | 7,129 | 1.44 % | 12.5 % |
| 1-4 coins, 0 migrated | 6,831 | 0.66 % | 20.7 % |
| 5-49 coins, 0 migrated | 14,072 | 0.39 % | 21.5 % |
| 50+ coins, 0 migrated | 5,576 | **0.22 %** | 25.1 % |
| Migrated < 5 % of coins | 2,555 | 0.98 % | 28.3 % |
| **Migrated ≥ 5 % of coins** | 538 | **7.06 %** (rough 95 % CI 4.9-9.2) | 27.8 % |

A dev who migrated ≥ 5 % before: next coin migrates 7.06 %, about 9× the average and 32× a 50+ coin dev with no migration. Migration history seen only through the person (not the wallet): 482 coins, 2.7 % migrated.

Check against GMGN: our person `bwamJz…` (payer of 201 fresh creator wallets) is the dev GMGN shows as `bwam…fSXa` with 198,828 tokens and 1.12 % migrated. We see 283 launches and 0.35 % migrated in our 24 h. GMGN also treats the fee payer as the dev.

Caveats: migration labels near the end of each capture piece are censored (a coin may migrate after the capture stopped); the 3,298-wallet attach group may mix people.

# Step 4: all 8.27 M trades processed + Algorithm 2 queue (13 Dec 2026)

Per-coin results for all 36,701 coins (`tools/entity/coin_results.sql` → `data/intel/entity/coin_results.tsv`, 8 s): flat 40.1 %, unknown (watched < 1 h) 22.0 %, no trades 15.6 %, rug 11.9 %, moon (sellable ATH ≥ 2x) 7.5 %, dead 2.2 %, migrated 0.8 %.

Dev report with full results (22,901 decided coins), next coin:

| Dev report | Coins | Good | Rug | Migrated |
|---|--:|--:|--:|--:|
| no results yet | 12,137 | 12.7 % | 14.0 % | 1.33 % |
| rug ≥ 50 % | 1,625 | 16.5 % | 45.0 % | 0.80 % |
| 0 good | 3,961 | 7.4 % | 10.4 % | 0.48 % |
| some good | 3,656 | 15.7 % | 28.1 % | 1.09 % |
| good ≥ 30 % | 1,522 | 23.5 % | 32.5 % | 2.96 % |

Algorithm 2 queue, 501,409 senders (`data/intel/entity/sender_report.tsv`):
- 1,371 done offline (have creator coins in our data);
- 1,559 done by Helius earlier;
- 1,044 hubs;
- 497,435 with no creator in our 11.6 h.

Of those, 7,645 with ML-1 p ≥ 0.02 are being traced with Helius on the PC (`logs/ftrace_pc.out`): about 2.4 s and 16 calls per sender, about 5 h. ftrace runs on the PC because of three changes:
- it accepts the key name `HELIUS_RPC_URL_1`;
- it reads the creator set from Parquet (`WI_PARQUET`);
- the Linux DuckDB from the VPS was replaced by the Windows build (kept as `tools/duckdb/duckdb_linux_vps`).
