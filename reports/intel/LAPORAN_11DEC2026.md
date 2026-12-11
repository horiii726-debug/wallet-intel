# Laporan 11 Des 2026 — apa yang lemah, apa yang diperbaiki

Untuk owner dan AI lain. Dasar: `SOLANA_WALLET_INTELLIGENCE_FINAL_COMBINED.md` (folder Downloads) + pemeriksaan
kode dan database. Data: 28–30 Nov 2026, kira-kira 14 jam rekaman efektif. Semua kode Rust.

## 1. Dari prinsip dasar

Untuk dapat uang dari coin baru, empat hal harus benar berurutan:

| Rantai | Pertanyaan | Keadaan |
|---|---|---|
| 1. Ukur | Apakah waktu dan datanya benar? | Waktu salah (sudah diperbaiki). Data kurang. |
| 2. Siapa | Wallet mana yang akan create? | Kuat untuk wallet lama, lemah untuk wallet baru |
| 3. Bagus | Coin-nya akan naik? | Belum bisa ditebak |
| 4. Untung | Bisa beli dan jual cukup cepat, untung setelah biaya? | Belum. Rata-rata rugi |

## 2. Yang diperbaiki

| Perbaikan | Hasil pada data yang tidak dipakai latih | Status |
|---|---|---|
| Lama slot 0,4 → 0,214 detik (`types::SLOT_S`) | semua horizon, jeda, dan latency sekarang waktu nyata | terpasang |
| Creator dikenal: tabel 5 baris → logistik atas riwayat create (`intel::kfeat`) | log-loss 0,3247 → 0,3079 (selang 95 % di bawah 0); selisih kalibrasi terburuk 0,056 (batas 0,10, tabel lama 0,102); pada ambang ketat 96,9 % benar, 48 % create diperingatkan | terpasang |
| `p_create`: kandidat model pohon (GBDT) | AUC 0,850 → 0,934; 100 skor teratas: 85 → 92 creator; precision 5,4 % → 10,3 %; menang di 4 potongan waktu | **siap, belum aktif** |

GBDT ditahan oleh aturan `mltrain`: AUC > 0,9 harus dikonfirmasi orang. Cek kebocoran: label acak (logistik) 0,45,
fitur dihitung as-of, kenaikan bertahan tanpa fitur waktu (0,933) dan tanpa fitur jaringan (0,917). Tanpa fitur
harga compute-unit turun ke 0,880, jadi sebagian besar kenaikan mungkin kebiasaan bot pada periode ini.

## 3. Temuan baru

- Slot Solana sekarang 200 ms (selesai 9 Okt 2026); di data ini 214 ms. Kode lama menganggap 400 ms.
- Daftar hitam dev "98,2 %" **tidak bertahan** setelah waktu dibetulkan: coin dev daftar hitam naik 9,5 % vs
  rata-rata 13,6 % (95 coin). `devqual` sekarang FAIL. File daftar lama (1 Des) masih dipakai `exec_cards`.
- Tabel peluang creator lama tidak lolos kalibrasi pada 1 jam nyata (selisih 0,102 > 0,10).
- Rencana exit median 1,1 detik (dulu tertulis 2,0). Exit + take-profit tetap rugi: −11,7 % per trade di data uji.
- `execml` tetap gagal; `execute = 0` untuk semua kartu.

Rincian angka: `reports/intel/ml/acclab.md`, `reports/intel/alg1/known_watch.md`.

## 4. Solusi di dokumen: mana yang bisa dipakai

| Metode | Sekarang? | Alasan |
|---|---|---|
| Model pohon (CatBoost / GBDT), logistik, validasi urut waktu, kalibrasi, ambang | sudah diuji | lihat §2 |
| PageRank, Eigenvector, Betweenness, Clustering, Louvain/Leiden, Jaccard, Hypergeometric, Cosine antar wallet | **belum bisa** | yang tersimpan hanya transfer ke creator + sampel 1 % transfer biasa; grafik dari data itu membocorkan jawaban. Butuh `xfer_index` / capture penuh |
| Poisson, CUSUM, change-point, cross-correlation | belum | butuh urutan beberapa hari |
| Mahalanobis, Isolation Forest | tidak diprioritaskan | mendeteksi "aneh", bukan "akan create" atau "untung" |
| Bayes terpisah | tidak diprioritaskan | fitur jaringan sudah memakai peluang yang dihaluskan |
| Expected Value | sudah jadi syarat | nilainya masih negatif |

## 5. Yang masih lemah (urut prioritas)

1. **Data.** Rekam beberapa hari penuh di VPS: `live capture <menit> detectfull` (`xfer_index`, `early_trades`).
2. **Wallet baru.** Satu-satunya jalur adalah transfer; precision 100 teratas masih sekitar 5–10 %.
3. **Detik-detik pertama coin** (sniper, bundle, dev jual) — belum ada datanya; ini kunci soal untung.
4. **Fitur transfer** masih memakai satuan lama (`FEAT_SLOT_S`), sehingga jendela "1 jam" nyatanya sekitar 32 menit.
   Ubah bersamaan dengan capture baru dan latih ulang.
5. Jalur live dengan model baru belum diuji dengan gRPC (belum ada langganan).

## 6. Mengulang pengukuran

```
target_live27\release\acclab.exe
target_live27\release\knowneval.exe
target_live27\release\mltrain.exe once
```

## 7. Perubahan dan cara kembali

- Backup sebelum perubahan: `backup\20261211\` (kode, config, model, database, laporan). Proyek tidak memakai git.
- Build baru `target_live27`; `config\capture_exe.txt` menunjuk ke sana (lama: `capture_exe_before_11dec.txt`).
- Kode baru: `intel/src/kfeat.rs`, `intel/src/bin/acclab.rs`. Diubah: `live_sink.rs`, `gbdt.rs`, `pcreate.rs`,
  `mltrain.rs`, `knowneval.rs`, `execcards.rs`, `types.rs`, dan pemakai durasi slot.
- Database ditulis ulang oleh `cprofile`, `predstore`, `execcards`.
- `cargo test` 137 lulus, `cargo clippy -D warnings` bersih.

## 8. Lanjutan 11 Des di VPS (menggantikan angka model di atas)

**Semua metode file md diuji** (`featlab`, laporan `ml/featlab.md`): urut waktu, dipilih di validasi, diuji ulang di 3 potongan.
- Creator dikenal: hanya **data transaksi create** yang menang di 3 dari 3 potongan -> dipasang.
- Poisson, CUSUM, Z-score, Bayes, PageRank, Eigenvector, Betweenness, Clustering, Louvain, Jaccard, Hypergeometric,
  Cosine, Mahalanobis, Isolation Forest, Cross-correlation, performa/DEV/pasar: tidak ada peningkatan yang tahan uji
  ulang dengan data sekarang (funding terlihat hanya untuk 27 % create). Uji lagi saat data bertambah.
- "Coin baru naik 2x?": AUC 0,39-0,57 untuk semua kelompok. **Belum bisa ditebak.**
- CatBoost GPU **belum diuji**: unduhan/jalankan program diblokir oleh aplikasi Claude. Model sekarang jalan di CPU.

**Mesin latih sendiri** (`autotune`, laporan `ml/autotune.md`): 133 pengaturan per tugas, cek kebocoran, 3 potongan
waktu, pasang hanya kalau lolos.

| model terpasang | uji | arti |
|---|---|---|
| creator bikin coin lagi (logistik + transaksi create) | log-loss 0,2923, AUC 0,911 | pada ambang ketat 96,3 % benar, menangkap 76 % (dasar tanpa model 79,1 % benar) |
| wallet baru -> create (pohon depth 5, 300 pohon) | log-loss 0,01783 -> 0,01472, AUC 0,850 -> 0,943 | dari 100 peringatan ~17 benar, menangkap 36 % (asal tebak < 1) |

Kembali ke p_create lama: tulis `data/intel/models/p_create_1796972557.txt` ke `data/intel/models/CURRENT`.
Live memuat model ke RAM saat start. Eksekusi order tetap tidak aktif (belum ada bukti untung).

**Ulangi saat data baru masuk:** `target/release/featlab`, lalu `target/release/autotune` (dari folder proyek).

## 9. Alur baru 11 Des: transfer -> rapor pengirim -> ML -> RAM -> Algoritma 4

- Jalur "creator lama" dimatikan (`KNOWN_WATCH_ON = false`); semua tebakan mulai dari transfer.
- Algoritma 2: `netfeat::report` = rapor pengirim (creator yang pernah didanai, nominal sama ATAU beda, coin naik >= 2x / rug / jelek, detik dev jual).
- ML-1 tanpa batas 60 menit: label "bikin kapan pun" (transfer sampel yang penerimanya bikin coin setelah 60 menit = positif). Target 2 hari (`ml1_horizon_s`); data rekaman terpanjang tanpa putus hanya 5,8 jam, jadi saat ini paling jauh 3 jam yang bisa diuji. Model 3 jam belum lebih baik -> tidak dipasang; model lama (1 jam) tetap.
- ML-2 (masuk RAM) dan ML-3 (BELI): 361 coin, 36 naik >= 2x. Keduanya tidak lolos (data uji hanya 9 coin naik). Beli semua coin uji: rata-rata -78,8 % per beli. Tidak dipasang.
- `execcards`: daftar RAM hanya dari ML; yang tidak layak ke DuckDB `transfer_archive`. Hasil sekarang: **0 wallet di RAM** (`reports/intel/ml/corong.md`).
- Algoritma 4: `live sniper <menit>` memuat daftar ke RAM, mencocokkan setiap create di ShredStream, mencatat BELI/LEWATI ke `alg4_hits`. Belum dijalankan (alamat ShredStream belum ada); order beli belum dikirim program.
- RPC Helius: nama `HELIUS_RPC_URL` di `.rpc.env` dipakai `ftrace`, `cdata` dan lainnya.
- Ulangi saat data bertambah: `target/release/autotune` lalu `target/release/execcards`.
