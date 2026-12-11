# Laporan akhir 1 Des 2026: perbaikan sistem wallet-intel (T0–T6)

Pembaca: owner dan asisten AI lain. Semua angka berasal dari program yang dijalankan pada data tersimpan
(DuckDB `data/intel/live/intel.duckdb`). Setiap angka diuji pada data yang **tidak dilihat saat latih**: bagian waktu
paling baru, funder yang belum pernah muncul, dan kontrol label diacak.
Aturan pemasangan: hanya dipasang kalau lebih bagus dari yang lama di data uji yang sama.

## 1. Ringkasan hasil

| Komponen | Sebelum | Sesudah (data uji) | Status |
|---|---|---|---|
| **Alg 1: creator yang tertangkap sebelum create** | 11.6 % (hanya jalur dana bersih) | **63 %** dengan precision **90 %**, rata-rata 2 menit sebelum create (jalur baru "creator dikenal") | **dipasang** |
| **ML p_create** (AUC, 30 % data terbaru) | 0.718 | **0.850**; log-loss 0.0261 → **0.0178**; 10 skor teratas: **10/10 creator** | **dipasang** |
| ML p_create, funder yang belum pernah dilihat | — | AUC **0.839** (tetap tinggi) | — |
| ML evaluasi jujur `pcreval` (funder baru, waktu baru) | 0.835 | **0.886**; top-50 precision 10.3 % → **19.4 %** | — |
| Kebocoran (label diacak, harus sekitar 0.5) | — | 0.45 (`mltrain`), 0.47 (`pcreval`) | lulus |
| Overfit (loss latih vs uji) | tidak diukur | 0.0164 vs 0.0178: selisih kecil, loss turun lalu mendatar | lulus |
| Data hilang di pemuatan DuckDB | 2.047 baris tertahan di karantina | dikembalikan; kunci database sekarang dicoba ulang | **diperbaiki** |
| Label ML palsu karena capture mati | 412 negatif palsu | dibuang (`CENSORED_GAP`) | **diperbaiki** |
| Model ML bisa dilatih ulang | tidak (0 negatif, horizon 72 jam) | ya (horizon 1 jam, sementara) | **diperbaiki** |
| Data histori Alg 2 terbaca DuckDB | tidak (kolom campur 3–19) | tabel bersih 7.965 wallet × 19 kolom | **diperbaiki** |
| Model exit (dev jual kapan) | tidak ada | PERSONAL: Brier 0.184 vs 0.242 (rata-rata populasi) | dibuat, kebijakan **belum dipasang** (lihat §5) |

## 2. Algoritma 1 (tarik data gRPC → kandidat)
Masalah yang diukur (`alg1eval` → [alg1/recall.md](alg1/recall.md)):
- 75 % create dibuat wallet yang sudah pernah create. Jalur dana lama tidak bisa melihatnya.
- Filter 0.4–20 SOL dan aturan lain membuang sekitar 82 % dana ke creator.

Yang dipasang: **jalur creator dikenal** (`intel/src/known.rs`, uji `knowneval` → [alg1/known_watch.md](alg1/known_watch.md)).
- Setiap create dicatat ke tabel `known_watch`, berisi peluang wallet itu create lagi dalam 1 jam, dari tabel `known_CURRENT.tsv`.
- Hasil uji per jumlah create sebelumnya: create ke-1 → 30 %, ke-2 → 64 %, ke-3–4 → 77 %, ke-5–9 → 85 %, ke-10+ → 96 %. Selisih prediksi vs kenyataan ≤ 0.05.

Belum dipasang (perlu gRPC hidup untuk dibuktikan): menurunkan filter 0.4 SOL (recall naik 2×, tapi kandidat naik 4×);
memantau semua coin, tidak hanya yang dananya bersih.

## 3. Algoritma 2 (penelusuran histori)
Masalah yang diukur: dari baris yang punya catatan waktu, hanya **0.3 %** funder ditelusuri sebelum dananya dikirim.
Penelusuran RPC/Zerion selalu datang terlambat untuk create yang sedang terjadi.

Yang dipasang: **jaringan lokal seketika** (`intel/src/netfeat.rs`, spec §8–§10). Ada 14 fitur as-of dari data sendiri,
tanpa menunggu penelusuran: creator yang pernah didanai funder ini, apakah funder ini sendiri pernah create, kapan
creator terakhirnya, riwayat rug, dan riwayat waktu jual dev. **Satu kode** dipakai oleh pelatihan, evaluasi, dan live
(tes paritas `t3_net_columns_match_header_and_netfeat`).
Data bersih: C3 menulis `data/intel/ftrace/funder_history_clean.tsv`, satu baris terbaru per wallet dengan kolom tetap.

## 4. Pengolahan data (bersih di setiap pintu)
- **gRPC → DuckDB (C6)**: database terkunci sekarang dicoba ulang, bukan dikarantina. 2.047 baris dikembalikan, dan 82 duplikat ditolak oleh kunci.
- **DuckDB → ML (C5)**: celah capture (> 10 menit tanpa create) memotong label negatif. Tidak ada contoh yang positif sekaligus negatif. Satu contoh per episode dana.
- **Alg 2 (C3)**: format tunggal, baris terbaru menang, baris rusak dikarantina.
- `dq`: FAIL tinggal 2, dan keduanya karena gRPC mati. C5 dan C6 PASS.

## 5. ML (data → prediksi → evaluasi → update)
- `mltrain` sekarang menampilkan kurva loss: 0.693 → 0.0164 (latih) dan 0.0178 (uji).
- Jumlah langkah dipilih dengan early stopping pada 20 % data latih terbaru, jadi data uji tidak ikut memilih.
- Model baru hanya menggantikan CURRENT kalau log-loss-nya tidak lebih buruk dari model lama di data uji yang sama (champion/challenger).
- Model lama tetap bisa dibaca (fitur baru diberi bobot 0).

**Model exit** (`intel/src/exit.rs`, `exitmodel` → [exit/exit_model.md](exit/exit_model.md)):
- Data: 894 coin, 641 dengan jual dev terlihat. Pantauan dipotong di checkpoint terakhir atau di celah capture.
- Ditemukan **satu bot (140 coin, semua dijual ≤ 10 detik)** yang muncul di periode akhir. Rata-rata populasi gagal membacanya. Model PERSONAL (riwayat dev sendiri dicampur dengan populasi, n0 = 2 dipilih dari data latih) jauh lebih tepat.
- Kebijakan yang dipilih tanpa melihat data uji (alpha 0.05, cadangan 1.2 detik): data uji **95.5 %** keluar sebelum dev jual, tapi **per creator 91.0 %**, kurang 2 poin dari syarat. Karena itu **tidak dipasang otomatis**.
- Opsi paling aman yang konsisten di semua periode: alpha 0.02, cadangan 0 detik. Hasilnya latih 98.9 %, validasi 98.8 %, uji **97.2 %** (per creator 95.0 %), dengan menahan rata-rata **2.1 detik**. Opsi ini butuh keputusan owner, karena dipilih setelah data uji terlihat.

## 5b. Tambahan (sesudah laporan pertama)
- **Uji exit per wallet/keluarga** ([exit/exit_backtest_moon.md](exit/exit_backtest_moon.md)): exit sebelum dev jual
  di 90 % coin (sama rata 10 detik: 77 %); 38 % trade untung. Tidak menangkap moonshot: puncaknya sekitar menit ke-24,
  sedangkan dev sudah jual pertama sekitar menit ke-1.
- **Model kualitas dev** ([ml/devqual.md](ml/devqual.md)): AUC 0.72 pada dev yang belum pernah dilihat, tapi 0.56 pada
  data waktu terbaru, karena 140 dari 225 coin uji berasal dari satu bot (tanpa bot itu 0.68). **Tidak dipasang.**
  Program siap dijalankan ulang begitu ada data beberapa hari.
- Risiko rug: 76–78 % coin yang dipantau akhirnya dikuras.

## 5c. Putaran perbaikan berikutnya (1 Des, sore)
| Komponen | Hasil di data uji | Status |
|---|---|---|
| Alg 1 gabungan (creator dikenal + funding ML) | **61.8 %** create diperingatkan sebelumnya; jalur funding ML hanya menambah 0.4 % | jalan |
| Model kualitas dev (bobot per dev dipilih di data latih) | AUC dev baru 0.757; uji waktu 0.613 (< 0.65); setiap dev berbobot sama 0.747 | daftar eksekusi **tidak** dipasang |
| **Daftar hitam dev** | coin dari dev daftar hitam hanya naik **1.8 %** (rata-rata 14.7 %), 56 coin uji | **dipasang**: 142 dev tidak dieksekusi, data tetap disimpan |
| Exit + take-profit ([exit/exit_tp_backtest.md](exit/exit_tp_backtest.md)) | semua kombinasi **merugi** di data uji (rata-rata −7 % sampai −19 % per trade setelah biaya 2 %), juga saat dev daftar hitam dilewati | **tidak** dipasang |
| **Tebakan ML di DuckDB** (`ml_predictions`, program `predstore`) | p_create 701, devqual 894, creator dikenal 15.638 baris, termasuk hasil sebenarnya; 0 duplikat saat dijalankan ulang | **dipasang**, diperbarui tiap 30 menit (report_loop) |

Kesimpulan jujur: menebak SIAPA yang akan create sudah kuat (62 %, 90 % tepat). Tapi membeli saat launch lalu
keluar sebelum dev jual **belum menguntungkan** di periode data terbaru. Perlu data beberapa hari sebelum ada
strategi beli/jual yang layak dipakai dengan uang.

