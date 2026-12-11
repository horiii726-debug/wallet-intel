# featlab: semua metode file md diuji sebagai tambahan fitur

Urut waktu: latih data lama, pilih di validasi, uji data terbaru. Log-loss makin kecil makin baik. "menang" = seluruh selang 95 % di bawah 0.

Data: 24187 create, 5956 dompet, 9530 sambungan funding creator, 5066 baris p_create. Create yang dompetnya punya funding terlihat: 34.7 %.

## A. Creator dikenal: bikin coin lagi dalam 60 menit?

Latih 10344 (7450 positif), validasi 3136 (2526), uji 8695 (6929).

### logistik: dasar + SATU kelompok

| kelompok | log-loss validasi | log-loss uji | AUC uji | PR-AUC uji | perubahan uji vs dasar (95 %) |
|---|--:|--:|--:|--:|---|
| riwayat create (dasar) | 0.28744 | 0.34614 | 0.866 | 0.955 | - |
| Poisson | 0.28777 | 0.34717 | 0.865 | 0.954 | [+0.00026, +0.00173] merusak |
| CUSUM / change-point | 0.28788 | 0.34624 | 0.866 | 0.955 | [-0.00040, +0.00065] |
| Z-score robust | 0.28724 | 0.34601 | 0.866 | 0.955 | [-0.00057, +0.00029] |
| pola funding (Algoritma 1) | 0.28737 | 0.35120 | 0.864 | 0.956 | [+0.00261, +0.00780] merusak |
| Degree / weighted degree | 0.29096 | 0.34665 | 0.866 | 0.957 | [-0.00026, +0.00132] |
| Jaccard / shared funder | 0.30553 | 0.34721 | 0.865 | 0.955 | [+0.00035, +0.00174] merusak |
| Hypergeometric | 0.28808 | 0.34710 | 0.865 | 0.955 | [+0.00043, +0.00147] merusak |
| PageRank | 0.28855 | 0.34667 | 0.865 | 0.955 | [-0.00074, +0.00176] |
| Eigenvector centrality | 0.28763 | 0.34649 | 0.865 | 0.955 | [-0.00013, +0.00101] |
| Betweenness centrality | 0.28942 | 0.34709 | 0.865 | 0.954 | [-0.00009, +0.00219] |
| Clustering coefficient | 0.28744 | 0.34616 | 0.866 | 0.955 | [-0.00003, +0.00007] |
| Louvain (komunitas) | 0.28821 | 0.34614 | 0.866 | 0.955 | [-0.00070, +0.00067] |
| Cross-correlation | 0.28866 | 0.34618 | 0.866 | 0.954 | [-0.00024, +0.00033] |
| performa creator | 0.28895 | 0.34684 | 0.865 | 0.954 | [+0.00007, +0.00135] merusak |
| perilaku DEV | 0.28758 | 0.34666 | 0.865 | 0.955 | [-0.00023, +0.00135] |
| pasar coin sebelumnya | 0.28744 | 0.34614 | 0.866 | 0.955 | [+0.00000, +0.00000] |
| data transaksi create | 0.27336 | 0.33076 | 0.880 | 0.962 | [-0.01953, -0.01182] **menang** |
| Cosine similarity | 0.28769 | 0.34611 | 0.866 | 0.955 | [-0.00010, +0.00004] |
| Mahalanobis | 0.28952 | 0.34630 | 0.866 | 0.955 | [-0.00041, +0.00065] |
| Isolation Forest | 0.29130 | 0.34620 | 0.866 | 0.955 | [-0.00060, +0.00066] |
| Bayes (prior kohort) | 0.28738 | 0.34622 | 0.866 | 0.954 | [-0.00021, +0.00038] |

Dipilih di validasi: **data transaksi create** → uji log-loss 0.33076, AUC 0.880, PR-AUC 0.962, perubahan vs dasar [-0.01953, -0.01182]

### model pohon (GBDT): dasar + SATU kelompok

