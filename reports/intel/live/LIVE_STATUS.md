# Status live Fri Dec 11 17:53:13 UTC 2026

# Pipeline data-quality audit (program `dq`, run at 1797009732204)

| stage | check | result | measured |
|---|---|---|---|
| 1 gRPC | capture process running (exactly 1) | PASS | 1 capture process(es) |
| 1 gRPC | stream alive (last minute line < 3 min old) | PASS | last line 17 s ago (capture_detect_live_stdout.txt) |
| 1 gRPC | stream lag now <= 30 s | PASS | lag 1 s |
| 1 gRPC | protobuf decode errors = 0 | PASS | 0 |
| 1 gRPC | unrecovered slot gaps (meta/gaps.tsv) | PASS | 0 gap rows, marked in meta/gaps.tsv (C1: never silent) |
| 1 DuckDB | staging files older than 1 closed hour (not loaded) | PASS | 0 [] |
| 1 DuckDB | duckload LOAD FAILED in 24 h | PASS | 0 (files are kept, never lost) |
| 1 DuckDB | staging rows with more columns than the header | PASS | 0 rows |
| clean | clean c1_capture — PASS | PASS | report age 0.0 h  |
| clean | clean c2_filter — PASS | PASS | report age 0.0 h  |
| clean | clean c3_ftrace — FAIL | FAIL | report age 0.0 h - FAIL: 13 wallets 'no history' without any provider call |
| clean | clean c4_labels — PASS | PASS | report age 0.0 h  |
| clean | clean c5_dataset — PASS | PASS | report age 0.7 h  |
| clean | clean c6_load — PASS | PASS | report age 0.3 h  |
| 1 DuckDB | duplicates launches (natural key, table + staging) | PASS | 0 of 27126 rows |
| 1 DuckDB | duplicates funding_pos_v2 (natural key, table + staging) | PASS | 0 of 14596 rows |
| 1 DuckDB | duplicates transfers_neg_v2 (natural key, table + staging) | PASS | 0 of 6395 rows |
| 1 DuckDB | duplicates scores (natural key, table + staging) | PASS | 0 of 2186 rows |
| 1 DuckDB | duplicates trades (natural key, table + staging) | PASS | 0 of 5016379 rows |
| 1 DuckDB | duplicates family_links (natural key, table + staging) | PASS | 0 of 3202 rows |
| 1 DuckDB | duplicates coin_outcome (natural key, table + staging) | PASS | 0 of 13001 rows |
| 1 DuckDB | duplicates funder_queue (natural key, table + staging) | PASS | 0 of 266003 rows |
| 1 DuckDB | duplicates transfers_sample (natural key, table + staging) | PASS | 0 of 13127 rows |
| 1 DuckDB | duplicates ml_scores (natural key, table + staging) | PASS | 0 of 21197 rows |
| 1 DuckDB | duplicates sim_trades (natural key, table + staging) | PASS | 0 of 233 rows |
| 1 DuckDB | duplicates ml_decision_log (natural key, table + staging) | PASS | 0 of 25137 rows |
| 1 DuckDB | funding_pos_v2 invalid lamports / address / time (keep rows) | PASS | lamports 0 address 0 keep-time 0 |
| 1 DuckDB | rule-dropped fundings without time (rows before the 30 Nov 15:15 fix) | WARN | 4010 |
| 1->2 hand-over | queued funders (24 h) traced by ftrace | WARN | 930/176480 = 0.01; median wait 820 s (G4 target: completion >= arrival) |
| 2 ftrace | identical duplicate history rows | PASS | 0 |
| 2 ftrace | provider errors < 1 % of traces (they are retried, never 'none') | PASS | 11/1616; states {"BUSY_LIMITED": 139, "COMPLETE": 957, "NO_RELEVANT_HISTORY_FOUND": 19, "PARTIAL": 453, "PROVIDER_ERROR": 11, "RECHECK": 37} |
| 2 ftrace | OPEN coins overdue for recheck (> 1 h past the 2 h point) | PASS | 0 overdue of 95 open, 310 coins |
| 2->3 ML | dataset C5 reconciles (in = examples + dropped + quarantined) | PASS | in 9573 = 4784 + 4789 + 0; {"BOTH_POS_AND_NEG": 18, "CENSORED": 2085, "CENSORED_GAP": 549, "DUPLICATE_KEY": 1785, "NEG_RECIPIENT_CREATED": 3, "SAME_EPISODE": 349} |
| 2->3 ML | one example per funding episode, never both positive and negative | PASS | 1115 positive + 3669 negative episodes, hash 77202ff8adf971f8 |
| 3 ML | latest model gate | PASS | verdict: PASS (CURRENT updated) |

