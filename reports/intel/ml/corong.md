# Corong: transfer (Alg 1) -> riwayat pengirim (Alg 2) -> ML-1 -> ML-2 -> RAM (execcards 1797011588608)

Urutan ketat: sebuah transfer baru dinilai ML-2 dan disimpan SETELAH Algoritma 2 (riwayat Helius) selesai untuk pengirimnya.

- Helius di .rpc.env: **ada**
- pengirim yang sudah selesai ditelusuri: 1341
- pengirim baru dikirim ke antrean Algoritma 2 kali ini: 11

| tahap | jumlah |
|---|--:|
| transfer calon yang dinilai ML-1 (`ml_scores`) | 17064 |
| menunggu Algoritma 2 (riwayat Helius belum selesai) | 13174 |
| ML-2 belum lolos uji | 2775 |
| ML-1: peluang bikin coin di bawah batas | 867 |
| sudah bikin coin (kartu selesai) | 248 |
| **wallet di RAM (exec_cards)** | **0** |

- saringan RAM (Algoritma 2): tolak pengirim kalau >= 1 trade kita di coin-coin lamanya (termasuk lewat wallet induk) rata-ratanya <= -5 %; mode bayangan (belum lolos uji, tidak memblokir; akan menolak 917 transfer)
- batas ML-1 (`alg4_min_p_create`): 0.05
- ML-2: belum lolos uji (daftar kosong)
- Algoritma 4: wallet di RAM yang bikin coin = langsung BELI (tanpa analisa lagi, tanpa ML-3)
- yang tidak layak hanya disimpan di DuckDB `transfer_archive` (bahan latihan), tidak dimuat ke RAM.
- catatan evaluasi `ml_decision_log` (SEMUA keputusan, bagus dan jelek, dengan model yang memutuskan): 30589 baris, 5452 baru kali ini.
- order beli belum dikirim oleh program: `live sniper` mencatat keputusan BELI/LEWATI ke `alg4_hits`.

## Prediksi ML-2 (bayangan): SHADOW 1797010419 (lolos uji: tidak)

Peluang coin dari wallet penerima naik >= 2x, dari rapor pengirim (gRPC + Helius). **Hanya prediksi: tidak memutuskan RAM** sampai modelnya lolos uji.

- transfer yang pengirimnya selesai Algoritma 2: 3773
- ambang (dari data validasi): 1.000 -> akan masuk RAM: **0**, tidak: 3773

| peluang ML-2 | peluang ML-1 | pengirim | penerima | creator yang pernah didanai | coin mereka | coin jelek / selesai dinilai | keputusan bayangan | status sekarang |
|--:|--:|---|---|--:|--:|--:|---|---|
| 87.7 % | 1.4 % | FBfQ..Wnys | EicQ..Ch98 | 6 | 26 | 1 / 2 | tidak | ML-1: peluang bikin coin di bawah batas |
| 85.4 % | 0.4 % | 5g7y..aBWs | EDzJ..qU9E | 5 | 14 | 3 / 3 | tidak | ML-1: peluang bikin coin di bawah batas |
| 82.7 % | 6.5 % | 7mGF..RfcF | HhQB..tmBa | 13 | 40 | 1 / 2 | tidak | ML-2 belum lolos uji |
| 82.2 % | 91.7 % | is6M..r8KV | 8LjA..69fs | 4 | 289 | 35 / 36 | tidak | ML-2 belum lolos uji |
| 82.2 % | 0.4 % | is6M..r8KV | 4Rx7..EJLt | 4 | 297 | 35 / 36 | tidak | ML-1: peluang bikin coin di bawah batas |
| 82.2 % | 9.2 % | is6M..r8KV | 8ZLU..iuXm | 7 | 300 | 36 / 37 | tidak | ML-2 belum lolos uji |
| 81.8 % | 24.1 % | is6M..r8KV | BPT5..WNPF | 5 | 298 | 35 / 36 | tidak | ML-2 belum lolos uji |
| 81.5 % | 5.4 % | FBfQ..Wnys | E9w9..d68m | 12 | 38 | 1 / 2 | tidak | ML-2 belum lolos uji |
| 81.1 % | 0.0 % | 8QCV..RNn5 | HFSE..3z25 | 18 | 190 | 10 / 11 | tidak | ML-1: peluang bikin coin di bawah batas |
| 80.5 % | 1.0 % | 5g7y..aBWs | 2PgN..qmd7 | 5 | 14 | 3 / 3 | tidak | ML-1: peluang bikin coin di bawah batas |
| 80.5 % | 1.2 % | 5g7y..aBWs | 886v..hxpp | 5 | 14 | 3 / 3 | tidak | ML-1: peluang bikin coin di bawah batas |
| 80.3 % | 0.0 % | Hjuv..JqJA | D5FC..9srb | 18 | 187 | 10 / 11 | tidak | ML-1: peluang bikin coin di bawah batas |
| 80.0 % | 5.5 % | 6LY1..zkzF | 3sgR..rSDt | 11 | 53 | 1 / 2 | tidak | ML-2 belum lolos uji |
| 79.6 % | 6.0 % | 5ndL..HEPs | 53yA..inn2 | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 5.7 % | 5ndL..HEPs | C8dg..xdkY | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 6.7 % | 5ndL..HEPs | H6GW..bub8 | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 5.1 % | 5ndL..HEPs | 8jwr..zhJx | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 13.2 % | 5ndL..HEPs | 4kQ9..uEPL | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 15.3 % | 5ndL..HEPs | DUFh..gL4Z | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
| 79.6 % | 9.8 % | 5ndL..HEPs | Gnwi..wzgE | 1 | 1 | - (belum ada) | tidak | ML-2 belum lolos uji |
