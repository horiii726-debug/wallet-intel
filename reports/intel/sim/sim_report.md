# Paper-trading simulation (live, NO real buy) — 1892 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 1121 | 951 | 99/951 = 10.4 % [CI 8.6-12.5 %] | -54.4 % | -517.68 | 0.13 | {"flat": 8, "moonshot/up": 2, "quiet": 180, "rug": 931} | {"DEV_SOLD": 419, "DRAINED": 61, "NO_ENTRY": 170, "SL": 347, "TIME": 39, "TP": 85} |
| LOW_P | 726 | 595 | 54/595 = 9.1 % [CI 7.0-11.7 %] | -62.0 % | -368.66 | 0.10 | {"down": 1, "flat": 2, "moonshot/up": 4, "quiet": 140, "rug": 579} | {"CREATOR_EARLY": 2, "DEV_SOLD": 208, "DRAINED": 47, "NO_ENTRY": 131, "SL": 233, "TIME": 61, "TP": 44} |
| SKIP_BAD | 45 | 44 | 0/44 = 0.0 % [CI 0.0-8.0 %] | -74.3 % | -32.69 | 0.00 | {"quiet": 4, "rug": 41} | {"CREATOR_EARLY": 17, "DEV_SOLD": 7, "DRAINED": 6, "NO_ENTRY": 1, "SL": 12, "TIME": 2} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 353 | 274 | 17/274 = 6.2 % [CI 3.9-9.7 %] | -56.1 % | -153.68 | 0.06 | {"flat": 3, "moonshot/up": 1, "quiet": 88, "rug": 261} | {"CREATOR_EARLY": 3, "DEV_SOLD": 128, "DRAINED": 31, "NO_ENTRY": 79, "SL": 88, "TIME": 14, "TP": 10} |
| p 0.5-0.7 | 295 | 259 | 30/259 = 11.6 % [CI 8.2-16.1 %] | -54.0 % | -139.94 | 0.15 | {"flat": 3, "quiet": 38, "rug": 254} | {"CREATOR_EARLY": 14, "DEV_SOLD": 115, "DRAINED": 9, "NO_ENTRY": 36, "SL": 90, "TIME": 5, "TP": 26} |
| p 0.3-0.5 | 518 | 462 | 52/462 = 11.3 % [CI 8.7-14.5 %] | -55.6 % | -256.76 | 0.15 | {"flat": 2, "moonshot/up": 1, "quiet": 58, "rug": 457} | {"DEV_SOLD": 183, "DRAINED": 27, "NO_ENTRY": 56, "SL": 181, "TIME": 22, "TP": 49} |
| p 0.1-0.3 | 356 | 299 | 27/299 = 9.0 % [CI 6.3-12.8 %] | -59.5 % | -178.00 | 0.10 | {"down": 1, "flat": 2, "moonshot/up": 1, "quiet": 60, "rug": 292} | {"CREATOR_EARLY": 2, "DEV_SOLD": 110, "DRAINED": 31, "NO_ENTRY": 57, "SL": 125, "TIME": 10, "TP": 21} |
| p 0.05-0.1 | 370 | 296 | 27/296 = 9.1 % [CI 6.3-12.9 %] | -64.4 % | -190.66 | 0.10 | {"moonshot/up": 3, "quiet": 80, "rug": 287} | {"DEV_SOLD": 98, "DRAINED": 16, "NO_ENTRY": 74, "SL": 108, "TIME": 51, "TP": 23} |

## $100 account, 1/4 Kelly (BUY trades in time order; a stake uses only trades closed before it opened, K26)

trades 951, final equity $100.00 (+0.0 %), max drawdown 0.0 %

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

