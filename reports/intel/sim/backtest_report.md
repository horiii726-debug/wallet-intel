# Paper-trading simulation (BACKTEST out-of-sample (coins created AFTER the model was trained)) — 613 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 24 | 20 | 6/20 = 30.0 % [CI 14.5-51.9 %] (TOO FEW, no claim) | -31.3 % | -6.26 | 0.40 | {"quiet": 8, "rug": 16} | {"DEV_SOLD": 5, "DRAINED": 2, "NO_ENTRY": 4, "SL": 6, "TIME": 3, "TP": 4} |
| LOW_P | 566 | 478 | 69/478 = 14.4 % [CI 11.6-17.9 %] | -52.8 % | -252.36 | 0.12 | {"down": 1, "flat": 10, "moonshot/up": 9, "quiet": 118, "rug": 428} | {"DEV_SOLD": 182, "DRAINED": 77, "NO_ENTRY": 88, "SL": 140, "TIME": 46, "TP": 33} |
| SKIP_BAD | 22 | 21 | 4/21 = 19.0 % [CI 7.7-40.0 %] (TOO FEW, no claim) | -43.8 % | -9.20 | 0.10 | {"quiet": 2, "rug": 20} | {"CREATOR_EARLY": 16, "DEV_SOLD": 1, "NO_ENTRY": 1, "SL": 3, "TIME": 1} |
| SKIP_FAST | 1 | 1 | 0/1 = 0.0 % [CI 0.0-79.3 %] (TOO FEW, no claim) | -10.6 % | -0.11 | 0.00 | {"quiet": 1} | {"CREATOR_EARLY": 1} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 38 | 34 | 7/34 = 20.6 % [CI 10.3-36.8 %] | -42.7 % | -14.53 | 0.15 | {"quiet": 8, "rug": 30} | {"CREATOR_EARLY": 16, "DEV_SOLD": 5, "DRAINED": 2, "NO_ENTRY": 4, "SL": 8, "TIME": 2, "TP": 1} |
| p 0.5-0.7 | 4 | 3 | 2/3 = 66.7 % [CI 20.8-93.9 %] (TOO FEW, no claim) | +39.1 % | +1.17 | 2.87 | {"quiet": 1, "rug": 3} | {"NO_ENTRY": 1, "SL": 1, "TP": 2} |
| p 0.3-0.5 | 5 | 5 | 1/5 = 20.0 % [CI 3.6-62.4 %] (TOO FEW, no claim) | -44.1 % | -2.21 | 0.29 | {"quiet": 2, "rug": 3} | {"CREATOR_EARLY": 1, "DEV_SOLD": 1, "TIME": 2, "TP": 1} |
| p 0.1-0.3 | 76 | 66 | 1/66 = 1.5 % [CI 0.3-8.1 %] | -66.1 % | -43.62 | 0.00 | {"quiet": 14, "rug": 62} | {"DEV_SOLD": 25, "DRAINED": 5, "NO_ENTRY": 10, "SL": 34, "TIME": 2} |
| p 0.05-0.1 | 490 | 412 | 68/412 = 16.5 % [CI 13.2-20.4 %] | -50.7 % | -208.74 | 0.14 | {"down": 1, "flat": 10, "moonshot/up": 9, "quiet": 104, "rug": 366} | {"DEV_SOLD": 157, "DRAINED": 72, "NO_ENTRY": 78, "SL": 106, "TIME": 44, "TP": 33} |

## $100 account, 1/4 Kelly (BUY trades in time order; a stake uses only trades closed before it opened, K26)

trades 20, final equity $83.74 (-16.3 %), max drawdown 19.0 % - TOO FEW trades (< 30): no claim

| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |
|---|---|---|---|---|---|---|---|---|---|
| 1 | HFZ8ghmq | 0.50 | creator sells - s -> we exit - s (this time dev sold 113.6) | SL | 0.37x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 2 | 5zGmAzrG | 0.50 | creator sells - s -> we exit - s (this time dev sold 53.2) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 3 | Ant9UoJu | 0.50 | creator sells - s -> we exit - s (this time dev sold 149.6) | TP | 1.90x | $3.78 | +3.40 | $103.40 | 1/4 Kelly 3.8 % from 2 closed trades / rug |
| 4 | FSd6HGeK | 0.92 | creator sells - s -> we exit - s (this time dev sold 42.4) | SL | 0.47x | $11.22 | -5.99 | $97.41 | 1/4 Kelly 10.9 % from 3 closed trades / rug |
| 5 | 2hN7B4gy | 0.92 | creator sells - s -> we exit - s (this time dev sold -) | TP | 1.90x | $4.32 | +3.89 | $101.30 | 1/4 Kelly 4.4 % from 4 closed trades / rug |
| 6 | BzJPTAFe | 0.37 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $8.66 | -8.66 | $92.64 | 1/4 Kelly 8.5 % from 5 closed trades / quiet |
| 7 | 4qR5oJXa | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $2.31 | -2.31 | $90.33 | 1/4 Kelly 2.5 % from 6 closed trades / quiet |
| 8 | HFQzyz5X | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | DRAINED | 0.00x | $2.25 | -2.25 | $88.08 | 1/4 Kelly 2.5 % from 6 closed trades / rug |
| 9 | 4j5LAe1c | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $2.20 | -2.20 | $85.88 | 1/4 Kelly 2.5 % from 6 closed trades / quiet |
| 10 | 5DPE8oG2 | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | DRAINED | 0.00x | $2.14 | -2.14 | $83.74 | 1/4 Kelly 2.5 % from 6 closed trades / quiet |
| 11 | BCxyJ7kj | 1.00 | creator sells - s -> we exit - s (this time dev sold 82.4) | SL | 0.47x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 12 | 8HRoiWzu | 1.00 | creator sells - s -> we exit - s (this time dev sold 236.0) | SL | 0.45x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 13 | GAq7ZnxL | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | SL | 0.41x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 14 | 7ecE2Zaa | 0.46 | creator sells - s -> we exit - s (this time dev sold 15.2) | DEV_SOLD | 0.00x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 15 | EeprCCoz | 1.00 | creator sells - s -> we exit - s (this time dev sold 5.6) | DEV_SOLD | 0.00x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 16 | 5gec6j9t | 1.00 | creator sells - s -> we exit - s (this time dev sold 154.4) | SL | 0.45x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 17 | EPMRKWti | 1.00 | creator sells - s -> we exit - s (this time dev sold 19.6) | DEV_SOLD | 0.98x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 18 | 2F64B4AV | 1.00 | creator sells - s -> we exit - s (this time dev sold 6.0) | DEV_SOLD | 1.27x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 19 | 8qWXmECg | 1.00 | creator sells - s -> we exit - s (this time dev sold 8.8) | DEV_SOLD | 1.26x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 20 | FoTrUT3v | 0.46 | creator sells - s -> we exit - s (this time dev sold 26.0) | TP | 1.90x | $0.00 | +0.00 | $83.74 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |



---

