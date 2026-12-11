# Exit backtest: per-wallet / family exit vs one exit for all, and moonshots (1 Dec 2026)

Read-only DuckDB query (followed coins, 762 with an entry price). Entry = first trade >= 0.4 s after the create
(optimistic: next slot). Exit price = last trade at or before the planned exit second. Cost 2 % round trip.
Policy A (owner idea): P10 of the first sells known BEFORE this create — the wallet's own if >= 3, else its family
(same first funder) if >= 3, else all coins — minus 2 s latency minus 5 s buffer; trade only when the plan is >= 1 s.

| policy | trades | exit before the dev sold | profitable after 2 % | median x | p75 x | p90 x | moonshots traded | moonshot x |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| A per wallet / family (P10 − 2 − 5) | 304 | **89.8 %** | **37.9 %** | 1.00 | 1.165 | 1.684 | 3 | 1.13 |
| B same for all, 5 s | 762 | 86.7 % | 33.6 % | 1.00 | 1.102 | 1.455 | 5 | 1.10 |
| C same for all, 10 s | 762 | 77.0 % | 34.7 % | 1.00 | 1.103 | 1.583 | 5 | 1.09 |
| D same for all, 30 s | 762 | 67.2 % | 35.6 % | 1.00 | 1.172 | 1.998 | 5 | 1.13 |
| E maximum possible (best price before the dev sold) | 762 | 100 % | 61.9 % | 1.137 | 1.693 | 2.865 | 5 | **9.31** |

Moonshots (class moon): only 5 of 762 followed coins. Their peak comes late (median 1,428 s after the create) while the
dev's first sell is at a median 71 s, so an exit before the dev sells catches ~1.1x of a possible ~9x.

Reading: the per-wallet / family exit is the safest of the real policies and has the most profitable trades, because
it skips wallets whose history says they dump in seconds (458 coins not traded). It does NOT capture moonshots: their
rise happens minutes after the first dev sell. Too few moonshots (5) for any claim about them.
Limits: one day of data; entry at +0.4 s is optimistic; thin-curve nominal prices make the mean unreliable (medians
and shares used).
