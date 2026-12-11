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
