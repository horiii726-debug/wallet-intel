# Backtest on REAL captured data (Yellowstone gRPC, 6.2 min of data)

Data: 18078 wallets, 33579 SOL transfers, 17 CREATE, 2322 curve trades (AMM trades without mint dropped: 5323). Warm-up = first 1.2 min; earlier half → later half split at minute 3.7.

## Step 3 kill test (repeat funders found in the earlier half, tested in the later half; H = 5 min)

| mode | repeat funders | conversion of their fresh recipients | base rate (all fresh fundings) | creates in later half by them | lead median s |
|---|---|---|---|---|---|
| Direct | 0 | 0/0 = 0.000 [0.000, 1.000] | 0/0 = 0.000 [0.000, 1.000] | 0 | n/a |
| Upstream | 0 | 0/0 = 0.000 [0.000, 1.000] | 0/0 = 0.000 [0.000, 1.000] | 0 | n/a |

Base rate over the whole window: fresh wallets funded ≥ 0.1 SOL that CREATE within 5 min: 0/0 = 0.000 [0.000, 1.000].

## Step 4 families

Evidence edges 10 (return flows E5: 0), joins 0, families (size ≥ 2) 0, collector hits 0.

## Step 6 outcomes (entry ≥ 3 s, 3-min horizon)

Coins closed 13 of 17 (censored 4). Labels {"Decline": 1, "Quiet": 3, "Healthy": 1, "RugLike": 8}. Peak from reachable entry p50/p90/max = 1.01× / 2.42× / 2.7734699249247408. Good (peak ≥ 2×): 1/13 = 0.077 [0.014, 0.333]. Rug-like: 8/13 = 0.615 [0.355, 0.823]. Dev first material sell p10/p50/p90 = 11.0 / 36.2 / 73.0 s (n 4).

## Steps 7–8 and Q1–Q3

QUALIFIED families at any funding: 0 events; launches with a QUALIFIED family at CREATE: 0. GOOD-family trading signals: 0.

Model training (Step 8) needs positives from qualified families: 0 positives → not trainable on this window (04 §0.5: < 30 events = too few).

