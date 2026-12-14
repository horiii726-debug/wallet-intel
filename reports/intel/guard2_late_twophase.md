# guard2: learned position guard + the dev's own history (entry: after every block-0 trade)

Inputs switched off for this run (A/B): none

Coins: 10259 learn (308595 trades used of 308595), 3715 limits, 6857 test (newest, used once). Sell fills 1 slot later, fee 1 % per side, max hold 600 s.

Per-trade model "no 25 % upside left": AUC learn 0.780, limits 0.644, test 0.626 (gap learn − test = memorising check).

Loss (log-loss per trade, lower is better): learn 0.5522 vs no-model 0.6909; test 0.6763 vs no-model 0.6880 (1.7 % better than guessing the base rate on test).

Limits from the middle coins: sell when P > 0.5 for 2 trades in a row.

Share sold at the first signal: 100 % (the rest is held under a 30 % trailing stop).

Early phase: for the first 5 s a 20 % trailing stop sells everything (0 s = off).


## all test coins: 6857 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.9 % ± 4.7 | -32.4 % | 23 % | -85 % (2096) | +22 % (781) | +170 % (184) | +946 % (71) | +182 % (87) |
| trailing stop | -0.8 % ± 1.2 | -7.4 % | 31 % | -15 % (2096) | +23 % (781) | +39 % (184) | +63 % (71) | +71 % (87) |
| guard2 | -0.7 % ± 2.5 | -5.1 % | 32 % | -65 % (2096) | +51 % (781) | +221 % (184) | +327 % (71) | +20 % (87) |
| guard2 best (moonshot mode, partial sell) | -1.2 % ± 1.9 | -10.9 % | 28 % | -35 % (2096) | +30 % (781) | +125 % (184) | +228 % (71) | +34 % (87) |

## ML-2 buys: pre-launch P(rug) < 0.3: 4779 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -4.8 % ± 5.3 | -24.9 % | 21 % | -84 % (1120) | +14 % (546) | +123 % (119) | +973 % (46) | +197 % (82) |
| trailing stop | -0.3 % ± 1.5 | -5.6 % | 29 % | -16 % (1120) | +24 % (546) | +32 % (119) | +86 % (46) | +75 % (82) |
| guard2 | +0.1 % ± 2.8 | -2.7 % | 31 % | -61 % (1120) | +42 % (546) | +196 % (119) | +334 % (46) | +19 % (82) |
| guard2 best (moonshot mode, partial sell) | +0.3 % ± 2.3 | -7.9 % | 27 % | -33 % (1120) | +26 % (546) | +133 % (119) | +274 % (46) | +34 % (82) |

## ML-2 buys: P(rug) < 0.3 and P(rise) in top 30 %: 861 coins

| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | -18.7 % ± 7.9 | -34.9 % | 14 % | -85 % (159) | -0 % (137) | +68 % (26) | +1000 % (3) | +252 % (13) |
| trailing stop | -3.1 % ± 2.8 | -8.3 % | 28 % | -16 % (159) | +18 % (137) | +14 % (26) | +170 % (3) | +54 % (13) |
| guard2 | -2.8 % ± 5.2 | -4.6 % | 34 % | -59 % (159) | +38 % (137) | +125 % (26) | +262 % (3) | +10 % (13) |
| guard2 best (moonshot mode, partial sell) | -3.0 % ± 4.2 | -10.7 % | 26 % | -32 % (159) | +29 % (137) | +76 % (26) | +262 % (3) | +56 % (13) |

## Bet size (Kelly), rule "guard2 best", half Kelly, bankroll starts at 1

| Coins bought | Kelly share (from limits coins) | test: final bankroll | test: worst drop from a high |
|---|--:|--:|--:|
| every coin (6857 test coins) | 3 % | 0.175x | 98.5 % |
| ML-2 buys: P(rug) < 0.3 (4779 test coins) | 4 % | 0.716x | 95.1 % |

Inputs ranked by how much the test AUC drops when that input is scrambled:

- dev_sold_sol: −0.013
- liq: −0.011
- dt_s: −0.011
- ln_x0: −0.009
- linked_sold_sol: −0.008
- pre_rug: −0.007
- h_n: −0.005
- s_to_dev_top_peak: −0.005
- kal_vel_sd: −0.005
- buy_int_fast: −0.005
- h_top_share: −0.004
- ln_x_peak: −0.004
- v2: −0.004
- h_good_share: −0.003
- pre_rise: −0.003