| kelompok | log-loss validasi | log-loss uji | AUC uji | PR-AUC uji | perubahan uji vs dasar (95 %) |
|---|--:|--:|--:|--:|---|
| riwayat create (dasar) | 0.29229 | 0.34683 | 0.866 | 0.955 | - |
| Poisson | 0.29110 | 0.34695 | 0.865 | 0.954 | [-0.00069, +0.00098] |
| CUSUM / change-point | 0.29184 | 0.34680 | 0.866 | 0.955 | [-0.00069, +0.00063] |
| Z-score robust | 0.29220 | 0.34664 | 0.866 | 0.955 | [-0.00085, +0.00041] |
| pola funding (Algoritma 1) | 0.29585 | 0.34733 | 0.866 | 0.957 | [-0.00105, +0.00201] |
| Degree / weighted degree | 0.29185 | 0.34700 | 0.867 | 0.957 | [-0.00093, +0.00133] |
| Jaccard / shared funder | 0.29799 | 0.34784 | 0.865 | 0.956 | [+0.00003, +0.00195] merusak |
| Hypergeometric | 0.29170 | 0.34663 | 0.865 | 0.955 | [-0.00120, +0.00090] |
| PageRank | 0.29239 | 0.34725 | 0.865 | 0.955 | [-0.00004, +0.00088] |
| Eigenvector centrality | 0.29224 | 0.34663 | 0.866 | 0.955 | [-0.00036, -0.00003] **menang** |
| Betweenness centrality | 0.29229 | 0.34670 | 0.866 | 0.955 | [-0.00040, +0.00015] |
| Clustering coefficient | 0.29229 | 0.34683 | 0.866 | 0.955 | [+0.00000, +0.00000] |
| Louvain (komunitas) | 0.29229 | 0.34697 | 0.866 | 0.955 | [-0.00016, +0.00045] |
| Cross-correlation | 0.29189 | 0.34686 | 0.865 | 0.954 | [-0.00031, +0.00036] |
| performa creator | 0.29229 | 0.34683 | 0.866 | 0.955 | [+0.00000, +0.00000] |
| perilaku DEV | 0.29619 | 0.34659 | 0.865 | 0.955 | [-0.00082, +0.00038] |
| pasar coin sebelumnya | 0.29229 | 0.34683 | 0.866 | 0.955 | [+0.00000, +0.00000] |
| data transaksi create | 0.27389 | 0.33021 | 0.880 | 0.961 | [-0.02113, -0.01271] **menang** |
| Cosine similarity | 0.29213 | 0.34684 | 0.866 | 0.955 | [-0.00043, +0.00047] |
| Mahalanobis | 0.29225 | 0.34708 | 0.866 | 0.955 | [+0.00003, +0.00046] merusak |
| Isolation Forest | 0.29231 | 0.34721 | 0.865 | 0.955 | [-0.00002, +0.00075] |
| Bayes (prior kohort) | 0.29136 | 0.34682 | 0.866 | 0.955 | [-0.00059, +0.00060] |

Dipilih di validasi: **data transaksi create** → uji log-loss 0.33021, AUC 0.880, PR-AUC 0.961, perubahan vs dasar [-0.02113, -0.01271]


### Uji ulang pemenang di 3 potongan waktu (perubahan log-loss vs dasar; negatif = lebih baik)

| kelompok | potongan 1 | potongan 2 | potongan 3 | menang di |
|---|--:|--:|--:|--:|
| data transaksi create | -0.01856 | -0.01615 | -0.01396 | 3 dari 3 |
### Setelah pemenang

| tambahan | log-loss uji | AUC uji | perubahan vs pemenang (95 %) |
|---|--:|--:|---|
| kalibrasi isotonik (dari validasi) | 0.33751 | 0.879 | [+0.00304, +0.01054] |
| gabungan logistik + GBDT | 0.32889 | 0.881 | [-0.00317, -0.00066] |

**Cek kebocoran** (label latih diacak 5 kali): AUC uji rata-rata 0.421 (harus sekitar 0,5): [0.327, 0.406, 0.572, 0.425, 0.377]

**HASIL AKHIR**: dasar log-loss 0.34614, AUC 0.866, PR-AUC 0.955 -> terbaik 0.33076, AUC 0.880, PR-AUC 0.962; perubahan [-0.01953, -0.01182]

## C. Coin baru: naik 2x? (ini yang menentukan untung)

Latih 1263 (178 positif), validasi 422 (56), uji 1124 (121).

### logistik: dasar + SATU kelompok

