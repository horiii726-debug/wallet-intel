# Coin outcome labels v2 (09 §5.3) — `cdata coins2`, input `data/intel/live/peek_test_input.tsv`

**PEEK — NOT FINAL.** Window = create .. run time (1796014221), coins younger than 48 h. Not used for training.

Entry = first trade at or after create + d (main d = 3 s; also 1 / 5 / 10 / 30 s). Multiples from the entry price. After graduation the PumpSwap pool (from the migrate tx) is followed when the last curve price and the first pool price agree within 5 % (DQ11), else post-graduation multiples are CENSORED. Labels in order UNKNOWN → DEV_SELF_DUMP → RUG_LIKE → WINNER → GRADUATED → HEALTHY → DECLINE → QUIET; NO_LABEL = none of the rules matched (reported, not forced).

- DEV_SELF_DUMP: 19/237 = 0.080 [0.052, 0.122]
- NO_LABEL: 9/237 = 0.038 [0.020, 0.071]
- QUIET: 148/237 = 0.624 [0.561, 0.684]
- RUG_LIKE: 61/237 = 0.257 [0.206, 0.317]

| mint | funder | label | peak × (d 1/3/5/10/30 s) | final × | dev buy→sell (base) | first dev sell (s) | graduated | DQ11 gap | curve / pool sigs |
|---|---|---|---|---|---|---|---|---|---|
| `DRWyfMJ4` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 693 / 0 |
| `6shop6KH` | `5g7yNHyG` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 204 / 0 |
| `8rv6BExw` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `25JEMG7x` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 405 / 0 |
| `AagWQ9NC` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `3dsVuuew` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `7WM6GMgJ` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 783646234737 | 757 | 0 | - | 111 / 0 |
| `4J6AjzCR` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 1074744803318 | 754 | 0 | - | 82 / 0 |
| `2mzxyeKJ` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 38 / 0 |
| `GSngidho` | `7Y7q2Say` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 294 / 0 |
| `4Wizbs1K` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 98102256826 | 652 | 0 | - | 401 / 0 |
| `FcaAcd91` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,-,- | 1.00 | 0 → 0 | - | 0 | - | 73 / 0 |
| `CZD3eZze` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 1056122666194 | 648 | 0 | - | 99 / 0 |
| `HkLMr8zy` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 70 / 0 |
| `4EfnnKmd` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 170 / 0 |
| `DHHSNawY` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 4 / 0 |
| `Dxw9aBtE` | `HiWcaM27` | NO_LABEL | 1.81,1.86,1.82,1.82,1.82 | 1.36 | 97545454545454 → 97545454545454 | 0 | 0 | - | 168 / 0 |
| `BpBSuXQ8` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 3 / 0 |
| `DS6Hxw8w` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `56M8dYPA` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 7 / 0 |
| `5RhZsFpU` | `3qArMDvE` | DEV_SELF_DUMP | 1.03,1.03,1.03,1.03,1.03 | 0.97 | 34085527856218 → 34085527856218 | 625 | 0 | - | 13 / 0 |
| `HhiFXJBx` | `Biw4eeai` | RUG_LIKE | 1.00,1.00,1.17,1.39,1.59 | 0.03 | 30342431669591 → 30342431669591 | 102 | 0 | - | 65 / 0 |
| `4zNuGxK2` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `3kfiTKGj` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `21D26yeG` | `6hQocbxa` | QUIET | no trades | | | | | | |
| `HhnAPhGX` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `Aigv8htw` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,-,- | 1.00 | 0 → 0 | - | 0 | - | 3 / 0 |
| `GEfUZxEf` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,-,- | 1.00 | 0 → 0 | - | 0 | - | 3 / 0 |
| `BuiYCH3V` | `8RjJghrH` | RUG_LIKE | 3.43,3.43,3.13,3.21,1.51 | 3.40 | 4247063437941 → 4247063437941 | 15 | 0 | - | 98 / 0 |
| `FJZaadFH` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `Acahjmi6` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 328 / 0 |
| `cWeT78zP` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `8uKVXxmS` | `7Y7q2Say` | NO_LABEL | 1.00,1.00,1.00,1.00,- | 1.00 | 0 → 0 | - | 0 | - | 182 / 0 |
| `91FZRV9y` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `23zxbbD3` | `Cc3bpPzU` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.09 | 0.50 | 51422596871940 → 51422596871940 | 204 | 0 | - | 37 / 0 |
| `7NrM7Eod` | `7Y7q2Say` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 230 / 0 |
| `95UzfBzm` | `DJtDpBjg` | RUG_LIKE | 1.01,1.01,1.00,1.00,1.00 | 0.79 | 66285714223523 → 66285714223523 | 14 | 0 | - | 33 / 0 |
| `5k9Ac5zK` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,-,- | 1.00 | 0 → 0 | - | 0 | - | 87 / 0 |
| `CqPwG6sw` | `iGdFcQoy` | RUG_LIKE | 1.00,1.01,1.01,1.05,1.00 | 0.82 | 20784503577184 → 20784503577184 | 87 | 0 | - | 34 / 0 |
| `EdyzmYAZ` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `7HxYfKhe` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 3 / 0 |
| `AiLakNPP` | `ASKNKJsi` | QUIET | -,-,-,-,- | NaN | 0 → 106906951306290 | 127 | 0 | - | 91 / 0 |
| `CRPfFjiR` | `3qArMDvE` | DEV_SELF_DUMP | 1.04,1.04,1.04,1.04,1.04 | 0.97 | 40641034475110 → 40641034475110 | 212 | 0 | - | 20 / 0 |
| `CQjdSh4m` | `iGdFcQoy` | DEV_SELF_DUMP | 1.00,1.11,1.11,1.11,1.11 | 1.00 | 20784503577184 → 20784503577184 | 69 | 0 | - | 14 / 0 |
| `ykSsFp8t` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `6vA2h8m4` | `7Y7q2Say` | QUIET | 1.00,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 351 / 0 |
| `HmUKFNP3` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `HypeRRqc` | `8eqD4QRo` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 156 / 0 |
| `6noX158X` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `2g4aGKk3` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `ehrZhwVp` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `88q2doqN` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `45yqLbQs` | `5W9VovxU` | DEV_SELF_DUMP | 1.01,1.00,1.00,1.03,1.03 | 0.98 | 17590163934426 → 17590163934426 | 49 | 0 | - | 8 / 0 |
| `4k1fRyWE` | `5AWXF3xR` | RUG_LIKE | 1.85,1.00,1.45,1.00,1.34 | 0.01 | 213501173169535 → 35321995045444 | 238 | 0 | - | 181 / 0 |
| `BXwtaxX2` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `GWor1bme` | `GAShug7V` | RUG_LIKE | 11.90,12.16,12.82,4.71,- | 11.39 | 6417524060997 → 6417524060997 | 13 | 0 | - | 37 / 0 |
| `FrZ2pQXe` | `GAShug7V` | RUG_LIKE | 2.21,2.20,3.61,2.86,7.06 | 0.01 | 92252071122572 → 13468771673313 | 43 | 0 | - | 182 / 0 |
| `5uQkXtao` | `5uAd2FXa` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 1 | 7.929 | 7 / 4265 |
| `afbXqaJX` | `5g7yNHyG` | RUG_LIKE | 1.58,2.13,2.13,1.24,1.90 | 0.02 | 43433536454174 → 0 | - | 0 | - | 151 / 0 |
| `He3oz7Ae` | `D89hHJT5` | RUG_LIKE | 6.40,6.40,13.64,8.29,7.45 | 0.64 | 34187262349112 → 34187262349112 | 65 | 0 | - | 132 / 0 |
| `CJrz2eFm` | `5g7yNHyG` | NO_LABEL | 1.61,1.59,1.59,1.55,1.38 | 0.91 | 362754006188893 → 362754006188893 | 153 | 0 | - | 74 / 0 |
| `8pq7p3c6` | `2UPzAimP` | NO_LABEL | 1.12,1.12,1.12,1.10,1.08 | 0.74 | 27534883660147 → 0 | - | 0 | - | 783 / 0 |
| `3hPcbRpf` | `A77HErqt` | NO_LABEL | 1.00,1.30,1.30,1.30,1.04 | 0.74 | 9922060766182 → 0 | - | 0 | - | 996 / 0 |
| `H65tbfY5` | `Cp2bJWHB` | NO_LABEL | 1.70,1.33,1.07,1.07,1.00 | 1.33 | 78572082307044 → 39286041153522 | 2 | 0 | - | 1826 / 0 |
| `7MfQ1rwj` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 31863974464975 → 32434515575681 | 1048 | 0 | - | 91 / 0 |
| `FqE1Yg5e` | `DxisWRgG` | DEV_SELF_DUMP | 1.11,1.00,-,-,- | 1.00 | 56000000000000 → 56000000000000 | 1 | 0 | - | 5 / 0 |
| `5pRb1apv` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 62670844925897 → 68576136315119 | 1038 | 0 | - | 65 / 0 |
| `4g7ArBSY` | `BmFdpraQ` | QUIET | -,-,-,-,- | NaN | 94870928163453 → 94870928163453 | 0 | 0 | - | 6 / 0 |
| `GLRTEetz` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 60692890602037 → 60692890602037 | 894 | 0 | - | 18 / 0 |
| `5F6DTkmj` | `FJYn6Gmd` | RUG_LIKE | 1.78,1.75,1.72,1.87,1.96 | 0.40 | 5338309407961 → 0 | - | 0 | - | 2411 / 0 |
| `55pCoe9P` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 385 / 0 |
| `BWAbzMVK` | `2UPzAimP` | RUG_LIKE | 1.08,1.08,1.08,1.12,1.17 | 0.76 | 42818132911392 → 42818132911392 | 433 | 0 | - | 31 / 0 |
| `521jSbnk` | `7Y7q2Say` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 433 / 0 |
| `HHX62BLJ` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `614wvzjn` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 31 / 0 |
| `724sSAtx` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `EaQrvbCU` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 44 / 0 |
| `8SVtDRoj` | `7Y7q2Say` | QUIET | 1.00,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 82 / 0 |
| `EX6yDGJp` | `7Y7q2Say` | QUIET | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 4 / 0 |
| `9VvL8cJe` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 337 / 0 |
| `BkxL4r5m` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 61 / 0 |
| `7pZVyaCK` | `3SVvvbKi` | RUG_LIKE | 1.36,1.15,1.08,-,- | 0.55 | 0 → 78572082307044 | 2 | 0 | - | 4081 / 0 |
| `PavFLTxi` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `DMR57dHr` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `aVwsoU5m` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `D6LKDpYK` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `6NSCWhfn` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `8KKDHe57` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 1258670554764 | 644 | 0 | - | 84 / 0 |
| `4Eo2xcxJ` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `EmSkuxH6` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 72 / 0 |
| `Aq7xRjRB` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `EcwCHKZX` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `68zGhf1b` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `7Dcervga` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 4831992101433 → 0 | - | 0 | - | 1450 / 0 |
| `APPTpbfC` | `3qArMDvE` | DEV_SELF_DUMP | 1.03,1.03,1.03,1.03,1.01 | 0.97 | 27446178379014 → 27446178379014 | 933 | 0 | - | 16 / 0 |
| `62emDaGS` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `Crx4XedM` | `4vrip4bT` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 0.97 | 17590163934426 → 17590163934426 | 48 | 0 | - | 5 / 0 |
| `7TzadYs4` | `Biw4eeai` | RUG_LIKE | 1.43,2.62,2.61,1.69,1.29 | 1.43 | 7196467292942 → 7196467292942 | 32 | 0 | - | 39 / 0 |
| `S5jRUJps` | `52yAMpyq` | RUG_LIKE | 1.59,1.59,1.59,1.66,1.13 | 0.37 | 0 → 13648433392287 | 10 | 0 | - | 4450 / 0 |
| `2TzaBeQz` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `DK54stA9` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `3XCg8Y3B` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `7GhXLHYD` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `GQkdGs5w` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `C2J1UEAj` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `mzAjU8Zn` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `4ff7PLvd` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `D3eFfztn` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 3 / 0 |
| `8TfvQnDg` | `2UPzAimP` | RUG_LIKE | 1.46,1.41,1.41,1.51,1.35 | 0.77 | 47276160425662 → 8864280079812 | 11 | 0 | - | 1014 / 0 |
| `4jAKkHdM` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 468 / 0 |
| `CSAvWLgp` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `8w7cNFfy` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `5wuzcrw3` | `BAoJmpEf` | QUIET | 1.00,1.00,1.00,1.00,1.00 | 0.94 | 36504626245933 → 15068339822739 | 6 | 0 | - | 20 / 0 |
| `HZ9C7ENo` | `C2qLh15L` | NO_LABEL | 1.12,1.10,1.10,1.00,1.00 | 0.90 | 17376518166910 → 0 | - | 0 | - | 356 / 0 |
| `3Cm68tvo` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `5V4a58Yg` | `Dvd27sWe` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 0.92 | 30040974005526 → 30040974005526 | 418 | 0 | - | 14 / 0 |
| `H8nzmEEU` | `DTzth8My` | RUG_LIKE | 1.07,1.00,1.00,1.00,1.00 | 0.91 | 66285714223523 → 14715428557623 | 2 | 0 | - | 318 / 0 |
| `FWuQkmhD` | `GAShug7V` | RUG_LIKE | 9.48,8.22,18.16,16.01,6.95 | 7.61 | 2085814141940 → 2085814141940 | 72 | 0 | - | 97 / 0 |
| `Dqv4TTV6` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `9Ttvnzuv` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `NR8jnfe2` | `5g7yNHyG` | RUG_LIKE | 3.09,1.33,1.11,1.05,1.41 | 0.01 | 6171956411420 → 6171956411420 | 32 | 0 | - | 152 / 0 |
| `J5zFnoFK` | `D89hHJT5` | RUG_LIKE | 1.28,1.28,4.21,10.29,2.69 | 0.55 | 51756348463387 → 51756348463387 | 68 | 0 | - | 125 / 0 |
| `9kiRpcBu` | `GUDP1dP2` | RUG_LIKE | 1.16,1.02,1.02,1.23,1.03 | 0.74 | 36963359169072 → 36963359169072 | 12 | 0 | - | 254 / 0 |
| `ARBi7Gtm` | `3fVvQpo3` | DEV_SELF_DUMP | 1.00,1.00,-,-,- | 1.00 | 25855421593387 → 25855421593387 | 1 | 0 | - | 4 / 0 |
| `BxaaXqnx` | `GJRs4FwH` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.31,1.00 | 0.10 | 20947153866370 → 20947153866370 | 44 | 0 | - | 19 / 0 |
| `2kPKnndc` | `7Y7q2Say` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 24 / 0 |
| `BtLXQJ36` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `A3z1x3VF` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 867387965303 | 812 | 0 | - | 80 / 0 |
| `4Rq9uCa8` | `7Y7q2Say` | QUIET | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 2 / 0 |
| `3bFjrufG` | `7Y7q2Say` | QUIET | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 2 / 0 |
| `EHftrDTq` | `5W9VovxU` | QUIET | -,-,-,-,- | NaN | 11444952375041 → 11444952375041 | 122 | 0 | - | 12 / 0 |
| `3WFP3rQy` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `A49uNpKg` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `8yJk1u6K` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 107 / 0 |
| `SisBe2tL` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `3risuKUZ` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `FNq9i81h` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 34 / 0 |
| `8dRwQvYZ` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 72 / 0 |
| `51893DCG` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 124 / 0 |
| `wSCyvhL9` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `CjV19DCu` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `Ex8Q6xsn` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 89 / 0 |
| `3PZrFszZ` | `oo7YiRPx` | NO_LABEL | 1.38,1.59,1.59,1.59,1.59 | 1.59 | 176989690673615 → 58406597922292 | 0 | 0 | - | 3348 / 0 |
| `6xh3rpZA` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `H3cNaBdi` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `2WfCqdDE` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 3 / 0 |
| `9VCTyc4L` | `3qArMDvE` | DEV_SELF_DUMP | 2.53,2.53,2.53,2.53,1.00 | 2.13 | 21942912845117 → 21942912845117 | 110 | 0 | - | 28 / 0 |
| `6ffGuEsd` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `H7tcui4u` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `6iZzxL7S` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `3nPAgEJi` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `4hNN3PCr` | `7vDkEtab` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 24147112841974 → 24147112841974 | 63 | 0 | - | 5 / 0 |
| `3CmeCV31` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `8iHxQwxp` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `Xf78ywG2` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `CXGKHrau` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `ENagzD2N` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `GNHkuSAC` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `FdQtd6gJ` | `FpwQQhQQ` | DEV_SELF_DUMP | 1.01,1.01,1.01,1.01,1.01 | 0.98 | 1785357737104 → 1785357737104 | 499 | 0 | - | 19 / 0 |
| `4epmijZV` | `64eGwVnk` | RUG_LIKE | 1.06,1.06,1.11,1.00,1.00 | 0.86 | 110551451991486 → 51928953523344 | 3 | 0 | - | 655 / 0 |
| `HSrPURgN` | `7vDkEtab` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 4922306330786 → 4922306330786 | 65 | 0 | - | 2 / 0 |
| `2v2R5roT` | `yJakt3BT` | QUIET | -,-,-,-,- | NaN | 4572467115059 → 0 | - | 0 | - | 749 / 0 |
| `8bv8Jjua` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `85KFWrN8` | `2sZ2xwUf` | QUIET | -,-,-,-,- | NaN | 8977967276197 → 8977967276197 | 12 | 0 | - | 2 / 0 |
| `7dTcKvDR` | `D89hHJT5` | RUG_LIKE | 1.00,2.00,1.77,2.59,1.43 | 0.11 | 18364936830656 → 18364936830656 | 59 | 0 | - | 122 / 0 |
| `CSEiGYKc` | `GAShug7V` | RUG_LIKE | 1.36,1.89,1.61,1.23,1.00 | 0.05 | 7692320143677 → 7692320143677 | 30 | 0 | - | 48 / 0 |
| `54rnmoxw` | `Cc3bpPzU` | RUG_LIKE | 7.14,5.93,5.21,9.81,3.46 | 1.49 | 9098146218991 → 9098146218991 | 36 | 0 | - | 63 / 0 |
| `6LqFkauR` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `72ij14YS` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `DxK14uSW` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 19 / 0 |
| `5sCJgwmW` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `HbwNJxmB` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `4JrEAKvy` | `DTzth8My` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 0.91 | 66285714223523 → 66285714223523 | 13 | 0 | - | 9 / 0 |
| `2tmjEGJZ` | `3FzDxj9T` | RUG_LIKE | 2.47,2.47,2.17,2.91,2.20 | 0.19 | 12257490660630 → 12257490660630 | 212 | 0 | - | 86 / 0 |
| `67Qemk4W` | `GAShug7V` | RUG_LIKE | 1.44,1.78,1.38,1.80,11.55 | 0.04 | 17423667396694 → 17423667396694 | 123 | 0 | - | 184 / 0 |
| `Chw69j96` | `HnpSTcuZ` | QUIET | 1.06,-,-,-,- | NaN | 22000000000000 → 22000000000000 | 1 | 0 | - | 5 / 0 |
| `3o8JJZ35` | `YYoi8E3e` | QUIET | 1.03,-,-,-,- | NaN | 17800000000000 → 17800000000000 | 1 | 0 | - | 5 / 0 |
| `5KozbKCv` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 17809899873868 → 5908299328460 | 1058 | 0 | - | 119 / 0 |
| `GAQ92C3E` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 98299223972438 → 98299223972438 | 1025 | 0 | - | 24 / 0 |
| `9y2U48i1` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 9003092302469 → 5524617935355 | 936 | 0 | - | 141 / 0 |
| `B93p36JX` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 60333030927012 → 29270285267501 | 916 | 0 | - | 59 / 0 |
| `RRtLinzm` | `3fyF29fm` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 0.92 | 30040974005526 → 30040974005526 | 878 | 0 | - | 18 / 0 |
| `6YXBctf5` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 417 / 0 |
| `A6V8FEHd` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 392 / 0 |
| `J9KAQopD` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 370 / 0 |
| `7Xj3TrtP` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 43284108393 | 819 | 0 | - | 386 / 0 |
| `7276NLzF` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 678408625323 | 816 | 0 | - | 107 / 0 |
| `3j5Gxk12` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 59 / 0 |
| `3hhCKZWD` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `6sNiqbUk` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `ArxZr6eC` | `7Y7q2Say` | QUIET | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 2 / 0 |
| `4XNB8iKZ` | `7Y7q2Say` | QUIET | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 2 / 0 |
| `2CZufWJ7` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `8zSgHJdB` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 54 / 0 |
| `BvxGAEXy` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `D6pmDRSx` | `7Y7q2Say` | QUIET | 1.00,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 496 / 0 |
| `6AsSWTQR` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `9zLBaVis` | `FgHjPyNn` | QUIET | -,-,-,-,- | NaN | 23897428648006 → 0 | - | 0 | - | 427 / 0 |
| `3ojXPWKQ` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 108 / 0 |
| `3nBjv9zY` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 4 / 0 |
| `2EZDjkxA` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 7 / 0 |
| `A82TzcXn` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 6 / 0 |
| `5K5K1auL` | `BmFdpraQ` | QUIET | -,-,-,-,- | NaN | 93470444971044 → 93470444971044 | 2 | 0 | - | 86 / 0 |
| `BjasL5P8` | `oo7YiRPx` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 0.70 | 0 → 0 | - | 0 | - | 6146 / 0 |
| `4ZQASk5N` | `7Y7q2Say` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 38 / 0 |
| `Ffp8tPzM` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `9exhbVJH` | `3iJy5HcG` | RUG_LIKE | 1.20,1.31,1.31,1.12,1.02 | 0.88 | 73178010311038 → 6115510311038 | 1438 | 0 | - | 22 / 0 |
| `BGYLosU6` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `C4G9Mrmg` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `675dskYM` | `8RjJghrH` | DEV_SELF_DUMP | 1.43,1.15,1.18,-,- | 1.14 | 3470075086473 → 3470075086473 | 8 | 0 | - | 8 / 0 |
| `8GteLmWJ` | `Cc3bpPzU` | RUG_LIKE | 1.12,1.31,1.31,1.40,1.00 | 0.00 | 596966614784362 → 1061694201867025 | 231 | 0 | - | 190 / 0 |
| `4rZvS4Yz` | `7Y7q2Say` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 338 / 0 |
| `9bhTAg5A` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `4CxBE2eP` | `BmFdpraQ` | QUIET | -,-,-,-,- | NaN | 99659209653830 → 99659209653830 | 2 | 0 | - | 6 / 0 |
| `memeRR74` | `FpwQQhQQ` | RUG_LIKE | 1.12,1.06,1.06,1.06,1.06 | 0.82 | 34199203120618 → 34199203120618 | 157 | 0 | - | 46 / 0 |
| `127UeobA` | `7Y7q2Say` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 323 / 0 |
| `EiEkg55w` | `ApRnQN2H` | QUIET | -,-,-,-,- | NaN | 65631976854527 → 39146863001274 | 15 | 0 | - | 201 / 0 |
| `4w697mwq` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `ECavKiE3` | `AufH68UF` | QUIET | -,-,-,-,- | NaN | 64644539001604 → 46972338152040 | 1 | 0 | - | 402 / 0 |
| `D49BvXoC` | `759d7FHA` | RUG_LIKE | 1.00,1.00,1.17,1.00,1.00 | 0.01 | 3513854808811 → 0 | - | 0 | - | 141 / 0 |
| `2EoQhjHv` | `DTzth8My` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 0.88 | 66285714223523 → 66285714223523 | 5 | 0 | - | 14 / 0 |
| `GBMYuhwx` | `fAUZqtVM` | QUIET | no trades | | | | | | |
| `HSi72VH8` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `3YDRJkwj` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `3kBeZXuP` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `CJJijKTy` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `4MKJM2SM` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `BwPch9Cz` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `24TbG4M8` | `4NyK1AdJ` | RUG_LIKE | 1.77,1.80,1.75,1.00,1.00 | 0.00 | 166132057153930 → 0 | - | 0 | - | 281 / 0 |
| `D2Wm1zv8` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `Bx542pR5` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `BhYpKNqh` | `7Y7q2Say` | QUIET | no trades | | | | | | |
| `8Ujqi3n6` | `3FzDxj9T` | DEV_SELF_DUMP | 1.01,1.00,1.00,1.00,1.00 | 0.98 | 6940355082396 → 6940355082396 | 86 | 0 | - | 16 / 0 |
| `HdJnQFXD` | `5s7rdX4j` | RUG_LIKE | 1.00,1.00,1.01,1.00,1.00 | 0.87 | 96188447906062 → 55608946445691 | 3 | 0 | - | 334 / 0 |
| `BfgZNv3K` | `ASTyfSim` | NO_LABEL | 1.31,1.19,1.00,1.01,- | 0.64 | 12373972548600 → 0 | - | 0 | - | 2511 / 0 |
| `GRakruYP` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 26967564695002 → 15038832387401 | 926 | 0 | - | 73 / 0 |
| `Co9sFGqy` | `EnBnpPuk` | QUIET | -,-,-,-,- | NaN | 97139577035468 → 50999028793631 | 906 | 0 | - | 35 / 0 |

Data quality: requests 13012, retried 297, unrecovered 0, getTransaction holes 0; 1702 s.
