# autotune 1797005967: sistem melatih, menguji, dan memasang sendiri

Alur: transfer A -> B (Algoritma 1) -> rapor pengirim A (Algoritma 2) -> ML -> daftar di RAM -> create di ShredStream (Algoritma 4).

## ML-1 (Algoritma 1): wallet B yang ditransfer SOL akan bikin coin? (tanpa batas 60 menit)

Target jangka: **tanpa batas waktu** (`ml1_horizon_s` di config/intel.toml). Jangka yang tidak bisa diperiksa data rekaman tidak dipakai.

| jangka | baris | bikin (dari transfer sampel, lewat 60 menit) | tidak bikin | uji: bikin / tidak | bisa dipakai |
|---|--:|--:|--:|--:|---|
| tanpa batas waktu | 5131 | 949 (3) | 4182 | 246 / 1294 | ya |

## ML-1 pada jangka tanpa batas waktu (A: 44 fitur)

2133 pengaturan dicoba. Terbaik di validasi: **pohon depth 6, 450 pohon, lr 0.04106628200117274, min_leaf 3, lambda 4.390983085433282** (log-loss validasi 0.00956); kalibrasi dari validasi: a 1.192, b +0.791.

| data uji (1540 baris, 246 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| terpasang sekarang | 0.01298 | 0.944 | 0.135 |
| hasil tuning | 0.01397 | 0.940 | 0.130 |

Selisih log-loss (95 %): [-0.00090, +0.00386] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.449 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.00297, -0.00042, -0.00944 (lebih baik di 3 dari 3 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

## ML-1 uji fitur B: + Isolation Forest (pemenang lab fitur md)

2133 pengaturan dicoba. Terbaik di validasi: **pohon depth 6, 90 pohon, lr 0.25607847644563086, min_leaf 2, lambda 6.597075144652651** (log-loss validasi 0.00922); kalibrasi dari validasi: a 1.201, b +0.771.

| data uji (1540 baris, 246 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: 44 fitur | 0.01397 | 0.940 | 0.130 |
| hasil tuning | 0.01423 | 0.946 | 0.114 |

Selisih log-loss (95 %): [-0.00002, +0.00059] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.502 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.00513, -0.00059, -0.00831 (lebih baik di 3 dari 3 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

- **Isolation Forest lolos uji** (B lebih baik dari A di data uji): **TIDAK -> tidak dipakai**

### Aturan latih dari jurnal (A/B di data uji yang sama)

| aturan | log-loss uji | AUC uji | PR-AUC uji | perubahan vs model terpilih (95 %) | hasil |
|---|--:|--:|--:|---|---|
| model terpilih (tanpa aturan baru) | 0.01397 | 0.940 | 0.130 | - | - |
| data baru diberi bobot lebih (tau 12 jam; Gama 2014) | 0.01310 | 0.920 | 0.161 | [-0.00602, +0.00194] | kalah / sama -> dibuang |
| data baru diberi bobot lebih (tau 48 jam; Gama 2014) | 0.01301 | 0.923 | 0.257 | [-0.00588, +0.00178] | kalah / sama -> dibuang |
| buang 13 negatif yang mungkin salah label (Frenay 2014) | 0.01417 | 0.939 | 0.119 | [-0.00008, +0.00049] | kalah / sama -> dibuang |

| target benar | benar di data uji | kejadian yang tertangkap |
|--:|--:|--:|
| 50 % | 100.0 % | 7.0 % |
| 90 % | 100.0 % | 7.0 % |
| 95 % | 100.0 % | 7.0 % |

File terpasang sebelumnya: data/intel/models/p_create_gbdt_1797004932.txt (jangka tanpa batas waktu)
Keputusan: **TIDAK dipasang** (yang lama tetap).

Label ML-2 = **trade cepat kita untung** (beli di blok 0, tepat setelah beli dev; TP 4.4x kalau likuiditas cukup, jual 25 % di TP, sisanya dikejar sampai turun 20 % dari puncak atau dev jual; sebelum TP keluar begitu dev jual: false; jeda 0.5 s; wallet tanpa riwayat jual ditahan maks 300 s; stop-loss 0; biaya 2 %; setingan: hasil simulasi exitbt): 3014 coin dipantau penuh, 2566 bisa ditradingkan, 801 untung (31.2 %).

## Saringan RAM (Algoritma 2): rekam jejak = untung trade kita di coin-coin lama pengirim

600 coin latihan. Punya rekam jejak (coin lama yang sudah selesai): **166** (tanpa riwayat wallet induk: 163); dengan hasil trade kita: 159. Dipilih di data lama (420 coin), dicek di data baru (180).

| saringan | data baru: lolos | rata-rata lolos [95 %] | ditolak | rata-rata ditolak [95 %] |
|---|--:|--:|--:|--:|
| bawaan: >= 2 trade lama, rata-rata <= +0 % | 163 | +10.8 % [-1.2, +22.8] | 17 | -1.9 % [-16.7, +12.9] |
| hasil pencarian: >= 1 trade lama, rata-rata <= -10 % | 165 | +5.2 % [-3.3, +13.6] | 15 | +58.5 % [-33.5, +150.5] |

**Saringan: >= 1 trade lama dengan rata-rata <= -10 % -> mode bayangan: belum memblokir (perlu >= 30 coin ditolak di data baru dan batas atas 95 % mereka di bawah rata-rata yang lolos)**

Coin yang DITOLAK saringan ini (semua data, urut waktu; untuk evaluasi):

| pengirim | penerima | coin | coin lama selesai | naik >= 2x | rug tanpa naik | trade lama | rata-rata trade lama | trade kita di coin ini |
|---|---|---|--:|--:|--:|--:|--:|--:|
| is6M..r8KV | 7Cqn..hLV9 | EB4u..pump | 1 | 1 | 0 | 1 | -57.3 % | +95.4 % |
| iGdF..Sdwu | 8Fzq..ibwT | BzJP..pump | 3 | 0 | 3 | 3 | -12.9 % | -1.9 % |
| 2AQd..Picm | CnTm..oXNC | CJxS..pump | 2 | 0 | 2 | 2 | -13.6 % | -1.3 % |
| 2AQd..Picm | 9Mr2..Ts93 | ivxc..pump | 2 | 0 | 2 | 2 | -13.6 % | -42.7 % |
| iGdF..Sdwu | GdTf..95Ws | AqJF..pump | 3 | 0 | 3 | 3 | -12.9 % | -2.0 % |
| iGdF..Sdwu | BJdY..5qwm | 5PX1..pump | 3 | 0 | 3 | 3 | -12.9 % | -2.0 % |
| 8DfH..m8hU | 3b57..P334 | JECR..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.5 % |
| 8DfH..m8hU | HyiL..yxHp | pZpH..pump | 7 | 0 | 5 | 7 | -14.1 % | -10.1 % |
| iGdF..Sdwu | 6wVN..5wfw | Aj7E..pump | 3 | 0 | 3 | 3 | -12.9 % | -76.7 % |
| 8DfH..m8hU | J8t4..7THY | CCA4..pump | 7 | 0 | 5 | 7 | -14.1 % | -8.3 % |
| iGdF..Sdwu | DxhX..bAsh | 4Xpt..pump | 3 | 0 | 3 | 3 | -12.9 % | -2.0 % |
| iGdF..Sdwu | 5fdi..9WGF | ExSg..pump | 3 | 0 | 3 | 3 | -12.9 % | -2.0 % |
| 8DfH..m8hU | Has9..4z2E | B7LN..pump | 7 | 0 | 5 | 7 | -14.1 % | -8.3 % |
| iGdF..Sdwu | Fwcp..fV15 | B7AC..pump | 3 | 0 | 3 | 3 | -12.9 % | -76.0 % |
| iGdF..Sdwu | 9c6a..yMXq | CLMz..pump | 3 | 0 | 3 | 3 | -12.9 % | +95.3 % |
| iGdF..Sdwu | 84yr..QJ9s | HcZR..pump | 3 | 0 | 3 | 3 | -12.9 % | +0.6 % |
| iGdF..Sdwu | 7xay..SM7o | Ck5R..pump | 3 | 0 | 3 | 3 | -12.9 % | -1.8 % |
| B48k..KAAn | Amfe..JHFW | 3g6c..pump | 2 | 2 | 0 | 2 | -51.0 % | -2.0 % |
| iGdF..Sdwu | 35eQ..ZTs3 | HqDP..pump | 3 | 0 | 3 | 3 | -12.9 % | +26.0 % |
| 8DfH..m8hU | HHap..1sdP | dQ93..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.7 % |
| 8DfH..m8hU | 2ycf..L34r | bWPU..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| CKZ7..4R2M | GkLq..txW7 | F5is..pump | 2 | 0 | 2 | 2 | -14.1 % | -8.3 % |
| 8DfH..m8hU | HTun..K4yw | GeH3..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.4 % |
| 8DfH..m8hU | Gef6..Fg9c | CrsW..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.8 % |
| 8DfH..m8hU | Get9..sQXh | 8QP6..pump | 7 | 0 | 5 | 7 | -14.1 % | -8.3 % |
| 8DfH..m8hU | 12kq..PwNL | EDat..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.7 % |
| 8DfH..m8hU | HVz6..MRSA | 2qJX..pump | 7 | 0 | 5 | 7 | -14.1 % | -2.0 % |
| iGdF..Sdwu | G864..TukH | HwBg..pump | 3 | 0 | 3 | 3 | -12.9 % | +72.3 % |
| 8DfH..m8hU | 2p3X..E1CK | HpiV..pump | 7 | 0 | 5 | 7 | -14.1 % | -1.7 % |
| 5g7y..aBWs | BuhC..XwZU | d36A..pump | 3 | 0 | 0 | 2 | -100.7 % | +78.7 % |
| 5g7y..aBWs | 8rQz..cfFr | AcRB..pump | 3 | 0 | 0 | 2 | -100.7 % | +121.1 % |
| 8DfH..m8hU | BYze..iFZa | 8zjE..pump | 8 | 0 | 5 | 8 | -12.6 % | -2.0 % |
| rfDz..sfXW | 6hQX..C9X7 | ECPc..pump | 1 | 0 | 0 | 1 | -14.2 % | -11.9 % |
| 131Q..ZRVe | 54Em..ZNCc | 4zR1..7EfV | 1 | 0 | 1 | 1 | -13.1 % | -7.2 % |
| FBfQ..Wnys | 3mDj..BaNN | P1d1..pump | 1 | 0 | 0 | 1 | -38.4 % | -2.0 % |
| Aq3b..xHiu | EGjK..kG1q | H6bU..pump | 1 | 0 | 0 | 1 | -28.3 % | -26.1 % |
| 5F1s..xUq1 | 8S61..Bz4w | FzFJ..pump | 56 | 4 | 46 | 56 | -11.5 % | -2.0 % |
| AobV..SyrS | BoW7..7a5e | 7i1f..pump | 16 | 4 | 0 | 16 | -41.5 % | -9.7 % |
| 5F1s..xUq1 | 63f3..4Jo2 | Gbwt..pump | 62 | 4 | 46 | 62 | -11.5 % | -2.0 % |
| DoAs..RxBb | EqiF..r1Zb | 24g5..pump | 2 | 1 | 0 | 2 | -10.1 % | -10.3 % |
| BNFQ..xpdT | 4U1Y..WP9g | 9NnD..pump | 17 | 0 | 7 | 3 | -28.3 % | -2.0 % |
| 95ip..nDW5 | Ejcw..DVgZ | AoUs..pump | 1 | 0 | 0 | 1 | -90.1 % | -69.0 % |
| Aq3b..xHiu | 67Xf..1CVB | GyMy..pump | 3 | 0 | 1 | 3 | -26.8 % | +147.7 % |
| 5F1s..xUq1 | Bnio..2hK1 | HN7D..pump | 65 | 4 | 48 | 65 | -13.9 % | +55.1 % |
| 5F1s..xUq1 | BCE2..z5dM | 5nk7..pump | 65 | 4 | 48 | 65 | -13.9 % | +54.5 % |
| 4NyK..LeFw | FRVp..QMoa | GuWX..pump | 1 | 0 | 1 | 1 | -96.9 % | -1.7 % |
| 5F1s..xUq1 | CqMY..6W6M | 6aQ9..pump | 65 | 4 | 48 | 65 | -13.9 % | +37.2 % |
| 5sgt..Fnov | Ejcw..DVgZ | DwPm..pump | 7 | 1 | 5 | 7 | -41.8 % | -59.9 % |
| 49tk..F9Zc | 7C8B..Zywk | 5D3i..pump | 17 | 5 | 12 | 17 | -24.5 % | +15.3 % |
| 4NyK..LeFw | Cfem..n3uW | 6hyd..pump | 1 | 0 | 1 | 1 | -96.9 % | +411.4 % |
| EMXJ..p3sg | Bhpg..R2Yr | tLdB..pump | 7 | 6 | 0 | 7 | -10.1 % | -2.0 % |
| 7Nth..Ahzu | BgeV..Uaq3 | 9996..pump | 2 | 0 | 2 | 2 | -86.1 % | -13.0 % |
| 5F1s..xUq1 | 6Vcg..An4G | 5Run..pump | 66 | 5 | 48 | 66 | -12.9 % | -51.7 % |
| 8JUE..gxfF | E75q..Zxht | 8ifL..pump | 1 | 0 | 1 | 1 | -92.1 % | -14.9 % |
| 8DfH..m8hU | A8oA..ztVh | AXZ8..pump | 58 | 6 | 24 | 58 | -13.6 % | -2.0 % |
| 337Y..C9aA | 5Nmy..mLU8 | 5p66..pump | 6 | 0 | 6 | 6 | -65.3 % | -27.9 % |
| 6LY1..zkzF | HtLx..LBPp | 9Ume..pump | 1 | 0 | 0 | 1 | -38.4 % | +575.1 % |
| EMXJ..p3sg | CSnQ..tbe5 | Cs29..pump | 7 | 6 | 0 | 7 | -10.1 % | -41.0 % |
| EMXJ..p3sg | 6PHb..kuJV | CrQj..pump | 7 | 6 | 0 | 7 | -10.1 % | -1.8 % |

## ML-2: trade cepat kita di coin dari wallet itu untung? (memutuskan masuk RAM; di RAM = langsung beli)

600 coin dari wallet penerima transfer yang bisa ditradingkan (192 untung). Coin hasil penelusuran Helius masuk ke rapor pengirim.
Latih 314 / uji 180 coin (urut waktu).

## ML-2 uji fitur A: rapor tanpa rekam jejak trade

2128 pengaturan dicoba. Terbaik di validasi: **pohon depth 2, 40 pohon, lr 0.03, min_leaf 3, lambda 1** (log-loss validasi -0.00000).

| data uji (180 baris, 75 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| tanpa model (rata-rata lama) | 0.74403 | 0.500 | 0.417 |
| hasil tuning | 0.73785 | 0.543 | 0.534 |

Selisih log-loss (95 %): [-0.03140, +0.01959] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.472 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.75668, tidak cukup data, +0.00052 (lebih baik di 1 dari 2 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

## ML-2 uji fitur B: + rekam jejak trade kita (coin lama pengirim dan wallet induknya)

2128 pengaturan dicoba. Terbaik di validasi: **pohon depth 2, 40 pohon, lr 0.03, min_leaf 3, lambda 1** (log-loss validasi -0.00000).

| data uji (180 baris, 75 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: tanpa rekam jejak trade | 0.73785 | 0.543 | 0.534 |
| hasil tuning | 0.73985 | 0.537 | 0.535 |

Selisih log-loss (95 %): [-0.00223, +0.00618] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.465 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.70271, tidak cukup data, -0.00781 (lebih baik di 2 dari 2 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

- **rekam jejak trade lolos uji** (B lebih baik dari A di data uji): **TIDAK** -> dimatikan (tidak dipakai model)

## ML-2 (Algoritma 2): rapor pengirim -> masuk RAM (= langsung beli) atau tidak

2128 pengaturan dicoba. Terbaik di validasi: **pohon depth 2, 40 pohon, lr 0.03, min_leaf 3, lambda 1** (log-loss validasi -0.00000).

| data uji (180 baris, 75 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| tanpa model (rata-rata lama) | 0.74403 | 0.500 | 0.417 |
| hasil tuning | 0.73785 | 0.543 | 0.534 |

Selisih log-loss (95 %): [-0.03140, +0.01959] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.472 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.75668, tidak cukup data, +0.00052 (lebih baik di 1 dari 2 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

### Aturan latih dari jurnal (A/B di data uji yang sama)

| aturan | log-loss uji | AUC uji | PR-AUC uji | perubahan vs model terpilih (95 %) | hasil |
|---|--:|--:|--:|---|---|
| model terpilih (tanpa aturan baru) | 0.73785 | 0.543 | 0.534 | - | - |
| data baru diberi bobot lebih (tau 12 jam; Gama 2014) | 0.68662 | 0.500 | 0.417 | [-0.12643, +0.02493] | kalah / sama -> dibuang |
| data baru diberi bobot lebih (tau 48 jam; Gama 2014) | 0.68038 | 0.500 | 0.417 | [-0.12254, +0.00863] | kalah / sama -> dibuang |
| buang 0 negatif yang mungkin salah label (Frenay 2014) | 0.73785 | 0.543 | 0.534 | [+0.00000, +0.00000] | kalah / sama -> dibuang |

Simulasi untung-rugi (trade cepat seperti label di atas; biaya 2 %):

| cara | beli | untung rata-rata per beli | menang | 95 % |
|---|--:|--:|--:|---|
| beli semua coin uji | 180 | +9.6 % | 75 | [-0.7 %, +21.1 %] |

- model bayangan disimpan ke data/intel/models/ml2_SHADOW.txt (hanya untuk melihat prediksinya; tidak memutuskan RAM)

Di data validasi tidak ada ambang yang untung. Keputusan: **TIDAK dipasang**.
