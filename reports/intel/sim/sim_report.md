# Paper-trading simulation (live, NO real buy) — 233 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 82 | 81 | 12/81 = 14.8 % [CI 8.7-24.1 %] | -45.3 % | -36.68 | 0.19 | {"moonshot/up": 2, "quiet": 1, "rug": 79} | {"DEV_SOLD": 26, "DRAINED": 4, "NO_ENTRY": 1, "SL": 39, "TIME": 3, "TP": 9} |
| LOW_P | 134 | 125 | 12/125 = 9.6 % [CI 5.6-16.0 %] | -61.3 % | -76.57 | 0.11 | {"flat": 1, "moonshot/up": 1, "quiet": 13, "rug": 119} | {"CREATOR_EARLY": 2, "DEV_SOLD": 39, "DRAINED": 26, "NO_ENTRY": 9, "SL": 43, "TIME": 5, "TP": 10} |
| SKIP_BAD | 17 | 17 | 0/17 = 0.0 % [CI 0.0-18.4 %] (TOO FEW, no claim) | -83.4 % | -14.19 | 0.00 | {"rug": 17} | {"CREATOR_EARLY": 17} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 24 | 24 | 1/24 = 4.2 % [CI 0.7-20.2 %] (TOO FEW, no claim) | -47.8 % | -11.47 | 0.07 | {"moonshot/up": 1, "rug": 23} | {"CREATOR_EARLY": 3, "DEV_SOLD": 1, "SL": 16, "TIME": 3, "TP": 1} |
| p 0.5-0.7 | 51 | 51 | 4/51 = 7.8 % [CI 3.1-18.5 %] | -67.7 % | -34.54 | 0.06 | {"rug": 51} | {"CREATOR_EARLY": 14, "DEV_SOLD": 21, "SL": 14, "TP": 2} |
| p 0.3-0.5 | 24 | 23 | 7/23 = 30.4 % [CI 15.6-50.9 %] (TOO FEW, no claim) | -21.1 % | -4.85 | 0.54 | {"moonshot/up": 1, "quiet": 1, "rug": 22} | {"DEV_SOLD": 4, "DRAINED": 4, "NO_ENTRY": 1, "SL": 9, "TP": 6} |
| p 0.1-0.3 | 91 | 87 | 5/87 = 5.7 % [CI 2.5-12.8 %] | -67.3 % | -58.58 | 0.05 | {"flat": 1, "quiet": 6, "rug": 84} | {"CREATOR_EARLY": 2, "DEV_SOLD": 30, "DRAINED": 19, "NO_ENTRY": 4, "SL": 31, "TIME": 2, "TP": 3} |
| p 0.05-0.1 | 43 | 38 | 7/38 = 18.4 % [CI 9.2-33.4 %] | -47.3 % | -17.99 | 0.26 | {"moonshot/up": 1, "quiet": 7, "rug": 35} | {"DEV_SOLD": 9, "DRAINED": 7, "NO_ENTRY": 5, "SL": 12, "TIME": 3, "TP": 7} |

## $100 account, 1/4 Kelly (BUY trades in time order; a stake uses only trades closed before it opened, K26)

trades 81, final equity $100.00 (+0.0 %), max drawdown 0.0 %

| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |
|---|---|---|---|---|---|---|---|---|---|
| 1 | BCxyJ7kj | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.47x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 2 | 8HRoiWzu | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 3 | GAq7ZnxL | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.41x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 4 | 7ecE2Zaa | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | DRAINED | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 5 | EeprCCoz | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.47x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 6 | 5gec6j9t | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 7 | EPMRKWti | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.36x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 8 | 2F64B4AV | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 9 | 8qWXmECg | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 10 | Edv4YaEe | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.46x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 11 | HRV8Y4VB | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 12 | 7fThmVS3 | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.47x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 13 | FoTrUT3v | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 14 | 71HeXLHZ | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.38x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 15 | JB93NPH7 | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 16 | FScLQQAa | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TIME | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 17 | AMVg9Xgd | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.44x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 18 | 558tQ6tg | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.36x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 19 | Bej6W4EZ | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 20 | 54trkFu7 | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.46x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 21 | HKppvUAp | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.37x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 22 | 5QTzcU6D | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TIME | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 23 | C54U8fUa | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 24 | Hr8FkTTu | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.43x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 25 | 6JSKDruf | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TIME | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |

