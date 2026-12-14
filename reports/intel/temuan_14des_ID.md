# Temuan 14 Des 2026 (ringkas, bahasa Indonesia)

Semua angka diuji di data yang **tidak dipakai latihan**. Versi Inggris dan lengkapnya ada di `docs/FINDINGS_14DEC.md`.

## Yang sudah presisi ✅
- **Algoritma 1:** 78% wallet baru pembuat coin ketahuan sebelum coin lahir.
- **ML-1 wallet lama:** 70% benar.
- **ML-1 wallet baru:** 75% benar (p ≥ 0,5), 10 teratas 100%. Dicek dengan label acak: lulus, tidak bocor.
- **ML-2 tebak rug:** AUC 0,72. Saringan rug conformal: janji maks. 5% rug → kenyataan 5,0%.
- **Model 7 hari "dev bakal bikin coin migrasi":** AUC 0,75, 50 teratas 40% benar (asal pilih 1,5%).

## Masalah utama ❌
- Dari rekam jejak dev saja, **coin mana yang bakal naik hampir tidak bisa ditebak**.
- Penyebabnya terbukti di data:
  - 75% coin naik dibuat dev yang coin lainnya gagal.
  - Di dalam satu dev, coin naik dan coin gagal punya rekam jejak yang sama persis.
- Pembeda di dalam dev hanya **modal dev waktu bikin coin** (1,70 vs 0,87 SOL).

## Yang mengurangi kecolongan ✅
- Rapor **% coin sepi** milik dev.
- Urutan **P(naik) − 0,25 × P(rug)**.
- **Pintu RAM 80%:** menangkap ±88% coin naik, 88% coin 5x, 89% coin 10x, dan semua coin 50–75x. Rug di RAM ±24–29%.
- **Latihan acak per dev (5 lipat):** P(naik) jadi 8,7% lebih baik dari asal nebak (dulu 0,4%). Artinya **jumlah data adalah kunci**.

## Yang dicoba tapi tidak membantu (dibuang)
PageRank, Bayes, latihan berbobot moonshot, rapor dev 7 hari untuk target "untung", sniper sendirian, dan penjaga dengan pertanyaan 1,5x/2x.

## Sistem koreksi (penjaga): sudah dibuat, sedang dijeda
- **Detik 0–5:** jual kalau harga turun 20% dari puncak.
- **Setelah itu, di setiap trade:** coin dicocokkan dengan jalur coin lama dev (terbaik / rug / sepi), ditambah IMM (dipompa / datar / dibuang), alarm Shiryaev–Roberts, Kalman, Hawkes, dan cek apakah dev sudah jual. Hasilnya satu angka peluang "tidak ada ruang naik lagi", lalu diputuskan jual atau tahan. Ada mode moonshot untuk coin yang sudah naik jauh.
- **Hasil uji:** rug −85% → −37%, coin 10x+ tetap +485%, rata-rata +0,9% (belum terbukti).

## PR
1. Tambah hari data (rekaman live atau paper trading).
2. Pasang pintu RAM 80%.
3. Hidupkan lagi penjaga.
4. Selesaikan tarikan CryptoHouse lalu latih ulang.
5. Kill switch dan paper trading sebelum memakai uang sungguhan.
