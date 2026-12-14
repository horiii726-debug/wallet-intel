-- Pump.fun trade summary per coin per window, from the free CryptoHouse SQL (TradeEvent, anchor tag + BDDB7FD34EE661EE).
-- TradeEvent bytes after the 16-byte header: mint 32, sol_amount u64, token_amount u64, is_buy u8, user 32,
-- timestamp i64, virtual_sol_reserves u64, virtual_token_reserves u64, real_sol_reserves u64, ...
-- price = virtual_sol / virtual_token (same as our gRPC price_num / price_den). One row per mint traded in the window:
-- first trade (time, price), last trade (time, price), highest price, highest price while real SOL in curve >= 1 SOL,
-- number of buys / sells, SOL bought / sold, and the wallet of the first buy (usually the creator).
-- A coin lives across windows: the rows of all windows are combined per mint afterwards.
-- {T0} / {T1} = UTC window.
WITH ev AS (
  SELECT block_timestamp AS ts, index AS ix, base58Decode(data) AS d
  FROM solana.instructions
  WHERE block_timestamp >= '{T0}' AND block_timestamp < '{T1}'
    AND program_id = '6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P'
    AND parent_index >= 0 AND length(data) > 100
    AND hex(substring(base58Decode(data), 1, 16)) = 'E445A52E51CB9A1DBDDB7FD34EE661EE'
),
t AS (
  SELECT base58Encode(substring(d, 17, 32)) AS mint,
         reinterpretAsUInt64(substring(d, 49, 8)) AS sol,
         reinterpretAsUInt8(substring(d, 65, 1)) AS is_buy,
         base58Encode(substring(d, 66, 32)) AS user,
         toUnixTimestamp64Milli(ts) * 1000 + ix AS ord,
         toUnixTimestamp64Milli(ts) AS ms,
         reinterpretAsUInt64(substring(d, 106, 8)) / greatest(reinterpretAsUInt64(substring(d, 114, 8)), 1) AS px,
         reinterpretAsUInt64(substring(d, 122, 8)) AS real_sol
  FROM ev
)
SELECT mint, min(ms) first_ms, argMin(px, ord) first_px, max(ms) last_ms, argMax(px, ord) last_px,
       max(px) max_px, maxIf(px, real_sol >= 1000000000) max_px_liq, argMax(ms, px) ath_ms,
       countIf(is_buy = 1) buys, countIf(is_buy = 0) sells, sumIf(sol, is_buy = 1) sol_in, sumIf(sol, is_buy = 0) sol_out,
       argMin(user, ord) first_buyer
FROM t GROUP BY mint
FORMAT TSV
