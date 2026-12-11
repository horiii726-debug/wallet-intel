# How real Pump.fun creators were funded (PAST real data, Alchemy RPC)

Sampled CREATEs spread over the window: 200 rows, 197 decoded with creator history (TXFAIL/NOCREATE: 3).

| last SOL received before CREATE (≥ 0.01 SOL, newest 10 txs) | creators |
|---|---|
| < 0.1 SOL | 37/65 = 0.569 [0.448, 0.682] |
| 0.1–0.5 | 15/65 = 0.231 [0.145, 0.346] |
| 0.5–1 | 3/65 = 0.046 [0.016, 0.127] |
| 1–3 | 6/65 = 0.092 [0.043, 0.187] |
| 3–6 | 2/65 = 0.031 [0.008, 0.105] |
| 6–20 | 1/65 = 0.015 [0.003, 0.082] |
| ≥ 20 | 1/65 = 0.015 [0.003, 0.082] |

p10 / p50 / p90 = 0.020 / 0.082 / 1.841 (n 65)

| delay last SOL received → CREATE (minutes) | creators |
|---|---|
| < 1 min | 23/65 = 0.354 [0.249, 0.475] |
| 1–10 min | 25/65 = 0.385 [0.276, 0.506] |
| 10–60 min | 12/65 = 0.185 [0.109, 0.296] |
| 1–24 h | 4/65 = 0.062 [0.024, 0.148] |
| > 24 h | 1/65 = 0.015 [0.003, 0.082] |

p10 / p50 / p90 = 0.000 / 2.300 / 39.560 (n 65)

Creators with no incoming SOL in their newest 10 txs before CREATE: 132/197 = 0.670 [0.602, 0.732].

That last transfer was the wallet's FIRST funding (fresh wallet): 15/65 = 0.231 [0.145, 0.346].

| creator SOL balance right before CREATE | creators |
|---|---|
| < 0.1 SOL | 53/197 = 0.269 [0.212, 0.335] |
| 0.1–0.5 | 39/197 = 0.198 [0.148, 0.259] |
| 0.5–1 | 25/197 = 0.127 [0.087, 0.181] |
| 1–3 | 28/197 = 0.142 [0.100, 0.198] |
| 3–6 | 12/197 = 0.061 [0.035, 0.103] |
| 6–20 | 14/197 = 0.071 [0.043, 0.116] |
| ≥ 20 | 26/197 = 0.132 [0.092, 0.186] |

p10 / p50 / p90 = 0.000 / 0.744 / 25.246 (n 197)

| first-ever funding of the creator wallet | creators |
|---|---|
| < 0.1 SOL | 4/66 = 0.061 [0.024, 0.146] |
| 0.1–0.5 | 30/66 = 0.455 [0.340, 0.574] |
| 0.5–1 | 9/66 = 0.136 [0.073, 0.239] |
| 1–3 | 17/66 = 0.258 [0.167, 0.374] |
| 3–6 | 1/66 = 0.015 [0.003, 0.081] |
| 6–20 | 2/66 = 0.030 [0.008, 0.104] |
| ≥ 20 | 3/66 = 0.045 [0.016, 0.125] |

p10 / p50 / p90 = 0.113 / 0.486 / 2.248 (n 66)

| creator txs before CREATE (wallet age in txs) | creators |
|---|---|
| 0–2 (brand new) | 49/197 = 0.249 [0.194, 0.314] |
| 3–10 | 8/197 = 0.041 [0.021, 0.078] |
| 11–100 | 14/197 = 0.071 [0.043, 0.116] |
| 101–1000 | 31/197 = 0.157 [0.113, 0.215] |
| > 1000 | 95/197 = 0.482 [0.413, 0.552] |

p10 / p50 / p90 = 0.000 / 878.000 / 3000.000 (n 197)

Serial creators (created another coin before this one, in the 7-day index): 132/197 = 0.670 [0.602, 0.732].

## Same sender behind several creators (last SOL before CREATE)

Senders with ≥ 2 sampled creators: 7 (covering 23 creators).

- `FHpcNSe6tb2n15bAdq4BkeYWGyZKFD7yLYrH92ng7wCT` → 10 creators
- `iGdFcQoyR2MwbXMHQskhmNsqddZ6rinsipHc4TNSdwu` → 3 creators
- `F7p3dFrjRTbtRp8FRF6qHLomXbKRBzpvBLjtQcfcgmNe` → 2 creators
- `AxiomRXZAq1Jgjj9pHmNqVP7Lhu67wLXZJZbaK87TTSk` → 2 creators
- `8DfHuYFv7VQ6wgcGtVDN2vtFn5ezF52hHNtPWYcqm8hU` → 2 creators
- `6tckHFBpiJ8YgYN8FUskvtvTpXQZ55g5LHeo1kvELoDQ` → 2 creators
- `2pvVnMzjFqXoq2W1huXQwAMnxtAuJTxXieGDg9ebSBnG` → 2 creators
