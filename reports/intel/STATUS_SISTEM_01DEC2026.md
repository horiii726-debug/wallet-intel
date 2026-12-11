# Status sistem wallet-intel — 1 Des 2026

Untuk owner dan AI lain. Bahasa sederhana. Semua angka diukur pada data nyata (DuckDB
`C:\Users\horii\wallet_intel\data\intel\live\intel.duckdb`, ±1 hari data gRPC 30 Nov) dan diuji pada data yang
TIDAK dilihat saat latih (bagian waktu terbaru, dev/funder baru, kontrol label diacak).
Aturan: sesuatu hanya dipasang kalau terbukti lebih bagus di data uji.

Kondisi sekarang: gRPC mati (paket habis), VPS Frankfurt belum ada → semua yang butuh data baru MENUNGGU.

---

## 1. Cara kerja sistem (alur)

```
Solana gRPC (nanti: VPS Frankfurt + ShredStream + 0block)
   │
   ▼
[Alg 1] Deteksi calon creator
   ├─ jalur A: setiap transfer SOL → filter noise → skor ML "akan create?" (p_create, 44 fitur)
   ├─ jalur B: creator dikenal (wallet yang create dalam 24 jam terakhir)
   └─ jalur C: wallet yang didanai funder yang pernah mendanai creator
   │
   ▼
[Alg 2] Jaringan wallet / histori
   ├─ lokal & seketika: 14 fitur jaringan dari data kita sendiri (netfeat)
   └─ penelusuran luar (Zerion / RPC): lambat, hanya pengayaan
   │
   ▼
Pembersihan data di setiap pintu (C1 capture … C6 DuckDB): tanpa duplikat, data rusak ke karantina, celah capture ditandai
   │
   ▼
DuckDB
   │
   ▼
[ML]
   ├─ p_create  : wallet ini akan create?
   ├─ devqual   : kualitas dev (daftar hitam)
   ├─ execml    : "kalau KITA beli, untung?" (target utama)
   └─ exit      : kapan keluar, per wallet / keluarga (P10 riwayat jual dev − latency − cadangan)
   │
   ▼
Tabel DuckDB: ml_predictions (semua tebakan + hasil nyata), exec_cards (kartu per wallet)
   │
   ▼
[Nanti] ShredStream melihat tx create → cari fee payer di exec_cards → execute = 1 → beli blok 0 / blok 1
```

Setiap 30 menit (`tools\report_loop.ps1`): pembersih data, audit `dq`, `devqual`, `predstore`, `execml`, `execcards`.

---

## 2. Akurasi per komponen (data uji)

| Komponen | Win rate (yang ditandai, berapa benar) | Cakupan | Status |
|---|---|---|---|
| Alg 1 creator dikenal | **90 %** create lagi dalam 1 jam | 63 % create (1 jam), **77.8 %** dengan daftar 24 jam + funder | dipasang |
| Alg 1 transfer + ML | skor ≥ 0.30: 15 %, ≥ 0.50: 21 %, ≥ 0.70: 31 % (model lama) | kecil | dipasang (skor) |
| Alg 2 histori funder | 4.65 % (dasar 0.89 %, 5×) | 27 % creator | dipasang (fitur) |
| ML p_create (model baru 44 fitur) | 10 skor teratas **100 %**; AUC 0.85 | — | dipasang |
| ML daftar hitam dev | **98.2 %** coin dari dev ini memang tidak naik | 142 dev | dipasang |
| ML daftar dev bagus | 14.8 % (dasar 14.7 % = belum belajar) | — | TIDAK dipasang |
| ML "trade kita untung" | 28 % (dasar 32 %), AUC ±0.5 | — | TIDAK dipasang |
| Exit per wallet | **90 %** keluar sebelum dev jual | — | dibuat, belum dipasang |
| Exit untung bersih | 25–38 % trade untung, rata-rata rugi | — | TIDAK dipasang |

Catatan "14 %": untuk pertanyaan "coin naik 2x?", tebak asal juga 15 % (hanya 15 dari 100 coin naik), bukan 50 %.
Artinya model itu belum belajar apa pun — bukan lebih jelek dari lempar koin.

