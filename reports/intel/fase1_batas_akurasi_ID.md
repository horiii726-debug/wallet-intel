# Fase 1: seberapa tinggi akurasi tiap tahap bisa naik? (13 Des 2026, tanpa data baru)

Versi bahasa Inggris: `phase1_ceilings.md` (isi dan angkanya sama).

**Kesalahan = titik buta** (informasinya tidak ada di data) **+ kesalahan model** (informasinya ada, tapi belum dipakai) **+ untung-untungan murni**.

**Data:** transfer lengkap (`xfer_index`, semua transfer SOL biasa ≥ 0,01 SOL) hanya ada untuk **11 Des 09.20–20.59 UTC (11,6 jam)**. Data 30 Nov hanya berisi sampel. Dalam jendela itu lahir 21.063 coin. Semua dihitung dengan DuckDB dari `data_grpc_helius_12dec/grpc_duckdb_parquet`.

## Algoritma 1: pembuat coin baru (coin pertama di data kita), 6.027 coin

| Jenis | Jumlah coin | Sumber dana terlihat | Bisa ditebak cara lain |
|---|--:|--:|--|
| Pembuat bayar sendiri | 3.262 (54%) | 46,6% | pembayar pernah terlihat: 4,9% |
| **Dibayari wallet lain** (pembayar ≠ pembuat) | **2.765 (46%)** | **0,2%** | **pembayar pernah membayari coin sebelumnya: 79,9%** |

- Coin yang punya ≥ 6 jam rekaman tanpa putus sebelumnya: hanya 26,5% yang pembuatnya menerima transfer SOL. Yang < 1 jam: 19,4%. Jadi rekaman putus hanya menjelaskan ±7 poin, dan jendela (1 jam → 6 jam) ±4 poin.
- **Titik buta utama: 46% pembuat baru tidak pernah menerima SOL.** Wallet lain yang menandatangani dan membayar pembuatan coin-nya. Jalur A (transfer → penerima) mustahil melihat mereka.
- 1.665 wallet pembayar membayari 5.672 coin milik wallet lain. **Setiap pembayar memakai wallet pembuat yang baru setiap kali** (pembayar terbesar membayari 201 coin, dengan 201 wallet berbeda). Tidak ada satu layanan yang mendominasi: 692 pembayar membayari 2–20 coin, 41 pembayar lebih dari 20. Jadi banyak "wallet baru" sebenarnya **pembuat coin berantai yang menyamar** dengan wallet baru.
- **Batas untuk pembuat baru: jalur transfer ±27% → transfer + pengawasan pembayar ±64%** ((3.262 × 50,1% + 2.765 × 79,9%) / 6.027).
- Jeda dana masuk → bikin coin (yang terlihat): median 183 detik; 75% dalam 17 menit; 90% dalam 68 menit; 95% dalam 2,4 jam.
- Pembuat lama (creator dikenal): hanya 0,2% yang dibayari wallet lain; 95% pernah mengirim SOL (mereka memegang SOL sendiri).

ATH dari tabel `coin_outcome` (datanya hanya sebagian, jadi baru gambaran): pembuat baru bayar sendiri 10,9–15,4% pernah naik 2x, pembuat baru yang dibayari pembayar berantai 10,4%, pembuat lama 24,2%. Untung trade cepat kita per jenis pembayar belum diukur.

## Algoritma 2: rekam jejak pengirim (48.702 transfer yang dinilai ML-1)

| Sumber | Pengirim yang punya rekam jejak |
|---|--:|
| Penelusuran Helius (selesai) | 10,7% |
| Tanpa Helius: pengirim pernah mendanai pembuat coin sebelumnya (as-of) | 11,4% |
| Salah satu dari keduanya | **20,1%** |
| Batas tanpa Helius: pengirim pernah mengirim SOL ke siapa pun (data 11,6 jam saja) | 34,0% |

## ML-1

