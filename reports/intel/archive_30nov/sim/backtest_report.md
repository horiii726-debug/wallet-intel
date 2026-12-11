# Paper-trading simulation (BACKTEST out-of-sample (coins created AFTER the model was trained)) — 86 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 3 | 3 | 1/3 = 33.3 % [CI 6.1-79.2 %] (TOO FEW, no claim) | -24.3 % | -0.73 | 0.55 | {"quiet": 1, "rug": 2} | {"SL": 1, "TIME": 1, "TP": 1} |
| LOW_P | 70 | 64 | 8/64 = 12.5 % [CI 6.5-22.8 %] | -62.9 % | -40.23 | 0.04 | {"flat": 2, "moonshot/up": 1, "quiet": 17, "rug": 50} | {"CREATOR_EARLY": 8, "DEV_SOLD": 21, "DRAINED": 9, "NO_ENTRY": 6, "SL": 11, "TIME": 14, "TP": 1} |
| SKIP_BAD | 13 | 13 | 4/13 = 30.8 % [CI 12.7-57.6 %] (TOO FEW, no claim) | -20.0 % | -2.60 | 0.49 | {"quiet": 1, "rug": 12} | {"CREATOR_EARLY": 7, "DEV_SOLD": 1, "SL": 3, "TP": 2} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 12 | 12 | 3/12 = 25.0 % [CI 8.9-53.2 %] (TOO FEW, no claim) | -29.2 % | -3.50 | 0.32 | {"quiet": 1, "rug": 11} | {"CREATOR_EARLY": 7, "DEV_SOLD": 1, "SL": 3, "TP": 1} |
| p 0.5-0.7 | 3 | 3 | 2/3 = 66.7 % [CI 20.8-93.9 %] (TOO FEW, no claim) | +39.1 % | +1.17 | 2.87 | {"rug": 3} | {"SL": 1, "TP": 2} |
| p 0.3-0.5 | 1 | 1 | 0/1 = 0.0 % [CI 0.0-79.3 %] (TOO FEW, no claim) | -100.0 % | -1.00 | 0.00 | {"quiet": 1} | {"TIME": 1} |
| p 0.1-0.3 | 19 | 16 | 0/16 = 0.0 % [CI 0.0-19.4 %] (TOO FEW, no claim) | -79.0 % | -12.65 | 0.00 | {"quiet": 4, "rug": 15} | {"CREATOR_EARLY": 5, "DEV_SOLD": 3, "NO_ENTRY": 3, "SL": 8} |
| p 0.05-0.1 | 51 | 48 | 8/48 = 16.7 % [CI 8.7-29.6 %] | -57.5 % | -27.59 | 0.05 | {"flat": 2, "moonshot/up": 1, "quiet": 13, "rug": 35} | {"CREATOR_EARLY": 3, "DEV_SOLD": 18, "DRAINED": 9, "NO_ENTRY": 3, "SL": 3, "TIME": 14, "TP": 1} |

## $100 account, 1/4 Kelly (BUY trades in time order)

trades 3, final equity $96.22 (-3.8 %), max drawdown 3.8 % - TOO FEW trades (< 30): no claim

| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |
|---|---|---|---|---|---|---|---|---|---|
| 1 | HFZ8ghmq | 0.50 | creator sells - s -> we exit - s (this time dev sold 113.6) | SL | 0.37x | $0.00 | -0.00 | $100.00 | no prior trade: Kelly unknown, stake 0 / rug |
| 2 | 5zGmAzrG | 0.50 | creator sells 113.6 s -> we exit 75.7 s (this time dev sold 53.2) | TP | 1.90x | $0.00 | +0.00 | $100.00 | 1/4 Kelly (W 0.00, b 0.00) / rug |
| 3 | BzJPTAFe | 0.37 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $3.78 | -3.78 | $96.22 | 1/4 Kelly (W 0.50, b 1.43) / quiet |



---

