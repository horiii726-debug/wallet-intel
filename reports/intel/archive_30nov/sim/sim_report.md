# Paper-trading simulation (live, NO real buy) — 71 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 27 | 26 | 4/26 = 15.4 % [CI 6.2-33.5 %] (TOO FEW, no claim) | -40.8 % | -10.60 | 0.25 | {"quiet": 1, "rug": 26} | {"DRAINED": 1, "NO_ENTRY": 1, "SL": 18, "TIME": 3, "TP": 4} |
| LOW_P | 44 | 43 | 1/43 = 2.3 % [CI 0.4-12.1 %] | -76.0 % | -32.67 | 0.03 | {"moonshot/up": 1, "quiet": 1, "rug": 42} | {"DRAINED": 20, "NO_ENTRY": 1, "SL": 20, "TIME": 2, "TP": 1} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 20 | 20 | 1/20 = 5.0 % [CI 0.9-23.6 %] (TOO FEW, no claim) | -56.0 % | -11.19 | 0.07 | {"rug": 20} | {"SL": 16, "TIME": 3, "TP": 1} |
| p 0.3-0.5 | 7 | 6 | 3/6 = 50.0 % [CI 18.8-81.2 %] (TOO FEW, no claim) | +9.9 % | +0.59 | 1.28 | {"quiet": 1, "rug": 6} | {"DRAINED": 1, "NO_ENTRY": 1, "SL": 2, "TP": 3} |
| p 0.1-0.3 | 35 | 34 | 0/34 = 0.0 % [CI 0.0-10.2 %] | -77.7 % | -26.41 | 0.00 | {"quiet": 1, "rug": 34} | {"DRAINED": 16, "NO_ENTRY": 1, "SL": 18} |
| p 0.05-0.1 | 9 | 9 | 1/9 = 11.1 % [CI 2.0-43.5 %] (TOO FEW, no claim) | -69.5 % | -6.26 | 0.13 | {"moonshot/up": 1, "rug": 8} | {"DRAINED": 4, "SL": 2, "TIME": 2, "TP": 1} |