Kurva belajar (tes = 25% data terbaru): ketika data latihan digandakan (3.576 → 7.152 baris), perbaikan log-loss dibanding tanpa model naik dari 0,00261 → 0,00319 (XGBoost) dan 0,00289 → 0,00311 (model kita); AUC 0,889 → 0,923. **Masih terus naik**, jadi ML-1 dibatasi jumlah data, bukan modelnya.

## ML-2 (849 baris)

- Rata-rata +15,5%, median −1,9%, simpangan baku 85,5%, menang 41,5%, tertinggi +875%.
- 5% coin teratas = **97,4% dari total untung**. Tanpa mereka, rata-rata hanya +0,43%.
- Indeks ekor (estimator Hill) dari kelipatan harga: α ≈ 2,8 (k = 20), 2,1 (k = 40), 2,3 (k = 80). Varians hampir tak terhingga, jadi rata-rata sangat tidak stabil.
- Galat baku rata-rata: 85,5 / √849 = 2,9 poin.
- Data yang dibutuhkan untuk membuktikan 10% pilihan teratas lebih untung δ poin: n_terpilih = (1,96 · σ / δ)².
  - δ = 10 poin → 281 terpilih → ±2.800 baris tes → **±5.600 baris** (6,6x dari sekarang).
  - δ = 20 poin → **±1.400 baris**.
- Sekarang 10% teratas dari separuh data tes hanya ±42 coin: terlalu sedikit untuk membuktikan apa pun.

## Langkah selanjutnya

1. Tambah **pengawasan pembayar** ke Algoritma 1 (pembayar coin; pengaruh terbesar, tanpa data baru).
2. Ukur untung trade cepat kita per jenis pembuat (bayar sendiri / dibayari pembayar berantai / pembuat lama).
3. Fitur ML-1: gelombang "saudara" dan pembayar (intensitas Hawkes), penyebaran lewat jaringan dari pembuat yang dikenal.
4. ML-2: target ya/tidak (naik ≥ 2x dan bisa dijual), dinilai dengan peringkat; batas jumlah data seperti di atas.

## Jurnal yang dicek

- Dataset MemeTrans / MELT, 41 ribu coin Solana dengan jejak akun berkelompok: arXiv 2602.13480.
- Pembeli awal yang terkoordinasi di 166 ribu coin: arXiv 2607.02795.
- "Rat bot" milik pembuat coin di blok pembuatan: SBFC 2025 (Sydney).
- Uji bebas kebocoran data, TabPFN untuk tabel kecil: arXiv 2603.11324.
- Prediksi rug awal di Solana (data tidak seimbang): arXiv 2608.20271.
- Proses Hawkes di kripto (order book, kedatangan blok): arXiv 2312.16190, 2203.16666. Belum ada yang memakainya untuk pembuatan coin.

# Langkah 1: wallet disatukan menjadi "orang" (13 Des 2026)

**Alat:** `tools/entity` (Rust, std saja, union-find, as-of). **Input:** `data/intel/entity/events.tsv` (transfer 11 Des, hubungan pengirim dari Helius, dan semua 36.701 coin, diurutkan waktu).

**Aturan sambungan:**
- Pembayar ↔ pembuat: selalu disambung.
- Pengirim ↔ penerima: hanya kalau pengirim mengirim ke ≤ 20 wallet berbeda (bukan exchange/bot), dan hanya menempelkan wallet yang masih sendirian ke grup. Dua grup tidak boleh digabung, karena cara itu menyambungkan 100.000+ orang asing.
- Hasil sebuah coin baru dihitung untuk orangnya 1 jam setelah coin lahir.

**Cakupan: coin 11 Des dari wallet yang belum pernah bikin coin (5.988)**

| Cara pengelompokan | Orangnya punya coin sebelumnya | Median ukuran grup | Grup terbesar |
|---|--:|--:|--:|
| Per wallet (dulu) | 0% | 1 | 1 |
| Sambungan pembayar saja | 40,8% | 2 | 202 |
| Pembayar + transfer (tempel, batas 20) | **50,1%** | 5 | 3.298 |
| Pembayar + transfer (gabung, batas 20) | 61,3% | 11 | 129.591 (ditolak: menyambungkan orang asing) |

