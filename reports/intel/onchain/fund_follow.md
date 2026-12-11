# On-chain first: SOL funding A -> fresh B, then follow B (PAST real data, Alchemy RPC)

Start = System Transfer >= 0.05 SOL to a wallet with pre-balance 0, taken from full blocks (`getBlock`), not from Pump.fun. Pump.fun is used only at the end: B's txs after funding are matched to the CREATE index (mint-authority PDA) and confirmed by decoding the CreateEvent (creator = B).

Distinct funded wallets B: 12 (followed 11, censored 1 = more than 3x1000 txs after funding, RPC error 0). Funders A: 11 (0 funded >= 2 B). RPC calls 52, errors 37, 24 s.

| B created a Pump.fun coin | B |
|---|---|
| <= 10 min after funding | 0/11 = 0.000 [0.000, 0.259] |
| <= 1 h after funding | 0/11 = 0.000 [0.000, 0.259] |
| <= 24 h after funding | 0/11 = 0.000 [0.000, 0.259] |
| <= 48 h after funding | 0/11 = 0.000 [0.000, 0.259] |

Delay funding -> CREATE p10 / p50 / p90: n/a / n/a / n/a (n 0).

Funders A with >= 1 creator B: 0; with >= 2 creator B: 0.
