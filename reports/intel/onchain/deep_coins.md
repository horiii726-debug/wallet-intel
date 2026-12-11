# Suspicious funding → all recipients of the funder → coins → rug analysis (PAST real data, 7 days)

Start: sampled full blocks over the last 7 days (`getBlock`); a funding is suspicious when A sends ≥ the threshold to a wallet with pre-balance 0. For each such A: every SOL transfer from A (≥ 0.05 SOL, new or old wallet) within ±48 h; for each recipient R: Pump.fun CREATE by R within 48 h after the transfer (CREATE index = mint-authority PDA, creator confirmed by decoding). Then the coin's bonding-curve trades in its first 48 h.

Funders A: 2 — status {"ok": 2}. Recipients followed: 5.

| recipient of A | n | created a coin ≤ 48 h |
|---|---|---|
| new wallet | 3 | 2/3 = 0.667 [0.208, 0.939] |
| old wallet | 2 | 0/2 = 0.000 [0.000, 0.658] |

Funders A with ≥ 1 creator recipient: 2; with ≥ 2: 0.

| A's largest funding to a fresh wallet | A (ok) | A with ≥ 1 creator recipient |
|---|---|---|
| < 3 SOL | 2 | 0/2 = 0.000 [0.000, 0.658] |
| 3–6 SOL | 0 | 0/0 = 0.000 [0.000, 1.000] |
| 6–20 SOL | 2 | 2/2 = 1.000 [0.342, 1.000] |
| ≥ 20 SOL | 0 | 0/0 = 0.000 [0.000, 1.000] |

Delay transfer → CREATE p10 / p50 / p90: 0 min / 0 min / 0 min (n 2).

## Coins (first 48 h on the bonding curve)

Label rule = rug label v2 (outcome.rs): RUG_LIKE = drained (liquidity < 10 % of its max) or a ≥ 90 % fall within 5 min; DECLINE = final < 0.3× peak (slow); HEALTHY = peak ≥ 2× first trade; GRADUATED = migrated.

- GRADUATED: 1/2 = 0.500 [0.095, 0.905]
- RUG_LIKE: 1/2 = 0.500 [0.095, 0.905]

| mint | trades (48 h) | MC first (SOL) | MC peak (SOL) | peak × | time to peak (min) | final × | 5-min drop | dev buy SOL | dev sell SOL | first dev sell (min) | label |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `HN74cGw1qnqFfqfg5ZugpXhs7cYvQxguppHNde9vpump` | 442 | 80.9 | 410.8 | 5.07 | 1 | 5.05 | 0.63 | 0.976 | 2.599 | 0 | GRADUATED |
| `6CMHJYg83sQBcnmVKPPQZVcVNF4CDx3b3i48ADmcpump` | 199 | 78.6 | 158.5 | 2.02 | 0 | 0.36 | 0.82 | 0.995 | 2.567 | 0 | RUG_LIKE |

## Pattern

| peak × from first trade | coins |
|---|---|
| < 2× | 0/2 = 0.000 [0.000, 0.658] |
| 2–5× | 1/2 = 0.500 [0.095, 0.905] |
| 5–10× | 1/2 = 0.500 [0.095, 0.905] |
| 10–100× | 0/2 = 0.000 [0.000, 0.658] |
| ≥ 100× | 0/2 = 0.000 [0.000, 0.658] |

Peak MC (SOL) p50 / p90 / max: 284.6 / 385.6 / 410.8. Time to peak (min) p50 / p90: 0.7 / 0.9. Dev first sell (min) p50 / p90: 0.0 / 0.0 (dev sold in 2 of 2 coins).

Data quality: RPC calls 1101, retried (429/busy) 499, getTransaction still failed after all retries 0 (data holes, counted not hidden). MC = price × 1e9 token supply, in SOL (bonding curve only; trading after graduation on the AMM is not included). Busy coins: first 100 trades + evenly spaced rest (max per coin), so a short spike can be missed.