**Apakah riwayat orang itu bisa menebak coin berikutnya?** Diukur dengan ATH ≥ 2x dari `coin_outcome` (7.126 coin punya hasil; datanya sebagian).

| Wallet baru, coin-coin orang itu sebelumnya | Jumlah coin | Naik ≥ 2x |
|---|--:|--:|
| Belum ada hasil | 1.315 | 12,5% |
| 0 coin pernah 2x | 183 | 8,2% |
| < 25% pernah 2x | 88 | 5,7% |
| ≥ 25% pernah 2x | 71 | **16,9%** |

Riwayat jelek: 7,4% (271 coin). Riwayat bagus: 16,9% (71 coin). Selisih ±9,5 poin, rentang 95% kira-kira [+0,3, +18,7]: **hampir pasti**, sampelnya kecil. Wallet lama menunjukkan pola yang sama (18–19% vs 29,6%).

**Catatan:** ATH bukan untung trade cepat kita, dan tabel hasil hanya mencakup sebagian coin.

# Langkah 2: pengawasan pembayar / orang untuk Algoritma 1 (13 Des 2026)

Coin dari wallet baru **dikenali** kalau pembuat atau pembayarnya milik orang (grup langkah 1) yang bikin coin dalam W jam terakhir. Pengenalan terjadi saat coin lahir (ShredStream menunjukkan pembuat dan pembayar), jadi cukup menyimpan peta wallet → orang di RAM untuk bisa beli di blok 0.

**Coin 11 Des dari wallet yang belum pernah bikin coin (5.988)**

| W (orang aktif dalam) | Jalur A: transfer dalam 6 jam | Jalur P: pengawasan orang | **A atau P** |
|---|--:|--:|--:|
| 1 jam | 24,8% | 40,5% | 60,1% |
| **6 jam** | 24,8% | 46,4% | **64,9%** |
| 24 jam | 24,8% | 46,8% | 65,2% |
| semua | 24,8% | 50,1% | 68,3% |

**Per jenis (W = 6 jam):**
- dibayari wallet lain: 0,2% → **78,3%**;
- bayar sendiri: 45,9% → 53,3%.

**Daftar pengawasan** (per jam, 11 Des, semua orang):
- W = 1 jam: ±383 orang di daftar, 27,1% dari mereka bikin coin dalam 1 jam berikutnya.
- W = 6 jam: ±1.724 orang, 8,4%.

Ini baru aturan sederhana. Model bisa mengurutkan daftar ini (model creator dikenal mencapai 91% di p ≥ 0,5).

**Kebutuhan live:**
- Jalur A dan sambungan "tempel" butuh data transfer.
- Sambungan pembayar hanya butuh data coin lahir (pembuat + pembayar). Jadi jalur P bisa jalan hanya dengan data coin lahir (40,8% dengan sambungan pembayar saja).

# Langkah 3: rapor dev per orang, seperti GMGN (13 Des 2026)

`tools/entity` sekarang juga membaca kejadian migrasi (`CompleteEvent`: 378 coin, 278 di antaranya lahir di data kita). Untuk setiap coin lahir, dihitung rapor dev **sebelum** coin itu (as-of), per orang dan per wallet: jumlah coin, jumlah migrasi, jumlah coin yang sudah ada hasilnya, jumlah yang naik 2x. Hasil: `data/intel/entity/dev_report.tsv`.

**Apakah rapor dev bisa menebak coin berikutnya?** (semua 36.701 coin)

| Rapor dev sebelum coin ini | Jumlah coin | Migrasi | ATH ≥ 2x (yang ada datanya) |
|---|--:|--:|--:|
| Semua coin | 36.701 | 0,76% | 21,9% |
| Coin pertama orang itu | 7.129 | 1,44% | 12,5% |
| 1–4 coin, 0 migrasi | 6.831 | 0,66% | 20,7% |
| 5–49 coin, 0 migrasi | 14.072 | 0,39% | 21,5% |
| 50+ coin, 0 migrasi | 5.576 | **0,22%** | 25,1% |
| Migrasi < 5% dari coin-nya | 2.555 | 0,98% | 28,3% |
| **Migrasi ≥ 5% dari coin-nya** | 538 | **7,06%** (rentang 95% kira-kira 4,9–9,2) | 27,8% |

