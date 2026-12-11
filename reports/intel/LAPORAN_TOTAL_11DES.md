# Laporan total 11 Des 2026 (sistem wallet_intel, semua di VPS)

## Alur (satu ekosistem)
gRPC -> Algoritma 1 (tidak membuang data; aturan noise hanya menandai) -> ML-1 (peluang B bikin coin) -> Algoritma 2 (Helius, 2 kunci, jalur segar untuk ML-1 p>=0,05) -> rapor pengirim -> ML-2 (beli/tidak, masuk RAM) -> ShredStream beli.

## Algoritma 1 (penarik data)
- Batas jumlah: 0,4 -> 0,1 -> 0 SOL (live_min_sol = 0, min_fund_sol = 0).
- Pada 0,1 SOL: 45 % transfer ke calon creator terbuang (35 % karena jumlah).
- Pada 0 SOL (18 menit): jumlah tidak membuang lagi, tapi aturan noise masih membuang 55 % (program_flow 38, active_recipient 25, busy_sender 16, above_max 11 dari 166; lolos 75).
- Sekarang live_drop_noise = 0: aturan noise hanya menandai dan menghitung, tidak membuang (kecuali tip Jito). ML-1 belajar memisahkan noise dari fiturnya. Calon ~5.800/menit.

## ML-1 (data uji yang belum dilihat, label tanpa batas waktu)
- AUC 0,94, log-loss 0,0130 (logistik lama 0,0223). Cek kebocoran lolos (AUC acak 0,45-0,50).
- Rekaman live: p>=0,3 -> 17,7 % benar bikin dalam 1 jam (66x acak), 49,5 % dalam 24 jam. p>=0,1 -> 6,0 % / 15,6 %. Jarak waktu sebelum create: median ~4 menit.
- Kelemahan: sebagian besar creator tidak terdeteksi (di ambang ketat hanya 7 % tertangkap, walau 100 % benar).

## Algoritma 2 (penelusuran Helius)
- 2 kunci, paralel 10 pekerja, ~1 pengirim/detik; jalur segar mendahulukan penerima dengan ML-1 p>=0,05.
- Info dari Algoritma 2 ("histori pemberi dana") menang di 3 dari 3 potongan waktu: berguna untuk ML.

## ML-2 (beli atau tidak)
- 600 coin (192 untung). AUC 0,54: belum bisa membedakan. TIDAK dipasang.
- Beli semua coin uji: +9,6 % rata-rata, 95 % [-0,7 %, +21,1 %] (180 coin): belum pasti untung.

## Fitur riset jurnal (12 kelompok, diuji di data asli)
- Menang di data uji tapi baru di potongan terbaru (riwayat transfer baru 6,7 jam): R2 intensitas Hawkes, R3 momen waktu + jeda terima-kirim, R10 umur/saldo pengirim, R12 aktivitas penerima. Diuji ulang saat data cukup.
- Belum membantu (kode disimpan di cadangan featlab_riset_lengkap.rs, diuji ulang saat riwayat transfer >= 3 hari): burstiness, Empirical Bayes, Benford, ritme harian, Adamic-Adar, entropi/Gini (merusak), Katz, pendana atas.
- Sebab utama gagal: DATA, bukan rumus. Data latih hanya 30 Nov + 11 Des; riwayat transfer (xfer_index) baru sejak 11 Des 09:20 UTC; 57 % baris latih tanpa riwayat.

## Aturan latih dari jurnal
- Dipakai: purging 1 jam / 3 jam sebelum tiap potongan (Lopez de Prado 2018), kalibrasi Platt, label tanpa batas waktu.
- Diuji, belum lolos: bobot data baru (Gama 2014; PR-AUC 0,13 -> 0,26 tapi rentang 95 % masih melewati 0), buang label salah (Frenay 2014; tidak membantu), Isolation Forest (gagal gerbang).

## Kejadian
- Rekaman mati ~1,5 menit (16:54-16:55 UTC): setelan baru kurang kolom date/command. Diperbaiki.
- Watchdog sempat menyalakan rekaman kedua ~1 menit (data bisa dobel di menit itu). Watchdog diperbaiki: tidak menyalakan rekaman kedua kalau run_live.sh hidup.

## Berikutnya (otomatis / saya)
- Setelah ~6 jam data tanpa buang: latih ulang ML-1, uji A/B gabung data lama yang dulu terbuang.
- Riwayat transfer >= 3 hari: uji ulang semua fitur jurnal.
- ML-2 butuh lebih banyak coin.