# Paper-trading simulation (BACKTEST all stored coins (includes coins the model was trained on = optimistic)) — 343 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 37 | 7 | 3/7 = 42.9 % [CI 15.8-75.0 %] (TOO FEW, no claim) | -7.3 % | -0.51 | 0.84 | {"quiet": 31, "rug": 6} | {"DEV_SOLD": 1, "NO_ENTRY": 30, "SL": 2, "TIME": 1, "TP": 3} |
| LOW_P | 280 | 237 | 38/237 = 16.0 % [CI 11.9-21.2 %] | -54.7 % | -129.73 | 0.13 | {"flat": 3, "moonshot/up": 6, "quiet": 67, "rug": 204} | {"CREATOR_EARLY": 36, "DEV_SOLD": 76, "DRAINED": 37, "NO_ENTRY": 43, "SL": 30, "TIME": 40, "TP": 18} |
| SKIP_BAD | 26 | 26 | 8/26 = 30.8 % [CI 16.5-50.0 %] (TOO FEW, no claim) | -23.7 % | -6.17 | 0.41 | {"quiet": 1, "rug": 25} | {"CREATOR_EARLY": 17, "DEV_SOLD": 2, "SL": 4, "TP": 3} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 27 | 27 | 9/27 = 33.3 % [CI 18.6-52.2 %] (TOO FEW, no claim) | -24.9 % | -6.72 | 0.44 | {"quiet": 1, "rug": 26} | {"CREATOR_EARLY": 16, "DEV_SOLD": 2, "SL": 5, "TP": 4} |
| p 0.5-0.7 | 5 | 5 | 2/5 = 40.0 % [CI 11.8-76.9 %] (TOO FEW, no claim) | +20.9 % | +1.04 | 2.38 | {"rug": 5} | {"CREATOR_EARLY": 1, "DEV_SOLD": 1, "SL": 1, "TP": 2} |
| p 0.3-0.5 | 31 | 1 | 0/1 = 0.0 % [CI 0.0-79.3 %] (TOO FEW, no claim) | -100.0 % | -1.00 | 0.00 | {"quiet": 31} | {"NO_ENTRY": 30, "TIME": 1} |
| p 0.1-0.3 | 86 | 73 | 8/73 = 11.0 % [CI 5.7-20.2 %] | -68.2 % | -49.78 | 0.09 | {"quiet": 26, "rug": 60} | {"CREATOR_EARLY": 14, "DEV_SOLD": 8, "DRAINED": 17, "NO_ENTRY": 13, "SL": 12, "TIME": 19, "TP": 3} |
| p 0.05-0.1 | 194 | 164 | 30/164 = 18.3 % [CI 13.1-24.9 %] | -48.7 % | -79.95 | 0.16 | {"flat": 3, "moonshot/up": 6, "quiet": 41, "rug": 144} | {"CREATOR_EARLY": 22, "DEV_SOLD": 68, "DRAINED": 20, "NO_ENTRY": 30, "SL": 18, "TIME": 21, "TP": 15} |

## $100 account, 1/4 Kelly (BUY trades in time order)

trades 7, final equity $96.79 (-3.2 %), max drawdown 3.2 % - TOO FEW trades (< 30): no claim

| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |
|---|---|---|---|---|---|---|---|---|---|
| 1 | CrejCdKc | 0.81 | creator sells - s -> we exit - s (this time dev sold 92.8) | TP | 1.90x | $0.00 | +0.00 | $100.00 | no prior trade: Kelly unknown, stake 0 / rug |
| 2 | B8X8vL2P | 0.81 | creator sells 92.8 s -> we exit 61.9 s (this time dev sold 59.2) | DEV_SOLD | 0.00x | $0.00 | -0.00 | $100.00 | 1/4 Kelly (W 1.00, b 0.00) / rug |
| 3 | 78RewgQq | 0.99 | creator sells - s -> we exit - s (this time dev sold 283.6) | SL | 0.42x | $0.00 | -0.00 | $100.00 | 1/4 Kelly (W 0.50, b 0.90) / rug |
| 4 | D9izogzK | 0.99 | creator sells 283.6 s -> we exit 189.1 s (this time dev sold 45.2) | TP | 1.90x | $0.00 | +0.00 | $100.00 | 1/4 Kelly (W 0.33, b 1.14) / rug |
| 5 | HFZ8ghmq | 0.50 | creator sells - s -> we exit - s (this time dev sold 113.6) | SL | 0.37x | $1.52 | -0.96 | $99.04 | 1/4 Kelly (W 0.50, b 1.14) / rug |
| 6 | 5zGmAzrG | 0.50 | creator sells 113.6 s -> we exit 75.7 s (this time dev sold 53.2) | TP | 1.90x | $0.00 | +0.00 | $99.04 | 1/4 Kelly (W 0.40, b 1.22) / rug |
| 7 | BzJPTAFe | 0.37 | creator sells - s -> we exit - s (this time dev sold -) | TIME | 0.00x | $2.25 | -2.25 | $96.79 | 1/4 Kelly (W 0.50, b 1.22) / quiet |

