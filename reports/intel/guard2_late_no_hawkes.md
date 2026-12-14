# guard2: learned position guard + the dev's own history (entry: after every block-0 trade)

Inputs switched off for this run (A/B): hawkes,buy_int,sell_int

Coins: 10259 learn (308595 trades used of 308595), 3715 limits, 6857 test (newest, used once). Sell fills 1 slot later, fee 1 % per side, max hold 600 s.

Per-trade model "no 25 % upside left": 
AUC learn 0.782, limits 0.652, test 0.626 (gap learn − test = memorising check).

Loss (log-loss per trade, lower is better): learn 0.5520 vs no-model 0.6909; test 0.6779 vs no-model 0.6880 (1.5 % better than guessing the base rate on test).

Limits from the middle coins: sell when P > 0.5 for 2 trades in a row.

Share sold at the first signal: 100 % (the rest is held under a 30 % trailing stop).

Early phase: for the first 5 s a 20 % trailing stop sells everything (0 s = off).

Dev-pattern rule (owner): sell when P(looks like this dev's rugs) > 0.5 for 2 trades; early phase 20 s at 10 %; moonshot mode from 1.5x.


## all test coins: 6857 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.9 % ± 4.7 | -32.4 % | 23 % | -85 % (2096) | +22 % (781) | +170 % (184) | +946 % (71) | +182 % (87) |
| trailing stop | -0.8 % ± 1.2 | -7.4 % | 31 % | -15 % (2096) | +23 % (781) | +39 % (184) | +63 % (71) | +71 % (87) |
| guard2 | -0.6 % ± 2.6 | -5.8 % | 31 % | -66 % (2096) | +48 % (781) | +228 % (184) | +387 % (71) | +21 % (87) |
| guard2 best (moonshot mode, partial sell) | -1.2 % ± 2.0 | -11.1 % | 27 % | -36 % (2096) | +27 % (781) | +135 % (184) | +251 % (71) | +39 % (87) |
| dev-pattern rule (owner) | -0.7 % ± 1.3 | -7.6 % | 31 % | -16 % (2096) | +22 % (781) | +41 % (184) | +61 % (71) | +96 % (87) |

## ML-2 buys: pre-launch P(rug) < 0.3: 4779 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.8 % ± 5.3 | -24.9 % | 21 % | -84 % (1120) | +14 % (546) | +123 % (119) | +973 % (46) | +197 % (82) |
| trailing stop | -0.3 % ± 1.5 | -5.6 % | 29 % | -16 % (1120) | +24 % (546) | +32 % (119) | +86 % (46) | +75 % (82) |
| guard2 | +0.4 % ± 2.9 | -2.7 % | 31 % | -61 % (1120) | +41 % (546) | +196 % (119) | +372 % (46) | +26 % (82) |
| guard2 best (moonshot mode, partial sell) | +0.5 % ± 2.3 | -7.7 % | 27 % | -33 % (1120) | +26 % (546) | +140 % (119) | +270 % (46) | +44 % (82) |
| dev-pattern rule (owner) | -0.2 % ± 1.6 | -5.8 % | 29 % | -17 % (1120) | +22 % (546) | +36 % (119) | +84 % (46) | +101 % (82) |

## ML-2 buys: P(rug) < 0.3 and P(rise) in top 30 %: 861 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -18.7 % ± 7.9 | -34.9 % | 14 % | -85 % (159) | -0 % (137) | +68 % (26) | +1000 % (3) | +252 % (13) |
| trailing stop | -3.1 % ± 2.8 | -8.3 % | 28 % | -16 % (159) | +18 % (137) | +14 % (26) | +170 % (3) | +54 % (13) |
| guard2 | -3.6 % ± 5.5 | -5.7 % | 33 % | -62 % (159) | +35 % (137) | +139 % (26) | +231 % (3) | +34 % (13) |
| guard2 best (moonshot mode, partial sell) | -2.5 % ± 4.4 | -10.7 % | 26 % | -31 % (159) | +26 % (137) | +100 % (26) | +231 % (3) | +83 % (13) |
| dev-pattern rule (owner) | -3.5 % ± 2.8 | -8.3 % | 28 % | -16 % (159) | +18 % (137) | +14 % (26) | +170 % (3) | +54 % (13) |

## Bet size (Kelly), rule "guard2 best", half Kelly, bankroll starts at 1

| Coins bought | Kelly share (from limits coins) | test: final bankroll | test: worst drop from a high |
|---|--:|--:|--:|
| every coin (6857 test coins) | 2 % | 0.357x | 92.5 % |
| ML-2 buys: P(rug) < 0.3 (4779 test coins) | 3 % | 1.019x | 84.3 % |

Inputs ranked by how much the test AUC drops when that input is scrambled:

- liq: −0.018
- dev_sold_sol: −0.015
- dt_s: −0.012
- linked_sold_sol: −0.011
- kal_vel_sd: −0.010
- buy_sol_5s: −0.006
- ln_x0: −0.006
- ln_x_peak: −0.005
- pre_rug: −0.005
- net_sol_15s: −0.005
- knn_p_rise: −0.003
- v2: −0.003
- is_buy: −0.003
- h_good_share: −0.003
- vs_dev_rise_path: −0.003
