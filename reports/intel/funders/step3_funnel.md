# 06 step 3 — F0→F1→F2 on REAL triggers (captured Yellowstone S2 transfers) + Alchemy Solana RPC

Run 60.0 min (budget 60 min). RPC = public mainnet endpoint (no credits; calls counted). Caps for public RPC (06 defaults in brackets): max_tx 60 [1000], max_recipients 12 [50], recipient scan 8 txs. min_fund 0.05 SOL, min_creators 2, relay window 10 min, ≤ 2 hops up.

## Funnel

| stage | count |
|---|---|
| captured SOL transfers (triggers) | 33579 |
| DROP not material (< 0.05 SOL) | 29454 |
| DROP A = B | 0 |
| DROP A is infra (program account or > 50 recipients in window) | 251 |
| DROP B already seen earlier in the capture | 1465 |
| candidates after free filters | 2409 |
| processed within budget (seeded random order) | 1961 |
| DROP B not fresh (pre-balance ≠ 0, checked on the funding tx) | 1676 |
| verified first fundings | 285 |
| F1 cache hits / misses | 52 / 233 |
| F2 verdict None | 233 |
| F2 verdict Weak | 0 |
| F2 verdict Infra | 0 |
| F2 verdict CreatorFunder | 0 |

## Cost and speed

- RPC calls 9132 (errors/retries 40); per quick check p50/p95 = 15 / 78 calls; NONE checks p50 15 calls.
- Quick-check time p50 / p95 = 5.6 / 35.6 s (public RPC, ~110 ms pacing per call).

Golden fixtures saved from real txs: first funding true, create by a funded wallet false.

