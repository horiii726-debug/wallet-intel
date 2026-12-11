# Transfer patterns BEFORE a CREATE vs ordinary fundings (PAST real data, `cdata pre`)

Rows by kind:status [("neg:censored", 1), ("neg:ok", 19), ("pos:no_funding_in_6", 16), ("pos:ok", 4)].

Positive = last SOL transfer (≥ 0.05 SOL, System Transfer) into a creator before its CREATE (newest 6 txs). Negative = funding ≥ 0.05 SOL to a fresh wallet from sampled blocks whose recipient did NOT create within 48 h. Main comparison uses positives where the creator was FRESH at the funding (same population as the negatives): 1 of 4 positives ok. Negatives whose recipient DID create: 1. Not a base rate: positives and negatives are sampled separately; the table shows shares and the lift (share pos / share neg).

## amount (SOL)

| bucket | positives | negatives | lift |
|---|---|---|---|
| < 0.1 | 0/1 = 0.000 [0.000, 0.793] | 6/18 = 0.333 [0.163, 0.563] | 0.00 |
| 0.1–0.5 | 0/1 = 0.000 [0.000, 0.793] | 5/18 = 0.278 [0.125, 0.509] | 0.00 |
| 0.5–1 | 0/1 = 0.000 [0.000, 0.793] | 4/18 = 0.222 [0.090, 0.452] | 0.00 |
| 1–2 | 1/1 = 1.000 [0.207, 1.000] | 1/18 = 0.056 [0.010, 0.258] | 18.00 |
| 2–3 | 0/1 = 0.000 [0.000, 0.793] | 1/18 = 0.056 [0.010, 0.258] | 0.00 |
| 3–6 | 0/1 = 0.000 [0.000, 0.793] | 1/18 = 0.056 [0.010, 0.258] | 0.00 |
| 6–20 | 0/1 = 0.000 [0.000, 0.793] | 0/18 = 0.000 [0.000, 0.176] | ∞ |
| ≥ 20 | 0/1 = 0.000 [0.000, 0.793] | 0/18 = 0.000 [0.000, 0.176] | ∞ |

## transfers from A in the same tx

| bucket | positives | negatives | lift |
|---|---|---|---|
| 1 | 1/1 = 1.000 [0.207, 1.000] | 17/18 = 0.944 [0.742, 0.990] | 1.06 |
| 2 | 0/1 = 0.000 [0.000, 0.793] | 0/18 = 0.000 [0.000, 0.176] | ∞ |
| 3–5 | 0/1 = 0.000 [0.000, 0.793] | 0/18 = 0.000 [0.000, 0.176] | ∞ |
| ≥ 6 | 0/1 = 0.000 [0.000, 0.793] | 1/18 = 0.056 [0.010, 0.258] | 0.00 |

## recipients with the same amount in the tx

| bucket | positives | negatives | lift |
|---|---|---|---|
| 1 | 1/1 = 1.000 [0.207, 1.000] | 17/18 = 0.944 [0.742, 0.990] | 1.06 |
| 2 | 0/1 = 0.000 [0.000, 0.793] | 0/18 = 0.000 [0.000, 0.176] | ∞ |
| 3–5 | 0/1 = 0.000 [0.000, 0.793] | 0/18 = 0.000 [0.000, 0.176] | ∞ |
| ≥ 6 | 0/1 = 0.000 [0.000, 0.793] | 1/18 = 0.056 [0.010, 0.258] | 0.00 |

## A's txs before the funding (capped 1000)

| bucket | positives | negatives | lift |
|---|---|---|---|
| 0–2 | 0/1 = 0.000 [0.000, 0.793] | 5/18 = 0.278 [0.125, 0.509] | 0.00 |
| 3–10 | 0/1 = 0.000 [0.000, 0.793] | 0/18 = 0.000 [0.000, 0.176] | ∞ |
| 11–100 | 0/1 = 0.000 [0.000, 0.793] | 2/18 = 0.111 [0.031, 0.328] | 0.00 |
| 101–999 | 0/1 = 0.000 [0.000, 0.793] | 5/18 = 0.278 [0.125, 0.509] | 0.00 |
| ≥ 1000 (busy) | 1/1 = 1.000 [0.207, 1.000] | 6/18 = 0.333 [0.163, 0.563] | 3.00 |

## A's age before the funding (h, from its oldest of ≤ 1000 txs)

| bucket | positives | negatives | lift |
|---|---|---|---|
| < 1 h | 0/1 = 0.000 [0.000, 0.793] | 9/18 = 0.500 [0.290, 0.710] | 0.00 |
| 1–24 h | 0/1 = 0.000 [0.000, 0.793] | 1/18 = 0.056 [0.010, 0.258] | 0.00 |
| 1–7 d | 1/1 = 1.000 [0.207, 1.000] | 2/18 = 0.111 [0.031, 0.328] | 9.00 |
| 7–30 d | 0/1 = 0.000 [0.000, 0.793] | 4/18 = 0.222 [0.090, 0.452] | 0.00 |
| > 30 d | 0/1 = 0.000 [0.000, 0.793] | 2/18 = 0.111 [0.031, 0.328] | 0.00 |

## hour (UTC)

| bucket | positives | negatives | lift |
|---|---|---|---|
| 00–05 | 0/1 = 0.000 [0.000, 0.793] | 4/18 = 0.222 [0.090, 0.452] | 0.00 |
| 06–11 | 0/1 = 0.000 [0.000, 0.793] | 4/18 = 0.222 [0.090, 0.452] | 0.00 |
| 12–17 | 1/1 = 1.000 [0.207, 1.000] | 4/18 = 0.222 [0.090, 0.452] | 4.50 |
| 18–23 | 0/1 = 0.000 [0.000, 0.793] | 6/18 = 0.333 [0.163, 0.563] | 0.00 |

createAccount in the funding tx: positives 0/1 = 0.000 [0.000, 0.793], negatives 4/18 = 0.222 [0.090, 0.452].

Delay funding → CREATE (all ok positives) p10 / p50 / p90: 680 s / 2230 s / 7989 s.

Next: these are univariate shares only. A predictive claim needs the day-split test with wallets disjoint between train and test (09 §12).