Dev yang dulu migrasi ≥ 5%: coin berikutnya migrasi 7,06%, sekitar 9x rata-rata dan 32x dev "pabrik" (50+ coin tanpa migrasi). Riwayat migrasi yang hanya terlihat lewat "orang" (bukan wallet): 482 coin, 2,7% migrasi.

**Cocok dengan GMGN:** orang `bwamJz…` (pembayar untuk 201 wallet pembuat baru) adalah dev yang di GMGN tampil sebagai `bwam…fSXa`, dengan 198.828 token dan 1,12% migrasi. Di data 24 jam kita: 283 coin, 0,35% migrasi. GMGN juga menganggap pembayar sebagai dev.

**Catatan:** label migrasi di akhir setiap potongan rekaman bisa terlewat (coin migrasi setelah rekaman berhenti). Grup tempel berisi 3.298 wallet mungkin mencampur beberapa orang.

# Langkah 4: semua 8,27 juta trade diproses + antrean Algoritma 2 (13 Des 2026)

**Hasil per coin** (`tools/entity/coin_results.sql` → `data/intel/entity/coin_results.tsv`). Semua 36.701 coin dihitung dari setiap trade curve, selesai dalam 8 detik.

Isinya: harga beli blok 0, ATH, ATH yang bisa dijual (likuiditas ≥ 1 SOL), harga terakhir, kapan dev pertama jual, migrasi, dan berapa lama coin itu diamati.

| Kelas | Coin | % |
|---|--:|--:|
| flat (tidak ke mana-mana) | 14.710 | 40,1% |
| unknown (diamati < 1 jam, tidak bisa dinilai) | 8.077 | 22,0% |
| no_trades | 5.723 | 15,6% |
| rug (dev jual < 5 menit, harga < 0,5x) | 4.363 | 11,9% |
| moon (ATH bisa dijual ≥ 2x) | 2.752 | 7,5% |
| dead | 798 | 2,2% |
| migrated | 278 | 0,8% |

**Rapor dev dengan hasil lengkap** (22.901 coin dengan hasil jelas; hasil dihitung 1 jam setelah lahir):

| Rapor dev sebelum coin ini | Coin | Berikutnya bagus (moon/migrasi) | Berikutnya rug | Berikutnya migrasi |
|---|--:|--:|--:|--:|
| Dev belum punya hasil | 12.137 | 12,7% | 14,0% | 1,33% |
| Dev sering rug (≥ 50%) | 1.625 | 16,5% | **45,0%** | 0,80% |
| Dev 0 coin bagus | 3.961 | **7,4%** | 10,4% | 0,48% |
| Dev ada yang bagus | 3.656 | 15,7% | 28,1% | 1,09% |
| **Dev bagus ≥ 30%** | 1.522 | **23,5%** | 32,5% | **2,96%** |

Wallet baru saja: dev bagus ≥ 30% → 26,0% bagus (223 coin), dev 0 bagus → 11,7% (737 coin).

**Antrean Algoritma 2: 501.409 pengirim** (`data/intel/entity/sender_report.tsv`)

| Status | Semua | ML-1 p ≥ 0,02 |
|---|--:|--:|
| Selesai tanpa Helius (punya coin pembuat di data kita) | 1.371 | 363 |
| Selesai oleh Helius sebelumnya | 1.559 | 1.028 |
| HUB (exchange/bot, > 20 penerima) | 1.044 | 278 |
| Belum ada pembuat dalam 11,6 jam kita | 497.435 | 7.645 |

**Helius (pelengkap) untuk 7.645 pengirim prioritas** (p ≥ 0,02): sedang berjalan di PC (`logs/ftrace_pc.out`), sekitar 2,4 detik dan ±16 panggilan per pengirim, perkiraan ±5 jam. Hasil ditambahkan ke `data/intel/ftrace/funder_history.tsv` dan `funder_coins.tsv`.

