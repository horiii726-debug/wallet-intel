# clean c5_dataset — PASS

run_ms 1797013395173

| rows in | out | dropped | quarantined | in = out + dropped + quarantined |
|---|---|---|---|---|
| 15044 | 6943 | 8101 | 0 | yes |

- dropped BOTH_POS_AND_NEG: 29
- dropped CENSORED: 3147
- dropped CENSORED_GAP: 549
- dropped DUPLICATE_KEY: 3454
- dropped NEG_RECIPIENT_CREATED: 3
- dropped SAME_EPISODE: 919
- LATE_POSITIVE: 0 sampled transfers whose recipient created after 60 min but within H
- episode rule: EP1: same recipient, consecutive transfers <= 600 s apart; examples 6943 (1449 positive episodes, 5494 negative)
- day 20261130: positive 583, negative 1761
- day 20261211: positive 866, negative 3733
- dataset hash 81d6f7fb6f876ff0
- horizon 60 min; capture gaps > 10 min: 6 (18528 min)
