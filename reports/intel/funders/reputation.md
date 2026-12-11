# Funder reputation (09 §5–§6.1) — `cdata rep`, coins labelled by `cdata coins2` (data/intel/onchain/track_coins.tsv)

Funder record = coins created by its recipients AFTER it funded them (index window). Main wallet M = followed up through relays (young, ≤ 20 txs, forwarded ≥ 80 %). Verdict rules (config): INCOMPLETE on any data error; NONE 0 creators; WEAK 1; TOO_FEW < 3 closed coins; SKIP_BAD bad Wilson LB ≥ 0.6; WATCH_GOOD good Wilson LB > 0.5; else MIXED. Bad = RUG_LIKE / DEV_SELF_DUMP / QUIET / DECLINE; good = HEALTHY / GRADUATED / WINNER.

| funder | hop | main wallet | verdict (A / M) | recipients (fresh) | creators | coins closed: good / bad | best peak × (d 3 s) | labels |
|---|---|---|---|---|---|---|---|---|
| `4pXSvjZx` | 0 | `5EXktgmk` | WEAK / INCOMPLETE | 1 (1) | 1 | 1: 0 / 1 | 1.00 | DEV_SELF_DUMP 1 |
| `5HuvUqWN` | 0 | `5HuvUqWN` | MIXED / MIXED | 8 (4) | 3 | 4: 0 / 4 | 1.09 | DEV_SELF_DUMP 4 |
| `6es4Y1iR` | 0 | `6es4Y1iR` | MIXED / MIXED | 60 (40) | 5 | 3: 0 / 3 | 1.04 | CENSORED 1, DEV_SELF_DUMP 1, QUIET 1, RUG_LIKE 1, UNKNOWN 1 |
| `7f7S9Qkz` | 0 | `7f7S9Qkz` | MIXED / MIXED | 9 (9) | 2 | 3: 0 / 3 | 2.16 | DEV_SELF_DUMP 2, RUG_LIKE 1 |
| `CS9o4WvY` | 0 | `Gmg5eq2T` | WEAK / TOO_FEW | 2 (1) | 1 | 1: 1 / 0 | 5.61 | GRADUATED 1 |
| `Fj9iRU76` | 0 | `G52T6Xwg` | WEAK / INCOMPLETE | 3 (2) | 1 | 1: 0 / 1 | 2.23 | RUG_LIKE 1 |
| `cy3kzPip` | 0 | `cy3kzPip` | SKIP_BAD / SKIP_BAD | 33 (21) | 7 | 7: 0 / 7 | 2.59 | DEV_SELF_DUMP 1, QUIET 1, RUG_LIKE 5 |
| `5EXktgmk` | 1 | `5EXktgmk` | INCOMPLETE / INCOMPLETE | 0 (0) | 0 | 0: 0 / 0 | - |  |
| `9tgBPp4q` | 1 | `Gmg5eq2T` | NONE / TOO_FEW | 2 (1) | 0 | 0: 0 / 0 | - |  |
| `G52T6Xwg` | 1 | `G52T6Xwg` | INCOMPLETE / INCOMPLETE | 2 (2) | 1 | 1: 0 / 1 | 1.00 | RUG_LIKE 1 |
| `4XeLuXJV` | 2 | `Gmg5eq2T` | NONE / TOO_FEW | 3 (2) | 0 | 0: 0 / 0 | - |  |
| `Gmg5eq2T` | 3 | `Gmg5eq2T` | WEAK / TOO_FEW | 2 (1) | 1 | 1: 0 / 1 | 1.00 | DEV_SELF_DUMP 1 |

Verdicts: [("INCOMPLETE", 2), ("MIXED", 3), ("NONE", 2), ("SKIP_BAD", 1), ("WEAK", 4)]. Recipients 122 (of which created ≥ 1 coin in the index: 22).

## Recipients that created coins (whole record in the index)

| recipient | coins | closed: good / bad | best peak × |
|---|---|---|---|
| `J5odWj3r` | 2 | 2: 0 / 2 | 1.00 |
| `3q957c57` | 2 | 2: 0 / 2 | 1.07 |
| `Fj9iRU76` | 1 | 1: 0 / 1 | 1.00 |
| `4PrKDNxg` | 1 | 1: 0 / 1 | 1.08 |
| `DAR55sNY` | 1 | 1: 0 / 1 | 2.16 |
| `H9xE6P45` | 1 | 1: 0 / 1 | 1.16 |
| `E63GGqsk` | 1 | 1: 0 / 1 | - |
| `4XeLuXJV` | 1 | 1: 0 / 1 | 1.00 |
| `4nBDvf2S` | 1 | 0: 0 / 0 | - |
| `BhahFp6d` | 1 | 1: 0 / 1 | 1.00 |
| `7ysyYuY2` | 1 | 1: 0 / 1 | 2.59 |
| `293Et7yJ` | 1 | 1: 0 / 1 | - |
| `GnT8unim` | 1 | 1: 0 / 1 | 1.00 |
| `4hfhrqcM` | 1 | 1: 0 / 1 | 1.08 |
| `552pFofj` | 1 | 1: 0 / 1 | 1.09 |
| `Dd8a1pwQ` | 1 | 1: 1 / 0 | 5.61 |
| `CVQGgSYA` | 1 | 1: 0 / 1 | 1.00 |
| `BJGBij8S` | 1 | 1: 0 / 1 | 1.04 |
| `9Nc7dv6z` | 1 | 1: 0 / 1 | 1.00 |
| `3U8Y7EoJ` | 1 | 1: 0 / 1 | 1.02 |
| `6oiMymW4` | 1 | 1: 0 / 1 | 2.23 |
| `DEZihWxU` | 1 | 0: 0 / 0 | - |