Perbaikan agar ftrace jalan di PC: nama kunci `HELIUS_RPC_URL_1` diterima; daftar pembuat dibaca dari Parquet (`WI_PARQUET`); DuckDB Linux dari VPS diganti versi Windows (yang Linux disimpan sebagai `tools/duckdb/duckdb_linux_vps`).

# Langkah 5: presisi tebakan "siapa bikin coin dalam 1 jam" di atas 60% (13 Des 2026)

**Data:** 48.943 transfer yang dinilai ML-1 (11 Des). Label = penerima bikin coin dalam 1 jam setelah transfer. Semua fitur dihitung **as-of** (hanya data sebelum transfer). **File:** `data/intel/entity/ml1_eval_feat3.parquet`.

| Aturan | Separuh lama | Separuh baru |
|---|--:|--:|
| ML-1 lama, p ≥ 0,5 | 33,2% (328) | 37,1% (898) |
| **A: penerima bikin coin < 10 menit lalu dan ≥ 3 coin dalam 1 jam terakhir** | **81,5%** (92) | **80,7%** (429) |
| B: < 10 menit lalu dan ≥ 2 coin dalam 1 jam terakhir | 75,0% (128) | 73,8% (539) |
| A atau ML-1 p ≥ 0,9 | 67,8% (146) | 78,3% (446) |
| Wallet baru, ML-1 p ≥ 0,5 | 8,1% (149) | 23,5% (247) |

- Aturan A stabil di kedua separuh data (±81%). Aturan A menangkap ±30% dari semua transfer yang berujung coin dalam 1 jam (1.415).
- **Wallet baru** tetap sulit, maksimal ±24%. Grup "orang" (pembayar/tempel) yang baru bikin coin < 10 menit lalu hanya menaikkan dari 0,5% ke 7,2%. Informasinya belum ada di data.
- **Catatan:** aturan A menangkap pembuat coin berantai. Coin mereka rata-rata tidak menguntungkan untuk trade cepat (lihat `known_profit.md`). Untung per kelompok harus dicek sebelum dipakai untuk beli.

# Langkah 6: algoritmanya juga dilatih, bukan hanya ML (13 Des 2026)

Setelan dipilih di **separuh data lama**, lalu dicek di **separuh data baru**.

**Algoritma 1, pengelompokan wallet → orang** (`data/intel/entity/tune/`). Ukurannya: seberapa baik riwayat orang menebak coin berikutnya dari wallet baru (log-loss dibanding tanpa model; makin negatif makin baik).

| Setelan | Lama | Baru | Grup terbesar (baru) |
|---|--:|--:|--:|
| tempel, batas 20 (dulu) | −0,00278 | −0,00612 | 2.447 |
| **tempel, batas 50 (dipilih)** | **−0,00624** | **−0,00906** | 2.501 |
| tempel, batas 100 | −0,00570 | −0,00988 | 2.988 |
| gabung, batas 20 | +0,00144 | −0,00589 | 128.293 (salah) |

**Algoritma 1, aturan "dev berantai aktif"** (grid: menit 2–60 × coin dalam 1 jam 1–5; syarat presisi ≥ 75% di data lama).

Dipilih: **coin terakhir < 60 menit lalu dan ≥ 3 coin dalam 1 jam terakhir**.

| | Lama | Baru |
|---|--:|--:|
| Presisi | 82,8% | 76,0% |
| Tertangkap | 106 | 455 dari 1.031 (44%) |

Aturan lama (< 10 menit) menangkap 30%.

**Dari mana tebakan meleset (dulu ML-1 p ≥ 0,5):**

| Kelompok | Presisi lama | Presisi baru |
|---|--:|--:|
| Dev berantai aktif (aturan) | 86,4% | 75,8% |
| Wallet lama, tidak aktif | 38,3% | 25,2% |
| Wallet baru | 8,1% | 23,5% |

**Sistem gabungan** (aturan atau ML-1 p ≥ 0,9):

| | Lama | Baru |
|---|--:|--:|
| Presisi | 70,3% | 74,3% |
| Recall | 32% | 44% |