# Paper-trading simulation (BACKTEST all stored coins (includes coins the model was trained on = optimistic)) — 870 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 66 | 32 | 12/32 = 37.5 % [CI 22.9-54.7 %] | -19.0 % | -6.07 | 0.61 | {"quiet": 38, "rug": 28} | {"DEV_SOLD": 9, "DRAINED": 2, "NO_ENTRY": 34, "SL": 8, "TIME": 3, "TP": 10} |
| LOW_P | 776 | 651 | 104/651 = 16.0 % [CI 13.4-19.0 %] | -50.7 % | -330.16 | 0.16 | {"down": 1, "flat": 11, "moonshot/up": 14, "quiet": 168, "rug": 582} | {"CREATOR_EARLY": 1, "DEV_SOLD": 243, "DRAINED": 106, "NO_ENTRY": 125, "SL": 169, "TIME": 72, "TP": 60} |
| SKIP_BAD | 25 | 24 | 6/24 = 25.0 % [CI 12.0-44.9 %] (TOO FEW, no claim) | -36.4 % | -8.74 | 0.18 | {"quiet": 2, "rug": 23} | {"CREATOR_EARLY": 19, "DEV_SOLD": 1, "NO_ENTRY": 1, "SL": 3, "TIME": 1} |
| SKIP_FAST | 3 | 3 | 0/3 = 0.0 % [CI 0.0-56.1 %] (TOO FEW, no claim) | -7.8 % | -0.23 | 0.00 | {"quiet": 1, "rug": 2} | {"CREATOR_EARLY": 2, "DEV_SOLD": 1} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 53 | 49 | 15/49 = 30.6 % [CI 19.5-44.5 %] | -28.3 % | -13.88 | 0.39 | {"quiet": 8, "rug": 45} | {"CREATOR_EARLY": 19, "DEV_SOLD": 9, "DRAINED": 2, "NO_ENTRY": 4, "SL": 10, "TIME": 2, "TP": 7} |
| p 0.5-0.7 | 6 | 5 | 2/5 = 40.0 % [CI 11.8-76.9 %] (TOO FEW, no claim) | +20.9 % | +1.04 | 2.38 | {"quiet": 1, "rug": 5} | {"CREATOR_EARLY": 1, "DEV_SOLD": 1, "NO_ENTRY": 1, "SL": 1, "TP": 2} |
| p 0.3-0.5 | 35 | 5 | 1/5 = 20.0 % [CI 3.6-62.4 %] (TOO FEW, no claim) | -44.1 % | -2.21 | 0.29 | {"quiet": 32, "rug": 3} | {"CREATOR_EARLY": 1, "DEV_SOLD": 1, "NO_ENTRY": 30, "TIME": 2, "TP": 1} |
| p 0.1-0.3 | 143 | 123 | 11/123 = 8.9 % [CI 5.1-15.3 %] | -63.1 % | -77.58 | 0.10 | {"quiet": 36, "rug": 107} | {"DEV_SOLD": 32, "DRAINED": 22, "NO_ENTRY": 20, "SL": 39, "TIME": 21, "TP": 9} |
| p 0.05-0.1 | 633 | 528 | 93/528 = 17.6 % [CI 14.6-21.1 %] | -47.8 % | -252.58 | 0.17 | {"down": 1, "flat": 11, "moonshot/up": 14, "quiet": 132, "rug": 475} | {"CREATOR_EARLY": 1, "DEV_SOLD": 211, "DRAINED": 84, "NO_ENTRY": 105, "SL": 130, "TIME": 51, "TP": 51} |

## $100 account, 1/4 Kelly (BUY trades in time order; a stake uses only trades closed before it opened, K26)

trades 32, final equity $86.47 (-13.5 %), max drawdown 13.5 %

| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |
|---|---|---|---|---|---|---|---|---|---|
| 1 | CrejCdKc | 0.81 | creator sells - s -> we exit - s (this time dev sold 92.8) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 2 | B8X8vL2P | 0.81 | creator sells - s -> we exit - s (this time dev sold 59.2) | DEV_SOLD | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 3 | 78RewgQq | 0.99 | creator sells - s -> we exit - s (this time dev sold 283.6) | SL | 0.42x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 4 | D9izogzK | 0.99 | creator sells - s -> we exit - s (this time dev sold 45.2) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 5 | BsJVeiYY | 0.81 | creator sells - s -> we exit - s (this time dev sold 30.8) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 6 | 9mzLjwuJ | 0.99 | creator sells - s -> we exit - s (this time dev sold 36.0) | SL | 0.37x | $6.22 | -3.94 | $96.06 | 1/4 Kelly 6.2 % from 5 closed trades / rug |
| 7 | 9Ycq6eMe | 0.81 | creator sells - s -> we exit - s (this time dev sold 91.6) | DEV_SOLD | 0.00x | $2.17 | -2.17 | $93.90 | 1/4 Kelly 2.3 % from 6 closed trades / rug |
| 8 | 58Uga5jm | 0.99 | creator sells - s -> we exit - s (this time dev sold 83.2) | TP | 1.90x | $0.00 | +0.00 | $93.90 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 9 | GQ2PPHuA | 0.81 | creator sells - s -> we exit - s (this time dev sold 69.6) | DEV_SOLD | 0.00x | $1.26 | -1.26 | $92.64 | 1/4 Kelly 1.3 % from 8 closed trades / rug |
| 10 | DVkbL6m1 | 0.81 | creator sells - s -> we exit - s (this time dev sold 57.2) | DEV_SOLD | 0.00x | $0.00 | +0.00 | $92.64 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 11 | DMJKnMhD | 0.99 | creator sells - s -> we exit - s (this time dev sold 67.6) | TP | 1.90x | $0.00 | +0.00 | $92.64 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 12 | 6S7gpTnb | 0.99 | creator sells - s -> we exit - s (this time dev sold 557.2) | TP | 1.90x | $0.00 | +0.00 | $92.64 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 13 | HFZ8ghmq | 0.50 | creator sells - s -> we exit - s (this time dev sold 113.6) | SL | 0.37x | $0.40 | -0.25 | $92.39 | 1/4 Kelly 0.4 % from 12 closed trades / rug |
| 14 | 5zGmAzrG | 0.50 | creator sells - s -> we exit - s (this time dev sold 53.2) | TP | 1.90x | $0.00 | +0.00 | $92.39 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 15 | Ant9UoJu | 0.50 | creator sells - s -> we exit - s (this time dev sold 149.6) | TP | 1.90x | $0.84 | +0.76 | $93.14 | 1/4 Kelly 0.9 % from 14 closed trades / rug |
| 16 | FSd6HGeK | 0.92 | creator sells - s -> we exit - s (this time dev sold 42.4) | SL | 0.47x | $2.34 | -1.25 | $91.89 | 1/4 Kelly 2.5 % from 15 closed trades / rug |
| 17 | 2hN7B4gy | 0.92 | creator sells - s -> we exit - s (this time dev sold -) | TP | 1.90x | $1.32 | +1.19 | $93.08 | 1/4 Kelly 1.4 % from 16 closed trades / rug |
| 18 | BzJPTAFe | 0.37 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $2.62 | -2.62 | $90.45 | 1/4 Kelly 2.8 % from 17 closed trades / quiet |
| 19 | 4qR5oJXa | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $1.01 | -1.01 | $89.44 | 1/4 Kelly 1.1 % from 18 closed trades / quiet |
| 20 | HFQzyz5X | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | DRAINED | 0.00x | $1.00 | -1.00 | $88.44 | 1/4 Kelly 1.1 % from 18 closed trades / rug |
| 21 | 4j5LAe1c | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $0.99 | -0.99 | $87.45 | 1/4 Kelly 1.1 % from 18 closed trades / quiet |
| 22 | 5DPE8oG2 | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | DRAINED | 0.00x | $0.98 | -0.98 | $86.47 | 1/4 Kelly 1.1 % from 18 closed trades / quiet |
| 23 | BCxyJ7kj | 1.00 | creator sells - s -> we exit - s (this time dev sold 82.4) | SL | 0.47x | $0.00 | +0.00 | $86.47 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 24 | 8HRoiWzu | 1.00 | creator sells - s -> we exit - s (this time dev sold 236.0) | SL | 0.45x | $0.00 | +0.00 | $86.47 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 25 | GAq7ZnxL | 1.00 | creator sells - s -> we exit - s (this time dev sold -) | SL | 0.41x | $0.00 | +0.00 | $86.47 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |

