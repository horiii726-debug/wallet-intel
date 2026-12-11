# Live prediction check (A precision, B lead time, C generalization) — run at 1797022224988

K28 rules: only scores BEFORE the recipient's create; lead time from the FIRST score >= tau; created = within horizon H after that score; recipients whose H has not closed are censored (left out). 36075 scored recipients.

## Horizon H = 1 h

base rate (all scored recipients with a closed horizon, sampling-weighted): 0.32 % of 31855 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 9187 | 572 | 6.2 % [5.8-6.7 %] | 19.7x |
| 0.1 | 4613 | 439 | 9.5 % [8.7-10.4 %] | 30.2x |
| 0.3 | 1217 | 272 | 22.4 % [20.1-24.8 %] | 70.8x |
| 0.5 | 445 | 167 | 37.5 % [33.2-42.1 %] | 118.9x |
| 0.7 | 186 | 93 | 50.0 % [42.9-57.1 %] | 158.4x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 572 | 239 s | 9 s | 2154 s | 550 |
| 0.1 | 439 | 232 s | 9 s | 2238 s | 427 |
| 0.3 | 272 | 201 s | 9 s | 2249 s | 266 |
| 0.5 | 167 | 199 s | 9 s | 1826 s | 164 |
| 0.7 | 93 | 163 s | 9 s | 2183 s | 93 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 2620 | 328 | 12.5 % [11.3-13.8 %] |
| 0.3 | 869 | 226 | 26.0 % [23.2-29.0 %] |
| 0.5 | 346 | 144 | 41.6 % [36.5-46.9 %] |

## Horizon H = 24 h

base rate (all scored recipients with a closed horizon, sampling-weighted): 3.88 % of 8106 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 2293 | 639 | 27.9 % [26.1-29.7 %] | 7.2x |
| 0.1 | 1082 | 489 | 45.2 % [42.3-48.2 %] | 11.7x |
| 0.3 | 354 | 308 | 87.0 % [83.1-90.1 %] | 22.4x |
| 0.5 | 205 | 186 | 90.7 % [86.0-94.0 %] | 23.4x |
| 0.7 | 112 | 104 | 92.9 % [86.5-96.3 %] | 23.9x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 639 | 321 s | 10 s | 3894 s | 617 |
| 0.1 | 489 | 303 s | 11 s | 3648 s | 477 |
| 0.3 | 308 | 332 s | 9 s | 4295 s | 302 |
| 0.5 | 186 | 328 s | 9 s | 3648 s | 183 |
| 0.7 | 104 | 223 s | 9 s | 3648 s | 104 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 363 | 363 | 100.0 % [99.0-100.0 %] |
| 0.3 | 253 | 253 | 100.0 % [98.5-100.0 %] |
| 0.5 | 160 | 160 | 100.0 % [97.7-100.0 %] |

## Horizon H = 72 h (owner horizon)

base rate (all scored recipients with a closed horizon, sampling-weighted): 3.88 % of 8106 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 2293 | 639 | 27.9 % [26.1-29.7 %] | 7.2x |
| 0.1 | 1082 | 489 | 45.2 % [42.3-48.2 %] | 11.7x |
| 0.3 | 354 | 308 | 87.0 % [83.1-90.1 %] | 22.4x |
| 0.5 | 205 | 186 | 90.7 % [86.0-94.0 %] | 23.4x |
| 0.7 | 112 | 104 | 92.9 % [86.5-96.3 %] | 23.9x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 639 | 321 s | 10 s | 3894 s | 617 |
| 0.1 | 489 | 303 s | 11 s | 3648 s | 477 |
| 0.3 | 308 | 332 s | 9 s | 4295 s | 302 |
| 0.5 | 186 | 328 s | 9 s | 3648 s | 183 |
| 0.7 | 104 | 223 s | 9 s | 3648 s | 104 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 363 | 363 | 100.0 % [99.0-100.0 %] |
| 0.3 | 253 | 253 | 100.0 % [98.5-100.0 %] |
| 0.5 | 160 | 160 | 100.0 % [97.7-100.0 %] |
