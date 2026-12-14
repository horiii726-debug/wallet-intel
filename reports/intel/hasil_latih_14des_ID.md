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