---

## 3. Yang SUDAH diuji

| Uji | Hasil | Dipasang? |
|---|---|---|
| Recall Alg 1 per aturan filter (`alg1eval`) | dana bersih hanya 11.6 % create; filter 0.4 SOL membuang ±82 % dana ke creator | — |
| Kenapa create terlewat | wallet baru tanpa dana terlihat 14.2 %, wallet dikenal > 1 jam 8.7 %, aturan 6.5 %, skor rendah 5.1 % + 3.6 % | — |
| Jalur creator dikenal (`knowneval`) | 90 % tepat, kalibrasi ≤ 0.05 | ya |
| Daftar pantau 24 jam + funder | 77.8 % create | ya (exec_cards) |
| Alg 2: penelusuran luar tepat waktu? | hanya 0.3 % selesai sebelum dana dikirim → diganti jaringan lokal | ya (netfeat) |
| Fitur jaringan lokal (`pcreval` A/B/C) | AUC funder baru 0.793 → 0.886; top-50 2.5 % → 19.4 % | ya |
| ML p_create + kurva loss + early stopping + kontrol bocor + champion/challenger | AUC 0.718 → 0.850, loss 0.693 → 0.016 / 0.018, label acak 0.45 | ya |
| Bug data | 2.047 baris hilang dikembalikan; 412 label palsu (celah capture) dibuang; file histori Alg 2 dirapikan | ya |
| Horizon ML 15 jam | 0 negatif (data negatif hanya 12 jam) → sementara 1 jam | ganti nanti |
| Model exit BASE / FULL / PERSONAL (`exitmodel`) | PERSONAL paling tepat (Brier 0.184 vs 0.242); kebijakan otomatis kurang 2 poin per creator | belum |
| Exit per wallet vs sama rata | 90 % vs 77 % keluar sebelum dev jual | — |
| Moonshot | puncak ±24 menit, dev jual pertama ±1 menit; hanya 5 moonshot → tidak bisa disimpulkan | — |
| Exit + take-profit (`exitbt`) | semua kombinasi rugi di data uji (−7 % s/d −19 %) | tidak |
| Kualitas dev (`devqual`) | AUC dev baru 0.757, uji waktu 0.613 (satu bot 140 coin) | hanya daftar hitam |
| Markov (as-of) | "sepi → sepi" bertahan (filter penolak); "naik → naik" 48 % latih → 9 % uji | sebagai filter |
| ML eksekusi: Markov+Bayes, logistik, GBDT/XGBoost (`execml`) | AUC ±0.5 di 3 lipatan waktu | tidak |
| Ambang tinggi naikkan akurasi? | ya: skor ≥ 0.05 → 2.3 %, ≥ 0.70 → 31 %, top-10 model baru 100 % | belum (opsi 1) |
| Tebakan ML disimpan (`predstore`) | `ml_predictions`, 0 duplikat | ya |
| Kartu eksekusi (`execcards`) | 4.316 wallet, execute = 0 | ya |

## 4. Yang BELUM diuji (butuh data baru / VPS)

| Belum diuji | Kenapa | Butuh |
|---|---|---|
| Harga masuk blok 0 / blok 1 yang realistis | data hanya menyimpan beli dev di slot 0, pembeli lain tidak | `early_trades` dari capture `detectfull` |
| Tanda 1–3 detik pertama (sniper, bundle, dev tambah/jual) | belum ada data trade slot 0–2 semua coin | VPS + `detectfull` |
| Wallet baru dengan dana > 1 jam sebelum create (14.2 %) | jendela RAM 1 jam, `xfer_index` belum jalan | VPS + build baru |
| Filter 0.4 SOL mode bayangan | fitur transfer yang dibuang tidak tersimpan | VPS |
| HMM (mode dev), Hawkes (waktu create), Thompson sampling | sekuens per dev terlalu pendek di 1 hari | ≥ 5 hari data |
| Uji walk-forward per HARI | data hanya ±1 hari | ≥ 5 hari |
| Horizon ML 15 jam | negatif tersimpan hanya 12 jam | > 15 jam tanpa putus |
| Pembaca ShredStream + eksekusi 0block | belum dibangun (sengaja: belum ada model untung) | setelah execml lolos |

