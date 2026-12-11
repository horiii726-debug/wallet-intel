# autotune 1797020958: the system trains, tests and installs by itself

Flow: transfer A -> B (Algorithm 1) -> report card of sender A (Algorithm 2) -> ML -> list in RAM -> create on ShredStream (Algorithm 4).

## ML-1 (Algorithm 1): will wallet B that received SOL create a coin? (no 60-minute limit)

Target horizon: **no time limit** (`ml1_horizon_s` in config/intel.toml). A horizon the captured data cannot check is not used.

| horizon | rows | created (from sampled transfers, after 60 min) | did not create | test: created / not | usable |
|---|--:|--:|--:|--:|---|
| no time limit | 15711 | 2183 (12) | 13528 | 581 / 4133 | yes |

### Data drift alarm (feature PSI, training data vs newest data)

Largest PSI: hour_sin 5.61, log_sol 1.43, log_cu_limit 0.45, n_same_in_tx 0.43, fam_hops 0.42. Alarm limit 0.25: **ALARM, 7 features changed: hour_sin 5.61, log_sol 1.43, log_cu_limit 0.45, n_same_in_tx 0.43, fam_hops 0.42, fan_out 0.40, log_cu_price 0.27**

## ML-1 at horizon no time limit (A: 44 features)

2133 settings tried. Best on validation: **logistik 300 langkah** (validation log-loss -0.00000); calibration from validation: a 1.000, b +0.000.

| test data (2357 rows, 311 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| terpasang sekarang | 0.00877 | 0.862 | 0.180 |
| tuned | 0.01160 | 0.819 | 0.285 |

Log-loss change (95 %): [-0.00056, +0.00886] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.425 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.00088, not enough data, -0.00217 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

## ML-1 feature test B: + Isolation Forest (feature-lab winner)

2133 settings tried. Best on validation: **logistik 300 langkah** (validation log-loss -0.00000); calibration from validation: a 1.000, b +0.000.

| test data (2357 rows, 311 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: 44 features | 0.01160 | 0.819 | 0.285 |
| tuned | 0.01166 | 0.818 | 0.282 |

Log-loss change (95 %): [+0.00000, +0.00013] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.428 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.00100, not enough data, -0.00213 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

- **Isolation Forest passes** (B better than A on test data): **NO -> not used**

### Training rules from papers (A/B on the same test data)

| rule | test log-loss | test AUC | test PR-AUC | change vs chosen model (95 %, Bonferroni-corrected) | result |
|---|--:|--:|--:|---|---|
| chosen model (no new rule) | 0.01160 | 0.819 | 0.285 | - | - |
| newer data weighted more (tau 12 h; Gama 2014) | 0.01373 | 0.803 | 0.275 | [+0.00026, +0.00494] | kalah / sama -> dibuang |
| newer data weighted more (tau 48 h; Gama 2014) | 0.01355 | 0.804 | 0.274 | [+0.00024, +0.00465] | kalah / sama -> dibuang |
| drop 33 negatives that may be mislabelled (Frenay 2014) | 0.01475 | 0.816 | 0.262 | [+0.00122, +0.00580] | kalah / sama -> dibuang |

| target precision | precision on test | events caught |
|--:|--:|--:|
| 50 % | not reached | - |
| 90 % | not reached | - |
| 95 % | not reached | - |

Previously installed file: data/intel/models/p_create_gbdt_1797010419.txt (horizon no time limit)
- final holdout (newest 15 %, 2357 rows, 270 events, used once): log-loss 0.01230 vs old 0.00698, AUC 0.895 -> **NOT passed**
Decision: **NOT installed** (the old one stays).

ML-2 label = **our fast trade is profitable** (buy in block 0, right after the dev's buy; TP 3.6x if liquidity allows, sell 25 % at TP, trail the rest until 20 % below the peak or the dev sells; before TP exit as soon as the dev sells: true; delay 5 s; wallets with no sell history held max 300 s; stop-loss 0; costs 2 %; setting: exitbt simulation result): 7155 coins fully watched, 4398 tradable, 1534 profitable (34.9 %).

## RAM guard (Algorithm 2): track record = profit of our trades on the sender's old coins

1138 training coins. With a track record (old coins already finished): **344** (without parent-wallet history: 320); with our trade results: 298. Chosen on old data (796 coins), checked on new data (342).

| guard | new data: passed | mean passed [95 %] | rejected | mean rejected [95 %] |
|---|--:|--:|--:|--:|
| default: >= 2 old trades, mean <= +0 % | 285 | +42.5 % [+13.5, +71.5] | 57 | -3.5 % [-14.3, +7.3] |
| search result: >= 5 old trades, mean <= +0 % | 291 | +42.3 % [+13.9, +70.7] | 51 | -7.8 % [-16.5, +0.8] |

**Guard: >= 5 old trades with mean <= +0 % -> ACTIVE: blocking (passed the new-data check)**

Coins REJECTED by this guard (all data, time order; for evaluation):

| sender | recipient | coin | old coins finished | rose >= 2x | rug without rise | old trades | mean old trade | our trade on this coin |
|---|---|---|--:|--:|--:|--:|--:|--:|
| 8DfH..m8hU | 3b57..P334 | JECR..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.5 % |
| 8DfH..m8hU | HyiL..yxHp | pZpH..pump | 7 | 0 | 5 | 7 | -14.1 % | -10.1 % |
| 8DfH..m8hU | J8t4..7THY | CCA4..pump | 7 | 0 | 5 | 7 | -14.1 % | -8.3 % |
| 8DfH..m8hU | Has9..4z2E | B7LN..pump | 7 | 0 | 5 | 7 | -14.1 % | -8.3 % |
| 8DfH..m8hU | HHap..1sdP | dQ93..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.5 % |
| 8DfH..m8hU | 2ycf..L34r | bWPU..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| 8DfH..m8hU | HTun..K4yw | GeH3..pump | 7 | 0 | 5 | 7 | -14.1 % | +5.2 % |
| 8DfH..m8hU | Gef6..Fg9c | CrsW..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.8 % |
| 8DfH..m8hU | Get9..sQXh | 8QP6..pump | 7 | 0 | 5 | 7 | -14.1 % | +3.4 % |
| 8DfH..m8hU | 12kq..PwNL | EDat..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.7 % |
| 8DfH..m8hU | HVz6..MRSA | 2qJX..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| 8DfH..m8hU | 2p3X..E1CK | HpiV..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| 8DfH..m8hU | BYze..iFZa | 8zjE..pump | 8 | 0 | 5 | 8 | -12.6 % | -2.0 % |
| iGdF..Sdwu | Cs5o..eeKr | CpNH..pump | 6 | 0 | 3 | 6 | -0.2 % | +43.2 % |
| Cc3b..TCu6 | x72C..nSNK | BGWD..pump | 35 | 9 | 10 | 29 | -3.0 % | -2.0 % |
| iGdF..Sdwu | 97ne..knVW | Hi6S..pump | 18 | 0 | 5 | 17 | -1.1 % | -2.0 % |
| AobV..SyrS | BoW7..7a5e | 7i1f..pump | 16 | 4 | 0 | 16 | -42.3 % | -9.7 % |
| 8DfH..m8hU | 8J9c..Naey | o349..pump | 20 | 0 | 7 | 20 | -6.6 % | -2.0 % |
| 5F1s..xUq1 | 63f3..4Jo2 | Gbwt..pump | 62 | 4 | 46 | 57 | -9.0 % | -2.0 % |
| iGdF..Sdwu | 4oWG..ZpxL | 7cWU..pump | 19 | 0 | 5 | 18 | -1.2 % | -1.5 % |
| 8DfH..m8hU | YE4p..VkHX | Gfhs..pump | 21 | 0 | 7 | 21 | -6.4 % | -1.4 % |
| iGdF..Sdwu | C2R8..jA3V | 7oaB..pump | 19 | 0 | 5 | 18 | -1.2 % | +143.3 % |
| Cc3b..TCu6 | 6DA5..H3N5 | BZWc..pump | 53 | 10 | 14 | 37 | -6.3 % | -0.7 % |
| Cc3b..TCu6 | Cxt7..Phqb | GA17..pump | 53 | 10 | 14 | 37 | -6.3 % | +6.1 % |
| 5F1s..xUq1 | Bnio..2hK1 | HN7D..pump | 65 | 4 | 48 | 60 | -11.3 % | -7.4 % |
| 5F1s..xUq1 | BCE2..z5dM | 5nk7..pump | 65 | 4 | 48 | 60 | -11.3 % | +26.6 % |
| Cc3b..TCu6 | 73X4..rZrT | 6PVi..pump | 54 | 10 | 15 | 38 | -6.2 % | -2.0 % |
| Cc3b..TCu6 | 3v2L..WeJ9 | 6sUL..pump | 54 | 10 | 15 | 38 | -6.2 % | -2.0 % |
| 5F1s..xUq1 | CqMY..6W6M | 6aQ9..pump | 65 | 4 | 48 | 60 | -11.3 % | -18.2 % |
| 49tk..F9Zc | 7C8B..Zywk | 5D3i..pump | 17 | 5 | 12 | 17 | -23.9 % | +57.3 % |
| 5F1s..xUq1 | 6Vcg..An4G | 5Run..pump | 66 | 5 | 48 | 61 | -11.3 % | -38.5 % |
| 8DfH..m8hU | A8oA..ztVh | AXZ8..pump | 58 | 6 | 24 | 58 | -3.4 % | -2.0 % |
| 337Y..C9aA | 5Nmy..mLU8 | 5p66..pump | 6 | 0 | 6 | 6 | -74.1 % | -5.1 % |
| 4kCv..MrH3 | E24S..Dia4 | 4J64..pump | 37 | 2 | 34 | 37 | -6.4 % | +36.4 % |
| 5F1s..xUq1 | AyhR..Kkt5 | DZqK..pump | 94 | 15 | 54 | 89 | -2.9 % | -1.8 % |
| 5F1s..xUq1 | 8vYp..xzx6 | FWMt..pump | 96 | 15 | 54 | 91 | -2.6 % | -66.1 % |
| AobV..SyrS | 7ijL..7Jk5 | 6Ssb..pump | 21 | 5 | 3 | 21 | -17.9 % | -51.3 % |
| Cc3b..TCu6 | BDZv..xC9o | DJqW..pump | 64 | 11 | 18 | 48 | -10.1 % | -2.0 % |
| 4vBN..NMMR | 8WZw..9iLV | 32ua..pump | 11 | 2 | 3 | 8 | -22.5 % | -12.6 % |
| 8DfH..m8hU | J6Q9..Fjeg | 8pF2..pump | 77 | 11 | 24 | 77 | -7.1 % | -21.3 % |
| 337Y..C9aA | 5Nmy..mLU8 | 6bNZ..pump | 7 | 0 | 6 | 7 | -72.8 % | -62.4 % |
| 8DfH..m8hU | DdBW..YdMN | GDVt..pump | 79 | 11 | 24 | 77 | -7.1 % | -5.2 % |
| FH8B..GKMp | 22Mj..4Pp6 | 7N6E..pump | 121 | 20 | 51 | 91 | -1.9 % | -2.0 % |
| BQZi..NBfx | FjLa..83e5 | C3wF..2aUr | 17 | 2 | 0 | 17 | -5.0 % | -2.0 % |
| HYky..347L | GyGp..ptu5 | FMs2..pump | 9 | 1 | 6 | 8 | -45.4 % | -2.0 % |
| 337Y..C9aA | 5Nmy..mLU8 | BgpX..pump | 7 | 0 | 6 | 7 | -72.8 % | -73.8 % |
| 5F1s..xUq1 | FBgz..mjpz | C8U9..pump | 108 | 19 | 54 | 103 | -2.5 % | -2.0 % |
| 8DfH..m8hU | FccE..GQNq | E4TC..pump | 79 | 11 | 24 | 77 | -7.1 % | -2.0 % |
| EuQP..1fcJ | 7JXZ..MxZs | 2HEu..Veq5 | 50 | 4 | 26 | 50 | -15.2 % | +80.8 % |
| 8DfH..m8hU | 7qMM..h35C | 7Zma..pump | 82 | 11 | 24 | 79 | -6.9 % | +5.7 % |
| 54HL..9Je1 | A6TJ..T9by | 2FJu..pump | 5 | 3 | 0 | 5 | -12.0 % | +19.3 % |
| 6THo..i3UC | DFPJ..GSKz | HL25..pump | 7 | 1 | 0 | 7 | -5.3 % | -2.0 % |
| 23RT..8GHo | DYd3..DSm5 | D2hM..pump | 6 | 0 | 0 | 6 | -1.9 % | -2.1 % |
| 8DfH..m8hU | Hiv4..6zo5 | E6Hw..pump | 84 | 11 | 24 | 81 | -6.8 % | -21.4 % |
| Cc3b..TCu6 | 9h6z..V8UV | 8KyQ..pump | 80 | 11 | 18 | 64 | -10.5 % | +19.6 % |
| H9Dt..WNCN | E24S..Dia4 | DxVk..pump | 50 | 2 | 34 | 50 | -6.1 % | +9.5 % |
| 5F1s..xUq1 | 6g7z..84LQ | FbrA..pump | 111 | 19 | 54 | 106 | -0.6 % | +1.4 % |
| 8DfH..m8hU | HpCS..jMsk | Ho97..pump | 86 | 11 | 24 | 83 | -6.7 % | +10.6 % |
| 8DfH..m8hU | 3W76..gJCc | 673F..YQ4n | 88 | 11 | 24 | 84 | -6.4 % | +40.9 % |
| 8DfH..m8hU | AE2D..4r5w | 8Xyn..pump | 89 | 11 | 24 | 84 | -6.4 % | -0.3 % |
| Cc3b..TCu6 | 9h6z..V8UV | 2ER4..pump | 93 | 11 | 18 | 74 | -9.6 % | +22.6 % |
| G1N2..w9Pr | 8GjT..AArP | GkJj..pump | 17 | 3 | 0 | 16 | -7.6 % | -2.0 % |
| JAaj..41rU | 9DyS..yeCE | Fxng..pump | 20 | 0 | 4 | 10 | -23.4 % | -101.9 % |
| 8DfH..m8hU | 9JDW..MbpT | HDK1..pump | 90 | 11 | 24 | 84 | -6.4 % | -1.4 % |
| A6Sv..2ibk | 2VGm..XrDQ | Cjv9..pump | 18 | 1 | 0 | 18 | -4.3 % | +26.4 % |
| 5njZ..qLWZ | AKCi..tadg | 8YQv..pump | 38 | 0 | 28 | 38 | -13.3 % | -63.3 % |
| 8DfH..m8hU | 8BTD..8exM | 2oH4..pump | 90 | 11 | 24 | 84 | -6.4 % | -2.0 % |
| AobV..SyrS | 7ijL..7Jk5 | Cf6g..pump | 22 | 5 | 3 | 22 | -19.4 % | -82.2 % |
| 8DfH..m8hU | 2Ped..EZVt | 3YV4..pump | 90 | 11 | 24 | 84 | -6.4 % | -2.0 % |
| 8DfH..m8hU | aeEz..3o5t | Byyh..pump | 90 | 11 | 24 | 84 | -6.4 % | -0.7 % |
| 8DfH..m8hU | CTpm..tdEG | EQNz..pump | 90 | 11 | 24 | 84 | -6.4 % | +4.7 % |
| 8DfH..m8hU | CcjK..npJq | 6Wdq..pump | 90 | 11 | 24 | 84 | -6.4 % | -2.0 % |
| 8DfH..m8hU | 21yx..w2v7 | 7bmX..pump | 90 | 11 | 24 | 84 | -6.4 % | +1.6 % |
| 8DfH..m8hU | 3UMr..xXpV | EYfR..pump | 90 | 11 | 24 | 84 | -6.4 % | -2.0 % |
| 8DfH..m8hU | 3Xid..akbw | FgKJ..pump | 90 | 11 | 24 | 84 | -6.4 % | -0.0 % |
| 8DfH..m8hU | 4pS2..U94N | 8DNQ..pump | 90 | 11 | 24 | 84 | -6.4 % | -1.8 % |
| JAaj..41rU | 9DyS..yeCE | DoRG..pump | 20 | 0 | 4 | 10 | -23.4 % | +13.4 % |
| 9gXC..UsH9 | 4ngy..P7eK | 3BvP..pump | 9 | 1 | 6 | 8 | -45.4 % | -2.1 % |
| 8DfH..m8hU | 8T1o..Z6zn | 2LLN..pump | 90 | 11 | 24 | 84 | -6.4 % | -1.4 % |
| 5F1s..xUq1 | DDg5..YZW6 | 7d3S..pump | 114 | 19 | 54 | 109 | -1.2 % | -2.0 % |
| Cc3b..TCu6 | 9h6z..V8UV | Gmvn..pump | 93 | 11 | 18 | 74 | -9.6 % | +66.9 % |
| 2AQd..Picm | HhLB..NoQW | 9jXo..pump | 18 | 0 | 2 | 8 | -6.0 % | +7.6 % |
| JBXk..GxKT | Ec59..NfHQ | Dg4z..pump | 15 | 1 | 5 | 8 | -0.8 % | -8.1 % |
| Cc3b..TCu6 | 7ETW..byvi | EZPx..pump | 95 | 12 | 18 | 76 | -4.1 % | +6.2 % |
| AobV..SyrS | D8na..C7yt | JDEC..pump | 52 | 15 | 4 | 52 | -5.7 % | -36.0 % |
| 4YFH..X3F1 | 7JXZ..MxZs | 55Yh..T8uj | 61 | 5 | 26 | 61 | -12.0 % | -65.6 % |
| 9tik..QiME | p3e7..iqCo | GDTZ..pump | 5 | 0 | 0 | 5 | -4.4 % | -1.8 % |
| 8DfH..m8hU | 4sNG..2qPB | Hy59..pump | 98 | 11 | 24 | 89 | -6.6 % | -2.0 % |
| 8DfH..m8hU | 93oA..P4oo | CP3Y..pump | 94 | 11 | 24 | 85 | -6.6 % | +13.8 % |
| 4YFH..X3F1 | GKrw..8fRm | 3516..pump | 63 | 5 | 26 | 63 | -11.8 % | -44.8 % |
| 4EHE..2jCX | 6CF7..ffxB | 3cyP..pump | 52 | 15 | 4 | 52 | -5.7 % | -2.0 % |
| EB6w..ofHo | CSnQ..tbe5 | 48kW..pump | 39 | 11 | 0 | 26 | -3.1 % | -29.7 % |
| 8DfH..m8hU | BEz4..mVV9 | CwGg..pump | 98 | 11 | 24 | 89 | -6.6 % | +13.4 % |
| 5F1s..xUq1 | H8GJ..P2uQ | DQAo..pump | 115 | 19 | 54 | 110 | -2.0 % | +31.4 % |
| EuQP..1fcJ | Aauh..jb3D | FwwX..pump | 67 | 6 | 28 | 66 | -10.1 % | -2.0 % |
| 8DfH..m8hU | C1mJ..53u9 | CJ46..pump | 99 | 11 | 24 | 90 | -6.6 % | -1.8 % |
| 8DfH..m8hU | 8uMq..F2PC | 8JeY..pump | 99 | 11 | 24 | 90 | -6.6 % | +2.0 % |
| 8DfH..m8hU | 5du2..CAnD | G1ap..pump | 99 | 11 | 24 | 90 | -6.6 % | -61.9 % |
| G9X7..Q3FE | 7ZsA..MVQg | 375n..pump | 30 | 1 | 6 | 18 | -7.4 % | -0.0 % |
| 3L57..JK2u | B9un..PMQf | 8wX4..pump | 12 | 0 | 4 | 12 | -9.8 % | -23.9 % |
| AobV..SyrS | D8na..C7yt | 5XXL..pump | 52 | 15 | 4 | 52 | -5.7 % | -45.4 % |
| Cc3b..TCu6 | 7gwF..dwUd | 4gjm..pump | 102 | 12 | 18 | 82 | -3.9 % | +25.8 % |
| FsKt..1UJS | rYxj..x5sv | 6bDU..pump | 16 | 0 | 13 | 11 | -2.9 % | -2.0 % |
| 8DfH..m8hU | Htiz..YkpJ | BJgC..pump | 103 | 11 | 24 | 94 | -6.7 % | +32.0 % |
| Fnca..ktLj | 45Ad..Y5dE | 9yDY..pump | 8 | 0 | 2 | 8 | -24.3 % | -2.3 % |
| 6LY1..zkzF | GS4R..bJpU | 5sw9..pump | 18 | 3 | 0 | 16 | -7.6 % | -1.3 % |
| AafG..hUvH | AJUp..n5mh | 38TG..pump | 10 | 1 | 3 | 8 | -0.5 % | -1.9 % |
| 8DfH..m8hU | 5riJ..Nmy6 | BqD7..pump | 105 | 11 | 24 | 95 | -6.8 % | -10.0 % |
| Cc3b..TCu6 | 7gwF..dwUd | DhvJ..pump | 102 | 12 | 18 | 82 | -3.9 % | +25.8 % |
| 9EAj..LVKe | 7JXZ..MxZs | 2trw..ezgp | 98 | 8 | 28 | 98 | -5.9 % | -82.2 % |

## ML-2: is our fast trade on a coin from that wallet profitable? (decides RAM; in RAM = buy at once)

1028 tradable coins from wallets that received a transfer (421 profitable). Coins found by the Helius trace go into the sender report card.
Latih 479 / uji 154 coin (urut waktu).

## ML-2 feature test A: report card without trade track record

2128 settings tried. Best on validation: **pohon depth 2, 40 pohon, lr 0.03, min_leaf 3, lambda 1** (validation log-loss -0.00000).

| test data (154 rows, 61 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| no model (old mean) | 0.68006 | 0.500 | 0.396 |
| tuned | 0.69139 | 0.417 | 0.364 |

Log-loss change (95 %): [-0.00138, +0.02478] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.512 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.02177, not enough data, -0.25901 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

## ML-2 feature test B: + our trade track record (sender's and parent wallets' old coins)

2128 settings tried. Best on validation: **pohon depth 2, 40 pohon, lr 0.03, min_leaf 3, lambda 1** (validation log-loss -0.00000).

| test data (154 rows, 61 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: without trade track record | 0.69139 | 0.417 | 0.364 |
| tuned | 0.69296 | 0.409 | 0.359 |

Log-loss change (95 %): [-0.00296, +0.00646] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.497 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.02608, not enough data, -0.24883 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

- **trade track record passes** (B better than A on test data): **NO** -> off (not used by the model)

## ML-2 (Algorithm 2): sender report card -> into RAM (= buy at once) or not

2128 settings tried. Best on validation: **pohon depth 2, 40 pohon, lr 0.03, min_leaf 3, lambda 1** (validation log-loss -0.00000).

| test data (154 rows, 61 events) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| no model (old mean) | 0.68006 | 0.500 | 0.396 |
| tuned | 0.69139 | 0.417 | 0.364 |

Log-loss change (95 %): [-0.00138, +0.02478] (below 0 = better)

- leak check (labels shuffled 10 times): mean AUC 0.512 (must be 0.4 - 0.6)
- 3 time slices, change vs plain logistic: -0.02177, not enough data, -0.25901 (better in 2 of 2 testable)
- passes the accuracy test: **NO**

### Training rules from papers (A/B on the same test data)

| rule | test log-loss | test AUC | test PR-AUC | change vs chosen model (95 %, Bonferroni-corrected) | result |
|---|--:|--:|--:|---|---|
| chosen model (no new rule) | 0.69139 | 0.417 | 0.364 | - | - |
| newer data weighted more (tau 12 h; Gama 2014) | 0.72053 | 0.413 | 0.370 | [+0.00286, +0.05781] | kalah / sama -> dibuang |
| newer data weighted more (tau 48 h; Gama 2014) | 0.74331 | 0.391 | 0.352 | [+0.02020, +0.08818] | kalah / sama -> dibuang |
| weight = size of each coin's win/loss (cost-sensitive, Elkan 2001) | 0.93838 | 0.476 | 0.382 | [+0.12242, +0.37227] | kalah / sama -> dibuang |
| drop 0 negatives that may be mislabelled (Frenay 2014) | 0.69139 | 0.417 | 0.364 | [+0.00000, +0.00000] | kalah / sama -> dibuang |

Profit simulation (fast trade as in the label above; costs 2 %):

| method | buys | mean profit per buy | wins | 95 % |
|---|--:|--:|--:|---|
| buy every test coin | 154 | +32.4 % | 61 | [+15.0 %, +51.8 %] |

- shadow model saved to data/intel/models/ml2_SHADOW.txt (only to watch its predictions; it does not decide RAM)

No threshold is profitable on validation data. Decision: **NOT installed**.