| kelompok | log-loss validasi | log-loss uji | AUC uji | PR-AUC uji | perubahan uji vs dasar (95 %) |
|---|--:|--:|--:|--:|---|
| riwayat create (dasar) | 0.41416 | 0.34851 | 0.580 | 0.129 | - |
| Poisson | 0.41747 | 0.35034 | 0.575 | 0.127 | [-0.00021, +0.00380] |
| CUSUM / change-point | 0.41395 | 0.34977 | 0.570 | 0.126 | [-0.00043, +0.00304] |
| Z-score robust | 0.41413 | 0.34677 | 0.589 | 0.138 | [-0.00464, +0.00109] |
| pola funding (Algoritma 1) | 0.41317 | 0.36402 | 0.489 | 0.102 | [+0.00567, +0.02518] merusak |
| Degree / weighted degree | 0.41238 | 0.36177 | 0.547 | 0.118 | [-0.00269, +0.03427] |
| Jaccard / shared funder | 0.42054 | 0.34133 | 0.602 | 0.166 | [-0.01358, -0.00107] **menang** |
| Hypergeometric | 0.42407 | 0.34806 | 0.587 | 0.132 | [-0.00086, -0.00005] **menang** |
| PageRank | 0.40652 | 0.35506 | 0.577 | 0.128 | [-0.00539, +0.02600] |
| Eigenvector centrality | 0.41953 | 0.34852 | 0.579 | 0.129 | [-0.00013, +0.00011] |
| Betweenness centrality | 0.41302 | 0.34947 | 0.573 | 0.124 | [-0.00263, +0.00445] |
| Clustering coefficient | 0.41416 | 0.34851 | 0.580 | 0.129 | [+0.00000, +0.00000] |
| Louvain (komunitas) | 0.41545 | 0.34664 | 0.592 | 0.140 | [-0.00768, +0.00395] |
| Cross-correlation | 0.40771 | 0.35480 | 0.565 | 0.131 | [+0.00251, +0.01043] merusak |
| performa creator | 0.42211 | 0.34898 | 0.583 | 0.130 | [-0.00220, +0.00336] |
| perilaku DEV | 0.42336 | 0.34610 | 0.601 | 0.138 | [-0.00666, +0.00230] |
| pasar coin sebelumnya | 0.41416 | 0.34851 | 0.580 | 0.129 | [+0.00000, +0.00000] |
| data transaksi create | 0.40255 | 0.34350 | 0.633 | 0.142 | [-0.01386, +0.00361] |
| Cosine similarity | 0.41455 | 0.34805 | 0.581 | 0.130 | [-0.00128, +0.00041] |
| Mahalanobis | 0.42353 | 0.34843 | 0.581 | 0.129 | [-0.00040, +0.00025] |
| Isolation Forest | 0.41415 | 0.34677 | 0.587 | 0.134 | [-0.00354, +0.00021] |

Dipilih di validasi: **data transaksi create + perilaku DEV + Cross-correlation** → uji log-loss 0.34189, AUC 0.646, PR-AUC 0.152, perubahan vs dasar [-0.01711, +0.00366]

### model pohon (GBDT): dasar + SATU kelompok

| kelompok | log-loss validasi | log-loss uji | AUC uji | PR-AUC uji | perubahan uji vs dasar (95 %) |
|---|--:|--:|--:|--:|---|
| riwayat create (dasar) | 0.45388 | 0.35233 | 0.601 | 0.154 | - |
| Poisson | 0.45085 | 0.35216 | 0.604 | 0.163 | [-0.00328, +0.00313] |
| CUSUM / change-point | 0.45033 | 0.35114 | 0.597 | 0.149 | [-0.00564, +0.00275] |
| Z-score robust | 0.45477 | 0.35321 | 0.603 | 0.151 | [-0.00280, +0.00401] |
| pola funding (Algoritma 1) | 0.39976 | 0.35321 | 0.545 | 0.118 | [-0.01234, +0.01349] |
| Degree / weighted degree | 0.44383 | 0.34748 | 0.599 | 0.143 | [-0.01094, +0.00059] |
| Jaccard / shared funder | 0.43885 | 0.35583 | 0.565 | 0.139 | [-0.00756, +0.01591] |
| Hypergeometric | 0.45326 | 0.35039 | 0.628 | 0.165 | [-0.00692, +0.00221] |
| PageRank | 0.44698 | 0.35267 | 0.583 | 0.131 | [-0.00718, +0.00746] |
| Eigenvector centrality | 0.45617 | 0.35333 | 0.594 | 0.147 | [-0.00241, +0.00476] |
| Betweenness centrality | 0.44358 | 0.35078 | 0.603 | 0.149 | [-0.00442, +0.00131] |
| Clustering coefficient | 0.45388 | 0.35233 | 0.601 | 0.154 | [+0.00000, +0.00000] |
| Louvain (komunitas) | 0.44491 | 0.35305 | 0.576 | 0.139 | [-0.00435, +0.00621] |
| Cross-correlation | 0.41937 | 0.36247 | 0.588 | 0.136 | [-0.00192, +0.02322] |
| performa creator | 0.45499 | 0.35043 | 0.601 | 0.149 | [-0.00530, +0.00130] |
| perilaku DEV | 0.42687 | 0.34849 | 0.604 | 0.144 | [-0.01284, +0.00576] |
| pasar coin sebelumnya | 0.45388 | 0.35233 | 0.601 | 0.154 | [+0.00000, +0.00000] |
| data transaksi create | 0.41857 | 0.35096 | 0.625 | 0.142 | [-0.01094, +0.00777] |
| Cosine similarity | 0.46977 | 0.35084 | 0.602 | 0.151 | [-0.00709, +0.00506] |
| Mahalanobis | 0.44762 | 0.35142 | 0.605 | 0.156 | [-0.00351, +0.00209] |
| Isolation Forest | 0.45117 | 0.34792 | 0.602 | 0.157 | [-0.00887, -0.00044] **menang** |

