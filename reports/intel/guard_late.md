# Position guard replay, entry = after every block-0 trade (realistic) (newest 30 % of coins, never used for learning or settings)

Coin bands (rug, 5x, 10x+) are measured from the dev's price, as in every other report.

Coins: 10259 learn, 3715 settings, 6857 test. Buy at block-0 price, sell fills 1 slot after the decision, fee 1 % per side, max hold 600 s.

Settings from validation: guard alpha 0.2 limit 0 confirmations 5; trailing stop 10 %; 10-s check sells below 1.2x.

Guard + moonshot mode: alpha 0.7 limit 0.5 confirmations 3; moonshot mode from 1.5x, then sell only 30 % below the peak.

| Exit rule | coins | mean return ± 95 % | median | win | mean on rugs | mean on ≥5x coins | ≥5x coins sold at ≥3x |
|---|--:|--:|--:|--:|--:|--:|--:|
| hold 600 s | 6857 | -4.9 % ± 4.7 | -32.4 % | 23 % | -84.6 % | +393.1 % | 48 % |
| 10-s check | 6857 | -4.1 % ± 4.0 | -17.4 % | 24 % | -51.3 % | +250.0 % | 30 % |
| trailing stop | 6857 | -0.8 % ± 1.2 | -7.4 % | 31 % | -15.5 % | +61.1 % | 9 % |
| guard | 6857 | -1.7 % ± 1.9 | -2.7 % | 37 % | -35.2 % | +85.4 % | 9 % |
| **guard + moonshot mode** | 6857 | -1.3 % ± 2.3 | -2.6 % | 38 % | -51.9 % | +152.0 % | 23 % |

| Coin result | coins | hold 600 s | guard | guard + moonshot mode | trailing stop |
|---|--:|--:|--:|--:|--:|
| rug | 2096 | -84.6 % | -35.2 % | -51.9 % | -15.5 % |
| flat/dead | 3638 | +3.2 % | +3.3 % | +5.7 % | -2.4 % |
| 2-5x | 781 | +22.3 % | +32.8 % | +45.5 % | +23.1 % |
| 5-10x | 184 | +170.1 % | +61.4 % | +126.8 % | +38.7 % |
| 10x+ | 71 | +945.8 % | +171.6 % | +273.8 % | +62.7 % |
| migrated | 87 | +182.1 % | +12.7 % | +11.8 % | +71.4 % |

Evidence per feature bin (log-likelihood ratio, > 0 = looks like a rug / no upside left), learned on the oldest coins:

- seconds since launch: 0:+0.07 1:-0.01 2:-0.21 3:-0.20 4:-0.05 5:+0.61
- price / peak: 0:-0.22 1:+0.14 2:+0.07 3:+0.15 4:+0.28
- price / entry: 0:-0.32 1:+0.33 2:+0.34 3:-0.06 4:+0.21 5:+1.07
- trade kind: 0:-0.29 1:+0.88 2:+0.67 3:+1.05 4:-0.07 5:-0.12 6:+0.34 7:+0.04
- net SOL last 5 s: 0:+0.48 1:+0.02 2:-0.21 3:-0.15 4:+0.03
- trades last 5 s: 0:+1.04 1:+0.37 2:-0.20 3:+0.01
- dev sold, linked sold: 0:-0.11 1:+0.33 2:-0.03 3:+0.44
- seconds since last peak: 0:-0.03 1:-0.08 2:-0.12 3:+0.12
