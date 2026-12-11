# autotune 1797012852: sistem melatih, menguji, dan memasang sendiri

Alur: transfer A -> B (Algoritma 1) -> rapor pengirim A (Algoritma 2) -> ML -> daftar di RAM -> create di ShredStream (Algoritma 4).

## ML-1 (Algoritma 1): wallet B yang ditransfer SOL akan bikin coin? (tanpa batas 60 menit)

Target jangka: **tanpa batas waktu** (`ml1_horizon_s` di config/intel.toml). Jangka yang tidak bisa diperiksa data rekaman tidak dipakai.

| jangka | baris | bikin (dari transfer sampel, lewat 60 menit) | tidak bikin | uji: bikin / tidak | bisa dipakai |
|---|--:|--:|--:|--:|---|
| tanpa batas waktu | 9207 | 1403 (3) | 7804 | 326 / 2437 | ya |

### Alarm perubahan data (PSI fitur, data latih vs data terbaru)

PSI terbesar: hour_sin 8.28, log_sol 2.37, n_same_in_tx 1.38, fan_out 0.93, fam_hops 0.48. Batas alarm 0,25: **ALARM, 12 fitur berubah: hour_sin 8.28, log_sol 2.37, n_same_in_tx 1.38, fan_out 0.93, fam_hops 0.48, a_out_1h 0.46, log_a_since_prev 0.44, round_01 0.43, a_out_10m 0.34, n_fresh_in_tx 0.32, round_001 0.28, a_since_prev_missing 0.25**

## ML-1 pada jangka tanpa batas waktu (A: 44 fitur)

2133 pengaturan dicoba. Terbaik di validasi: **pohon depth 6, 143 pohon, lr 0.27912320568502874, min_leaf 2, lambda 7.427723628793402** (log-loss validasi 0.00723); kalibrasi dari validasi: a 1.444, b +2.146.

