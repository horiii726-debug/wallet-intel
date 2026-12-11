# ALL RESULTS wallet-intel 30 Nov 2026 (one file for other AI tools)

Project: C:\Users\horii\wallet_intel. Plan: docs\wallet_intel\10_MISSION_GOALS_AND_PLAN.md. All numbers come from Rust programs on real data.
Data files: data\intel\sim\backtest_trades.tsv, data\intel\labels\coin_labels_L3.tsv, data\intel\onchain\ath.tsv, data\intel\onchain\curve_state.tsv


---

<!-- source: reports\intel\SUMMARY_30NOV2026.md -->

# Wallet-intel — results 30 Nov 2026 (all numbers from programs on real data)

Written for: the owner. Each section links to the full report produced by the program.

## 1. Live prediction check (A precision, B lead time, C generalization) — `predeval`
[ml/predeval.md](ml/predeval.md). ~1-2 h of live ML scores, every result still "too few" (< 30 creates).
- A: p_create >= 0.05 -> 8 of 281 wallets created a coin (2.8 %, base 0.40 %, 7x); >= 0.1 -> 5/110 (4.5 %, 11x).
- B: flagged creators were flagged a median 273 s (p10 15 s, p90 585 s) before CREATE; 8/8 >= 3 s before.
- C: later half, unseen funders, p >= 0.1: 1/27.

## 2. "Coin will rise" ML, never-seen creators — `mlrise`
[ml/mlrise.md](ml/mlrise.md). 262 system coins, 121 creators, label = liquid peak.
- >= 2x: AUC 0.80, top-20 % precision 68 % (base 24 %); time split AUC 0.74; label-shuffle 0.48.
- >= 3x: AUC 0.90, top-20 % precision 41 % (base 12 %); time split 12/16; label-shuffle 0.53.
- >= 5x (11 coins) and >= 10x (1 coin): too few. Still to do: grouping by funder family.

