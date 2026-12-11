# Simulasi exit + take-profit (exitbt)

Coins watched 5917: train = 3550 oldest, test = 2367 newest. **73920 settings simulated** on train and test data in 738.0 s: TP none / 1.2x..6.0x step 0.2; share sold at TP 100 / 50 / 25 % (the rest = a runner chasing a moonshot, exits when the price is 20 / 35 / 50 % below the peak or the dev sells, cap 30x); wallets with no sell history: population sell time (~1 s) or hold max 5..300 s; stop-loss none / -30 / -50 %; exit when the dev sells yes/no before TP; delay 0..5 s before that wallet's sell time; skip blacklist yes/no. Coins that never reach TP are still sold at that wallet's sell time (rug safety). Latency 0.214 s, costs 2 % (+1 % for the runner sale). Settings are chosen ONLY on train data; test data is only reported.

| rank on TRAIN | setting | TRAIN trades | TRAIN mean | TEST trades | TEST mean |
|--:|---|--:|--:|--:|--:|
| 1 | TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.077 | 1320 | +0.053 |
| 2 | TP 3.4x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 60 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.076 | 1320 | +0.065 |
| 3 | TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist false | 2553 | +0.075 | 1320 | +0.053 |
| 4 | TP 3.4x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.075 | 1320 | +0.054 |
| 5 | TP 3.8x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.075 | 1320 | +0.051 |
| 6 | TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 60 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.075 | 1320 | +0.064 |
| 7 | TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 120 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.075 | 1320 | +0.057 |
| 8 | TP 3.8x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist false | 2553 | +0.073 | 1320 | +0.051 |
| 9 | TP 5.4x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.073 | 1320 | +0.049 |
| 10 | TP 5.2x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.073 | 1320 | +0.050 |
| 11 | TP 3.4x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist false | 2553 | +0.073 | 1320 | +0.054 |
| 12 | TP 3.8x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 60 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.073 | 1320 | +0.062 |
| 13 | TP 5.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.073 | 1320 | +0.049 |
| 14 | TP 5.0x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.073 | 1320 | +0.049 |
| 15 | TP 4.0x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | 2347 | +0.073 | 1320 | +0.051 |

Walk-forward (choose on older coins, score on the next block):

| train coins | coins scored | chosen | mean in block |
|--:|--:|---|--:|
| 2366 | 888 | TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | +0.035 |
| 3254 | 887 | TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | -0.026 |
| 4141 | 888 | TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | +0.082 |
| 5029 | 888 | TP 3.4x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 60 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | +0.084 |

On TEST data: 20 moonshot coins (peak >= 10x), 1708 rugs without a rise (peak < 2x, dev sold).

| exit | mean on moonshots | best on moonshots | mean on rugs without a rise |
|---|--:|--:|--:|
| best sell-all: TP 2.0x, sell all at TP, wallets with no sell history held max 120 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | +1.990 | +3.980 | -0.078 |
| best overall (chosen): TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true | +3.194 | +13.567 | -0.080 |

Entry in block 0 (our target) vs block 1, chosen setting, TEST data:

| entry | trades | mean | profitable | moonshots traded (of 20) | mean on moonshots | mean on rugs without a rise |
|---|--:|--:|--:|--:|--:|--:|
| blok 0 (bersamaan create, < 10 ms) | 1320 | +0.053 | 34.2 % | 16 | +3.194 | -0.080 |
| blok 1 (satu blok sesudahnya) | 1150 | -0.032 | 33.0 % | 15 | +1.218 | -0.113 |

ML-2 label (best on TRAIN, no blacklist): TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist false -> data/intel/models/trade_setting.tsv

**Chosen on TRAIN (mean +0.077): TP 3.6x, sell 25 % at TP, the rest exits when 20 % below the peak / dev sells, wallets with no sell history held max 300 s, tanpa stop-loss, exit when the dev sells true, delay 5 s, skip blacklist true** -> TEST mean +0.053, median -0.020, profitable 34.2 %, exit before the dev sells 68.5 %. Sell-time only on TEST: +0.035. Profitable walk-forward blocks: 3 of 4.

INSTALLED: data/intel/models/exit_CURRENT.tsv (TEST positive, better than sell-time only, and >= 3 of 4 walk-forward blocks profitable).

Limits: entry in block 0 right after the dev's buy is optimistic (our order must land in the same block); the price impact of our own order is not counted yet; dev = create fee payer.
