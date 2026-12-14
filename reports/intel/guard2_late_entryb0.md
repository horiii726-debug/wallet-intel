# guard2: learned position guard + the dev's own history (entry: after every block-0 trade)

Inputs switched off for this run (A/B): none

Coins: 10259 learn (308595 trades used of 308595), 3715 limits, 6857 test (newest, used once). Sell fills 1 slot later, fee 1 % per side, max hold 600 s.

Per-trade model "no 25 % upside left": AUC learn 0.790, limits 0.663, test 0.619 (gap learn − test = memorising check).

Loss (log-loss per trade, lower is better): learn 0.5423 vs no-model 0.6909; test 0.7005 vs no-model 0.6880 (-1.8 % better than guessing the base rate on test).

Limits from the middle coins: sell when P > 0.5 for 1 trades in a row.

Share sold at the first signal: 100 % (the rest is held under a 30 % trailing stop).

Early phase: for the first 3 s a 20 % trailing stop sells everything (0 s = off).

Dev-pattern rule (owner): sell when P(looks like this dev's rugs) > 0.5 for 2 trades; early phase 20 s at 10 %; moonshot mode from 1.5x.


## all test coins: 6857 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.9 % ± 4.7 | -32.4 % | 23 % | -85 % (2096) | +22 % (781) | +170 % (184) | +946 % (71) | +182 % (87) |
| trailing stop | -0.8 % ± 1.2 | -7.4 % | 31 % | -15 % (2096) | +23 % (781) | +39 % (184) | +63 % (71) | +71 % (87) |
| guard2 | -1.3 % ± 2.0 | -2.6 % | 33 % | -46 % (2096) | +37 % (781) | +140 % (184) | +204 % (71) | +27 % (87) |
| guard2 best (moonshot mode, partial sell) | -1.2 % ± 1.9 | -8.1 % | 29 % | -36 % (2096) | +31 % (781) | +115 % (184) | +203 % (71) | +32 % (87) |
| dev-pattern rule (owner) | -0.7 % ± 1.3 | -7.6 % | 31 % | -16 % (2096) | +22 % (781) | +41 % (184) | +61 % (71) | +96 % (87) |

## ML-2 buys: pre-launch P(rug) < 0.3: 3008 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -9.9 % ± 4.1 | -15.3 % | 14 % | -83 % (396) | -10 % (364) | +52 % (76) | +545 % (18) | +283 % (63) |
| trailing stop | -0.7 % ± 1.7 | -4.6 % | 25 % | -15 % (396) | +22 % (364) | +42 % (76) | +37 % (18) | +98 % (63) |
| guard2 | -2.0 % ± 1.8 | -2.0 % | 28 % | -28 % (396) | +15 % (364) | +36 % (76) | +100 % (18) | +30 % (63) |
| guard2 best (moonshot mode, partial sell) | -1.6 % ± 2.0 | -2.7 % | 26 % | -30 % (396) | +20 % (364) | +90 % (76) | +96 % (18) | +39 % (63) |
| dev-pattern rule (owner) | -0.7 % ± 1.9 | -4.6 % | 25 % | -17 % (396) | +19 % (364) | +44 % (76) | +31 % (18) | +131 % (63) |

## ML-2 buys: P(rug) < 0.3 and P(rise) in top 30 %: 985 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -9.9 % ± 6.8 | -32.0 % | 14 % | -78 % (99) | -16 % (207) | +34 % (38) | +142 % (4) | +298 % (41) |
| trailing stop | +1.3 % ± 3.8 | -8.1 % | 29 % | -16 % (99) | +22 % (207) | +9 % (38) | +18 % (4) | +116 % (41) |
| guard2 | -2.3 % ± 3.4 | -2.0 % | 29 % | -30 % (99) | +15 % (207) | +22 % (38) | +70 % (4) | +49 % (41) |
| guard2 best (moonshot mode, partial sell) | -0.2 % ± 3.8 | -7.2 % | 29 % | -24 % (99) | +18 % (207) | +65 % (38) | +69 % (4) | +64 % (41) |
| dev-pattern rule (owner) | +1.5 % ± 4.5 | -8.1 % | 28 % | -18 % (99) | +18 % (207) | +13 % (38) | +18 % (4) | +154 % (41) |

## Bet size (Kelly), rule "guard2 best", half Kelly, bankroll starts at 1

| Coins bought | Kelly share (from limits coins) | test: final bankroll | test: worst drop from a high |
|---|--:|--:|--:|
| every coin (6857 test coins) | 3 % | 0.190x | 97.7 % |
| ML-2 buys: P(rug) < 0.3 (3008 test coins) | 14 % | 0.005x | 100.0 % |

Inputs ranked by how much the test AUC drops when that input is scrambled:

- dt_s: −0.012
- dev_sold_sol: −0.011
- liq: −0.010
- pre_rug: −0.010
- linked_sold_sol: −0.009
- kal_vel_sd: −0.006
- ln_x: −0.006
- net_sol_15s: −0.005
- h_n: −0.005
- v2: −0.005
- buy_int_fast: −0.005
- knn_p_rise: −0.004
- ln_x0: −0.004
- ln_x_peak: −0.003
- trades_15s: −0.002
