# ptrain rep — P(recipient creates a coin within 48 h | transfer A → R)

Offline, 0 RPC calls. Loss = log-loss + L2 (Newton). Judged on held-out data only.

- input `data/intel/onchain/expand2.tsv`: funders by status [("busy", 192), ("incomplete", 18), ("ok", 750)]; only `ok` funders are used (busy / incomplete get no rows, DQ2)
- events 2526; label not closed (outside CREATE index window 1795228796..1795840792) 274 → dropped
- DQ10 truncation test (features recomputed after deleting all later rows): 0 mismatches (must be 0)
- label = recipient created within 48 h (CREATE index + decoded creator, `cdata expand`); funder history = expand window (its sampled fundings ± 48 h, ≤ 20 recipients), not the full 30-day record
- NOT in this data yet: main wallet M above relays (trace-up), outcomes of the funder's earlier coins (no 48 h outcome closes inside a 4-day window)

Rows 2252, positives 15/2252 = 0.7 % [0.4, 1.1], funders 713.

| day (unix/86400) | rows | positives |
|---|---|---|
| 20778 | 378 | 2 |
| 20779 | 425 | 3 |
| 20780 | 471 | 4 |
| 20781 | 502 | 1 |
| 20782 | 426 | 4 |
| 20783 | 50 | 1 |

## Held-out tests

### 1. time split (train days < 20782, test days ≥ 20782; same funders may appear in both)

train rows 1776 (positives 10, funders 550), test rows 476 (positives 5, funders 214).

λ = 0.1 (train CV log-loss 0.001: 0.032, 0.01: 0.028, 0.1: 0.027, 1: 0.032, 10: 0.035). Train log-loss 0.0251 (in-sample, not a result) vs test 0.0716.

| model (test) | log-loss | gain vs base | Brier skill | AUC | PR-AUC | top 1 % precision | top 10 precision |
|---|---|---|---|---|---|---|---|
| base rate 0.0059 | 0.0598 | +0.0 % | 0.0000 | 0.500 | 0.013 | 0/4 = 0.0 % [0.0, 49.0] | 0/10 = 0.0 % [0.0, 27.8] |
| rule: funder conversion as-of t (09 §6.2 step 1) | 0.0516 | +13.6 % | 0.0285 | 0.725 | 0.084 | 0/4 = 0.0 % [0.0, 49.0] | 1/10 = 10.0 % [1.8, 40.4] |
| logistic (L2) | 0.0716 | -19.9 % | -0.5672 | 0.904 | 0.125 | 1/4 = 25.0 % [4.6, 69.9] | 1/10 = 10.0 % [1.8, 40.4] |

**DQ12 alarm: test AUC > 0.9 — treated as a bug / leak until disproven.**

### 2. funder-disjoint (1/3 of funders by hash held out; any day)

train rows 1461 (positives 13, funders 467), test rows 791 (positives 2, funders 246).

λ = 0.1 (train CV log-loss 0.001: 0.068, 0.01: 0.053, 0.1: 0.047, 1: 0.049, 10: 0.051). Train log-loss 0.0423 (in-sample, not a result) vs test 0.0175.

| model (test) | log-loss | gain vs base | Brier skill | AUC | PR-AUC | top 1 % precision | top 10 precision |
|---|---|---|---|---|---|---|---|
| base rate 0.0092 | 0.0211 | +0.0 % | 0.0000 | 0.500 | 0.005 | 0/7 = 0.0 % [0.0, 35.4] | 0/10 = 0.0 % [0.0, 27.8] |
| rule: funder conversion as-of t (09 §6.2 step 1) | 0.0161 | +23.9 % | 0.0462 | 0.646 | 0.252 | 1/7 = 14.3 % [2.6, 51.3] | 1/10 = 10.0 % [1.8, 40.4] |
| logistic (L2) | 0.0175 | +16.9 % | 0.0443 | 0.592 | 0.502 | 1/7 = 14.3 % [2.6, 51.3] | 1/10 = 10.0 % [1.8, 40.4] |

### 3. H4 forward test: later days AND unseen funders (the answer to "can the algorithm tell them apart")

train rows 1176 (positives 8, funders 368), test rows 191 (positives 0, funders 81).

**Not enough positives to train or to test** (needs ≥ 3 in train and ≥ 1 in test). No result.

## Model on all rows (λ = 0.1)

| feature | mean | sd | weight (per sd) |
|---|---|---|---|
| ln_sol | 0.2432 | 1.3449 | +0.021 |
| r_fresh | 0.8339 | 0.3721 | +0.007 |
| round_0.1 | 0.0644 | 0.2454 | +0.003 |
| ln1p_prior_recips | 1.1871 | 1.0341 | -0.005 |
| ln1p_known_creators | 0.0093 | 0.0949 | +0.093 |
| conv_shrunk | 0.0057 | 0.0066 | +0.067 |
| exact_repeat_creator_amt | 0.0013 | 0.0365 | +0.081 |
| ln1p_prior_same_amt | 0.1407 | 0.4419 | -0.014 |
| ln1p_gap_prev_s | 8.6560 | 3.5650 | -0.009 |
| creator_last_24h | 0.0084 | 0.0915 | +0.122 |
| hour_sin | -0.2155 | 0.6901 | -0.003 |
| hour_cos | 0.0426 | 0.6895 | +0.025 |