---

## 5. Opsi peningkatan akurasi

**Opsi 1 — ambang per komponen dengan target 90 % (bisa dikerjakan dengan data sekarang, MENUNGGU keputusan):**
setiap komponen hanya bertindak kalau sangat yakin; ambang dipilih di data latih dengan target win rate ≥ 90 %,
dicek di data uji; komponen yang tidak sanggup 90 % di ambang mana pun tidak dipakai. Akibatnya trade lebih sedikit
tapi tajam (contoh: creator dikenal 90 %, daftar hitam 98 %, top-10 p_create 100 %).

**Opsi 2 — data lebih banyak + tanda 1–3 detik pertama (menunggu VPS):**
jalankan capture `detectfull` ± 5 hari di VPS Frankfurt → `early_trades`, `xfer_index`, semua coin creator dikenal
dipantau → latih model "1–3 detik pertama" (tahan / langsung keluar), model execml per hari, HMM / Hawkes.
Riset pendukung: Catching the Rug (arXiv 2608.20271), MemeTrans (2602.13480), Early Rug Pull Detection (2611.13342),
Serial Rug-Pull Exits (2610.41597), Pump.fun graduation (2602.14860), Markov-modulated Hawkes (2502.04027).

## 6. Yang harus dimaksimalkan

1. **Untung bersih per trade (Expected Value) > 0** di beberapa hari uji — ini yang menentukan uang, bukan win rate saja.
2. Akurasi tinggi hanya pada sinyal paling yakin (opsi 1).
3. Tanda detik pertama setelah masuk (opsi 2) — paling kuat memisahkan coin bagus dari rug menurut riset.
4. Cakupan wallet BARU (bukan hanya yang dikenal): histori transfer 24 jam, dana non-transfer biasa (CEX).

## 7. Yang BELUM dikerjakan

- Opsi 1 (ambang 90 % per komponen) — menunggu keputusan owner.
- Model "1–3 detik pertama" — menunggu data VPS.
- Pembaca ShredStream + eksekusi 0block — menunggu model yang lolos.
- `xfer_index` 24 jam jalan di live (kode sudah ada di build baru, belum pernah jalan).
- Kartu eksekusi real-time di proses live (sekarang dibuat ulang tiap 30 menit dari DuckDB).
- Kebijakan exit otomatis (alpha 0.02 / cadangan 0 s paling aman — butuh keputusan owner).
- Ganti horizon ML ke 15 jam setelah datanya cukup.

## 8. Cara menjalankan

Capture di VPS (setelah gRPC aktif):
```
C:\Users\horii\wallet_intel\target_live26\release\live.exe capture 2880 detectfull
```
Ukur ulang semua (dari `C:\Users\horii\wallet_intel`):
```
target_live26\release\alg1eval.exe
target_live26\release\knowneval.exe
target_live26\release\pcreval.exe
target_live26\release\mltrain.exe once
target_live26\release\devqual.exe
target_live26\release\exitbt.exe
target_live26\release\execml.exe
target_live26\release\predstore.exe
target_live26\release\execcards.exe
target_live26\release\dq.exe
```

## 9. Lokasi file

- Laporan ini: `C:\Users\horii\wallet_intel\reports\intel\STATUS_SISTEM_01DEC2026.md`
- Laporan detail: `C:\Users\horii\wallet_intel\reports\intel\LAPORAN_AKHIR_01DEC2026.md`
- Cara kerja teknis: `C:\Users\horii\wallet_intel\reports\intel\SYSTEM_HOW_IT_WORKS.md`
- Database: `C:\Users\horii\wallet_intel\data\intel\live\intel.duckdb` (tabel `ml_predictions`, `exec_cards`, `known_watch`)
- Kode: `C:\Users\horii\wallet_intel\intel\src\`
- Program siap pakai: `C:\Users\horii\wallet_intel\target_live26\release\`