## 3. Paper-trading backtest ($100, 1/4 Kelly + compounding) — `simbt` + `simreport bt`
[sim/backtest_report.md](sim/backtest_report.md), trades: [../../data/intel/sim/backtest_trades.tsv](../../data/intel/sim/backtest_trades.tsv).
- 343 coins; BUY filled 7 (all coins) / 3 (after the model's training time): equity $96.79 / $96.22,
  profit factor 0.84 / 0.55 — too few trades (< 30), and losing.
- Of 60 coins that really rose >= 2x, the rules bought 5 (42 rejected as LOW_P, 13 as SKIP_BAD).
- Live paper simulation (running): [sim/sim_report.md](sim/sim_report.md).

## 4. Coins: real rise of the 343 backtest coins (liquid >= 1 SOL)
not sellable 175, < 1x 3, 1-2x 105, 2-5x 50, 5-10x 9, >= 10x 1 (26.3x). Labels: [../../data/intel/labels/coin_labels_L3.tsv](../../data/intel/labels/coin_labels_L3.tsv).

## 5. On-chain state and ATH sample (NOT used by the live system)
- [onchain/curve_state.md](onchain/curve_state.md): 11,272 coins now — dead 8,611, graduated 191, rising now 31.
- ATH sample (155 coins, scan stopped on the owner's request): rug 129, up-then-rug 17 (9 >= 5x, 6 >= 10x),
  graduated 4, quiet 4 — [../../data/intel/onchain/ath.tsv](../../data/intel/onchain/ath.tsv).

## 6. Data quality and goals
- [dq/latest.md](dq/latest.md) (pipeline audit, every 30 min), [goals/baseline.md](goals/baseline.md) (G1-G10 baseline),
  [profiles/creator_profiles.md](profiles/creator_profiles.md).


---

<!-- source: reports\intel\ml\predeval.md -->

# Live prediction check (A precision, B lead time, C generalization) — run at 1796032546274

scored recipients = transfers scored by the live ML (ml_scores), before any create; created = a launch by that wallet afterwards (until now, censored); last hour excluded.

## A. Did the predicted wallets create a coin?

| p_create >= | recipients | created | precision [95 % CI] | base rate (all scored, weighted) | lift |
|---|---|---|---|---|---|
| 0.05 | 281 | 8 | 2.8 % [1.4-5.5 %] (too few: < 30 created) | 0.40 % | 7.0x |
| 0.1 | 110 | 5 | 4.5 % [2.0-10.2 %] (too few: < 30 created) | 0.40 % | 11.2x |
| 0.3 | 10 | 1 | 10.0 % [1.8-40.4 %] (too few: < 30 created) | 0.40 % | 24.7x |
| 0.5 | 6 | 0 | 0.0 % [0.0-39.0 %] (too few: < 30 created) | 0.40 % | 0.0x |
| 0.7 | 3 | 0 | 0.0 % [0.0-56.1 %] (too few: < 30 created) | 0.40 % | 0.0x |

## B. Lead time: how long before CREATE was the wallet flagged?

| p_create >= | creators flagged | median | p10 | p90 | flagged >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 8 | 273 s | 15 s | 585 s | 8 |
| 0.3 | 1 | 17 s | 17 s | 17 s | 1 |
| 0.5 | 0 | NaN s | NaN s | NaN s | NaN |

## C. Generalization: later half of the data, funders NEVER seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 27 | 1 | 3.7 % [0.7-18.3 %] (too few) |
| 0.3 | 1 | 0 | 0.0 % [0.0-79.3 %] (too few) |
| 0.5 | 1 | 0 | 0.0 % [0.0-79.3 %] (too few) |


---

<!-- source: reports\intel\ml\mlrise.md -->

# mlrise — P(coin rises >= 2x with real liquidity), known before birth

data: 262 coins (64 rose = base rate 24.4 %), 121 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.800 (min 0.715, max 0.843); top-20 % precision 68.1 % (CI 54.7-79.1 %, per shuffle n 53) vs base 24.4 %
(b) time split (train oldest 70 %, test newest 79 coins, 24 rose): AUC 0.736; top-20 % precision 9/16; l2 0.01
(c) label-shuffle control: AUC 0.483 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 2.51x, max 8.9x, >= 2x 36/52; rest -> median 1.00x, >= 2x 28/210

verdict: signal on never-seen creators (still small data: re-check on new days)

---

# mlrise — P(coin rises >= 3x with real liquidity), known before birth

data: 262 coins (32 rose = base rate 12.2 %), 121 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.901 (min 0.847, max 0.924); top-20 % precision 40.8 % (CI 28.7-54.3 %, per shuffle n 53) vs base 12.2 %
(b) time split (train oldest 70 %, test newest 79 coins, 15 rose): AUC 0.903; top-20 % precision 12/16; l2 1
(c) label-shuffle control: AUC 0.533 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 2.69x, max 8.9x, >= 3x 22/52; rest -> median 1.00x, >= 3x 10/210

verdict: signal on never-seen creators (still small data: re-check on new days)

---

# mlrise — P(coin rises >= 5x with real liquidity), known before birth

data: 262 coins (11 rose = base rate 4.2 %), 121 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.698 (min 0.569, max 0.775); top-20 % precision 7.8 % (CI 3.1-18.2 %, per shuffle n 53) vs base 4.2 %
(b) time split (train oldest 70 %, test newest 79 coins, 7 rose): AUC 0.712; top-20 % precision 3/16; l2 0.01
(c) label-shuffle control: AUC 0.583 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 1.79x, max 8.9x, >= 5x 4/52; rest -> median 1.00x, >= 5x 7/210

verdict: TOO FEW positives (< 30): no accuracy claim

---

# mlrise — P(coin rises >= 10x with real liquidity), known before birth

data: 262 coins (1 rose = base rate 0.4 %), 121 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.437 (min 0.272, max 0.544); top-20 % precision 0.0 % (CI 0.0-6.8 %, per shuffle n 53) vs base 0.4 %
(b) time split (train oldest 70 %, test newest 79 coins, 0 rose): AUC NaN; top-20 % precision 0/16; l2 0.01
(c) label-shuffle control: AUC 0.414 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 1.00x, max 7.0x, >= 10x 0/52; rest -> median 1.00x, >= 10x 1/210

verdict: TOO FEW positives (< 30): no accuracy claim

---



---

<!-- source: reports\intel\sim\backtest_report.md -->

# Paper-trading simulation (BACKTEST out-of-sample (coins created AFTER the model was trained)) — 86 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 3 | 3 | 1/3 = 33.3 % [CI 6.1-79.2 %] (TOO FEW, no claim) | -24.3 % | -0.73 | 0.55 | {"quiet": 1, "rug": 2} | {"SL": 1, "TIME": 1, "TP": 1} |
| LOW_P | 70 | 64 | 8/64 = 12.5 % [CI 6.5-22.8 %] | -62.9 % | -40.23 | 0.04 | {"flat": 2, "moonshot/up": 1, "quiet": 17, "rug": 50} | {"CREATOR_EARLY": 8, "DEV_SOLD": 21, "DRAINED": 9, "NO_ENTRY": 6, "SL": 11, "TIME": 14, "TP": 1} |
| SKIP_BAD | 13 | 13 | 4/13 = 30.8 % [CI 12.7-57.6 %] (TOO FEW, no claim) | -20.0 % | -2.60 | 0.49 | {"quiet": 1, "rug": 12} | {"CREATOR_EARLY": 7, "DEV_SOLD": 1, "SL": 3, "TP": 2} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 12 | 12 | 3/12 = 25.0 % [CI 8.9-53.2 %] (TOO FEW, no claim) | -29.2 % | -3.50 | 0.32 | {"quiet": 1, "rug": 11} | {"CREATOR_EARLY": 7, "DEV_SOLD": 1, "SL": 3, "TP": 1} |
| p 0.5-0.7 | 3 | 3 | 2/3 = 66.7 % [CI 20.8-93.9 %] (TOO FEW, no claim) | +39.1 % | +1.17 | 2.87 | {"rug": 3} | {"SL": 1, "TP": 2} |
| p 0.3-0.5 | 1 | 1 | 0/1 = 0.0 % [CI 0.0-79.3 %] (TOO FEW, no claim) | -100.0 % | -1.00 | 0.00 | {"quiet": 1} | {"TIME": 1} |
| p 0.1-0.3 | 19 | 16 | 0/16 = 0.0 % [CI 0.0-19.4 %] (TOO FEW, no claim) | -79.0 % | -12.65 | 0.00 | {"quiet": 4, "rug": 15} | {"CREATOR_EARLY": 5, "DEV_SOLD": 3, "NO_ENTRY": 3, "SL": 8} |
| p 0.05-0.1 | 51 | 48 | 8/48 = 16.7 % [CI 8.7-29.6 %] | -57.5 % | -27.59 | 0.05 | {"flat": 2, "moonshot/up": 1, "quiet": 13, "rug": 35} | {"CREATOR_EARLY": 3, "DEV_SOLD": 18, "DRAINED": 9, "NO_ENTRY": 3, "SL": 3, "TIME": 14, "TP": 1} |

## $100 account, 1/4 Kelly (BUY trades in time order)

trades 3, final equity $96.22 (-3.8 %), max drawdown 3.8 % - TOO FEW trades (< 30): no claim

| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |
|---|---|---|---|---|---|---|---|---|---|
| 1 | HFZ8ghmq | 0.50 | creator sells - s -> we exit - s (this time dev sold 113.6) | SL | 0.37x | $0.00 | -0.00 | $100.00 | no prior trade: Kelly unknown, stake 0 / rug |
| 2 | 5zGmAzrG | 0.50 | creator sells 113.6 s -> we exit 75.7 s (this time dev sold 53.2) | TP | 1.90x | $0.00 | +0.00 | $100.00 | 1/4 Kelly (W 0.00, b 0.00) / rug |
| 3 | BzJPTAFe | 0.37 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $3.78 | -3.78 | $96.22 | 1/4 Kelly (W 0.50, b 1.43) / quiet |



---

# Paper-trading simulation (BACKTEST all stored coins (includes coins the model was trained on = optimistic)) — 343 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 37 | 7 | 3/7 = 42.9 % [CI 15.8-75.0 %] (TOO FEW, no claim) | -7.3 % | -0.51 | 0.84 | {"quiet": 31, "rug": 6} | {"DEV_SOLD": 1, "NO_ENTRY": 30, "SL": 2, "TIME": 1, "TP": 3} |
| LOW_P | 280 | 237 | 38/237 = 16.0 % [CI 11.9-21.2 %] | -54.7 % | -129.73 | 0.13 | {"flat": 3, "moonshot/up": 6, "quiet": 67, "rug": 204} | {"CREATOR_EARLY": 36, "DEV_SOLD": 76, "DRAINED": 37, "NO_ENTRY": 43, "SL": 30, "TIME": 40, "TP": 18} |
| SKIP_BAD | 26 | 26 | 8/26 = 30.8 % [CI 16.5-50.0 %] (TOO FEW, no claim) | -23.7 % | -6.17 | 0.41 | {"quiet": 1, "rug": 25} | {"CREATOR_EARLY": 17, "DEV_SOLD": 2, "SL": 4, "TP": 3} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 27 | 27 | 9/27 = 33.3 % [CI 18.6-52.2 %] (TOO FEW, no claim) | -24.9 % | -6.72 | 0.44 | {"quiet": 1, "rug": 26} | {"CREATOR_EARLY": 16, "DEV_SOLD": 2, "SL": 5, "TP": 4} |
| p 0.5-0.7 | 5 | 5 | 2/5 = 40.0 % [CI 11.8-76.9 %] (TOO FEW, no claim) | +20.9 % | +1.04 | 2.38 | {"rug": 5} | {"CREATOR_EARLY": 1, "DEV_SOLD": 1, "SL": 1, "TP": 2} |
| p 0.3-0.5 | 31 | 1 | 0/1 = 0.0 % [CI 0.0-79.3 %] (TOO FEW, no claim) | -100.0 % | -1.00 | 0.00 | {"quiet": 31} | {"NO_ENTRY": 30, "TIME": 1} |
| p 0.1-0.3 | 86 | 73 | 8/73 = 11.0 % [CI 5.7-20.2 %] | -68.2 % | -49.78 | 0.09 | {"quiet": 26, "rug": 60} | {"CREATOR_EARLY": 14, "DEV_SOLD": 8, "DRAINED": 17, "NO_ENTRY": 13, "SL": 12, "TIME": 19, "TP": 3} |
| p 0.05-0.1 | 194 | 164 | 30/164 = 18.3 % [CI 13.1-24.9 %] | -48.7 % | -79.95 | 0.16 | {"flat": 3, "moonshot/up": 6, "quiet": 41, "rug": 144} | {"CREATOR_EARLY": 22, "DEV_SOLD": 68, "DRAINED": 20, "NO_ENTRY": 30, "SL": 18, "TIME": 21, "TP": 15} |

## $100 account, 1/4 Kelly (BUY trades in time order)

trades 7, final equity $96.79 (-3.2 %), max drawdown 3.2 % - TOO FEW trades (< 30): no claim

| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |
|---|---|---|---|---|---|---|---|---|---|
| 1 | CrejCdKc | 0.81 | creator sells - s -> we exit - s (this time dev sold 92.8) | TP | 1.90x | $0.00 | +0.00 | $100.00 | no prior trade: Kelly unknown, stake 0 / rug |
| 2 | B8X8vL2P | 0.81 | creator sells 92.8 s -> we exit 61.9 s (this time dev sold 59.2) | DEV_SOLD | 0.00x | $0.00 | -0.00 | $100.00 | 1/4 Kelly (W 1.00, b 0.00) / rug |
| 3 | 78RewgQq | 0.99 | creator sells - s -> we exit - s (this time dev sold 283.6) | SL | 0.42x | $0.00 | -0.00 | $100.00 | 1/4 Kelly (W 0.50, b 0.90) / rug |
| 4 | D9izogzK | 0.99 | creator sells 283.6 s -> we exit 189.1 s (this time dev sold 45.2) | TP | 1.90x | $0.00 | +0.00 | $100.00 | 1/4 Kelly (W 0.33, b 1.14) / rug |
| 5 | HFZ8ghmq | 0.50 | creator sells - s -> we exit - s (this time dev sold 113.6) | SL | 0.37x | $1.52 | -0.96 | $99.04 | 1/4 Kelly (W 0.50, b 1.14) / rug |
| 6 | 5zGmAzrG | 0.50 | creator sells 113.6 s -> we exit 75.7 s (this time dev sold 53.2) | TP | 1.90x | $0.00 | +0.00 | $99.04 | 1/4 Kelly (W 0.40, b 1.22) / rug |
| 7 | BzJPTAFe | 0.37 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $2.25 | -2.25 | $96.79 | 1/4 Kelly (W 0.50, b 1.22) / quiet |



---

<!-- source: reports\intel\sim\sim_report.md -->

# Paper-trading simulation (live, NO real buy) — 0 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|



---

<!-- source: reports\intel\onchain\curve_state.md -->

# Bonding-curve state NOW of 11272 stored coins (getMultipleAccounts: 113 calls, 200 coins in failed calls)

State counts: {"ALIVE": 608, "DEAD": 8611, "GRADUATED": 191, "NON_SOL_QUOTE": 1631, "RPC_FAILED": 200, "UP_NOW": 31}

Multiple NOW vs launch price (not graduated): < 1x 3544, 1-2x 4815, 2-5x 508, 5-10x 177, >= 10x 206 (median 1.00x)

GRADUATED = the curve completed (moved to PumpSwap: the big risers). NOW is not the ATH.


---

<!-- source: reports\intel\dq\latest.md -->

# Pipeline data-quality audit (program `dq`, run at 1796034151557)

| stage | check | result | measured |
|---|---|---|---|
| 1 gRPC | capture process running (exactly 1) | PASS | 1 capture process(es) |
| 1 gRPC | stream alive (last minute line < 3 min old) | PASS | last line 58 s ago (capture_detect24_stdout.txt) |
| 1 gRPC | stream lag now <= 30 s | PASS | lag 2 s |
| 1 gRPC | protobuf decode errors = 0 | PASS | 0 |
| 1 gRPC | unrecovered slot gaps (meta/gaps.tsv) | FAIL | 1 gap rows |
| 1 DuckDB | staging files older than 1 closed hour (not loaded) | FAIL | 1 ["funder_queue/498896"] |
| 1 DuckDB | duckload LOAD FAILED in 24 h | WARN | 14 (files are kept, never lost) |
| 1 DuckDB | staging rows with more columns than the header | FAIL | 11001 rows |
| 1 DuckDB | duplicates launches (natural key, loaded table) | PASS | 0 of 12178 rows |
| 1 DuckDB | duplicates funding_pos_v2 (natural key, loaded table) | PASS | 0 of 5819 rows |
| 1 DuckDB | duplicates transfers_neg_v2 (natural key, loaded table) | PASS | 0 of 1856 rows |
| 1 DuckDB | duplicates scores (natural key, loaded table) | PASS | 0 of 761 rows |
| 1 DuckDB | duplicates trades (natural key, loaded table) | PASS | 0 of 159203 rows |
| 1 DuckDB | duplicates family_links (natural key, loaded table) | PASS | 0 of 1617 rows |
| 1 DuckDB | duplicates coin_outcome (natural key, loaded table) | PASS | 0 of 1168 rows |
| 1 DuckDB | duplicates funder_queue (natural key, loaded table) | PASS | 0 of 39047 rows |
| 1 DuckDB | duplicates transfers_sample (natural key, loaded table) | PASS | 0 of 2016 rows |
| 1 DuckDB | funding_pos_v2 invalid lamports / address / time (keep rows) | PASS | lamports 0 address 0 keep-time 0 |
| 1 DuckDB | rule-dropped fundings without time (rows before the 30 Nov 15:15 fix) | WARN | 4010 |
| 1->2 hand-over | queued funders (24 h) traced by ftrace | WARN | 4860/51638 = 0.09; median wait 1505 s (G4 target: completion >= arrival) |
| 2 ftrace | identical duplicate history rows | PASS | 0 |
| 2 ftrace | provider errors < 1 % of traces (they are retried, never 'none') | PASS | 0/6129; states {"BUSY": 393, "BUSY_LIMITED": 692, "COMPLETE": 1332, "OK": 3280, "PARTIAL": 427, "RECHECK": 5} |
| 2 ftrace | OPEN coins overdue for recheck (> 1 h past the 2 h point) | WARN | 5 overdue of 5 open, 99 coins |
| 2->3 ML | positive rows (keep) unique per funding | WARN | 1303 rows, 579 unique fundings (several coins per funding collapse to one row) |
| 2->3 ML | negatives whose recipient DID create within 1 h (must be removed as negatives) | WARN | 10 of 1935 (mltrain drops them: check) |
| 2->3 ML | same transfer positive AND (kept) negative in training | PASS | 0 |
| 3 ML | latest model gate | FAIL | verdict: not run |

FAIL 4 / WARN 6 (WARN = measured, needs attention, not a data error)


---

<!-- source: reports\intel\goals\baseline.md -->

# Goals G1-G10 — measured 2026-11-30 (run at 1796019561422, program `goals`)

All numbers from stored real data; day = local (UTC+7) 2026-11-30.

| # | Metric | Now | Target | Status |
|---|---|---|---|---|
| G1 | clean data | OPEN history coins 13/16; duplicate funding_pos_v2 rows 2635; known bugs K1-K15 open (S1-S6); rerun hash not measured | 0 bugs, 0 dup, 100 % OPEN rechecked | NOT MET |
| G2 | creator fundings KEEP/HOLD (finished capture runs today, summed) | 850/4452 = 0.191 [95 % CI 0.180, 0.203] (above_max 102, active_recipient 174, below_min 3187, busy_sender 98, keep 850, program_flow 10, return_flow 31) | ≥ 0.70 | NOT MET |
| G3 | CREATEs today whose creator had a profile at birth (own earlier launch in store or family link) | 5597/8751 = 0.640 [95 % CI 0.629, 0.650] (own 5008, family 1253) | ≥ 0.60 | MET (1 day) |
| G4 | traced funders/min vs arriving/min | traced 33.2 vs arriving 96.3; oldest queue age not logged yet | traced ≥ arriving (priority items); oldest < 10 min | NOT MET |
| G5 | WATCH recipients that create ≤ 60 min (all stored days) | WATCH 0/116 = 0.000 [95 % CI 0.000, 0.032]; base 8/905 = 0.009 [95 % CI 0.004, 0.017] (base UB 0.017) | LB ≥ 0.30 and ≥ 3 × base | NOT MET |
| G6 | bad share of SKIP-family coins | not measurable yet (no SKIP verdict exists before S4) | LB > base UB | - |
| G7 | p_create precision top 100 (newest 30 % test, prior-corrected) | TEST (newest 30 %): 216 positives; AUC 0.719; log-loss 0.0364 vs constant prior 0.0404 (+9.9 %); top-10: 10 positives, prior-corrected precision 1.000; top-100: 87 positives, prior-corrected precision 0.063;  | ≥ 0.20 and beats champion | NOT MET (no champion/challenger yet) |
| G8 | realistic good rate of WATCH-family coins | not measurable yet (no realistic 'good' label before S8; 30 Nov peek: ATH ≥ 2x 11/205, ATH-only label) | LB > base UB (≥ 100 good coins) | - |
| G9 | gRPC lag (per-minute samples today) | n 368 p50 3 s, p95 222 s, max 731 s; reader queue max 57; RAM lookup not measured | p95 ≤ 5 s; lookup < 1 ms | NOT MET |
| G10 | best named segment precision | not measurable yet (segments defined in S9) | ≥ 0.90 with n and CI | - |


---

<!-- source: reports\intel\profiles\creator_profiles.md -->

# creator profiles (2692 creators, 9534 creates, 227 labelled coins; p0 rug 0.599, p0 moon 0.009)

| launches in 24 h | creators | creates |
|---|---|---|
| 1 | 1776 | 1776 |
| 2 | 298 | 596 |
| 3-4 | 240 | 819 |
| 5-9 | 177 | 1153 |
| 10-49 | 166 | 3325 |
| 50+ | 19 | 1848 |

serial_deployer = launches_24h >= 3.