| data uji (1381 baris, 172 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| terpasang sekarang | 0.00841 | 0.864 | 0.168 |
| hasil tuning | 0.01108 | 0.846 | 0.120 |

Selisih log-loss (95 %): [+0.00006, +0.00721] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.467 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.00969, +0.00138, -0.31463 (lebih baik di 2 dari 3 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

## ML-1 uji fitur B: + Isolation Forest (pemenang lab fitur md)

2133 pengaturan dicoba. Terbaik di validasi: **pohon depth 5, 79 pohon, lr 0.29252168120115246, min_leaf 2, lambda 0.49546823761599335** (log-loss validasi 0.00708); kalibrasi dari validasi: a 1.420, b +2.206.

| data uji (1381 baris, 172 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: 44 fitur | 0.01108 | 0.846 | 0.120 |
| hasil tuning | 0.01351 | 0.844 | 0.108 |

Selisih log-loss (95 %): [+0.00068, +0.00476] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.453 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.00641, +0.00035, -0.05118 (lebih baik di 2 dari 3 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

- **Isolation Forest lolos uji** (B lebih baik dari A di data uji): **TIDAK -> tidak dipakai**

### Aturan latih dari jurnal (A/B di data uji yang sama)

| aturan | log-loss uji | AUC uji | PR-AUC uji | perubahan vs model terpilih (95 %, dikoreksi Bonferroni) | hasil |
|---|--:|--:|--:|---|---|
| model terpilih (tanpa aturan baru) | 0.01108 | 0.846 | 0.120 | - | - |
| data baru diberi bobot lebih (tau 12 jam; Gama 2014) | 0.00842 | 0.880 | 0.177 | [-0.00876, +0.00030] | kalah / sama -> dibuang |
| data baru diberi bobot lebih (tau 48 jam; Gama 2014) | 0.00866 | 0.873 | 0.187 | [-0.00852, +0.00047] | kalah / sama -> dibuang |
| buang 20 negatif yang mungkin salah label (Frenay 2014) | 0.01326 | 0.848 | 0.098 | [+0.00024, +0.00579] | kalah / sama -> dibuang |

| target benar | benar di data uji | kejadian yang tertangkap |
|--:|--:|--:|
| 50 % | 16.7 % | 46.5 % |
| 90 % | 16.7 % | 46.5 % |
| 95 % | 16.7 % | 46.5 % |

File terpasang sebelumnya: data/intel/models/p_create_gbdt_1797010419.txt (jangka tanpa batas waktu)
- data penutup (15 % terbaru, 1382 baris, 154 kejadian, dipakai sekali): log-loss 0.00843 vs lama 0.00661, AUC 0.894 -> **TIDAK lolos**
Keputusan: **TIDAK dipasang** (yang lama tetap).

Label ML-2 = **trade cepat kita untung** (beli di blok 0, tepat setelah beli dev; TP 3.6x kalau likuiditas cukup, jual 25 % di TP, sisanya dikejar sampai turun 20 % dari puncak atau dev jual; sebelum TP keluar begitu dev jual: true; jeda 5 s; wallet tanpa riwayat jual ditahan maks 300 s; stop-loss 0; biaya 2 %; setingan: hasil simulasi exitbt): 4733 coin dipantau penuh, 3256 bisa ditradingkan, 1147 untung (35.2 %).

## Saringan RAM (Algoritma 2): rekam jejak = untung trade kita di coin-coin lama pengirim

775 coin latihan. Punya rekam jejak (coin lama yang sudah selesai): **205** (tanpa riwayat wallet induk: 197); dengan hasil trade kita: 187. Dipilih di data lama (542 coin), dicek di data baru (233).

| saringan | data baru: lolos | rata-rata lolos [95 %] | ditolak | rata-rata ditolak [95 %] |
|---|--:|--:|--:|--:|
| bawaan: >= 2 trade lama, rata-rata <= +0 % | 204 | +11.6 % [-2.2, +25.4] | 29 | +5.6 % [-27.3, +38.5] |
| hasil pencarian: >= 3 trade lama, rata-rata <= -5 % | 215 | +10.7 % [-2.4, +23.8] | 18 | +13.0 % [-39.8, +65.7] |

**Saringan: >= 3 trade lama dengan rata-rata <= -5 % -> mode bayangan: belum memblokir (perlu >= 30 coin ditolak di data baru dan batas atas 95 % mereka di bawah rata-rata yang lolos)**

Coin yang DITOLAK saringan ini (semua data, urut waktu; untuk evaluasi):

| pengirim | penerima | coin | coin lama selesai | naik >= 2x | rug tanpa naik | trade lama | rata-rata trade lama | trade kita di coin ini |
|---|---|---|--:|--:|--:|--:|--:|--:|
| Biw4..PTUU | He7H..wj8h | FSd6..pump | 3 | 1 | 2 | 3 | -23.7 % | -73.2 % |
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
| 5F1s..xUq1 | CqMY..6W6M | 6aQ9..pump | 65 | 4 | 48 | 60 | -11.3 % | -18.2 % |
| 49tk..F9Zc | 7C8B..Zywk | 5D3i..pump | 17 | 5 | 12 | 17 | -23.9 % | +57.3 % |
| 5F1s..xUq1 | 6Vcg..An4G | 5Run..pump | 66 | 5 | 48 | 61 | -11.3 % | -38.5 % |
| 337Y..C9aA | 5Nmy..mLU8 | 5p66..pump | 6 | 0 | 6 | 6 | -74.1 % | -5.1 % |
| 4kCv..MrH3 | E24S..Dia4 | 4J64..pump | 37 | 2 | 34 | 37 | -6.4 % | +36.4 % |
| AobV..SyrS | 7ijL..7Jk5 | 6Ssb..pump | 21 | 5 | 3 | 21 | -17.9 % | -51.3 % |
| Cc3b..TCu6 | BDZv..xC9o | DJqW..pump | 64 | 11 | 18 | 48 | -10.1 % | -2.0 % |
| 4vBN..NMMR | 8WZw..9iLV | 32ua..pump | 11 | 2 | 3 | 8 | -22.5 % | -12.6 % |
| 8DfH..m8hU | J6Q9..Fjeg | 8pF2..pump | 77 | 11 | 24 | 77 | -7.1 % | -21.3 % |
| 337Y..C9aA | 5Nmy..mLU8 | 6bNZ..pump | 7 | 0 | 6 | 7 | -72.8 % | -62.4 % |
| 8DfH..m8hU | DdBW..YdMN | GDVt..pump | 79 | 11 | 24 | 77 | -7.1 % | -5.2 % |
| HYky..347L | GyGp..ptu5 | FMs2..pump | 9 | 1 | 6 | 8 | -45.4 % | -2.0 % |
| 337Y..C9aA | 5Nmy..mLU8 | BgpX..pump | 7 | 0 | 6 | 7 | -72.8 % | -73.8 % |
| 8DfH..m8hU | FccE..GQNq | E4TC..pump | 79 | 11 | 24 | 77 | -7.1 % | -2.0 % |
| EuQP..1fcJ | 7JXZ..MxZs | 2HEu..Veq5 | 50 | 4 | 26 | 50 | -15.2 % | +80.8 % |
| 8DfH..m8hU | 7qMM..h35C | 7Zma..pump | 82 | 11 | 24 | 79 | -6.9 % | +5.7 % |
| 54HL..9Je1 | A6TJ..T9by | 2FJu..pump | 5 | 3 | 0 | 5 | -12.0 % | +19.3 % |
| 6THo..i3UC | DFPJ..GSKz | HL25..pump | 7 | 1 | 0 | 7 | -5.3 % | -2.0 % |
| 95ip..nDW5 | 4Z51..B3u1 | 28ho..pump | 12 | 2 | 7 | 3 | -11.6 % | -89.5 % |
| 8DfH..m8hU | Hiv4..6zo5 | E6Hw..pump | 84 | 11 | 24 | 81 | -6.8 % | -21.4 % |
| 95ip..nDW5 | 4Z51..B3u1 | 28hq..pump | 12 | 2 | 7 | 3 | -11.6 % | +442.8 % |
| Cc3b..TCu6 | 9h6z..V8UV | 8KyQ..pump | 80 | 11 | 18 | 64 | -10.5 % | +19.6 % |
| 8DfH..m8hU | HpCS..jMsk | Ho97..pump | 86 | 11 | 24 | 83 | -6.7 % | +10.6 % |

## ML-2: trade cepat kita di coin dari wallet itu untung? (memutuskan masuk RAM; di RAM = langsung beli)

775 coin dari wallet penerima transfer yang bisa ditradingkan (324 untung). Coin hasil penelusuran Helius masuk ke rapor pengirim.
Latih 416 / uji 116 coin (urut waktu).

## ML-2 uji fitur A: rapor tanpa rekam jejak trade

2128 pengaturan dicoba. Terbaik di validasi: **pohon depth 1, 28 pohon, lr 0.28837957094558314, min_leaf 18, lambda 1.6530948598828834** (log-loss validasi 0.74832).

| data uji (116 baris, 27 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| tanpa model (rata-rata lama) | 0.62990 | 0.500 | 0.233 |
| hasil tuning | 0.64447 | 0.407 | 0.207 |

Selisih log-loss (95 %): [-0.01909, +0.05037] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.513 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: +0.02417, tidak cukup data, -0.18078 (lebih baik di 1 dari 2 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

## ML-2 uji fitur B: + rekam jejak trade kita (coin lama pengirim dan wallet induknya)

2128 pengaturan dicoba. Terbaik di validasi: **pohon depth 1, 28 pohon, lr 0.28837957094558314, min_leaf 18, lambda 1.6530948598828834** (log-loss validasi 0.74832).

| data uji (116 baris, 27 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| A: tanpa rekam jejak trade | 0.64447 | 0.407 | 0.207 |
| hasil tuning | 0.64699 | 0.392 | 0.200 |

Selisih log-loss (95 %): [-0.00166, +0.00692] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.514 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: +0.00456, tidak cukup data, -0.16864 (lebih baik di 1 dari 2 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

- **rekam jejak trade lolos uji** (B lebih baik dari A di data uji): **TIDAK** -> dimatikan (tidak dipakai model)

## ML-2 (Algoritma 2): rapor pengirim -> masuk RAM (= langsung beli) atau tidak

2128 pengaturan dicoba. Terbaik di validasi: **pohon depth 1, 28 pohon, lr 0.28837957094558314, min_leaf 18, lambda 1.6530948598828834** (log-loss validasi 0.74832).

| data uji (116 baris, 27 kejadian) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| tanpa model (rata-rata lama) | 0.62990 | 0.500 | 0.233 |
| hasil tuning | 0.64447 | 0.407 | 0.207 |

Selisih log-loss (95 %): [-0.01909, +0.05037] (di bawah 0 = lebih baik)

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.513 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: +0.02417, tidak cukup data, -0.18078 (lebih baik di 1 dari 2 yang bisa diuji)
- lolos uji akurasi: **TIDAK**

### Aturan latih dari jurnal (A/B di data uji yang sama)

| aturan | log-loss uji | AUC uji | PR-AUC uji | perubahan vs model terpilih (95 %, dikoreksi Bonferroni) | hasil |
|---|--:|--:|--:|---|---|
| model terpilih (tanpa aturan baru) | 0.64447 | 0.407 | 0.207 | - | - |
| data baru diberi bobot lebih (tau 12 jam; Gama 2014) | 0.71916 | 0.500 | 0.233 | [+0.00498, +0.13888] | kalah / sama -> dibuang |
| data baru diberi bobot lebih (tau 48 jam; Gama 2014) | 0.71288 | 0.500 | 0.233 | [+0.00077, +0.13126] | kalah / sama -> dibuang |
| bobot = besar untung/rugi tiap coin (cost-sensitive, Elkan 2001) | 1.04462 | 0.407 | 0.213 | [+0.25927, +0.52359] | kalah / sama -> dibuang |
| buang 0 negatif yang mungkin salah label (Frenay 2014) | 0.64447 | 0.407 | 0.207 | [+0.00000, +0.00000] | kalah / sama -> dibuang |

Simulasi untung-rugi (trade cepat seperti label di atas; biaya 2 %):

| cara | beli | untung rata-rata per beli | menang | 95 % |
|---|--:|--:|--:|---|
| beli semua coin uji | 116 | +6.4 % | 27 | [-12.8 %, +29.3 %] |

- model bayangan disimpan ke data/intel/models/ml2_SHADOW.txt (hanya untuk melihat prediksinya; tidak memutuskan RAM)
| pilihan model (ambang 0.328 dari validasi) | 96 | +12.0 % | 23 | [-9.9 %, +41.3 %] |

- syarat untung: minimal 10 beli di data uji dan batas bawah 95 % di atas 0: **TIDAK**
- data penutup (15 % terbaru, 117 baris, 50 kejadian, dipakai sekali): log-loss 0.70532 vs lama 0.68261, AUC 0.452 -> **TIDAK lolos**
- data penutup: model beli 99 coin, untung rata-rata +11.5 % (beli semua +15.3 %) -> **lolos**
- keputusan: **TIDAK dipasang**
