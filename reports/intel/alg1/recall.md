# Algorithm 1 — creators caught by the live funding filter (step T1, read-only)

Program `alg1eval` (see its header for the rules). Data: DuckDB `launches`, `funding_pos_v2`, `transfers_sample`.
Times are chain time (slot × 0.214 s), not receive time.

## 1. Creates caught, by path

known creator = the fee payer created an earlier coin; clean = a funding passed every noise rule.

|              path              | creates | funding_visible | pct_visible | clean | pct_clean |
|--------------------------------|--------:|----------------:|------------:|------:|----------:|
| first create seen              | 6778    | 2756            | 40.7        | 1465  | 21.6      |
| known creator (created before) | 24819   | 8358            | 33.7        | 4492  | 18.1      |
| NULL                           | 31597   | 11114           | 35.2        | 5957  | 18.9      |

## 2. Upper bound if a known-creator path is added

today = clean funding only; + known = clean funding OR the fee payer created before (a watch list of past creators).

| creates | today | pct_today | with_known_path | pct_with_known_path |
|--------:|------:|----------:|----------------:|--------------------:|
| 31597   | 5957  | 18.9      | 26284           | 83.2                |

## 3. Which rule removed the creator fundings (first-create path only)

per create: the rules its visible fundings got (a create can count under several rules).

|       rule        | creates | pct_of_first_creates | fundings | median_sol |
|-------------------|--------:|---------------------:|---------:|-----------:|
| keep              | 1465    | 21.6                 | 2059     | 0.719      |
| below_min         | 1106    | 16.3                 | 2010     | 0.04       |
| above_max         | 220     | 3.2                  | 226      | 256.412    |
| busy_sender       | 121     | 1.8                  | 121      | 1.426      |
| program_flow      | 19      | 0.3                  | 19       | 0.207      |
| return_flow       | 14      | 0.2                  | 18       | 2.082      |
| airdrop_fanout    | 7       | 0.1                  | 7        | 3.059      |
| infra_split_fresh | 1       | 0.0                  | 1        | 4.4        |

## 4. Shadow sweep of the minimum (first-create path; upper bound, see header)

recall = first creates with a funding >= min that was `keep` or `below_min`; volume = sampled plain transfers with the same test, per hour.

| min_sol | creates_kept | recall_pct | candidates_per_h | creates_per_100_candidates |
|--------:|-------------:|-----------:|-----------------:|---------------------------:|
| 0.01    | 2144         | 31.6       | 4402.0           | 0.172                      |
| 0.02    | 2051         | 30.3       | 3762.0           | 0.193                      |
| 0.05    | 1763         | 26.0       | 2544.0           | 0.245                      |
| 0.10    | 1572         | 23.2       | 2077.0           | 0.268                      |
| 0.20    | 1386         | 20.4       | 1712.0           | 0.287                      |
| 0.40    | 1078         | 15.9       | 1334.0           | 0.286                      |

## 5. Funding -> create delay of the visible fundings (10-min buckets)

the RAM window is 1 h; a flat distribution up to the edge means older fundings are cut off.

|  bucket   | fundings | pct  |
|-----------|---------:|-----:|
| 0-10 min  | 12545    | 54.7 |
| 10-20 min | 5559     | 24.3 |
| 20-30 min | 3972     | 17.3 |
| 30-40 min | 838      | 3.7  |

## 6. Known creators: time since the same wallet's previous create

how long a watch list must remember a past creator to see its next create.

| known_creates | median_min | pct_le_1h | pct_le_6h | pct_le_24h | pct_le_72h |
|--------------:|-----------:|----------:|----------:|-----------:|-----------:|
| 24819         | 1.5        | 93.0      | 98.1      | 98.7       | 98.7       |

## 7. Watch-list size

distinct past creators a known-creator path would have to watch (all creates in `launches` up to the window end).

| creators_ever | creators_in_window | repeat_creators_in_window | window_h |
|--------------:|-------------------:|--------------------------:|---------:|
| 7455          | 6801               | 2323                      | 282.4    |

