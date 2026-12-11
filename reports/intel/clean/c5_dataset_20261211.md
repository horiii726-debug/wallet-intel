# clean c5_dataset — PASS

run_ms 1797024028583

| rows in | out | dropped | quarantined | in = out + dropped + quarantined |
|---|---|---|---|---|
| 33179 | 15186 | 17993 | 0 | yes |

- dropped BOTH_POS_AND_NEG: 45
- dropped CENSORED: 2930
- dropped CENSORED_GAP: 549
- dropped DUPLICATE_KEY: 10602
- dropped NEG_RECIPIENT_CREATED: 6
- dropped SAME_EPISODE: 3861
- LATE_POSITIVE: 0 sampled transfers whose recipient created after 60 min but within H
- episode rule: EP1: same recipient, consecutive transfers <= 600 s apart; examples 15186 (2485 positive episodes, 12701 negative)
- day 20261130: positive 583, negative 1761
- day 20261211: positive 1902, negative 10940
- dataset hash 559b50a4cc40f8aa
- horizon 60 min; capture gaps > 10 min: 6 (18528 min)
