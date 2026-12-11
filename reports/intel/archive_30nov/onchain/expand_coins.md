# Suspicious funding → all recipients of the funder → coins → rug analysis (PAST real data, 7 days)

Start: sampled full blocks over the last 7 days (`getBlock`); a funding is suspicious when A sends ≥ the threshold to a wallet with pre-balance 0. For each such A: every SOL transfer from A (≥ 0.05 SOL, new or old wallet) within ±48 h; for each recipient R: Pump.fun CREATE by R within 48 h after the transfer (CREATE index = mint-authority PDA, creator confirmed by decoding). Then the coin's bonding-curve trades in its first 48 h.

Funders A: 514 — status {"rpc_error": 17, "no_recips": 1, "ok": 383, "busy": 113}. Recipients followed: 1405.

| recipient of A | n | created a coin ≤ 48 h |
|---|---|---|
| new wallet | 1186 | 9/1186 = 0.008 [0.004, 0.014] |
| old wallet | 219 | 2/219 = 0.009 [0.003, 0.033] |

Funders A with ≥ 1 creator recipient: 6; with ≥ 2: 3.

| A's largest funding to a fresh wallet | A (ok) | A with ≥ 1 creator recipient |
|---|---|---|
| < 3 SOL | 154 | 3/154 = 0.019 [0.007, 0.056] |
| 3–6 SOL | 129 | 1/129 = 0.008 [0.001, 0.043] |
| 6–20 SOL | 79 | 2/79 = 0.025 [0.007, 0.088] |
| ≥ 20 SOL | 21 | 0/21 = 0.000 [0.000, 0.155] |

Delay transfer → CREATE p10 / p50 / p90: 0 min / 1 min / 4 min (n 11).

## Coins (first 48 h on the bonding curve)

Label rule = rug label v2 (outcome.rs): RUG_LIKE = drained (liquidity < 10 % of its max) or a ≥ 90 % fall within 5 min; DECLINE = final < 0.3× peak (slow); HEALTHY = peak ≥ 2× first trade; GRADUATED = migrated.

- GRADUATED: 1/11 = 0.091 [0.016, 0.377]
- RUG_LIKE: 10/11 = 0.909 [0.623, 0.984]

| mint | trades (48 h) | MC first (SOL) | MC peak (SOL) | peak × | time to peak (min) | final × | 5-min drop | dev buy SOL | dev sell SOL | first dev sell (min) | label |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `HN74cGw1qnqFfqfg5ZugpXhs7cYvQxguppHNde9vpump` | 442 | 80.9 | 410.8 | 5.07 | 1 | 5.05 | 0.63 | 0.976 | 2.599 | 0 | GRADUATED |
| `6CMHJYg83sQBcnmVKPPQZVcVNF4CDx3b3i48ADmcpump` | 199 | 78.6 | 158.5 | 2.02 | 0 | 0.36 | 0.82 | 0.995 | 2.567 | 0 | RUG_LIKE |
| `FvdTGcnMN9gz14Nj5fKakj9RpBccFH6awqHaJjuRpump` | 25 | 33.8 | 36.5 | 1.08 | 0 | 0.83 | 0.22 | 3.061 | 3.232 | 2 | RUG_LIKE |
| `286FGjfFdrtE32vEx4UyYfFyHyGiAseQHenM6JJgpump` | 11 | 35.6 | 35.6 | 1.00 | 0 | 0.79 | 0.21 | 2.962 | 2.962 | 0 | RUG_LIKE |
| `286FPmvj6MkpnXcx41PU4eTa3bAtm75N9ppa3TpRpump` | 20 | 40.1 | 47.0 | 1.17 | 0 | 0.70 | 0.40 | 2.962 | 3.066 | 0 | RUG_LIKE |
| `G1xtVU6pVtVwfhzp9HyL5SXKsYZFmwey3rrJPaTApump` | 691 | 43.9 | 67.9 | 1.55 | 0 | 0.64 | 0.59 | 0.988 | 2.150 | 0 | RUG_LIKE |
| `3sNo1kKGH3BnxstLARG5eNHC2vZvsNqZgZMBkQy8pump` | 644 | 44.4 | 75.6 | 1.70 | 0 | 0.69 | 0.59 | 0.988 | 1.588 | 0 | RUG_LIKE |
| `6Yhyd9GuRqYUZmqqoRQgDwZJeQBF16zN6tkKSvMCpump` | 166 | 44.5 | 49.5 | 1.11 | 0 | 0.63 | 0.42 | 1.475 | 1.729 | 0 | RUG_LIKE |
| `GDBny2qKouYtFsBjEbRoASqhrseodTKUG8CqpBrtpump` | 1778 | 67.2 | 117.0 | 1.74 | 2 | 0.42 | 0.76 | 0.863 | 0.000 | - | RUG_LIKE |
| `FJFDd3HE9M4U7jon2cN66nZXGyWdgcQGX4VzhGcnpump` | 662 | 57.7 | 63.9 | 1.11 | 0 | 0.49 | 0.56 | 0.800 | 0.604 | 0 | RUG_LIKE |
| `7kirLoASFfXaX6qiFdUYJo943qyP4rQw5tXTyDahpump` | 12 | 30.8 | 38.4 | 1.25 | 0 | 0.91 | 0.25 | 1.478 | 1.833 | 0 | RUG_LIKE |

## Pattern

| peak × from first trade | coins |
|---|---|
| < 2× | 9/11 = 0.818 [0.523, 0.949] |
| 2–5× | 1/11 = 0.091 [0.016, 0.377] |
| 5–10× | 1/11 = 0.091 [0.016, 0.377] |
| 10–100× | 0/11 = 0.000 [0.000, 0.259] |
| ≥ 100× | 0/11 = 0.000 [0.000, 0.259] |

Peak MC (SOL) p50 / p90 / max: 63.9 / 158.5 / 410.8. Time to peak (min) p50 / p90: 0.3 / 1.0. Dev first sell (min) p50 / p90: 0.2 / 0.6 (dev sold in 10 of 11 coins).

Data quality: RPC calls 4409, retried (429/busy) 1955, getTransaction still failed after all retries 6 (data holes, counted not hidden). MC = price × 1e9 token supply, in SOL (bonding curve only; trading after graduation on the AMM is not included). Busy coins: first 100 trades + evenly spaced rest (max per coin), so a short spike can be missed.

