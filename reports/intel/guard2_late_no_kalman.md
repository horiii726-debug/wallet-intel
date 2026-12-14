# guard2: learned position guard + the dev's own history (entry: after every block-0 trade)

Inputs switched off for this run (A/B): kal_

Coins: 10259 learn (308595 trades used of 308595), 3715 limits, 6857 test (newest, used once). Sell fills 1 slot later, fee 1 % per side, max hold 600 s.

Per-trade model "no 25 % upside left": 
AUC learn 0.781, limits 0.648, test 0.624 (gap learn − test = memorising check).

Loss (log-loss per trade, lower is better): learn 0.5520 vs no-model 0.6909; test 0.6749 vs no-model 0.6880 (1.9 % better than guessing the base rate on test).

Limits from the middle coins: sell when P > 0.5 for 1 trades in a row.

Share sold at the first signal: 100 % (the rest is held under a 30 % trailing stop).

Early phase: for the first 5 s a 20 % trailing stop sells everything (0 s = off).

Dev-pattern rule (owner): sell when P(looks like this dev's rugs) > 0.5 for 2 trades; early phase 20 s at 10 %; moonshot mode from 1.5x.


## all test coins: 6857 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.9 % ± 4.7 | -32.4 % | 23 % | -85 % (2096) | +22 % (781) | +170 % (184) | +946 % (71) | +182 % (87) |
| trailing stop | -0.8 % ± 1.2 | -7.4 % | 31 % | -15 % (2096) | +23 % (781) | +39 % (184) | +63 % (71) | +71 % (87) |
| guard2 | -1.5 % ± 2.0 | -2.6 % | 33 % | -49 % (2096) | +41 % (781) | +155 % (184) | +202 % (71) | +21 % (87) |
| guard2 best (moonshot mode, partial sell) | -1.3 % ± 1.7 | -8.5 % | 28 % | -30 % (2096) | +29 % (781) | +105 % (184) | +171 % (71) | +36 % (87) |
| dev-pattern rule (owner) | -0.7 % ± 1.3 | -7.6 % | 31 % | -16 % (2096) | +22 % (781) | +41 % (184) | +61 % (71) | +96 % (87) |

## ML-2 buys: pre-launch P(rug) < 0.3: 4779 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.8 % ± 5.3 | -24.9 % | 21 % | -84 % (1120) | +14 % (546) | +123 % (119) | +973 % (46) | +197 % (82) |
| trailing stop | -0.3 % ± 1.5 | -5.6 % | 29 % | -16 % (1120) | +24 % (546) | +32 % (119) | +86 % (46) | +75 % (82) |
| guard2 | -0.4 % ± 2.3 | -2.0 % | 31 % | -47 % (1120) | +37 % (546) | +141 % (119) | +196 % (46) | +25 % (82) |
| guard2 best (moonshot mode, partial sell) | +0.1 % ± 2.0 | -5.8 % | 28 % | -30 % (1120) | +27 % (546) | +104 % (119) | +204 % (46) | +40 % (82) |
| dev-pattern rule (owner) | -0.2 % ± 1.6 | -5.8 % | 29 % | -17 % (1120) | +22 % (546) | +36 % (119) | +84 % (46) | +101 % (82) |

## ML-2 buys: P(rug) < 0.3 and P(rise) in top 30 %: 861 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -18.7 % ± 7.9 | -34.9 % | 14 % | -85 % (159) | -0 % (137) | +68 % (26) | +1000 % (3) | +252 % (13) |
| trailing stop | -3.1 % ± 2.8 | -8.3 % | 28 % | -16 % (159) | +18 % (137) | +14 % (26) | +170 % (3) | +54 % (13) |
| guard2 | -2.6 % ± 4.4 | -2.6 % | 32 % | -48 % (159) | +39 % (137) | +31 % (26) | +190 % (3) | +45 % (13) |
| guard2 best (moonshot mode, partial sell) | -2.8 % ± 3.8 | -9.4 % | 26 % | -31 % (159) | +28 % (137) | +46 % (26) | +190 % (3) | +102 % (13) |
| dev-pattern rule (owner) | -3.5 % ± 2.8 | -8.3 % | 28 % | -16 % (159) | +18 % (137) | +14 % (26) | +170 % (3) | +54 % (13) |

## Bet size (Kelly), rule "guard2 best", half Kelly, bankroll starts at 1

| Coins bought | Kelly share (from limits coins) | test: final bankroll | test: worst drop from a high |
|---|--:|--:|--:|
| every coin (6857 test coins) | 3 % | 0.188x | 97.0 % |
| ML-2 buys: P(rug) < 0.3 (4779 test coins) | 4 % | 0.716x | 90.9 % |

Inputs ranked by how much the test AUC drops when that input is scrambled:

- liq: −0.016
- dev_sold_sol: −0.014
- dt_s: −0.012
- buy_int_fast: −0.008
- linked_sold_sol: −0.007
- pre_rug: −0.007
- ln_x_peak: −0.006
- h_top_share: −0.006
- ln_x0: −0.005
- h_n: −0.005
- knn_p_rise: −0.005
- net_sol_15s: −0.004
- v2: −0.003
- hawkes_fast: −0.003
- pre_rise: −0.003
