# Hasil latih ulang semua bagian (14 Des 2026)

**Data diperbaiki dulu:**
- Pipeline (bersihkan, karantina, cocokkan per jam).
- Label "bikin coin" = gRPC atau CryptoHouse. 108 dari 1.523 label positif lama (7,1%) ternyata salah.
- Ontology "per saat": dana berantai CryptoHouse, Helius lama dan baru, transfer gRPC, pembayar, 126.916 coin lahir 4–12 Des, migrasi.

**Cara uji:** dilatih di data lama, diuji di **30% data terbaru** yang tidak pernah dilihat, dengan jeda 1 jam supaya label tidak bocor.

## Ringkasan

| Bagian | Ukuran | Hasil | ≥ 60%? |
|---|---|--:|:--:|
| Algoritma 1 | wallet baru tertangkap sebelum coin lahir (6.306 coin, 11 Des) | **78,2%** (separuh terbaru 84,0%); dulu ±25% | ✅ |
| ML-1, wallet lama | presisi / tertangkap (p ≥ 0,3) | **70,0% / 59,5%** (dulu 51,6% / 32,8%) | ✅ |
| ML-1, wallet baru | presisi / tertangkap, ML-1 lama p ≥ 0,7 (terbaik) | 46,4% / 25,7% | ❌ |
| ML-1, wallet baru, model baru | AUC 0,905, presisi 100 teratas | 9% | ❌ (lebih buruk dari model lama) |
| Algoritma 2 | coin berikutnya bagus, dev ≥ 50% bagus | 31,2% (rata-rata 16,7%, dev 0% bagus: 12,3%) | ❌ |
| ML-2 | AUC / presisi 500 teratas | 0,566 / 21,2% (20 teratas: 65%, hanya 13 coin) | ❌ |

## Catatan jujur

- **ML-1 baru** sangat kuat untuk **wallet lama yang sedang aktif**, tapi untuk wallet baru tidak menebak sama sekali. Penyebabnya: pembuat coin dari wallet baru sangat jarang (0,6% di data latih), dan data latih hanya ±5 jam.
- **ML-2 dan Algoritma 2:** menebak "coin akan naik 2x" sebelum lahir masih lemah. Data latih ML-2 sebagian besar dari 30 Nov, diuji di 11 Des: polanya berbeda (dasar 7,6% vs 16,7%).
- Coin "bagus" di sini = ATH ≥ 2x yang bisa dijual, atau migrasi. Ini **belum** untung trade cepat sungguhan.

## Langkah berikutnya untuk mencapai ≥ 60%

1. **Data transfer 4–11 Des dari CryptoHouse** (perubahan saldo; lengkap, termasuk bundle Jito). Data latih ML-1 untuk wallet baru jadi ±7x lebih banyak. Kurva belajar ML-1 terbukti naik dengan data.
2. **Hitung ulang 44 fitur ML-1 lama secara offline** dari data itu. Model lama masih yang terbaik untuk wallet baru.
3. **Hasil coin 4–10 Des** (TradeEvent CryptoHouse, ATH dan migrasi) untuk ML-2 dan Algoritma 2. Rapor dev dan contoh latih jadi ±3x lebih banyak, dan polanya dari hari-hari yang dekat dengan saat diuji.

# Pola peluncuran: rug vs moonshot, dan model di dua titik keputusan (14 Des 2026)

**Fitur:** dari 8,27 juta trade, per coin (`tools/entity/launch_features.sql`):
- detik 0: modal dev, pembeli blok 0, wallet terhubung dev;
- detik 10: pembeli, SOL masuk dan keluar, harga maks dan terakhir, dev jual;
- ditambah rapor dev dari ontology.

**Uji:** 6.868 coin terbaru, tidak pernah dilihat saat latihan.

| Model | AUC | Hasil terbaik |
|---|--:|---|
| Detik 0: naik ≥ 2x | 0,648 (dulu 0,533) | 50 teratas: 68% benar; 200 teratas: 57%; p ≥ 0,6: 81% (16 coin) |
| Detik 0: rug | 0,723 | p ≥ 0,5: 53% benar |
| Detik 10: rug | **0,877** | p ≥ 0,5: **70% benar**, 63% rug tertangkap; p ≥ 0,7: 81% benar, 35% tertangkap |
| Detik 10: naik ≥ 5x | 0,805 | 50 teratas: 58% benar; p ≥ 0,3: 49% benar, 24% tertangkap |
| Detik 10: naik ≥ 10x | 0,791 | 50 teratas: 20% benar (coin 10x hanya 1,4% dari semua coin) |

# Ciri coin naik vs rug, dan uji "penjaga posisi" (14 Des 2026, sore)

## Ciri pembeda (22.892 coin dengan hasil; `tools/entity/rise_patterns.sql`, angka mentah di `rise_patterns_raw.md`)

Kekuatan satu ciri saja (AUC: 0,5 = tidak membedakan, 1,0 = sempurna), coin naik ≥ 5x vs coin rug:

| Kapan diketahui | Ciri | AUC |
|---|---|--:|
| detik 0 | SOL pembeli lain di blok 0 | 0,63 |
| detik 0 | jumlah pembeli lain di blok 0 | 0,63 |
| detik 0 | modal dev | 0,56 |
| detik 10 | **harga di detik 10 dibanding harga masuk** | **0,87** |
| detik 10 | harga tertinggi dalam 10 detik | 0,78 |
| detik 10 | SOL masuk dalam 10 detik | 0,72 |
| detik 60 | **SOL masuk dalam 60 detik** | **0,85** |

Rekam jejak dev (ontology, median per kelompok):

| Kelompok | Coin | Dev tanpa riwayat | Coin dev sebelumnya | Rug dev sebelumnya |
|---|--:|--:|--:|--:|
| rug | 4.363 | 2 % | 73 | 37 % |
| naik 2–5x | 2.096 | 15 % | 63 | 18 % |
| naik 10–20x | 144 | 11 % | 40 | 32 % |
| naik 20–50x | 37 | 0 % | 35 | 9 % |
| migrasi | 269 | 31 % | 18 | 3 % |

Kesimpulan: di detik 0 tanda pembedanya lemah. Rekam jejak dev (rug sebelumnya) adalah tanda terkuat sebelum lahir.

## Penjaga posisi (`tools/entity/src/bin/guard.rs`)

Setiap posisi dibaca trade per trade. Bukti "mirip rug" dijumlahkan dengan uji berurutan ala SPRT, dan posisi dijual kalau beberapa konfirmasi berturut-turut. Penjaga dilatih di coin lama, disetel di coin tengah, lalu diuji sekali di **6.857 coin terbaru**. Jual terisi 1 slot setelah keputusan, dengan biaya 1% per sisi.

Harga beli realistis (setelah semua trade blok 0), untung rata-rata per posisi kalau SEMUA coin dibeli:

| Cara jual | Rata-rata | Rug | Coin 10x+ |
|---|--:|--:|--:|
| tahan 10 menit | −4,9 % | −84,6 % | +946 % |
| trailing stop 10 % | −0,8 % | −15,5 % | +63 % |
| penjaga | −1,7 % | −35,2 % | +172 % |
| penjaga + mode moonshot | −1,3 % | −51,9 % | +274 % |

Catatan jujur:
- Selisih rata-rata antar cara jual masih di dalam batas kebetulan (± 2–5 %).
- Penjaga menyelamatkan rug tapi memotong moonshot. Belum ada cara jual yang menang di keduanya.
- Membeli semua coin selalu rugi. Untung harus datang dari pilihan coin (ML-2), lalu penjaga mengurangi rugi.