Dipilih di validasi: **pola funding (Algoritma 1) + Cross-correlation + Degree / weighted degree + PageRank** → uji log-loss 0.35435, AUC 0.557, PR-AUC 0.129, perubahan vs dasar [-0.01042, +0.01526]


### Uji ulang pemenang di 3 potongan waktu (perubahan log-loss vs dasar; negatif = lebih baik)

| kelompok | potongan 1 | potongan 2 | potongan 3 | menang di |
|---|--:|--:|--:|--:|
| Jaccard / shared funder | -0.00305 | +0.02068 | -0.00504 | 2 dari 3 |
| Hypergeometric | +0.01199 | +0.02233 | +0.00143 | 0 dari 3 |
| SEMUA pemenang digabung | -0.00098 | +0.02305 | -0.00517 | 2 dari 3 |
### Setelah pemenang

| tambahan | log-loss uji | AUC uji | perubahan vs pemenang (95 %) |
|---|--:|--:|---|
| kalibrasi isotonik (dari validasi) | 0.37726 | 0.545 | [+0.00168, +0.04855] |
| gabungan logistik + GBDT | 0.35924 | 0.531 | [-0.00316, +0.01235] |

**Cek kebocoran** (label latih diacak 5 kali): AUC uji rata-rata 0.480 (harus sekitar 0,5): [0.522, 0.437, 0.504, 0.473, 0.462]

**HASIL AKHIR**: dasar log-loss 0.34851, AUC 0.580, PR-AUC 0.129 -> terbaik 0.35435, AUC 0.557, PR-AUC 0.129; perubahan [-0.00728, +0.01856]

Catatan: jendela 2 jam baris latih menyentuh awal data uji (data terlalu pendek untuk dipisah penuh).

## B. Wallet baru ditransfer SOL: bikin coin (tanpa batas waktu)?

Latih 2659 (553 positif), validasi 887 (145), uji 1520 (246).

### model pohon (GBDT): dasar + SATU kelompok

