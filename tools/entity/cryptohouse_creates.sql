-- Pump.fun creates (mint, creator, user = payer) from the free public CryptoHouse SQL (ClickHouse + Goldsky).
-- Endpoint: https://crypto-clickhouse.clickhouse.com/?user=crypto (read-only, no account). Limits seen 13 Dec 2026:
-- 60 s per query, 10 billion rows read. One hour per query fits.
-- Source: the CreateEvent that Pump.fun emits as an inner instruction (anchor event tag E445A52E51CB9A1D +
-- event discriminator 1B72A94DDEEB6376). Layout after the 16 bytes: name, symbol, uri (u32 length + bytes each),
-- mint (32), bonding_curve (32), user (32), creator (32), timestamp (i64).
-- {T0} / {T1} = UTC window, replaced by the caller.
WITH ev AS (
  SELECT tx_signature AS sig, block_timestamp AS ts, base58Decode(data) AS d
  FROM solana.instructions
  WHERE block_timestamp >= '{T0}' AND block_timestamp < '{T1}'
    AND program_id = '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P'
    AND parent_index >= 0
    AND length(data) > 200
    AND hex(substring(base58Decode(data), 1, 16)) = 'E445A52E51CB9A1D1B72A94DDEEB6376'
),
pos AS (
  SELECT sig, ts, d,
         17 AS p1,
         p1 + 4 + reinterpretAsUInt32(substring(d, p1, 4)) AS p2,
         p2 + 4 + reinterpretAsUInt32(substring(d, p2, 4)) AS p3,
         p3 + 4 + reinterpretAsUInt32(substring(d, p3, 4)) AS p4
  FROM ev
)
SELECT sig, toUnixTimestamp64Milli(ts) AS ms,
       base58Encode(substring(d, p4, 32)) AS mint,
       base58Encode(substring(d, p4 + 64, 32)) AS user,
       base58Encode(substring(d, p4 + 96, 32)) AS creator
FROM pos
FORMAT TSV