FAIL 1 / WARN 2 (WARN = measured, needs attention, not a data error)

# autotune 1797010419: sistem melatih, menguji, dan memasang sendiri

Alur: transfer A -> B (Algoritma 1) -> rapor pengirim A (Algoritma 2) -> ML -> daftar di RAM -> create di ShredStream (Algoritma 4).

## ML-1 (Algoritma 1): wallet B yang ditransfer SOL akan bikin coin? (tanpa batas 60 menit)

Target jangka: **tanpa batas waktu** (`ml1_horizon_s` di config/intel.toml). Jangka yang tidak bisa diperiksa data rekaman tidak dipakai.

| jangka | baris | bikin (dari transfer sampel, lewat 60 menit) | tidak bikin | uji: bikin / tidak | bisa dipakai |
|---|--:|--:|--:|--:|---|
| tanpa batas waktu | 7607 | 1191 (3) | 6416 | 208 / 2075 | ya |

## ML-1 pada jangka tanpa batas waktu (A: 44 fitur)

2133 pengaturan dicoba. Terbaik di validasi: **pohon depth 6, 245 pohon, lr 0.12287724373457119, min_leaf 3, lambda 6.143588163561212** (log-loss validasi 0.01243); kalibrasi dari validasi: a 1.185, b +0.952.