## 5d. Putaran sniper (1 Des, malam): semua yang terlewat diukur, riset diuji
**Alg 1 — kenapa create terlewat** (12.808 create): tertangkap 61.9 %. Terlewat: wallet baru tanpa dana terlihat
dalam 1 jam 14.2 %, wallet dikenal tapi create terakhir > 1 jam 8.7 %, dana dibuang aturan 6.5 %, wallet dikenal
dengan skor rendah 5.1 %, wallet baru dengan skor ML rendah 3.6 %.
**Perbaikan:** daftar pantau = wallet yang create dalam 24 jam + wallet yang didanai funder yang dikenal →
**77.8 %** create ada di daftar sebelum dia create (rata-rata 1.392 wallet, paling banyak 3.879; ringan untuk RAM).
Wallet baru tetap terus masuk lewat analisa transfer (`transfer_ml`) dan histori funder (`known_funder`).
**Alg 2:** funder yang sudah pernah mendanai creator → 4.65 % create (vs 0.89 %, 5×), mencakup 26.7 % creator.
**ML eksekusi** ([ml/execml.md](ml/execml.md)), target = profit trade kita (bukan "akan create"):
Markov+Bayes, logistik, dan GBDT (gaya XGBoost, Rust murni) diuji walk-forward 3 lipatan → AUC sekitar 0.5,
kontrol label acak juga sekitar 0.6 → **tidak ada sinyal profit di data 1 hari; tidak dipasang.**
Markov as-of: "sepi → sepi" bertahan (filter penolak), "naik → naik" tidak bertahan.
**`exec_cards` di DuckDB** ([ml/exec_cards.md](ml/exec_cards.md)): 4.316 wallet (dikenal + transfer + funder),
rencana exit per wallet, kualitas dev; `execute = 0` sampai model eksekusi lolos.
**Capture untuk VPS Frankfurt** (aktif di build berikutnya): `live capture <min> detectfull` = semua trade Pump;
tabel `early_trades` (semua trade slot 0–2 setiap coin: sniper, bundle, harga masuk blok 0); coin creator dikenal
ikut dipantau walau dananya tidak bersih.
Riset dipakai: Catching the Rug (arXiv 2608.20271), Early Rug Pull Detection (2611.13342), Serial Rug-Pull Exits
(2610.41597), MemeTrans (2602.13480), Pump.fun graduation (2602.14860), Markov-modulated Hawkes (2502.04027).

## 6. Keputusan yang butuh owner
1. **gRPC**: tanpa data baru, 15 jam horizon, mode bayangan filter, dan konfirmasi kebijakan exit tidak bisa dijalankan.
2. **Kebijakan exit**: pakai alpha 0.02 / cadangan 0 detik sekarang, atau tunggu konfirmasi dari 1 hari data baru.
3. Horizon ML 15 jam: tinggal ganti `ml_label_horizon_h` setelah lebih dari 15 jam data negatif tanpa putus tersimpan.

## 7. File yang berubah
Baru: `intel/src/{known,netfeat,exit,devqual,trade_label,gbdt}.rs`, `intel/src/bin/{alg1eval,knowneval,exitmodel,exitbt,devqual,predstore,execml,execcards}.rs`.
`tools/report_loop.ps1` sekarang juga menjalankan `devqual`, `predstore`, `execml`, `execcards` setiap 30 menit.
Diubah: `live_sink.rs` (known_watch, 14 kolom jaringan), `pcreate.rs` (44 fitur), `dataset.rs` (celah capture, fitur jaringan),
`mltrain.rs` (kurva loss, early stopping, kontrol kebocoran, champion/challenger), `pcreval.rs` (modul bersama),
`duckload.rs` (kunci → coba ulang), `clean.rs` (tabel C3 bersih), `store.rs`, `bin/live.rs` (memuat indeks jaringan),
`config/intel.toml` (`ml_label_horizon_h` 72 → 1, alasan dicatat).
Build baru: `target_live26` (`config/capture_exe.txt` sekarang menunjuk ke sini; yang lama disimpan di
`config/capture_exe_before_1dec.txt`). `duckload` yang jalan sudah versi baru (cadangan lama:
`target_live25/release/duckload_before_1dec.exe`).
Pemeriksaan: `cargo test` 123 lulus, `cargo clippy -D warnings` bersih.

## 8. Cara mengulang pengukuran
```
target_live26\release\alg1eval.exe
target_live26\release\knowneval.exe
target_live26\release\pcreval.exe
target_live26\release\mltrain.exe once
target_live26\release\exitmodel.exe
target_live26\release\exitbt.exe
target_live26\release\devqual.exe
target_live26\release\predstore.exe
target_live26\release\dq.exe
```
