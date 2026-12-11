# Wallet-intel — work done and findings, 30 Nov – 1 Dec 2026

Readers: the owner and other AI assistants working on this project. Project root: `C:\Users\horii\wallet_intel`.
Plans: `docs/wallet_intel/10_MISSION_GOALS_AND_PLAN.md`, `docs/wallet_intel/11_RESULTS_30NOV_FIXES.md`.
Step log: `C:\Users\horii\checkpoints\intel\STEP_LOG.md`. All numbers below come from programs run on the stored data.

**Owner focus (1 Dec, binding):** detect wallets that will CREATE a meme coin, before the create, from funding patterns,
the funding network and the creators' behaviour after earlier launches. No entry/exit, buyer, trading-flow, ATH
prediction or auto-buy work. RAM cache / ShredStream only after detection accuracy is proven.

## 1. Main results

### 1.1 Creator detection before CREATE (p_create) — works, and improved
Program `pcreval` → [ml/pcreval.md](ml/pcreval.md). One example per funding episode, tested on funders the model never
saw, labels censored at the end of observation.

| horizon | examples | transfer features only | + funding network & creator character |
|---|---|---|---|
| created within 1 h | 583 creators / 2,145 non-creators | AUC 0.839 | **AUC 0.871** |
| 1 h, newest 30 % (time split) | 176 creators | 0.815 | **0.862** |
| 1 h, newest 30 %, funders never seen | 101 creators | 0.816 | **0.837** |
| created within 6 h | 583 / 1,109 | 0.857 | **0.887** |

- Label-shuffle control AUC ≈ 0.50: the model does not memorise addresses.
- Newest 30 %, top 50 scores: 44 were creators; prior-corrected precision 6.8 % vs base rate 0.27 % (~25x).
- Live check `predeval` (H = 1 h): p ≥ 0.05 → 41 of 1,353 wallets created a coin (3.0 % vs base 0.29 %, 10x);
  median warning 227 s before the create, all ≥ 3 s ([ml/predeval.md](ml/predeval.md)).
- Limits: positive/negative funding data covers only 12 h (30 Nov 08:31–20:30); the owner's 72 h horizon cannot be
  measured on it; stability across days is not proven yet (needs a second day of gRPC data).

### 1.2 Creator behaviour profiles (point 3 of the owner's flow) — built
Program `cprofile` → DuckDB tables `creator_coin_behavior`, `creator_profile_v2` (TSV copies in
`data/intel/profiles/`).
- 4,030 creators (fee payers of 15,205 creates); 1,265 created more than one coin; 847 are serial (≥ 3 per 24 h).
- 894 coins followed for their whole 2 h window: 678 drained (rug); median dev first sell 46 s; 493 sold in one shot,
  127 staged, 253 no sell seen.
- Per coin: liquid ATH, time to ATH, dev first sell, number of dev sells, % sold, sell style, drained, time to drain,
  launches in the 24 h before. Per creator: launches, max per 24 h, class mix, rug share, median first sell, median %
  sold, staged share, consistency.
- NOT available yet: token / SOL transfers after launch and their destinations (column `transfers_after_launch` = na).
  Needs `xfer_index` from the new capture build or a Zerion / RPC trace.

## 2. Findings (problems found and fixed)
1. **Duplicate ML examples**: one funding was stored once per coin (1,571 rows = 640 fundings; mlrise 927 coins = 325
   fundings). Fixed with one shared rule (`intel::dataset`): one example per funding episode.
2. **Look-ahead in the measuring tools**: backtest used a creator's outcome before it was known; predeval used scores
   made after the create; Kelly used results of still-open trades. All fixed (truncation tests pass). Old 30 Nov
   numbers were partly wrong.
3. **"Coin will rise" ML was a false signal**: AUC 0.83 came from open coins kept only when they had already risen.
   With mature coins only, AUC 0.48–0.58 (no signal). Per owner, rise / ATH prediction is not a goal anymore.
4. **Labels must be censored at the end of observation**, not "now": after gRPC stopped, wallets that created later
   would count as false negatives. Fixed.
5. **Capture restarts lose the followed coins** (kept in RAM only): 530 coins never got a final label. Open: reload
   followed coins at start.
6. **Filter rule 0.4–20 SOL drops 48.8 % of the fundings into wallets that later created** (only 39.5 % pass). The
   outcome of those coins is unknown (they were not followed). Open: shadow-follow dropped fundings (S5).
7. **Receive time ≠ chain time**: 24 % of creates were received > 10 min late (provider lag). New capture build
   stores chain time per slot (`slot_times`) and splits lag per stage (K29).
8. **gRPC provider**: refused connects from 30 Nov ~18:56 on and off; plan ended 1 Dec. Supervisor paused
   (`data/intel/live/NO_RESTART`).
9. **History tracing without RPC**: GoldRush does not support Solana transactions (501). Zerion works (1 call = 100
   decoded transactions) but each demo key has 300 calls/day. `ztrace` traced 598 wallets with 2 keys; with the
   priority "funders of real creators first", 277 of 289 traced wallets had recipients that created coins.

## 3. Data cleaning (file 11, steps R0–R2)
- R0: 30 Nov reports archived with hashes (`reports/intel/archive_30nov/`).
- R1: one cleaner per stage, never deletes (bad rows → `data/intel/quarantine/`), each reconciles
  in = out + dropped + quarantined: [clean/](clean/) (C1 capture, C2 filter, C3 history, C4 labels, C5 ML dataset,
  C6 DuckDB load). All PASS. Fixed K16 (old-header file; 12,096 rows loaded), K17, K18 (missing-value flags), K19 (one
  natural key + one data scope), K22 (unknown liquidity is not liquid).
- R2: K20, K24, K25 (one `decide()` for live and backtest; parity 51/51), K26, K28, K29.
- 104 tests pass, `cargo clippy -D warnings` clean.

## 4. Programs (Rust, `intel/src/bin/`)
`pcreval` (detection evaluation), `cprofile` (creator behaviour), `clean` (C1–C4), `duckload` (C6), `dq` (audit),
`htrace` (history from our own gRPC transfers, no RPC), `ztrace` (Zerion, all keys, priority order), `predeval`,
`mltrain`, `simbt` / `simreport` (kept, not a focus now). Background loops: `tools/history_loop.ps1`,
`tools/report_loop.ps1`, `tools/capture_supervisor.ps1` (paused).

## 5. Next steps (detection focus)
1. gRPC back (owner): renew the plan; the new capture build (`target_live25`) adds `xfer_index` (all SOL transfers
   ≥ 0.01 SOL → local history, no RPC) and `slot_times`.
2. Reload followed coins after a capture restart (finding 5).
3. Creator transfers after launch (token / SOL destinations) from `xfer_index` + Zerion → add to the creator profile.
4. Add the network / creator-character features to the live p_create model (`mltrain`) and prove them on a second
   day (time split across days, unseen funders, label shuffle).
5. Shadow-follow fundings dropped by the 0.4 SOL rule to measure what the filter loses.