| data uji (2283 baris, 208 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| terpasang sekarang | 0.00943 | 0.870 | 0.063 |
| hasil tuning | 0.00670 | 0.898 | 0.162 |

Selisih log-loss (95 %): [-0.00504, -0.00089] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.427 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.01220, -0.00811, -0.30781 (lebih baik di 3 dari 3 yang bisa diuji)
- lolos uji akurasi: **YA**

## ML-1 uji fitur B: + Isolation Forest (pemenang lab fitur md)

2133 pengaturan dicoba. Terbaik di validasi: **pohon depth 3, 452 pohon, lr 0.19979362691621208, min_leaf 2, lambda 3.5264783596331237** (log-loss validasi 0.01140); kalibrasi dari validasi: a 1.303, b +1.517.

| data uji (2283 baris, 208 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: 44 fitur | 0.00670 | 0.898 | 0.162 |
| hasil tuning | 0.01116 | 0.874 | 0.122 |

Selisih log-loss (95 %): [+0.00122, +0.00928] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.407 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.00546, -0.00469, -0.02558 (lebih baik di 3 dari 3 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

- **Isolation Forest lolos uji** (B lebih baik dari A di data uji): **TIDAK -> tidak dipakai**

### Aturan latih dari jurnal (A/B di data uji yang sama)

| aturan | log-loss uji | AUC uji | PR-AUC uji | perubahan vs model terpilih (95 %) | hasil |
|---|--:|--:|--:|---|---|
| model terpilih (tanpa aturan baru) | 0.00670 | 0.898 | 0.162 | - | - |
| data baru diberi bobot lebih (tau 12 jam; Gama 2014) | 0.00811 | 0.899 | 0.065 | [-0.00050, +0.00385] | kalah / sama -> dibuang |
| data baru diberi bobot lebih (tau 48 jam; Gama 2014) | 0.00917 | 0.891 | 0.098 | [-0.00020, +0.00651] | kalah / sama -> dibuang |
| buang 19 negatif yang mungkin salah label (Frenay 2014) | 0.00700 | 0.889 | 0.126 | [-0.00049, +0.00126] | kalah / sama -> dibuang |

| target benar | benar di data uji | kejadian yang tertangkap |
|--:|--:|--:|
| 50 % | 17.4 % | 20.2 % |
| 90 % | 17.4 % | 20.2 % |
| 95 % | 17.4 % | 20.2 % |

File terpasang sebelumnya: data/intel/models/p_create_gbdt_1797004932.txt (jangka tanpa batas waktu)
Keputusan: **PASANG**. Ditulis: data/intel/models/p_create_gbdt_1797010419.txt dan CURRENT menunjuk ke sana

Label ML-2 = **trade cepat kita untung** (beli di blok 0, tepat setelah beli dev; TP 3.6x kalau likuiditas cukup, jual 25 % di TP, sisanya dikejar sampai turun 20 % dari puncak atau dev jual; sebelum TP keluar begitu dev jual: true; jeda 5 s; wallet tanpa riwayat jual ditahan maks 300 s; stop-loss 0; biaya 2 %; setingan: hasil simulasi exitbt): 3605 coin dipantau penuh, 2583 bisa ditradingkan, 931 untung (36.0 %).

## Saringan RAM (Algoritma 2): rekam jejak = untung trade kita di coin-coin lama pengirim

604 coin latihan. Punya rekam jejak (coin lama yang sudah selesai): **152** (tanpa riwayat wallet induk: 147); dengan hasil trade kita: 142. Dipilih di data lama (422 coin), dicek di data baru (182).

| saringan | data baru: lolos | rata-rata lolos [95 %] | ditolak | rata-rata ditolak [95 %] |
|---|--:|--:|--:|--:|
| bawaan: >= 2 trade lama, rata-rata <= +0 % | 167 | +12.0 % [-1.8, +25.8] | 15 | -13.5 % [-30.3, +3.3] |
| hasil pencarian: >= 1 trade lama, rata-rata <= -5 % | 166 | +6.3 % [-4.9, +17.5] | 16 | +47.0 % [-40.8, +134.9] |

**Saringan: >= 1 trade lama dengan rata-rata <= -5 % -> mode bayangan: belum memblokir (perlu >= 30 coin ditolak di data baru dan batas atas 95 % mereka di bawah rata-rata yang lolos)**

Coin yang DITOLAK saringan ini (semua data, urut waktu; untuk evaluasi):

| pengirim | penerima | coin | coin lama selesai | naik >= 2x | rug tanpa naik | trade lama | rata-rata trade lama | trade kita di coin ini |
|---|---|---|--:|--:|--:|--:|--:|--:|
| Biw4..PTUU | He7H..wj8h | FSd6..pump | 3 | 1 | 2 | 3 | -23.7 % | -73.2 % |
| 8DfH..m8hU | 3b57..P334 | JECR..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.5 % |
| 8DfH..m8hU | HyiL..yxHp | pZpH..pump | 7 | 0 | 5 | 7 | -14.1 % | -10.1 % |
| 8DfH..m8hU | J8t4..7THY | CCA4..pump | 7 | 0 | 5 | 7 | -14.1 % | -8.3 % |
| DPqs..t1xo | 2VGm..XrDQ | B4Xn..pump | 1 | 0 | 1 | 1 | -6.6 % | -2.0 % |
| 8DfH..m8hU | Has9..4z2E | B7LN..pump | 7 | 0 | 5 | 7 | -14.1 % | -8.3 % |
| B48k..KAAn | Amfe..JHFW | 3g6c..pump | 2 | 2 | 0 | 2 | -5.7 % | -2.0 % |
| 8DfH..m8hU | HHap..1sdP | dQ93..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.5 % |
| 8DfH..m8hU | 2ycf..L34r | bWPU..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| CKZ7..4R2M | GkLq..txW7 | F5is..pump | 2 | 0 | 2 | 2 | -9.2 % | -8.3 % |
| 8DfH..m8hU | HTun..K4yw | GeH3..pump | 7 | 0 | 5 | 7 | -14.1 % | +5.2 % |
| 8DfH..m8hU | Gef6..Fg9c | CrsW..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.8 % |
| 8DfH..m8hU | Get9..sQXh | 8QP6..pump | 7 | 0 | 5 | 7 | -14.1 % | +3.4 % |
| 8DfH..m8hU | 12kq..PwNL | EDat..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.7 % |
| 8DfH..m8hU | HVz6..MRSA | 2qJX..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| FpwQ..E99Q | BFt6..SFoc | 7Hgt..pump | 2 | 0 | 2 | 2 | -5.0 % | +26.2 % |
| 8DfH..m8hU | 2p3X..E1CK | HpiV..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| 5g7y..aBWs | BuhC..XwZU | d36A..pump | 3 | 0 | 0 | 2 | -96.0 % | +75.8 % |
| 5g7y..aBWs | 8rQz..cfFr | AcRB..pump | 3 | 0 | 0 | 2 | -96.0 % | +88.0 % |
| 8DfH..m8hU | BYze..iFZa | 8zjE..pump | 8 | 0 | 5 | 8 | -12.6 % | -2.0 % |
| rfDz..sfXW | 6hQX..C9X7 | ECPc..pump | 1 | 0 | 0 | 1 | -14.2 % | -11.6 % |
| 131Q..ZRVe | 54Em..ZNCc | 4zR1..7EfV | 1 | 0 | 1 | 1 | -13.1 % | -7.2 % |
| FBfQ..Wnys | 3mDj..BaNN | P1d1..pump | 1 | 0 | 0 | 1 | -38.0 % | -2.0 % |
| AobV..SyrS | BoW7..7a5e | 7i1f..pump | 16 | 4 | 0 | 16 | -42.3 % | -9.7 % |
| 8DfH..m8hU | 8J9c..Naey | o349..pump | 20 | 0 | 7 | 20 | -6.6 % | -2.0 % |
| 5F1s..xUq1 | 63f3..4Jo2 | Gbwt..pump | 62 | 4 | 46 | 57 | -9.0 % | -2.0 % |
| 8DfH..m8hU | YE4p..VkHX | Gfhs..pump | 21 | 0 | 7 | 21 | -6.4 % | -1.4 % |
| Cc3b..TCu6 | 6DA5..H3N5 | BZWc..pump | 53 | 10 | 14 | 37 | -6.3 % | -0.7 % |
| 5g7y..aBWs | 2F6p..pT18 | EcND..pump | 5 | 1 | 1 | 4 | -7.0 % | +27.0 % |
| BNFQ..xpdT | 4U1Y..WP9g | 9NnD..pump | 17 | 0 | 7 | 3 | -9.3 % | -2.0 % |
| Cc3b..TCu6 | Cxt7..Phqb | GA17..pump | 53 | 10 | 14 | 37 | -6.3 % | +6.1 % |
| 5F1s..xUq1 | Bnio..2hK1 | HN7D..pump | 65 | 4 | 48 | 60 | -11.3 % | -7.4 % |
| 5F1s..xUq1 | BCE2..z5dM | 5nk7..pump | 65 | 4 | 48 | 60 | -11.3 % | +26.6 % |
| Cc3b..TCu6 | 73X4..rZrT | 6PVi..pump | 54 | 10 | 15 | 38 | -6.2 % | -2.0 % |
| Cc3b..TCu6 | 3v2L..WeJ9 | 6sUL..pump | 54 | 10 | 15 | 38 | -6.2 % | -2.0 % |
| 4NyK..LeFw | FRVp..QMoa | GuWX..pump | 1 | 0 | 1 | 1 | -96.9 % | -4.4 % |
| 5F1s..xUq1 | CqMY..6W6M | 6aQ9..pump | 65 | 4 | 48 | 60 | -11.3 % | -18.2 % |
| 49tk..F9Zc | 7C8B..Zywk | 5D3i..pump | 17 | 5 | 12 | 17 | -23.9 % | +57.3 % |
| 4NyK..LeFw | Cfem..n3uW | 6hyd..pump | 1 | 0 | 1 | 1 | -96.9 % | +405.8 % |
| 7Nth..Ahzu | BgeV..Uaq3 | 9996..pump | 2 | 0 | 2 | 2 | -54.0 % | -13.0 % |
| 5F1s..xUq1 | 6Vcg..An4G | 5Run..pump | 66 | 5 | 48 | 61 | -11.3 % | -38.5 % |
| 337Y..C9aA | 5Nmy..mLU8 | 5p66..pump | 6 | 0 | 6 | 6 | -74.1 % | -5.1 % |
| 4kCv..MrH3 | E24S..Dia4 | 4J64..pump | 37 | 2 | 34 | 37 | -6.4 % | +36.4 % |
| 6LY1..zkzF | HtLx..LBPp | 9Ume..pump | 1 | 0 | 0 | 1 | -38.0 % | +575.1 % |
| AobV..SyrS | 7ijL..7Jk5 | 6Ssb..pump | 21 | 5 | 3 | 21 | -17.9 % | -51.3 % |
| 8JUE..gxfF | F3pr..xFg6 | AcaU..pump | 1 | 0 | 1 | 1 | -92.1 % | -91.1 % |
| Cc3b..TCu6 | BDZv..xC9o | DJqW..pump | 64 | 11 | 18 | 48 | -10.1 % | -2.0 % |
| 4vBN..NMMR | 8WZw..9iLV | 32ua..pump | 11 | 2 | 3 | 8 | -22.5 % | -12.6 % |
| 8DfH..m8hU | J6Q9..Fjeg | 8pF2..pump | 77 | 11 | 24 | 77 | -7.1 % | -21.3 % |
| 337Y..C9aA | 5Nmy..mLU8 | 6bNZ..pump | 7 | 0 | 6 | 7 | -72.8 % | -62.4 % |

## ML-2: trade cepat kita di coin dari wallet itu untung? (memutuskan masuk RAM; di RAM = langsung beli)

604 coin dari wallet penerima transfer yang bisa ditradingkan (258 untung). Coin hasil penelusuran Helius masuk ke rapor pengirim.
Latih 317 / uji 182 coin (urut waktu).

## ML-2 uji fitur A: rapor tanpa rekam jejak trade

2128 pengaturan dicoba. Terbaik di validasi: **pohon depth 1, 431 pohon, lr 0.2428611521523162, min_leaf 2, lambda 1.0344939396277744** (log-loss validasi 0.39642).

| data uji (182 baris, 75 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| tanpa model (rata-rata lama) | 0.67788 | 0.500 | 0.412 |
| hasil tuning | 0.70529 | 0.533 | 0.474 |

Selisih log-loss (95 %): [-0.02449, +0.08731] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.492 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.54761, tidak cukup data, -0.00305 (lebih baik di 2 dari 2 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

## ML-2 uji fitur B: + rekam jejak trade kita (coin lama pengirim dan wallet induknya)

2128 pengaturan dicoba. Terbaik di validasi: **pohon depth 3, 464 pohon, lr 0.16030166365193993, min_leaf 9, lambda 21.052535599310094** (log-loss validasi 0.39228).

| data uji (182 baris, 75 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: tanpa rekam jejak trade | 0.70529 | 0.533 | 0.474 |
| hasil tuning | 0.70235 | 0.531 | 0.452 |

Selisih log-loss (95 %): [-0.04168, +0.02973] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.506 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.67355, tidak cukup data, -0.00251 (lebih baik di 2 dari 2 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

- **rekam jejak trade lolos uji** (B lebih baik dari A di data uji): **TIDAK** -> dimatikan (tidak dipakai model)

## ML-2 (Algoritma 2): rapor pengirim -> masuk RAM (= langsung beli) atau tidak

2128 pengaturan dicoba. Terbaik di validasi: **pohon depth 1, 431 pohon, lr 0.2428611521523162, min_leaf 2, lambda 1.0344939396277744** (log-loss validasi 0.39642).

| data uji (182 baris, 75 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| tanpa model (rata-rata lama) | 0.67788 | 0.500 | 0.412 |
| hasil tuning | 0.70529 | 0.533 | 0.474 |

Selisih log-loss (95 %): [-0.02449, +0.08731] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.492 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.54761, tidak cukup data, -0.00305 (lebih baik di 2 dari 2 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

### Aturan latih dari jurnal (A/B di data uji yang sama)

| aturan | log-loss uji | AUC uji | PR-AUC uji | perubahan vs model terpilih (95 %) | hasil |
|---|--:|--:|--:|---|---|
| model terpilih (tanpa aturan baru) | 0.70529 | 0.533 | 0.474 | - | - |
| data baru diberi bobot lebih (tau 12 jam; Gama 2014) | 0.67792 | 0.500 | 0.412 | [-0.08741, +0.02446] | kalah / sama -> dibuang |
| data baru diberi bobot lebih (tau 48 jam; Gama 2014) | 0.67792 | 0.500 | 0.412 | [-0.08743, +0.02444] | kalah / sama -> dibuang |
| buang 0 negatif yang mungkin salah label (Frenay 2014) | 0.70529 | 0.533 | 0.474 | [+0.00000, +0.00000] | kalah / sama -> dibuang |

Simulasi untung-rugi (trade cepat seperti label di atas; biaya 2 %):

| cara | beli | untung rata-rata per beli | menang | 95 % |
|---|--:|--:|--:|---|
| beli semua coin uji | 182 | +9.9 % | 75 | [-1.3 %, +23.3 %] |

- model bayangan disimpan ke data/intel/models/ml2_SHADOW.txt (hanya untuk melihat prediksinya; tidak memutuskan RAM)

Di data validasi tidak ada ambang yang untung. Keputusan: **TIDAK dipasang**.

# Corong: transfer (Alg 1) -> riwayat pengirim (Alg 2) -> ML-1 -> ML-2 -> RAM (execcards 1797011588608)

Urutan ketat: sebuah transfer baru dinilai ML-2 dan disimpan SETELAH Algoritma 2 (riwayat Helius) selesai untuk pengirimnya.

- Helius di .rpc.env: **ada**
- pengirim yang sudah selesai ditelusuri: 1341
- pengirim baru dikirim ke antrean Algoritma 2 kali ini: 11

| tahap | jumlah |
|---|--:|
| transfer calon yang dinilai ML-1 (`ml_scores`) | 17064 |
| menunggu Algoritma 2 (riwayat Helius belum selesai) | 13174 |
| ML-2 belum lolos uji | 2775 |
| ML-1: peluang bikin coin di bawah batas | 867 |
| sudah bikin coin (kartu selesai) | 248 |
| **wallet di RAM (exec_cards)** | **0** |

- saringan RAM (Algoritma 2): tolak pengirim kalau >= 1 trade kita di coin-coin lamanya (termasuk lewat wallet induk) rata-ratanya <= -5 %; mode bayangan (belum lolos uji, tidak memblokir; akan menolak 917 transfer)
- batas ML-1 (`alg4_min_p_create`): 0.05
- ML-2: belum lolos uji (daftar kosong)
- Algoritma 4: wallet di RAM yang bikin coin = langsung BELI (tanpa analisa lagi, tanpa ML-3)
- yang tidak layak hanya disimpan di DuckDB `transfer_archive` (bahan latihan), tidak dimuat ke RAM.
- catatan evaluasi `ml_decision_log` (SEMUA keputusan, bagus dan jelek, dengan model yang memutuskan): 30589 baris, 5452 baru kali ini.
- order beli belum dikirim oleh program: `live sniper` mencatat keputusan BELI/LEWATI ke `alg4_hits`.

## Prediksi ML-2 (bayangan): SHADOW 1797010419 (lolos uji: tidak)

Peluang coin dari wallet penerima naik >= 2x, dari rapor pengirim (gRPC + Helius). **Hanya prediksi: tidak memutuskan RAM** sampai modelnya lolos uji.

- transfer yang pengirimnya selesai Algoritma 2: 3773
- ambang (dari data validasi): 1.000 -> akan masuk RAM: **0**, tidak: 3773

| peluang ML-2 | peluang ML-1 | pengirim | penerima | creator yang pernah didanai | coin mereka | coin jelek / selesai dinilai | keputusan bayangan | status sekarang |
|--:|--:|---|---|--:|--:|--:|---|---|
| 87.7 % | 1.4 % | FBfQ..Wnys | EicQ..Ch98 | 6 | 26 | 1 / 2 | tidak | ML-1: peluang bikin coin di bawah batas |
| 85.4 % | 0.4 % | 5g7y..aBWs | EDzJ..qU9E | 5 | 14 | 3 / 3 | tidak | ML-1: peluang bikin coin di bawah batas |
| 82.7 % | 6.5 % | 7mGF..RfcF | HhQB..tmBa | 13 | 40 | 1 / 2 | tidak | ML-2 belum lolos uji |
| 82.2 % | 91.7 % | is6M..r8KV | 8LjA..69fs | 4 | 289 | 35 / 36 | tidak | ML-2 belum lolos uji |
| 82.2 % | 0.4 % | is6M..r8KV | 4Rx7..EJLt | 4 | 297 | 35 / 36 | tidak | ML-1: peluang bikin coin di bawah batas |
| 82.2 % | 9.2 % | is6M..r8KV | 8ZLU..iuXm | 7 | 300 | 36 / 37 | tidak | ML-2 belum lolos uji |
| 81.8 % | 24.1 % | is6M..r8KV | BPT5..WNPF | 5 | 298 | 35 / 36 | tidak | ML-2 belum lolos uji |
| 81.5 % | 5.4 % | FBfQ..Wnys | E9w9..d68m | 12 | 38 | 1 / 2 | tidak | ML-2 belum lolos uji |
| 81.1 % | 0.0 % | 8QCV..RNn5 | HFSE..3z25 | 18 | 190 | 10 / 11 | tidak | ML-1: peluang bikin coin di bawah batas |
| 80.5 % | 1.0 % | 5g7y..aBWs | 2PgN..qmd7 | 5 | 14 | 3 / 3 | tidak | ML-1: peluang bikin coin di bawah batas |
| 80.5 % | 1.2 % | 5g7y..aBWs | 886v..hxpp | 5 | 14 | 3 / 3 | tidak | ML-1: peluang bikin coin di bawah batas |
| 80.3 % | 0.0 % | Hjuv..JqJA | D5FC..9srb | 18 | 187 | 10 / 11 | tidak | ML-1: peluang bikin coin di bawah batas |
| 80.0 % | 5.5 % | 6LY1..zkzF | 3sgR..rSDt | 11 | 53 | 1 / 2 | tidak | ML-2 belum lolos uji |
| 79.6 % | 6.0 % | 5ndL..HEPs | 53yA..inn2 | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 5.7 % | 5ndL..HEPs | C8dg..xdkY | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 6.7 % | 5ndL..HEPs | H6GW..bub8 | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 5.1 % | 5ndL..HEPs | 8jwr..zhJx | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 13.2 % | 5ndL..HEPs | 4kQ9..uEPL | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 15.3 % | 5ndL..HEPs | DUFh..gL4Z | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 9.8 % | 5ndL..HEPs | Gnwi..wzgE | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |

# Live prediction check (A precision, B lead time, C generalization) — run at 1797011581730

K28 rules: only scores BEFORE the recipient's create; lead time from the FIRST score >= tau; created = within horizon H after that score; recipients whose H has not closed are censored (left out). 21158 scored recipients.

## Horizon H = 1 h

base rate (all scored recipients with a closed horizon, sampling-weighted): 0.43 % of 14378 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 4679 | 272 | 5.8 % [5.2-6.5 %] | 13.4x |
| 0.1 | 2124 | 192 | 9.0 % [7.9-10.3 %] | 20.9x |
| 0.3 | 364 | 99 | 27.2 % [22.9-32.0 %] | 62.9x |
| 0.5 | 114 | 56 | 49.1 % [40.1-58.2 %] | 113.5x |
| 0.7 | 48 | 29 | 60.4 % [46.3-73.0 %] (too few: < 30 created) | 139.6x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 272 | 250 s | 13 s | 1831 s | 259 |
| 0.1 | 192 | 267 s | 21 s | 2012 s | 188 |
| 0.3 | 99 | 261 s | 17 s | 1820 s | 96 |
| 0.5 | 56 | 396 s | 21 s | 2183 s | 55 |
| 0.7 | 29 | 332 s | 12 s | 2183 s | 29 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 676 | 103 | 15.2 % [12.7-18.1 %] |
| 0.3 | 149 | 66 | 44.3 % [36.6-52.3 %] |
| 0.5 | 61 | 39 | 63.9 % [51.4-74.8 %] |

## Horizon H = 24 h

base rate (all scored recipients with a closed horizon, sampling-weighted): 1.63 % of 7723 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 1943 | 289 | 14.9 % [13.4-16.5 %] | 9.1x |
| 0.1 | 792 | 199 | 25.1 % [22.2-28.3 %] | 15.4x |
| 0.3 | 147 | 101 | 68.7 % [60.8-75.6 %] | 42.2x |
| 0.5 | 75 | 56 | 74.7 % [63.8-83.1 %] | 45.9x |
| 0.7 | 37 | 29 | 78.4 % [62.8-88.6 %] (too few: < 30 created) | 48.2x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 289 | 267 s | 14 s | 2535 s | 276 |
| 0.1 | 199 | 292 s | 21 s | 2336 s | 195 |
| 0.3 | 101 | 267 s | 17 s | 2183 s | 98 |
| 0.5 | 56 | 396 s | 21 s | 2183 s | 55 |
| 0.7 | 29 | 332 s | 12 s | 2183 s | 29 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 104 | 104 | 100.0 % [96.4-100.0 %] |
| 0.3 | 66 | 66 | 100.0 % [94.5-100.0 %] |
| 0.5 | 39 | 39 | 100.0 % [91.0-100.0 %] |

## Horizon H = 72 h (owner horizon)

base rate (all scored recipients with a closed horizon, sampling-weighted): 1.63 % of 7723 recipients

### A. Did the predicted wallets create a coin within H?

| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |
|---|---|---|---|---|
| 0.05 | 1943 | 289 | 14.9 % [13.4-16.5 %] | 9.1x |
| 0.1 | 792 | 199 | 25.1 % [22.2-28.3 %] | 15.4x |
| 0.3 | 147 | 101 | 68.7 % [60.8-75.6 %] | 42.2x |
| 0.5 | 75 | 56 | 74.7 % [63.8-83.1 %] | 45.9x |
| 0.7 | 37 | 29 | 78.4 % [62.8-88.6 %] (too few: < 30 created) | 48.2x |

### B. Lead time (create - first score >= tau)

| p_create >= | creators | median | p10 | p90 | >= 3 s before |
|---|---|---|---|---|---|
| 0.05 | 289 | 267 s | 14 s | 2535 s | 276 |
| 0.1 | 199 | 292 s | 21 s | 2336 s | 195 |
| 0.3 | 101 | 267 s | 17 s | 2183 s | 98 |
| 0.5 | 56 | 396 s | 21 s | 2183 s | 55 |
| 0.7 | 29 | 332 s | 12 s | 2183 s | 29 |

### C. Later half, funders never seen in the earlier half

| p_create >= | recipients | created | precision [95 % CI] |
|---|---|---|---|
| 0.1 | 104 | 104 | 100.0 % [96.4-100.0 %] |
| 0.3 | 66 | 66 | 100.0 % [94.5-100.0 %] |
| 0.5 | 39 | 39 | 100.0 % [91.0-100.0 %] |

# Paper-trading simulation (live, NO real buy) — 233 closed coins

Rules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.

## By decision

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|
| BUY | 82 | 81 | 12/81 = 14.8 % [CI 8.7-24.1 %] | -45.3 % | -36.68 | 0.19 | {"moonshot/up": 2, "quiet": 1, "rug": 79} | {"DEV_SOLD": 26, "DRAINED": 4, "NO_ENTRY": 1, "SL": 39, "TIME": 3, "TP": 9} |
| LOW_P | 134 | 125 | 12/125 = 9.6 % [CI 5.6-16.0 %] | -61.3 % | -76.57 | 0.11 | {"flat": 1, "moonshot/up": 1, "quiet": 13, "rug": 119} | {"CREATOR_EARLY": 2, "DEV_SOLD": 39, "DRAINED": 26, "NO_ENTRY": 9, "SL": 43, "TIME": 5, "TP": 10} |
| SKIP_BAD | 17 | 17 | 0/17 = 0.0 % [CI 0.0-18.4 %] (TOO FEW, no claim) | -83.4 % | -14.19 | 0.00 | {"rug": 17} | {"CREATOR_EARLY": 17} |

## By p_create band (all decisions)

| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |
|---|---|---|---|---|---|---|---|---|

| p >= 0.7 | 24 | 24 | 1/24 = 4.2 % [CI 0.7-20.2 %] (TOO FEW, no claim) | -47.8 % | -11.47 | 0.07 | {"moonshot/up": 1, "rug": 23} | {"CREATOR_EARLY": 3, "DEV_SOLD": 1, "SL": 16, "TIME": 3, "TP": 1} |
| p 0.5-0.7 | 51 | 51 | 4/51 = 7.8 % [CI 3.1-18.5 %] | -67.7 % | -34.54 | 0.06 | {"rug": 51} | {"CREATOR_EARLY": 14, "DEV_SOLD": 21, "SL": 14, "TP": 2} |
| p 0.3-0.5 | 24 | 23 | 7/23 = 30.4 % [CI 15.6-50.9 %] (TOO FEW, no claim) | -21.1 % | -4.85 | 0.54 | {"moonshot/up": 1, "quiet": 1, "rug": 22} | {"DEV_SOLD": 4, "DRAINED": 4, "NO_ENTRY": 1, "SL": 9, "TP": 6} |
| p 0.1-0.3 | 91 | 87 | 5/87 = 5.7 % [CI 2.5-12.8 %] | -67.3 % | -58.58 | 0.05 | {"flat": 1, "quiet": 6, "rug": 84} | {"CREATOR_EARLY": 2, "DEV_SOLD": 30, "DRAINED": 19, "NO_ENTRY": 4, "SL": 31, "TIME": 2, "TP": 3} |
| p 0.05-0.1 | 43 | 38 | 7/38 = 18.4 % [CI 9.2-33.4 %] | -47.3 % | -17.99 | 0.26 | {"moonshot/up": 1, "quiet": 7, "rug": 35} | {"DEV_SOLD": 9, "DRAINED": 7, "NO_ENTRY": 5, "SL": 12, "TIME": 3, "TP": 7} |

## $100 account, 1/4 Kelly (BUY trades in time order; a stake uses only trades closed before it opened, K26)

trades 81, final equity $100.00 (+0.0 %), max drawdown 0.0 %

| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |
|---|---|---|---|---|---|---|---|---|---|
| 1 | BCxyJ7kj | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.47x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 2 | 8HRoiWzu | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 3 | GAq7ZnxL | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.41x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 4 | 7ecE2Zaa | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | DRAINED | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 5 | EeprCCoz | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.47x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 6 | 5gec6j9t | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 7 | EPMRKWti | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.36x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 8 | 2F64B4AV | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 9 | 8qWXmECg | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 10 | Edv4YaEe | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.46x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 11 | HRV8Y4VB | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 12 | 7fThmVS3 | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.47x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 13 | FoTrUT3v | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 14 | 71HeXLHZ | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.38x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 15 | JB93NPH7 | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.45x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 16 | FScLQQAa | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TIME | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 17 | AMVg9Xgd | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.44x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 18 | 558tQ6tg | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.36x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 19 | Bej6W4EZ | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 20 | 54trkFu7 | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.46x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 21 | HKppvUAp | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.37x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 22 | 5QTzcU6D | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TIME | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 23 | C54U8fUa | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | TP | 1.90x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 24 | Hr8FkTTu | 0.46 | creator sells  s -> we exit  s (this time dev sold ) | SL | 0.43x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |
| 25 | 6JSKDruf | 1.00 | creator sells  s -> we exit  s (this time dev sold ) | TIME | 0.00x | $0.00 | +0.00 | $100.00 | Kelly 0 / unknown (no closed win+loss before): stake 0 / rug |

