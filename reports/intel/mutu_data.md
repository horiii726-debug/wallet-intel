# Mutu data (laporan otomatis pipeline)

Dibuat oleh `tools/entity/target/release/pipeline.exe`. Aturan tetap, tanpa AI. Baris yang salah dikarantina di `data/intel/quarantine/` beserta alasannya; tidak ada yang dihapus.

## Penarikan data di latar belakang

- **Coin lahir (CryptoHouse):** berjalan; gagal/sebagian: 0; baris terakhir: `17:58:39 ok 2026-12-12 00:00:00 1075 creates`
- **Penelusuran dana berantai (CryptoHouse):** berjalan; gagal/sebagian: 1; baris terakhir: `17:58:32 error 2026-12-11 02:30:00 try 2: Code: 201. DB::Exception: Quota for user `crypto` for 3600s has been exceeded: queries = 145/120. Interval will end at`
- **Helius (Algoritma 2):** berjalan; gagal/sebagian: 31; baris terakhir: `3280/7372 6998s calls 30453 reqs 3093 limited 401 [helius 15284 helius2 15169] | HJCmUsYmuxTYSN1ecGc7vFe8NEZNjyzMscjUX43GfzTM	PARTIAL	445	445	8	0	0	0	0	0	0	0	0.`

## Pemeriksaan per sumber

| Sumber | Status | Baris |
|---|---|--:|
| chain_funding | bersih | 8923 |
| coin_results | bersih | 36701 |
| cryptohouse_creates | bersih | 111385 |
| grpc_launches | bersih | 36701 |
| grpc_transfers | bersih | 1240789 |
| helius_funding | bersih | 2518 |
| helius_funding | karantina: duplicate | 383 |

## Perbandingan sumber per jam (gRPC vs CryptoHouse)

- jam cocok (gRPC ≥ 90% dari CryptoHouse): 6
- jam gRPC melewatkan > 10% coin: 6
- jam gRPC mati (hanya CryptoHouse): 43

| Jam (UTC) | gRPC | CryptoHouse | Bagian gRPC |
|---|--:|--:|--:|
| 2026-12-11 09:00 | 567 | 1180 | 0.481 |
| 2026-12-11 10:00 | 1001 | 1145 | 0.874 |
| 2026-12-11 13:00 | 1514 | 1886 | 0.803 |
| 2026-12-11 14:00 | 1725 | 2406 | 0.717 |
| 2026-12-11 15:00 | 1342 | 2225 | 0.603 |
| 2026-12-11 16:00 | 1713 | 2729 | 0.628 |


## Ontology

`ontology: 587516 wallets, 409922 links used, 22644 persons with coins, 292 hubs`