| kelompok | log-loss validasi | log-loss uji | AUC uji | PR-AUC uji | perubahan uji vs dasar (95 %) |
|---|--:|--:|--:|--:|---|
| 44 fitur produksi (dasar) | 0.01046 | 0.01488 | 0.928 | 0.132 | - |
| histori pemberi dana (Algoritma 2 + Poisson) | 0.01039 | 0.01458 | 0.937 | 0.151 | [-0.00066, -0.00005] **menang** |
| riwayat create penerima | 0.00985 | 0.01458 | 0.931 | 0.168 | [-0.00065, +0.00007] |
| riwayat create pemberi | 0.01072 | 0.01485 | 0.929 | 0.111 | [-0.00019, +0.00011] |
| Poisson | 0.01049 | 0.01465 | 0.933 | 0.109 | [-0.00068, +0.00004] |
| CUSUM / change-point | 0.01046 | 0.01488 | 0.928 | 0.132 | [+0.00000, +0.00000] |
| Z-score robust | 0.01046 | 0.01488 | 0.928 | 0.132 | [+0.00000, +0.00000] |
| Degree / weighted degree | 0.01046 | 0.01492 | 0.925 | 0.128 | [-0.00003, +0.00014] |
| Jaccard / shared funder | 0.01046 | 0.01488 | 0.928 | 0.132 | [+0.00000, +0.00000] |
| Hypergeometric | 0.01046 | 0.01488 | 0.928 | 0.132 | [+0.00000, +0.00000] |
| PageRank | 0.01051 | 0.01450 | 0.936 | 0.139 | [-0.00085, -0.00012] **menang** |
| Eigenvector centrality | 0.01037 | 0.01497 | 0.924 | 0.124 | [-0.00003, +0.00023] |
| Betweenness centrality | 0.01050 | 0.01498 | 0.924 | 0.133 | [-0.00002, +0.00034] |
| Clustering coefficient | 0.01046 | 0.01488 | 0.928 | 0.132 | [+0.00000, +0.00000] |
| Louvain (komunitas) | 0.01033 | 0.01494 | 0.925 | 0.130 | [-0.00005, +0.00018] |
| Cross-correlation | 0.01046 | 0.01488 | 0.928 | 0.132 | [+0.00000, +0.00000] |
| performa creator | 0.01046 | 0.01488 | 0.928 | 0.132 | [+0.00000, +0.00000] |
| perilaku DEV | 0.01038 | 0.01444 | 0.939 | 0.124 | [-0.00087, -0.00017] **menang** |
| pasar coin sebelumnya | 0.00996 | 0.01454 | 0.934 | 0.159 | [-0.00064, -0.00008] **menang** |
| R1 burstiness & memory (Goh-Barabasi 2008) | 0.01046 | 0.01488 | 0.926 | 0.135 | [-0.00005, +0.00007] |
| R2 intensitas Hawkes (Hawkes 1971, TiDeH) | 0.01040 | 0.01445 | 0.938 | 0.127 | [-0.00101, -0.00010] **menang** |
| R3 momen waktu + jeda terima-kirim (Lin 2019, Bartoletti 2018) | 0.01046 | 0.01414 | 0.937 | 0.148 | [-0.00201, -0.00008] **menang** |
| R4 konversi Empirical Bayes (Efron-Morris 1975) | 0.01046 | 0.01480 | 0.928 | 0.134 | [-0.00016, -0.00000] **menang** |
| R5 angka jumlah: Benford + bulat (Nigrini) | 0.01046 | 0.01492 | 0.927 | 0.137 | [-0.00001, +0.00014] |
| R6 ritme harian/mingguan (TiDeH) | 0.01044 | 0.01454 | 0.925 | 0.114 | [-0.00095, +0.00001] |
| R7 Adamic-Adar / Resource Allocation (Liben-Nowell 2007, Zhou 2009) | 0.01046 | 0.01488 | 0.928 | 0.132 | [+0.00000, +0.00000] |
| Cosine similarity | 0.01038 | 0.01471 | 0.932 | 0.129 | [-0.00057, +0.00010] |
| Mahalanobis | 0.01034 | 0.01463 | 0.925 | 0.139 | [-0.00112, +0.00023] |
| Isolation Forest | 0.01011 | 0.01425 | 0.937 | 0.136 | [-0.00166, -0.00007] **menang** |

Dipilih di validasi: **riwayat create penerima + Isolation Forest + histori pemberi dana (Algoritma 2 + Poisson)** → uji log-loss 0.01437, AUC 0.936, PR-AUC 0.165, perubahan vs dasar [-0.00083, -0.00025]


### Uji ulang pemenang di 3 potongan waktu (perubahan log-loss vs dasar; negatif = lebih baik)

| kelompok | potongan 1 | potongan 2 | potongan 3 | menang di |
|---|--:|--:|--:|--:|
| histori pemberi dana (Algoritma 2 + Poisson) | -0.00019 | -0.00014 | -0.00029 | 3 dari 3 |
| PageRank | -0.00017 | +0.00007 | -0.00038 | 2 dari 3 |
| perilaku DEV | +0.00000 | -0.00014 | -0.00044 | 2 dari 3 |
| pasar coin sebelumnya | -0.00023 | -0.00054 | -0.00034 | 3 dari 3 |
| R2 intensitas Hawkes (Hawkes 1971, TiDeH) | -0.00002 | +0.00007 | -0.00043 | 2 dari 3 |
| R3 momen waktu + jeda terima-kirim (Lin 2019, Bartoletti 2018) | +0.00000 | +0.00000 | -0.00074 | 1 dari 3 |
| R4 konversi Empirical Bayes (Efron-Morris 1975) | +0.00000 | +0.00000 | -0.00007 | 1 dari 3 |
| Isolation Forest | +0.00044 | -0.00048 | -0.00063 | 2 dari 3 |
| SEMUA pemenang digabung | +0.00014 | -0.00099 | -0.00131 | 2 dari 3 |
### Setelah pemenang

| tambahan | log-loss uji | AUC uji | perubahan vs pemenang (95 %) |
|---|--:|--:|---|
| kalibrasi isotonik (dari validasi) | 0.02164 | 0.928 | [-0.00040, +0.02182] |

**Cek kebocoran** (label latih diacak 5 kali): AUC uji rata-rata 0.594 (harus sekitar 0,5): [0.664, 0.544, 0.636, 0.539, 0.587]

**HASIL AKHIR**: dasar log-loss 0.01488, AUC 0.928, PR-AUC 0.132 -> terbaik 0.01437, AUC 0.936, PR-AUC 0.165; perubahan [-0.00083, -0.00025]
