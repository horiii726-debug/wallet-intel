# clean c5_dataset — PASS

run_ms 1797019197410

| rows in | out | dropped | quarantined | in = out + dropped + quarantined |
|---|---|---|---|---|
| 28117 | 15711 | 12406 | 0 | yes |

- dropped BOTH_POS_AND_NEG: 37
- dropped DUPLICATE_KEY: 8824
- dropped NEG_RECIPIENT_CREATED: 5
- dropped SAME_EPISODE: 3540
- LATE_POSITIVE: 12 sampled transfers whose recipient created after 60 min but within H
- episode rule: EP1: same recipient, consecutive transfers <= 600 s apart; examples 15711 (2183 positive episodes, 13528 negative)
- day 20261130: positive 585, negative 2288
- day 20261211: positive 1598, negative 11240
- dataset hash 7fc89fc3b62c28bd
- horizon 307445734561825 min; capture gaps > 10 min: 6 (18528 min)
