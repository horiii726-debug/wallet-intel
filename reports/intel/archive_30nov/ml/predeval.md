# Live prediction check (A precision, B lead time, C generalization) — run at 1796032546274

scored recipients = transfers scored by the live ML (ml_scores), before any create; created = a launch by that wallet afterwards (until now, censored); last hour excluded.

## A. Did the predicted wallets create a coin?

| p_create >= | recipients | created | precision [95 % CI] | base rate (all scored, weighted) | lift |
|---|---|---|---|---|---|
| 0.05 | 281 | 8 | 2.8 % [1.4-5.5 %] (too few: < 30 created) | 0.40 % | 7.0x |
| 0.1 | 110 | 5 | 4.5 % [2.0-10.2 %] (too few: < 30 created) | 0.40 % | 11.2x |
| 0.3 | 10 | 1 | 10.0 % [1.8-40.4 %] (too few: < 30 created) | 0.40 % | 24.7x |
| 0.5 | 6 | 0 | 0.0 % [0.0-39.0 %] (too few: < 30 created) | 0.40 % | 0.0x |
| 0.7 | 3 | 0 | 0.0 % [0.0-56.1 %] (too few: < 30 created) | 0.40 % | 0.0x |

## B. Lead time: how long before CREATE was the wallet flagged?

| p_create >= | creators flagged | median | p10 | p90 | flagged >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 8 | 273 s | 15 s | 585 s | 8 |
| 0.3 | 1 | 17 s | 17 s | 17 s | 1 |
| 0.5 | 0 | NaN s | NaN s | NaN s | NaN |

## C. Generalization: later half of the data, funders NEVER seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 27 | 1 | 3.7 % [0.7-18.3 %] (too few) |
| 0.3 | 1 | 0 | 0.0 % [0.0-79.3 %] (too few) |
| 0.5 | 1 | 0 | 0.0 % [0.0-79.3 %] (too few) |
