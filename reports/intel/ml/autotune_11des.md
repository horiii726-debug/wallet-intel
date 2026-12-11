# autotune 1796976133: sistem melatih, menguji, dan memasang sendiri

## Creator dikenal: bikin coin lagi dalam 60 menit?

133 pengaturan dicoba. Terbaik di validasi: **pohon depth 5, 80 pohon, lr 0.08, min_leaf 10, lambda 1** (log-loss validasi 0.26906).

| data uji (5455 baris) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| terpasang sekarang | 0.29233 | 0.911 | 0.972 |
| hasil tuning | 0.30215 | 0.901 | 0.968 |

Selisih log-loss (95 %): [+0.00445, +0.01596]

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.517 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.00424, +0.00264, +0.00113 (lebih baik di 1 dari 3)
- keputusan: **TIDAK dipasang (yang lama tetap)**

| target benar | benar di data uji | kejadian yang tertangkap |
|--:|--:|--:|
| 90 % | 79.7 % | 99.9 % |
| 95 % | 91.3 % | 93.6 % |
| 98 % | 95.2 % | 76.6 % |

File terpasang: logistik

## Wallet baru ditransfer SOL: create dalam 60 menit?

133 pengaturan dicoba. Terbaik di validasi: **pohon depth 5, 300 pohon, lr 0.08, min_leaf 3, lambda 5** (log-loss validasi 0.00955).

| data uji (704 baris) | log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| terpasang sekarang | 0.01783 | 0.850 | 0.165 |
| hasil tuning | 0.01472 | 0.943 | 0.212 |

Selisih log-loss (95 %): [-0.00501, -0.00122]

- cek kebocoran (label diacak 10 kali): AUC rata-rata 0.433 (batas 0,4 - 0,6)
- 3 potongan waktu, selisih vs logistik biasa: -0.06596, -0.30804, -0.00285 (lebih baik di 3 dari 3)
- keputusan: **PASANG**

| target benar | benar di data uji | kejadian yang tertangkap |
|--:|--:|--:|
| 90 % | 17.4 % | 35.8 % |
| 95 % | 17.4 % | 35.8 % |
| 98 % | 17.4 % | 35.8 % |

File terpasang sebelumnya: data/intel/models/p_create_1796972557.txt
Ditulis: data/intel/models/p_create_gbdt_1796976133.txt dan CURRENT menunjuk ke sana
