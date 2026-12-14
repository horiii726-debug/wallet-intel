# guard2: learned position guard + the dev's own history (entry: after every block-0 trade)

Inputs switched off for this run (A/B): pre_

Coins: 10259 learn (308595 trades used of 308595), 3715 limits, 6857 test (newest, used once). Sell fills 1 slot later, fee 1 % per side, max hold 600 s.

Per-trade model "no 25 % upside left": 
AUC learn 0.779, limits 0.655, test 0.630 (gap learn − test = memorising check).

Loss (log-loss per trade, lower is better): learn 0.5522 vs no-model 0.6909; test 0.6790 vs no-model 0.6880 (1.3 % better than guessing the base rate on test).

Limits from the middle coins: sell when P > 0.6 for 1 trades in a row.

Share sold at the first signal: 100 % (the rest is held under a 30 % trailing stop).

Early phase: for the first 5 s a 20 % trailing stop sells everything (0 s = off).

Dev-pattern rule (owner): sell when P(looks like this dev's rugs) > 0.5 for 2 trades; early phase 20 s at 10 %; moonshot mode from 1.5x.


## all test coins: 6857 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.9 % ± 4.7 | -32.4 % | 23 % | -85 % (2096) | +22 % (781) | +170 % (184) | +946 % (71) | +182 % (87) |
| trailing stop | -0.8 % ± 1.2 | -7.4 % | 31 % | -15 % (2096) | +23 % (781) | +39 % (184) | +63 % (71) | +71 % (87) |
| guard2 | -0.7 % ± 3.2 | -6.0 % | 30 % | -67 % (2096) | +38 % (781) | +230 % (184) | +538 % (71) | +13 % (87) |
| guard2 best (moonshot mode, partial sell) | -0.9 % ± 2.7 | -11.1 % | 26 % | -36 % (2096) | +23 % (781) | +132 % (184) | +386 % (71) | +35 % (87) |
| dev-pattern rule (owner) | -0.7 % ± 1.3 | -7.6 % | 31 % | -16 % (2096) | +22 % (781) | +41 % (184) | +61 % (71) | +96 % (87) |

## ML-2 buys: pre-launch P(rug) < 0.3: 4779 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.8 % ± 5.3 | -24.9 % | 21 % | -84 % (1120) | +14 % (546) | +123 % (119) | +973 % (46) | +197 % (82) |
| trailing stop | -0.3 % ± 1.5 | -5.6 % | 29 % | -16 % (1120) | +24 % (546) | +32 % (119) | +86 % (46) | +75 % (82) |
| guard2 | +0.8 % ± 3.9 | -2.7 % | 29 % | -61 % (1120) | +34 % (546) | +169 % (119) | +615 % (46) | +18 % (82) |
| guard2 best (moonshot mode, partial sell) | +1.6 % ± 3.6 | -7.6 % | 26 % | -34 % (1120) | +22 % (546) | +116 % (119) | +522 % (46) | +39 % (82) |
| dev-pattern rule (owner) | -0.2 % ± 1.6 | -5.8 % | 29 % | -17 % (1120) | +22 % (546) | +36 % (119) | +84 % (46) | +101 % (82) |

## RAM gate: pre-launch score in top 50 %: 3535 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -0.8 % ± 8.1 | -46.2 % | 27 % | -85 % (1343) | +33 % (440) | +224 % (87) | +1033 % (49) | +126 % (40) |
| trailing stop | +0.3 % ± 1.9 | -9.2 % | 35 % | -15 % (1343) | +24 % (440) | +45 % (87) | +75 % (49) | +71 % (40) |
| guard2 | +1.6 % ± 5.6 | -19.2 % | 33 % | -70 % (1343) | +45 % (440) | +310 % (87) | +612 % (49) | +6 % (40) |
| guard2 best (moonshot mode, partial sell) | +0.9 % ± 4.8 | -18.2 % | 29 % | -37 % (1343) | +25 % (440) | +151 % (87) | +485 % (49) | +24 % (40) |
| dev-pattern rule (owner) | -0.0 % ± 1.9 | -9.3 % | 35 % | -15 % (1343) | +22 % (440) | +48 % (87) | +75 % (49) | +71 % (40) |

## ML-2 buys: P(rug) < 0.3 and P(rise) in top 30 %: 1004 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.1 % ± 11.8 | -44.1 % | 25 % | -86 % (299) | +27 % (169) | +202 % (23) | +703 % (16) | +165 % (22) |
| trailing stop | +1.9 % ± 4.3 | -9.4 % | 35 % | -18 % (299) | +25 % (169) | +13 % (23) | +159 % (16) | +69 % (22) |
| guard2 | +1.3 % ± 8.0 | -12.5 % | 33 % | -74 % (299) | +47 % (169) | +230 % (23) | +498 % (16) | +44 % (22) |
| guard2 best (moonshot mode, partial sell) | +0.1 % ± 6.4 | -18.1 % | 29 % | -38 % (299) | +27 % (169) | +56 % (23) | +434 % (16) | +38 % (22) |
| dev-pattern rule (owner) | +0.5 % ± 4.3 | -9.9 % | 34 % | -19 % (299) | +20 % (169) | +13 % (23) | +159 % (16) | +69 % (22) |

## Bet size (Kelly), rule "guard2 best", half Kelly, bankroll starts at 1

| Coins bought | Kelly share (from limits coins) | test: final bankroll | test: worst drop from a high |
|---|--:|--:|--:|
| every coin (6857 test coins) | 3 % | 0.167x | 99.3 % |
| ML-2 buys: P(rug) < 0.3 (4779 test coins) | 4 % | 1.441x | 96.8 % |

Inputs ranked by how much the test AUC drops when that input is scrambled:

- imm_p_flat: −0.022
- liq: −0.019
- h_n: −0.017
- dt_s: −0.014
- dev_sold_sol: −0.010
- net_sol_15s: −0.008
- knn_p_rise: −0.006
- h_good_share: −0.005
- vs_dev_rise_path: −0.005
- s_to_dev_top_peak: −0.004
- net_sol_5s: −0.003
- linked_sold_sol: −0.003
- ln_x_peak: −0.003
- buy_sol_5s: −0.003
- buy_int_fast: −0.003
