# Funnel: transfer (Alg 1) -> sender history (Alg 2) -> ML-1 -> ML-2 -> RAM (execcards 1797025554115)

Strict order: a new transfer is scored by ML-2 and stored only AFTER Algorithm 2 (Helius history) has finished for its sender.

- Helius in .rpc.env: **yes**
- senders fully traced: 3027
- new senders sent to the Algorithm 2 queue this time: 15

| stage | count |
|---|--:|
| candidate transfers scored by ML-1 (`ml_scores`) | 48943 |
| waiting for Algorithm 2 (Helius history not finished) | 36400 |
| LAYAK: no ML-2 yet (every ML-1 pass) | 4962 |
| ML-1: create probability below the limit | 3309 |
| Algorithm 2: bad track record (our trades on its old coins lose) | 2212 |
| already created a coin (card done) | 2060 |
| **wallets in RAM (exec_cards)** | **4010** |

- RAM guard (Algorithm 2): reject a sender if >= 5 of our trades on its old coins (including via parent wallets) average <= +0 %; ACTIVE (blocking)
- ML-1 limit (`alg4_min_p_create`): 0.05
- ML-2: has not passed its test (list empty)
- Algorithm 4: a wallet in RAM that creates a coin = BUY at once (no more analysis, no ML-3)
- the rejected ones are only stored in DuckDB `transfer_archive` (training material), not loaded into RAM.
- evaluation log `ml_decision_log` (ALL decisions, good and bad, with the model that decided): 92329 rows, 11234 new this time.
- no buy order is sent by the program yet: `live sniper` records BUY/SKIP decisions in `alg4_hits`.

## ML-2 predictions (shadow): SHADOW 1797020958 (passed test: no)

Probability that the recipient wallet's coin rises >= 2x, from the sender report card (gRPC + Helius). **Prediction only: does not decide RAM** until the model passes its test.

- transfers whose sender finished Algorithm 2: 12111
- threshold (from validation data): 1.000 -> would go into RAM: **0**, not: 12111

| ML-2 probability | ML-1 probability | sender | recipient | creators funded before | their coins | bad coins / finished | shadow decision | status now |
|--:|--:|---|---|--:|--:|--:|---|---|
| 52.6 % | 6.1 % | 69ai..VSM1 | Eft2..DKay | 1 | 10 | 10 / 10 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 52.6 % | 5.7 % | HfuZ..uaKw | 9a2R..N4f6 | 1 | 10 | 10 / 10 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 52.6 % | 5.7 % | HfuZ..uaKw | Ckq4..VpqA | 1 | 10 | 10 / 10 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 52.5 % | 0.9 % | 9cDD..TTAX | HDLH..oyJB | 3 | 14 | - (none yet) | no | ML-1: create probability below the limit |
| 52.5 % | 2.5 % | BmFd..ymy6 | BJaf..M9CR | 15 | 15 | 7 / 7 | no | ML-1: create probability below the limit |
| 52.5 % | 1.3 % | 9cDD..TTAX | 6nEQ..kS8u | 3 | 14 | - (none yet) | no | ML-1: create probability below the limit |
| 52.5 % | 23.7 % | 5njZ..qLWZ | Hoji..nD9F | 1 | 16 | - (none yet) | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 52.3 % | 6.4 % | 2UPz..Mt4s | 6Rsv..gsSX | 19 | 63 | 8 / 12 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 52.3 % | 5.3 % | FohL..cLcr | DMZU..V6bb | 10 | 97 | 56 / 61 | no | Algorithm 2: bad track record (our trades on its old coins lose) |
| 51.9 % | 7.2 % | 9jzY..ppnK | 32kd..hfvW | 3 | 25 | 14 / 14 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 51.9 % | 0.6 % | 8JUE..gxfF | H5Sr..9xxR | 7 | 13 | 1 / 1 | no | ML-1: create probability below the limit |
| 51.7 % | 0.7 % | 6LY1..zkzF | gs79..7f5z | 2 | 13 | - (none yet) | no | ML-1: create probability below the limit |
| 51.7 % | 0.6 % | 6LY1..zkzF | B1aP..svg6 | 2 | 13 | - (none yet) | no | ML-1: create probability below the limit |
| 51.7 % | 22.5 % | CviK..nJUN | DE8L..UVDC | 3 | 14 | 0 / 11 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 51.7 % | 38.8 % | CviK..nJUN | 8FVi..pump | 3 | 14 | 0 / 11 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 51.7 % | 34.7 % | CviK..nJUN | 7Ess..pump | 3 | 14 | 0 / 11 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 51.7 % | 26.5 % | CviK..nJUN | CJZz..pump | 3 | 14 | 0 / 11 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 51.7 % | 28.1 % | CviK..nJUN | 5J2e..pump | 3 | 14 | 0 / 11 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 51.7 % | 33.9 % | CviK..nJUN | 8uNS..pump | 3 | 14 | 0 / 11 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
| 51.7 % | 19.1 % | CviK..nJUN | BinN..pump | 3 | 14 | 0 / 11 | no | LAYAK: no ML-2 yet (every ML-1 pass) |
