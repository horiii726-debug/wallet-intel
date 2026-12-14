# guard2: learned position guard + the dev's own history (entry: after every block-0 trade)

Inputs switched off for this run (A/B): pre_

Coins: 10259 learn (308595 trades used of 308595), 3715 limits, 6857 test (newest, used once). Sell fills 1 slot later, fee 1 % per side, max hold 600 s.

Per-trade model "no 25 % upside left": 
AUC learn 0.776, limits 0.652, test 0.628 (gap learn − test = memorising check).

Loss (log-loss per trade, lower is better): learn 0.5551 vs no-model 0.6909; test 0.6820 vs no-model 0.6880 (0.9 % better than guessing the base rate on test).

Limits from the middle coins: sell when P > 0.5 for 1 trades in a row.

Share sold at the first signal: 100 % (the rest is held under a 30 % trailing stop).

Early phase: for the first 3 s a 20 % trailing stop sells everything (0 s = off).

Dev-pattern rule (owner): sell when P(looks like this dev's rugs) > 0.5 for 2 trades; early phase 20 s at 10 %; moonshot mode from 1.5x.


## all test coins: 6857 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.9 % ± 4.7 | -32.4 % | 23 % | -85 % (2096) | +22 % (781) | +170 % (184) | +946 % (71) | +182 % (87) |
| trailing stop | -0.8 % ± 1.2 | -7.4 % | 31 % | -15 % (2096) | +23 % (781) | +39 % (184) | +63 % (71) | +71 % (87) |
| guard2 | -1.8 % ± 2.0 | -2.6 % | 33 % | -46 % (2096) | +36 % (781) | +145 % (184) | +194 % (71) | +22 % (87) |
| guard2 best (moonshot mode, partial sell) | -1.4 % ± 1.8 | -8.1 % | 30 % | -36 % (2096) | +29 % (781) | +121 % (184) | +197 % (71) | +32 % (87) |
| dev-pattern rule (owner) | -0.7 % ± 1.3 | -7.6 % | 31 % | -16 % (2096) | +22 % (781) | +41 % (184) | +61 % (71) | +96 % (87) |

## ML-2 buys: pre-launch P(rug) < 0.3: 4779 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.8 % ± 5.3 | -24.9 % | 21 % | -84 % (1120) | +14 % (546) | +123 % (119) | +973 % (46) | +197 % (82) |
| trailing stop | -0.3 % ± 1.5 | -5.6 % | 29 % | -16 % (1120) | +24 % (546) | +32 % (119) | +86 % (46) | +75 % (82) |
| guard2 | -0.6 % ± 2.2 | -2.0 % | 32 % | -43 % (1120) | +32 % (546) | +136 % (119) | +184 % (46) | +25 % (82) |
| guard2 best (moonshot mode, partial sell) | -0.1 % ± 2.1 | -4.9 % | 29 % | -34 % (1120) | +26 % (546) | +128 % (119) | +229 % (46) | +35 % (82) |
| dev-pattern rule (owner) | -0.2 % ± 1.6 | -5.8 % | 29 % | -17 % (1120) | +22 % (546) | +36 % (119) | +84 % (46) | +101 % (82) |

## ML-2 buys: P(rug) < 0.3 and P(rise) in top 30 %: 861 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -18.7 % ± 7.9 | -34.9 % | 14 % | -85 % (159) | -0 % (137) | +68 % (26) | +1000 % (3) | +252 % (13) |
| trailing stop | -3.1 % ± 2.8 | -8.3 % | 28 % | -16 % (159) | +18 % (137) | +14 % (26) | +170 % (3) | +54 % (13) |
| guard2 | -3.7 % ± 4.1 | -2.5 % | 32 % | -41 % (159) | +31 % (137) | +27 % (26) | +41 % (3) | +64 % (13) |
| guard2 best (moonshot mode, partial sell) | -3.6 % ± 3.9 | -8.3 % | 28 % | -32 % (159) | +22 % (137) | +59 % (26) | +60 % (3) | +114 % (13) |
| dev-pattern rule (owner) | -3.5 % ± 2.8 | -8.3 % | 28 % | -16 % (159) | +18 % (137) | +14 % (26) | +170 % (3) | +54 % (13) |

## Bet size (Kelly), rule "guard2 best", half Kelly, bankroll starts at 1

| Coins bought | Kelly share (from limits coins) | test: final bankroll | test: worst drop from a high |
|---|--:|--:|--:|
| every coin (6857 test coins) | 3 % | 0.155x | 97.9 % |
| ML-2 buys: P(rug) < 0.3 (4779 test coins) | 2 % | 0.853x | 73.8 % |

Inputs ranked by how much the test AUC drops when that input is scrambled:

- liq: −0.020
- dev_sold_sol: −0.015
- linked_sold_sol: −0.015
- dt_s: −0.012
- ln_x0: −0.011
- knn_p_rise: −0.007
- ln_x_peak: −0.006
- kal_vel_sd: −0.006
- buy_int_fast: −0.005
- h_n: −0.004
- net_sol_15s: −0.004
- v2: −0.004
- vs_dev_rise_path: −0.003
- is_buy: −0.002
- buy_sol_5s: −0.002
