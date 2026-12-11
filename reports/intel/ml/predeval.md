# Live prediction check (A precision, B lead time, C generalization) — run at 1797011581730

K28 rules: only scores BEFORE the recipient's create; lead time from the FIRST score >= tau; created = within horizon H after that score; recipients whose H has not closed are censored (left out). 21158 scored recipients.

## Horizon H = 1 h

base rate (all scored recipients with a closed horizon, sampling-weighted): 0.43 % of 14378 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 4679 | 272 | 5.8 % [5.2-6.5 %] | 13.4x |
| 0.1 | 2124 | 192 | 9.0 % [7.9-10.3 %] | 20.9x |
| 0.3 | 364 | 99 | 27.2 % [22.9-32.0 %] | 62.9x |
| 0.5 | 114 | 56 | 49.1 % [40.1-58.2 %] | 113.5x |
| 0.7 | 48 | 29 | 60.4 % [46.3-73.0 %] (too few: < 30 created) | 139.6x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 272 | 250 s | 13 s | 1831 s | 259 |
| 0.1 | 192 | 267 s | 21 s | 2012 s | 188 |
| 0.3 | 99 | 261 s | 17 s | 1820 s | 96 |
| 0.5 | 56 | 396 s | 21 s | 2183 s | 55 |
| 0.7 | 29 | 332 s | 12 s | 2183 s | 29 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 676 | 103 | 15.2 % [12.7-18.1 %] |
| 0.3 | 149 | 66 | 44.3 % [36.6-52.3 %] |
| 0.5 | 61 | 39 | 63.9 % [51.4-74.8 %] |

## Horizon H = 24 h

base rate (all scored recipients with a closed horizon, sampling-weighted): 1.63 % of 7723 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 1943 | 289 | 14.9 % [13.4-16.5 %] | 9.1x |
| 0.1 | 792 | 199 | 25.1 % [22.2-28.3 %] | 15.4x |
| 0.3 | 147 | 101 | 68.7 % [60.8-75.6 %] | 42.2x |
| 0.5 | 75 | 56 | 74.7 % [63.8-83.1 %] | 45.9x |
| 0.7 | 37 | 29 | 78.4 % [62.8-88.6 %] (too few: < 30 created) | 48.2x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 289 | 267 s | 14 s | 2535 s | 276 |
| 0.1 | 199 | 292 s | 21 s | 2336 s | 195 |
| 0.3 | 101 | 267 s | 17 s | 2183 s | 98 |
| 0.5 | 56 | 396 s | 21 s | 2183 s | 55 |
| 0.7 | 29 | 332 s | 12 s | 2183 s | 29 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 104 | 104 | 100.0 % [96.4-100.0 %] |
| 0.3 | 66 | 66 | 100.0 % [94.5-100.0 %] |
| 0.5 | 39 | 39 | 100.0 % [91.0-100.0 %] |

## Horizon H = 72 h (owner horizon)

base rate (all scored recipients with a closed horizon, sampling-weighted): 1.63 % of 7723 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 1943 | 289 | 14.9 % [13.4-16.5 %] | 9.1x |
| 0.1 | 792 | 199 | 25.1 % [22.2-28.3 %] | 15.4x |
| 0.3 | 147 | 101 | 68.7 % [60.8-75.6 %] | 42.2x |
| 0.5 | 75 | 56 | 74.7 % [63.8-83.1 %] | 45.9x |
| 0.7 | 37 | 29 | 78.4 % [62.8-88.6 %] (too few: < 30 created) | 48.2x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 289 | 267 s | 14 s | 2535 s | 276 |
| 0.1 | 199 | 292 s | 21 s | 2336 s | 195 |
| 0.3 | 101 | 267 s | 17 s | 2183 s | 98 |
| 0.5 | 56 | 396 s | 21 s | 2183 s | 55 |
| 0.7 | 29 | 332 s | 12 s | 2183 s | 29 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 104 | 104 | 100.0 % [96.4-100.0 %] |
| 0.3 | 66 | 66 | 100.0 % [94.5-100.0 %] |
| 0.5 | 39 | 39 | 100.0 % [91.0-100.0 %] |
