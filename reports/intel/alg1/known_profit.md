# Known-creator path — our fast-trade profit by what is known before the create (12 Dec)

Program `knownprofit` (rules in its header). Exit: exitbt simulation result. Coins with a curve path and a trade: 4398. Return = our net trade return after costs (the ML-2 label). 95 % interval = bootstrap over wallets.

## Whole period

| group (known before the create) | coins | wallets | mean return | 95 % interval | winning trades |
|---|--:|--:|--:|--:|--:|
| buy every coin | 4398 | 1442 | +7.2 % | [+4.0 %, +11.1 %] | 34.9 % |
| new wallet (first create, k = 1) | 850 | 850 | +29.3 % | [+19.2 %, +41.0 %] | 40.7 % |
| known creator (k >= 2) | 3548 | 745 | +1.9 % | [-1.2 %, +5.2 %] | 33.5 % |
|   k = 2 | 404 | 404 | +3.5 % | [-3.9 %, +11.7 %] | 33.4 % |
|   k = 3-4 | 467 | 326 | +9.3 % | [+0.4 %, +20.4 %] | 33.8 % |
|   k = 5-9 | 576 | 257 | +2.9 % | [-3.5 %, +10.2 %] | 35.1 % |
|   k = 10+ | 2101 | 212 | -0.3 % | [-4.0 %, +3.6 %] | 33.0 % |
| known, no earlier trade of ours yet | 1180 | 692 | +5.8 % | [+0.2 %, +12.2 %] | 34.3 % |
| known, earlier trades average > 0 | 986 | 158 | +1.7 % | [-3.2 %, +7.7 %] | 36.5 % |
| known, earlier trades average <= 0 | 1382 | 221 | -1.2 % | [-5.0 %, +2.9 %] | 30.6 % |
| known, >= 3 earlier trades, average > 0 | 781 | 70 | +0.9 % | [-4.3 %, +6.8 %] | 34.7 % |
| known, >= 3 earlier trades, average <= 0 | 1056 | 106 | -0.9 % | [-4.7 %, +2.7 %] | 31.9 % |
| known, last earlier trade won | 782 | 181 | +2.4 % | [-3.4 %, +9.6 %] | 39.5 % |
| known, last earlier trade lost | 1586 | 247 | -1.2 % | [-4.6 %, +2.7 %] | 29.9 % |

## Newest 40 % (after the first 60 %)

| group (known before the create) | coins | wallets | mean return | 95 % interval | winning trades |
|---|--:|--:|--:|--:|--:|
| buy every coin | 1760 | 532 | +7.1 % | [+1.5 %, +13.8 %] | 33.3 % |
| new wallet (first create, k = 1) | 322 | 322 | +46.3 % | [+23.1 %, +75.0 %] | 34.5 % |
| known creator (k >= 2) | 1438 | 272 | -1.7 % | [-5.4 %, +2.1 %] | 33.0 % |
|   k = 2 | 115 | 115 | +6.4 % | [-1.0 %, +14.3 %] | 39.1 % |
|   k = 3-4 | 133 | 93 | -2.5 % | [-11.0 %, +6.4 %] | 27.1 % |
|   k = 5-9 | 184 | 87 | +1.5 % | [-8.8 %, +15.9 %] | 34.8 % |
|   k = 10+ | 1006 | 86 | -3.0 % | [-7.8 %, +1.2 %] | 32.8 % |
| known, no earlier trade of ours yet | 345 | 192 | +3.9 % | [-4.3 %, +14.2 %] | 36.2 % |
| known, earlier trades average > 0 | 425 | 60 | -1.3 % | [-7.7 %, +4.6 %] | 36.7 % |
| known, earlier trades average <= 0 | 668 | 96 | -4.8 % | [-10.5 %, -0.6 %] | 29.0 % |
| known, >= 3 earlier trades, average > 0 | 374 | 34 | -1.0 % | [-7.5 %, +5.3 %] | 35.8 % |
| known, >= 3 earlier trades, average <= 0 | 553 | 53 | -4.0 % | [-11.3 %, +0.6 %] | 31.6 % |
| known, last earlier trade won | 336 | 68 | +0.8 % | [-6.8 %, +11.2 %] | 39.9 % |
| known, last earlier trade lost | 757 | 113 | -5.3 % | [-9.4 %, -1.8 %] | 28.5 % |

## Coin ATH (price high / our block-0 entry), 6470 coins with a curve path

sellable = only prices on trades with >= 1 SOL liquidity. Earlier coins = the same wallet's coins created >= 1 h before.

| group | coins | median ATH | ATH >= 1.5x | ATH >= 2x | ATH >= 5x | ATH >= 10x | sellable >= 2x | median s to ATH |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| every coin | 6470 | 1.27x | 38.4 % | 23.9 % | 5.0 % | 1.5 % | 15.0 % | 5 |
| new wallet (k = 1) | 975 | 1.14x | 35.7 % | 22.8 % | 6.5 % | 2.4 % | 21.5 % | 9 |
| known creator (k >= 2) | 5495 | 1.29x | 38.8 % | 24.1 % | 4.7 % | 1.4 % | 13.8 % | 5 |
|   k = 2 | 436 | 1.16x | 30.7 % | 20.4 % | 4.8 % | 1.6 % | 12.6 % | 6 |
|   k = 3-9 | 1302 | 1.26x | 37.8 % | 24.0 % | 4.8 % | 1.8 % | 14.5 % | 5 |
|   k = 10+ | 3757 | 1.31x | 40.1 % | 24.6 % | 4.6 % | 1.2 % | 13.8 % | 5 |
| known, an earlier coin reached 2x | 1744 | 1.39x | 44.4 % | 28.0 % | 5.3 % | 1.6 % | 14.9 % | 6 |
| known, earlier coins never reached 2x | 578 | 1.15x | 28.9 % | 18.3 % | 4.0 % | 0.7 % | 9.5 % | 3 |
| known, earlier coins unknown yet (< 1 h) | 3173 | 1.27x | 37.6 % | 23.0 % | 4.5 % | 1.4 % | 14.1 % | 5 |
