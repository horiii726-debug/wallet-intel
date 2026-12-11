# Known-creator path — our fast-trade profit by what is known before the create (12 Dec)

Program `knownprofit` (rules in its header). Exit: exitbt simulation result. Coins with a curve path and a trade: 4398. Return = our net trade return after costs (the ML-2 label). 95 % interval = bootstrap over wallets.

## Whole period

| group (known before the create) | coins | wallets | mean return | 95 % interval | winning trades |
|---|--:|--:|--:|--:|--:|
| buy every coin | 4398 | 1442 | +7.2 % | [+3.9 %, +10.9 %] | 34.9 % |
| new wallet (first create, k = 1) | 850 | 850 | +29.3 % | [+18.9 %, +41.1 %] | 40.8 % |
| known creator (k >= 2) | 3548 | 745 | +1.9 % | [-1.0 %, +5.2 %] | 33.5 % |
|   k = 2 | 403 | 403 | +3.5 % | [-4.2 %, +11.8 %] | 33.3 % |
|   k = 3-4 | 467 | 326 | +9.3 % | [-0.3 %, +19.6 %] | 33.8 % |
|   k = 5-9 | 577 | 258 | +2.8 % | [-4.1 %, +10.3 %] | 35.0 % |
|   k = 10+ | 2101 | 212 | -0.3 % | [-3.8 %, +3.4 %] | 33.0 % |
| known, no earlier trade of ours yet | 1180 | 692 | +5.7 % | [+0.1 %, +11.6 %] | 34.2 % |
| known, earlier trades average > 0 | 986 | 158 | +1.7 % | [-3.2 %, +7.7 %] | 36.5 % |
| known, earlier trades average <= 0 | 1382 | 221 | -1.2 % | [-5.0 %, +2.7 %] | 30.6 % |
| known, >= 3 earlier trades, average > 0 | 781 | 70 | +0.9 % | [-4.5 %, +7.0 %] | 34.7 % |
| known, >= 3 earlier trades, average <= 0 | 1056 | 106 | -0.9 % | [-4.5 %, +2.5 %] | 31.9 % |
| known, last earlier trade won | 782 | 181 | +2.4 % | [-3.8 %, +10.1 %] | 39.5 % |
| known, last earlier trade lost | 1586 | 247 | -1.2 % | [-4.9 %, +2.9 %] | 29.9 % |

## Newest 40 % (after the first 60 %)

| group (known before the create) | coins | wallets | mean return | 95 % interval | winning trades |
|---|--:|--:|--:|--:|--:|
| buy every coin | 1760 | 532 | +7.1 % | [+1.8 %, +14.7 %] | 33.3 % |
| new wallet (first create, k = 1) | 322 | 322 | +46.4 % | [+23.4 %, +76.5 %] | 34.8 % |
| known creator (k >= 2) | 1438 | 272 | -1.7 % | [-5.3 %, +2.1 %] | 33.0 % |
|   k = 2 | 114 | 114 | +6.4 % | [-1.1 %, +14.5 %] | 38.6 % |
|   k = 3-4 | 133 | 93 | -2.5 % | [-11.1 %, +6.5 %] | 27.1 % |
|   k = 5-9 | 185 | 88 | +1.4 % | [-9.0 %, +15.1 %] | 34.6 % |
|   k = 10+ | 1006 | 86 | -3.0 % | [-8.1 %, +1.2 %] | 32.8 % |
| known, no earlier trade of ours yet | 345 | 192 | +3.9 % | [-4.5 %, +13.7 %] | 35.9 % |
| known, earlier trades average > 0 | 425 | 60 | -1.3 % | [-7.8 %, +4.8 %] | 36.7 % |
| known, earlier trades average <= 0 | 668 | 96 | -4.8 % | [-10.7 %, -0.4 %] | 29.0 % |
| known, >= 3 earlier trades, average > 0 | 374 | 34 | -1.0 % | [-7.7 %, +5.3 %] | 35.8 % |
| known, >= 3 earlier trades, average <= 0 | 553 | 53 | -4.0 % | [-10.8 %, +0.5 %] | 31.6 % |
| known, last earlier trade won | 336 | 68 | +0.8 % | [-7.0 %, +9.5 %] | 39.9 % |
| known, last earlier trade lost | 757 | 113 | -5.3 % | [-9.7 %, -1.6 %] | 28.5 % |
