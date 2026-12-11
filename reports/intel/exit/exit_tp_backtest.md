# Simulasi exit + take-profit (exitbt)

Coin dipantau 3605: latih = 2163 paling lama, uji = 1442 paling baru. **73920 setingan disimulasikan** di data latih dan uji dalam 248.0 s: TP tanpa / 1.2x..6.0x tiap 0.2; porsi jual di TP 100 / 50 / 25 % (sisanya = runner pengejar moonshot, keluar saat harga turun 20 / 35 / 50 % dari puncak atau dev jual, batas 30x); wallet tanpa riwayat jual: jam jual populasi (~1 s) atau tahan maks 5..300 s; stop-loss tanpa / -30 / -50 %; keluar saat dev jual ya/tidak sebelum TP; jeda 0..5 s sebelum jam jual wallet itu; skip blacklist ya/tidak. Coin yang tidak pernah sampai TP tetap dijual di jam jual wallet itu (pengaman rug). Latensi 0.214 s, biaya 2 % (+1 % untuk penjualan runner). Setingan dipilih HANYA di data latih; data uji hanya dilaporkan.

| urutan di LATIH | setingan | LATIH trade | LATIH rata-rata | UJI trade | UJI rata-rata |
|--:|---|--:|--:|--:|--:|
| 1 | TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 5 s, skip blacklist true | 1409 | +0.114 | 968 | +0.018 |
| 2 | TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 0.5 s, skip blacklist true | 1573 | +0.113 | 1297 | +0.009 |
| 3 | TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 0 s, skip blacklist true | 1588 | +0.112 | 1318 | +0.016 |
| 4 | TP 3.4x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 5 s, skip blacklist true | 1409 | +0.112 | 968 | +0.016 |
| 5 | TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 1 s, skip blacklist true | 1564 | +0.112 | 1290 | +0.006 |
| 6 | TP 3.4x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 0.5 s, skip blacklist true | 1573 | +0.111 | 1297 | +0.009 |
| 7 | TP 3.4x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 0 s, skip blacklist true | 1588 | +0.111 | 1318 | +0.015 |
| 8 | TP 3.8x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 0.5 s, skip blacklist true | 1573 | +0.110 | 1297 | +0.009 |
| 9 | TP 3.8x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 5 s, skip blacklist true | 1409 | +0.110 | 968 | +0.018 |
| 10 | TP 4.4x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual false, jeda 0.5 s, skip blacklist true | 1573 | +0.109 | 1297 | +0.003 |
| 11 | TP 4.8x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual false, jeda 0.5 s, skip blacklist true | 1573 | +0.109 | 1297 | +0.003 |
| 12 | TP 4.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual false, jeda 0.5 s, skip blacklist true | 1573 | +0.109 | 1297 | +0.003 |
| 13 | TP 3.4x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 1 s, skip blacklist true | 1564 | +0.109 | 1290 | +0.006 |
| 14 | TP 3.8x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 0 s, skip blacklist true | 1588 | +0.109 | 1318 | +0.016 |
| 15 | TP 3.8x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 1 s, skip blacklist true | 1564 | +0.108 | 1290 | +0.006 |

Walk-forward (pilih di coin yang lebih lama, nilai di blok berikutnya):

| coin latih | coin dinilai | dipilih | rata-rata di blok |
|--:|--:|---|--:|
| 1442 | 540 | TP 4.4x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual false, jeda 0.5 s, skip blacklist true | +0.022 |
| 1982 | 541 | TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 0.5 s, skip blacklist true | +0.015 |
| 2523 | 541 | TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 5 s, skip blacklist true | +0.074 |
| 3064 | 541 | TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 5 s, skip blacklist true | -0.048 |

Di data UJI: 17 coin moonshot (puncak >= 10x), 910 coin rug tanpa naik (puncak < 2x, dev jual).

| exit | rata-rata di moonshot | terbaik di moonshot | rata-rata di rug tanpa naik |
|---|--:|--:|--:|
| terbaik jual-semua: TP 2.0x, jual semua di TP, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 0 s, skip blacklist true | +1.324 | +3.980 | -0.076 |
| terbaik keseluruhan (dipilih): TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 5 s, skip blacklist true | +2.135 | +6.300 | -0.080 |

Masuk di blok 0 (target kita) vs blok 1, setingan terpilih, data UJI:

| masuk | trade | rata-rata | untung | moonshot ditradingkan (dari 17) | rata-rata di moonshot | rata-rata di rug tanpa naik |
|---|--:|--:|--:|--:|--:|--:|
| blok 0 (bersamaan create, < 10 ms) | 968 | +0.018 | 34.4 % | 14 | +2.135 | -0.080 |
| blok 1 (satu blok sesudahnya) | 871 | -0.013 | 31.7 % | 13 | +2.148 | -0.101 |

Label ML-2 (terbaik di LATIH, tanpa blacklist): TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 5 s, skip blacklist false -> data/intel/models/trade_setting.tsv

**Dipilih di LATIH (rata-rata +0.114): TP 3.6x, jual 25 % di TP, sisanya keluar saat turun 20 % dari puncak / dev jual, wallet tanpa riwayat jual ditahan maks 300 s, tanpa stop-loss, keluar saat dev jual true, jeda 5 s, skip blacklist true** -> UJI rata-rata +0.018, median -0.020, untung 34.4 %, keluar sebelum dev jual 62.2 %. Hanya jam jual di UJI: +0.013. Blok walk-forward yang untung: 3 dari 4.

DIPASANG: data/intel/models/exit_CURRENT.tsv (UJI positif, lebih baik dari jam jual saja, dan >= 3 dari 4 blok walk-forward untung).

Batas: masuk di blok 0 tepat setelah beli dev itu optimis (order kita harus sampai di blok yang sama); dampak harga dari order kita sendiri belum dihitung; dev = fee payer create.
