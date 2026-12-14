# Position guard replay, entry = the dev's block-0 price (optimistic) (newest 30 % of coins, never used for learning or settings)

Coin bands (rug, 5x, 10x+) are measured from the dev's price, as in every other report.

Coins: 10259 learn, 3715 settings, 6857 test. Buy at block-0 price, sell fills 1 slot after the decision, fee 1 % per side, max hold 600 s.

Settings from validation: guard alpha 0.4 limit 0 confirmations 5; trailing stop 10 %; 10-s check sells below 1.2x.

Guard + moonshot mode: alpha 0.4 limit 0.5 confirmations 5; moonshot mode from 3x, then sell only 45 % below the peak.

| Exit rule | coins | mean return ± 95 % | median | win | mean on rugs | mean on ≥5x coins | ≥5x coins sold at ≥3x |
|---|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | 6857 | -0.8 % ± 4.8 | -22.9 % | 24 % | -84.6 % | +440.9 % | 52 % |
| 10-s check | 6857 | -0.4 % ± 4.2 | -14.3 % | 25 % | -51.3 % | +302.4 % | 35 % |
| trailing stop | 6857 | +3.9 % ± 1.5 | -4.5 % | 35 % | -15.4 % | +96.2 % | 15 % |
| guard | 6857 | +3.2 % ± 1.5 | -2.0 % | 43 % | -24.7 % | +76.7 % | 8 % |
| **guard + moonshot mode** | 6857 | +3.8 % ± 2.1 | -1.9 % | 45 % | -40.3 % | +146.8 % | 18 % |

| Coin result | coins | hold 600 s | guard | guard + moonshot mode | trailing stop |
|---|--:|--:|--:|--:|--:|
| rug | 2096 | -84.6 % | -24.7 % | -40.3 % | -15.4 % |
| flat/dead | 3638 | +5.2 % | +5.1 % | +7.6 % | +0.2 % |
| 2-5x | 781 | +30.7 % | +41.5 % | +51.1 % | +37.8 % |
| 5-10x | 184 | +190.3 % | +63.2 % | +115.3 % | +62.1 % |
| 10x+ | 71 | +958.9 % | +106.6 % | +230.5 % | +82.5 % |
| migrated | 87 | +298.3 % | +40.9 % | +60.8 % | +131.7 % |

Evidence per feature bin (log-likelihood ratio, > 0 = looks like a rug / no upside left), learned on the oldest coins:

- seconds since launch: 0:+0.70 1:-0.06 2:-0.26 3:-0.25 4:-0.10 5:+0.57
- price / peak: 0:-0.27 1:+0.09 2:+0.02 3:+0.10 4:+0.41
- price / entry: 0:-0.46 1:+0.23 2:+0.53 3:+0.09 4:+0.04 5:+1.10
- trade kind: 0:+0.85 1:+0.84 2:+0.87 3:+1.00 4:-0.15 5:-0.16 6:+0.30 7:-0.00
- net SOL last 5 s: 0:+0.44 1:-0.03 2:-0.18 3:-0.14 4:+0.09
- trades last 5 s: 0:+1.38 1:+0.31 2:-0.24 3:-0.03
- dev sold, linked sold: 0:-0.06 1:+0.28 2:-0.07 3:+0.40
- seconds since last peak: 0:+0.14 1:-0.13 2:-0.16 3:+0.07
