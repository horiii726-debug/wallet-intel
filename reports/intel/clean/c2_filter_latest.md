# clean c2_filter — PASS

run_ms 1797019015037

| rows in | out | dropped | quarantined | in = out + dropped + quarantined |
|---|---|---|---|---|
| 22706 | 18696 | 0 | 4010 | yes |

- quarantined NO_TIME: 4010
- capture_detect29_stdout.txt: transfers seen 51712 = dropped by rule 44369 + candidates 7343: yes
- capture_detect28_stdout.txt: transfers seen 706 = dropped by rule 560 + candidates 146: yes
- funding_pos_v2: 22706 rows, 4010 without time (rule-dropped rows stored before the 30 Nov 15:15 fix; quarantined, excluded from ML), 0 without a rule, 0 with two decisions
- transfers_sample (0.5 % of all transfers): 17074 rows, 0 without a rule
