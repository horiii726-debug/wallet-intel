# Coin outcome labels v2 (09 §5.3) — `cdata coins2`, input `data/intel/live/peek59_input.tsv`

**PEEK — NOT FINAL.** Window = create .. run time (1795998670), coins younger than 48 h. Not used for training.

Entry = first trade at or after create + d (main d = 3 s; also 1 / 5 / 10 / 30 s). Multiples from the entry price. After graduation the PumpSwap pool (from the migrate tx) is followed when the last curve price and the first pool price agree within 5 % (DQ11), else post-graduation multiples are CENSORED. Labels in order UNKNOWN → DEV_SELF_DUMP → RUG_LIKE → WINNER → GRADUATED → HEALTHY → DECLINE → QUIET; NO_LABEL = none of the rules matched (reported, not forced).

- DEV_SELF_DUMP: 2/59 = 0.034 [0.009, 0.115]
- HEALTHY: 3/59 = 0.051 [0.017, 0.139]
- NO_LABEL: 6/59 = 0.102 [0.047, 0.205]
- QUIET: 18/59 = 0.305 [0.203, 0.431]
- RUG_LIKE: 30/59 = 0.508 [0.384, 0.632]

| mint | funder | label | peak × (d 1/3/5/10/30 s) | final × | dev buy→sell (base) | first dev sell (s) | graduated | DQ11 gap | curve / pool sigs |
|---|---|---|---|---|---|---|---|---|---|
| `Afu9vxQh` | `34crCmyB` | RUG_LIKE | 1.01,1.00,1.00,1.00,- | 0.99 | 0 → 6208985064262 | 8 | 0 | - | 35 / 0 |
| `3pjoHjEK` | `AobVSwdW` | RUG_LIKE | 2.87,4.13,4.21,5.75,5.97 | 3.76 | 11547060221348 → 45256748731025 | 52 | 0 | - | 40 / 0 |
| `8kQhBves` | `G2jzbuB6` | QUIET | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 3520918746848 | 79 | 0 | - | 1 / 0 |
| `Ck4tKT5f` | `8DfHuYFv` | QUIET | 1.00,1.00,1.00,1.00,- | 1.00 | 0 → 24170555050808 | 19 | 0 | - | 1 / 0 |
| `22PnCVbU` | `8yfz5zyq` | HEALTHY | 3.83,3.76,3.33,2.62,1.47 | 3.76 | 0 → 31233111612646 | 3 | 0 | - | 335 / 0 |
| `34ke25eQ` | `G2jzbuB6` | QUIET | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 2818584737504 | 56 | 0 | - | 1 / 0 |
| `ExnWBT9Q` | `6mAHY9aw` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 0 | - | 0 | - | 2 / 0 |
| `GXouwYHy` | `5MJYZPWc` | RUG_LIKE | 1.89,2.18,1.83,2.44,1.00 | 0.01 | 2032472463878 → 0 | - | 0 | - | 217 / 0 |
| `2T6eV5mv` | `GjLeeewc` | RUG_LIKE | 1.10,1.10,1.10,1.10,1.09 | 0.45 | 0 → 0 | - | 0 | - | 84 / 0 |
| `3AZSQ4Hw` | `8BGiMZjg` | DEV_SELF_DUMP | 1.00,1.00,1.00,1.00,1.00 | 0.91 | 3195484443638 → 40628384192619 | 16 | 0 | - | 5 / 0 |
| `8zisJmTf` | `EU7szsVF` | RUG_LIKE | 2.68,2.67,2.76,2.74,1.77 | 0.34 | 0 → 56787767000591 | 6 | 0 | - | 410 / 0 |
| `GPPP2tkg` | `EYdSu9WU` | RUG_LIKE | 1.00,1.00,-,-,- | 0.99 | 0 → 0 | - | 0 | - | 167 / 0 |
| `6reCDNWU` | `E1nN9U88` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 51095238095238 | 0 | 0 | - | 8 / 0 |
| `EgrqFTkt` | `3KACiNQm` | QUIET | -,-,-,-,- | NaN | 0 → 90582965307702 | 0 | 0 | - | 28 / 0 |
| `FCoehqyu` | `5y7v4Ati` | RUG_LIKE | 1.00,1.00,1.00,1.00,- | 0.96 | 0 → 17376518132293 | 26 | 0 | - | 4 / 0 |
| `2YPmoJi6` | `EYdSu9WU` | RUG_LIKE | 1.00,1.00,-,-,- | 0.97 | 0 → 66121393913083 | 1 | 0 | - | 317 / 0 |
| `DgSsNPGp` | `8RoJ9F1a` | QUIET | -,-,-,-,- | NaN | 0 → 1486481940792 | 524 | 0 | - | 2 / 0 |
| `91PsHmHJ` | `HXrNzqwG` | QUIET | 1.03,1.03,1.03,1.03,1.03 | 0.87 | 0 → 0 | - | 0 | - | 55 / 0 |
| `3nWXA6xM` | `B758JGuT` | NO_LABEL | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 372 / 0 |
| `Andu86bw` | `9wGh4N7J` | RUG_LIKE | 1.05,1.13,1.02,1.01,1.00 | 0.55 | 0 → 285890358451523 | 47 | 0 | - | 64 / 0 |
| `w3N2mYNj` | `98oZgfp1` | HEALTHY | 2.84,2.87,2.87,2.71,2.23 | 2.87 | 0 → 5000000000000 | 0 | 0 | - | 1697 / 0 |
| `64nVi9M1` | `wdzv6438` | RUG_LIKE | 3.21,3.29,3.05,2.86,1.53 | 0.36 | 0 → 55721975052044 | 2 | 0 | - | 831 / 0 |
| `CxPtRjjj` | `EH7E5exW` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 0.98 | 0 → 1763352433103 | 424 | 0 | - | 6 / 0 |
| `4Fa8SVCd` | `AxiomRXZ` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 27870129870129 | 30 | 0 | - | 48 / 0 |
| `HaYAJiGG` | `BmDYcavQ` | RUG_LIKE | 1.05,1.06,1.06,1.05,1.05 | 0.78 | 24894328813424 → 121082776719486 | 499 | 0 | - | 37 / 0 |
| `3aM7r4xQ` | `AobVSwdW` | RUG_LIKE | 1.11,1.22,1.07,1.38,10.76 | 0.70 | 59159105017383 → 96122464186455 | 173 | 0 | - | 152 / 0 |
| `H7LiXJqg` | `CSEncqtq` | NO_LABEL | 1.93,1.93,2.28,2.42,- | 1.93 | 0 → 59910372319901 | 23 | 0 | - | 39 / 0 |
| `Bsbtd5UW` | `4GDq6iUN` | DEV_SELF_DUMP | 1.12,1.07,1.07,1.07,1.07 | 0.51 | 53734061643859 → 318535124056811 | 616 | 0 | - | 15 / 0 |
| `4Z971qUF` | `Ef8hVChn` | HEALTHY | 4.15,4.16,2.94,2.51,1.29 | 4.10 | 0 → 33469693049899 | 6 | 0 | - | 461 / 0 |
| `GJufzUMG` | `BAoJmpEf` | QUIET | -,-,-,-,- | NaN | 933361733998 → 30960745892070 | 6 | 0 | - | 10 / 0 |
| `2Jc5LSQ3` | `G2jzbuB6` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 0.99 | 0 → 3520918746848 | 82 | 0 | - | 8 / 0 |
| `CBeMfit2` | `CMGxmW5i` | RUG_LIKE | 1.40,1.40,1.40,1.51,1.13 | 0.70 | 0 → 0 | - | 0 | - | 2753 / 0 |
| `CwrLXh2H` | `3PaycS2J` | RUG_LIKE | 1.50,1.01,1.07,1.04,- | 0.23 | 0 → 87534014819686 | 1 | 0 | - | 101 / 0 |
| `6LkD3WBP` | `5MJYZPWc` | RUG_LIKE | 1.10,1.37,1.03,1.30,1.96 | 0.01 | 86666492109660 → 0 | - | 0 | - | 661 / 0 |
| `8ZMQgTPz` | `A3ihCYk1` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 0.93 | 0 → 10493887485100 | 168 | 0 | - | 6 / 0 |
| `AgbcUFjr` | `6mAHY9aw` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 3 / 0 |
| `B7oBfRv7` | `6mAHY9aw` | QUIET | 1.00,1.00,1.00,1.00,- | 1.00 | 0 → 0 | - | 0 | - | 1 / 0 |
| `GvmfGkn5` | `AxiomRXZ` | QUIET | -,-,-,-,- | NaN | 1021176608675 → 24971086598000 | 3 | 0 | - | 63 / 0 |
| `CyHG2onR` | `AxiomRXZ` | RUG_LIKE | 1.10,1.10,1.10,1.05,1.00 | 0.97 | 10085024123018 → 20708786499255 | 34 | 0 | - | 73 / 0 |
| `C5fMzepg` | `HCd1HVKR` | QUIET | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 4 / 0 |
| `C6wxS4HS` | `H1Behkru` | NO_LABEL | 1.00,1.01,1.00,1.00,- | 1.00 | 0 → 6786560731110 | 1 | 0 | - | 170 / 0 |
| `3TpQqjZh` | `3mTN6Vk8` | QUIET | no trades | | | | | | |
| `9m7ZvdfH` | `HVBv53mm` | QUIET | no trades | | | | | | |
| `5Rn71m3Q` | `F7p3dFrj` | QUIET | -,-,-,-,- | NaN | 0 → 33197934761637 | 74 | 0 | - | 2 / 0 |
| `3X8SWFgj` | `6YQZDgLZ` | RUG_LIKE | 1.00,1.00,-,-,- | 1.00 | 0 → 3520918711316 | 4 | 0 | - | 223 / 0 |
| `7wn1SRFW` | `5ESUvEYY` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 0.99 | 0 → 3520918746848 | 85 | 0 | - | 9 / 0 |
| `7r9HCZ2s` | `DCHxvGzS` | QUIET | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 0 | - | 0 | - | 10 / 0 |
| `5YqHvXov` | `DdMzToWo` | RUG_LIKE | 1.45,1.24,1.19,4.29,1.00 | 0.28 | 0 → 21993662876971 | 5 | 0 | - | 59 / 0 |
| `2R5YxJFZ` | `DBb5CLjb` | RUG_LIKE | 1.21,1.17,1.08,1.01,1.00 | 0.30 | 0 → 30915474920156 | 1 | 0 | - | 50 / 0 |
| `5DMQRvW8` | `Fy5faB3s` | NO_LABEL | 1.05,1.05,1.05,1.05,1.05 | 0.91 | 0 → 0 | - | 0 | - | 4659 / 0 |
| `9oxJTNGR` | `HEcGukey` | QUIET | -,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 8032 / 0 |
| `5mYV75rt` | `DUadtTWk` | QUIET | 1.00,1.00,1.00,1.00,1.00 | 1.00 | 0 → 17376518166910 | 500 | 0 | - | 1 / 0 |
| `26Di3AYK` | `6mAHY9aw` | QUIET | 1.00,-,-,-,- | NaN | 0 → 0 | - | 0 | - | 1 / 0 |
| `EGDvFynT` | `9obNtb5G` | NO_LABEL | 1.29,1.29,1.29,1.29,1.26 | 1.03 | 0 → 0 | - | 0 | - | 174 / 0 |
| `3LiqSMpL` | `CMGxmW5i` | NO_LABEL | 1.04,1.04,1.11,1.00,1.00 | 0.61 | 0 → 54869318181819 | 4 | 0 | - | 1093 / 0 |
| `GXffA4tV` | `AxiomRXZ` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 0.97 | 6846428655349 → 17470191031586 | 26 | 0 | - | 142 / 0 |
| `4pFxwQdo` | `FoVaXx17` | RUG_LIKE | 1.00,1.00,1.00,1.00,1.00 | 0.98 | 0 → 0 | - | 0 | - | 18 / 0 |
| `D284419F` | `EVAerfDb` | QUIET | no trades | | | | | | |
| `AKZiBq6r` | `6mN1ACt1` | RUG_LIKE | 1.84,1.80,1.84,1.58,1.47 | 0.33 | 0 → 56793210571293 | 3 | 0 | - | 303 / 0 |

Data quality: requests 4532, retried 63, unrecovered 0, getTransaction holes 0; 693 s.
