-- Pump.fun bonding-curve completions (= the coin migrated) from the free CryptoHouse SQL (owner 14 Dec 2026).
-- CompleteEvent: anchor event tag E445A52E51CB9A1D + discriminator 5F72619CD42E9808 (vendor/pump.json); after the 16-byte
-- header: user (32), mint (32), bonding_curve (32), timestamp (i64). Checked against our gRPC migrations before use.
-- {T0} / {T1} = UTC window.
SELECT tx_signature AS sig, toUnixTimestamp64Milli(block_timestamp) AS ms,
       base58Encode(substring(base58Decode(data), 49, 32)) AS mint,
       base58Encode(substring(base58Decode(data), 17, 32)) AS user
FROM solana.instructions
WHERE block_timestamp >= '{T0}' AND block_timestamp < '{T1}'
  AND program_id = '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P'
  AND parent_index >= 0
  AND length(data) BETWEEN 195 AND 225
  AND hex(substring(base58Decode(data), 1, 16)) = 'E445A52E51CB9A1D5F72619CD42E9808'
FORMAT TSV
