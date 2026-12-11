# Algorithm 1 — creators caught by the live funding filter (step T1, read-only)

Program `alg1eval` (see its header for the rules). Data: DuckDB `launches`, `funding_pos_v2`, `transfers_sample`.
Times are chain time (slot × 0.214 s), not receive time.

## 1. Creates caught, by path

known creator = the fee payer created an earlier coin; clean = a funding passed every noise rule.

|              path              | creates | funding_visible | pct_visible | clean | pct_clean |
|--------------------------------|--------:|----------------:|------------:|------:|----------:|
| first create seen              | 4486    | 1853            | 41.3        | 675   | 15.0      |
| known creator (created before) | 13809   | 4437            | 32.1        | 1233  | 8.9       |
| NULL                           | 18295   | 6290            | 34.4        | 1908  | 10.4      |

## 2. Upper bound if a known-creator path is added

today = clean funding only; + known = clean funding OR the fee payer created before (a watch list of past creators).

| creates | today | pct_today | with_known_path | pct_with_known_path |
|--------:|------:|----------:|----------------:|--------------------:|
| 18295   | 1908  | 10.4      | 14484           | 79.2                |

## 3. Which rule removed the creator fundings (first-create path only)

per create: the rules its visible fundings got (a create can count under several rules).

|       rule        | creates | pct_of_first_creates | fundings | median_sol |
|-------------------|--------:|---------------------:|---------:|-----------:|
| below_min         | 1029    | 22.9                 | 1921     | 0.04       |
| keep              | 675     | 15.0                 | 753      | 1.77       |
| above_max         | 203     | 4.5                  | 209      | 253.734    |
| busy_sender       | 108     | 2.4                  | 108      | 1.491      |
| return_flow       | 13      | 0.3                  | 17       | 2.063      |
| program_flow      | 6       | 0.1                  | 6        | 5.785      |
| airdrop_fanout    | 3       | 0.1                  | 3        | 3.059      |
| infra_split_fresh | 1       | 0.0                  | 1        | 4.4        |

## 4. Shadow sweep of the minimum (first-create path; upper bound, see header)

recall = first creates with a funding >= min that was `keep` or `below_min`; volume = sampled plain transfers with the same test, per hour.

| min_sol | creates_kept | recall_pct | candidates_per_h | creates_per_100_candidates |
|--------:|-------------:|-----------:|-----------------:|---------------------------:|
| 0.01    | 1356         | 30.2       | 2913.0           | 0.168                      |
| 0.02    | 1274         | 28.4       | 2454.0           | 0.188                      |
| 0.05    | 1104         | 24.6       | 1537.0           | 0.26                       |
| 0.10    | 953          | 21.2       | 1210.0           | 0.285                      |
| 0.20    | 810          | 18.1       | 961.0            | 0.305                      |
| 0.40    | 675          | 15.0       | 731.0            | 0.334                      |

## 5. Funding -> create delay of the visible fundings (10-min buckets)

the RAM window is 1 h; a flat distribution up to the edge means older fundings are cut off.

|  bucket   | fundings | pct  |
|-----------|---------:|-----:|
| 0-10 min  | 6884     | 56.1 |
| 10-20 min | 3114     | 25.4 |
| 20-30 min | 1880     | 15.3 |
| 30-40 min | 399      | 3.2  |

## 6. Known creators: time since the same wallet's previous create

how long a watch list must remember a past creator to see its next create.

| known_creates | median_min | pct_le_1h | pct_le_6h | pct_le_24h | pct_le_72h |
|--------------:|-----------:|----------:|----------:|-----------:|-----------:|
| 13809         | 1.7        | 92.5      | 98.2      | 98.9       | 98.9       |

## 7. Watch-list size

distinct past creators a known-creator path would have to watch (all creates in `launches` up to the window end).

| creators_ever | creators_in_window | repeat_creators_in_window | window_h |
|--------------:|-------------------:|--------------------------:|---------:|
| 5378          | 4695               | 1575                      | 276.4    |

