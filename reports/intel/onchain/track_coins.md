# Coin outcome labels v2 (09 §5.3) — `cdata coins2`, input `data/intel/funders/track_recips.tsv`

Entry = first trade at or after create + d (main d = 3 s; also 1 / 5 / 10 / 30 s). Multiples from the entry price. After graduation the PumpSwap pool (from the migrate tx) is followed when the last curve price and the first pool price agree within 5 % (DQ11), else post-graduation multiples are CENSORED. Labels in order UNKNOWN → DEV_SELF_DUMP → RUG_LIKE → WINNER → GRADUATED → HEALTHY → DECLINE → QUIET; NO_LABEL = none of the rules matched (reported, not forced).

- CENSORED: 1/24 = 0.042 [0.007, 0.202]
- DEV_SELF_DUMP: 10/24 = 0.417 [0.245, 0.612]
- GRADUATED: 1/24 = 0.042 [0.007, 0.202]
- QUIET: 2/24 = 0.083 [0.023, 0.258]
- RUG_LIKE: 9/24 = 0.375 [0.212, 0.573]
- UNKNOWN: 1/24 = 0.042 [0.007, 0.202]

| mint | funder | label | peak × (d 1/3/5/10/30 s) | final × | dev buy→sell (base) | first dev sell (s) | graduated | DQ11 gap | curve / pool sigs |
|---|---|---|---|---|---|---|---|---|---|
| `HN74cGw1` | `CS9o4WvY` | GRADUATED | 5.63,5.61,2.54,2.31,1.24 | 5.58 | 33825018454294 → 33825018454294 | 2 | 1 | - | 442 / 0 |
| `6CMHJYg8` | `Fj9iRU76` | RUG_LIKE | 2.02,2.23,2.23,2.42,1.00 | 0.39 | 34429980189737 → 34429980189737 | 3 | 0 | - | 199 / 0 |
| `7kirLoAS` | `4pXSvjZx` | DEV_SELF_DUMP | 1.04,1.00,1.19,1.00,1.00 | 0.73 | 50366095641319 → 50366095641319 | 5 | 0 | - | 12 / 0 |
| `FvdTGcnM` | `5HuvUqWN` | DEV_SELF_DUMP | 1.08,1.07,1.07,1.05,1.00 | 0.82 | 99172829071093 → 99172829071093 | 137 | 0 | - | 25 / 0 |
| `7RpXVyRr` | `5HuvUqWN` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 0.87 | 66285714223523 → 66285714223523 | 20 | 0 | - | 10 / 0 |
| `286FGjfF` | `5HuvUqWN` | DEV_SELF_DUMP | 1.00,1.09,1.09,1.09,1.02 | 1.00 | 96435722411831 → 96435722411831 | 21 | 0 | - | 11 / 0 |
| `286FPmvj` | `5HuvUqWN` | DEV_SELF_DUMP | 1.00,1.02,1.00,1.00,1.00 | 0.81 | 96435722411831 → 96435722411831 | 10 | 0 | - | 20 / 0 |
| `DUXiNyNT` | `7f7S9Qkz` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 34612903225806 → 34612903225806 | 2 | 0 | - | 5 / 0 |
| `4bpZqq8m` | `7f7S9Qkz` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 29766917293233 → 29766917293233 | 934 | 0 | - | 5 / 0 |
| `2PDErFvY` | `7f7S9Qkz` | RUG_LIKE | 2.16,2.16,2.16,2.16,2.16 | 0.99 | 35616822429906 → 35616822429906 | 5 | 0 | - | 58 / 0 |
| `E4pLGRhN` | `cy3kzPip` | RUG_LIKE | 1.00,1.08,1.00,1.12,1.18 | 0.48 | 20000000000000 → 20000000000000 | 28 | 0 | - | 455 / 0 |
| `4i1Dg9EC` | `cy3kzPip` | DEV_SELF_DUMP | 1.00,1.16,1.00,1.00,1.00 | 0.84 | 49470588235294 → 49470588235294 | 5 | 0 | - | 26 / 0 |
| `8QDbjmiz` | `cy3kzPip` | QUIET | 1.31,-,-,-,- | NaN | 49470588235294 → 49470588235294 | 1 | 0 | - | 22 / 0 |
| `ExuZ8YGa` | `cy3kzPip` | RUG_LIKE | 1.27,1.08,1.00,1.00,- | 0.79 | 27870129870129 → 27870129870129 | 6 | 0 | - | 441 / 0 |
| `6Yhyd9Gu` | `cy3kzPip` | RUG_LIKE | 1.24,1.00,1.16,1.04,1.00 | 0.56 | 50283558379666 → 50283558379666 | 6 | 0 | - | 166 / 0 |
| `GDBny2qK` | `cy3kzPip` | RUG_LIKE | 1.70,2.59,1.88,1.97,1.72 | 0.63 | 30000000000000 → 39254311916833 | 270 | 0 | - | 1778 / 0 |
| `FJFDd3HE` | `cy3kzPip` | RUG_LIKE | 1.08,1.00,1.00,1.02,1.17 | 0.47 | 27870129870129 → 20902597402597 | 23 | 0 | - | 662 / 0 |
| `AeWJ23rg` | `6es4Y1iR` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 34199203120618 → 34199203120618 | 0 | 0 | - | 21 / 0 |
| `3S4TGWMQ` | `6es4Y1iR` | QUIET | -,-,-,-,- | NaN | 17065356608426 → 17065356608426 | 1 | 0 | - | 40 / 0 |
| `G1xtVU6p` | `6es4Y1iR` | UNKNOWN | 1 failed requests | | | | | | |
| `3sNo1kKG` | `6es4Y1iR` | RUG_LIKE | 1.37,1.04,1.11,1.21,1.25 | 0.39 | 34199203120618 → 34199203120618 | 14 | 0 | - | 644 / 0 |
| `HPjFaV7n` | `6es4Y1iR` | CENSORED | window open | | | | | | |
| `AC4L5ABT` | `G52T6Xwg` | RUG_LIKE | 1.00,1.00,1.01,1.01,- | 0.39 | 34258118825299 → 34258118825299 | 4 | 0 | - | 50 / 0 |
| `CnmdQp5B` | `Gmg5eq2T` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,- | 0.39 | 34209561875547 → 34209561875547 | 6 | 0 | - | 29 / 0 |

Data quality: requests 4338, retried 798, unrecovered 1, getTransaction holes 1; 2271 s.
