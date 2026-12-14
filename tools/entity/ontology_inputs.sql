-- Inputs for tools/entity ontology, read ONLY from the cleaned data (pipeline step 2-3).
-- Sources stay labelled: grpc (our capture), helius (ftrace), cryptohouse (free public SQL).
CREATE TEMP TABLE la AS SELECT * FROM 'data/intel/clean/grpc_launches.parquet';
CREATE TEMP TABLE ch AS SELECT * FROM 'data/intel/clean/cryptohouse_creates.parquet';

COPY (
  SELECT 'FUNDED' type, funder a, child b, ms, 'cryptohouse_chain' source FROM 'data/intel/clean/chain_funding.parquet'
  UNION ALL SELECT 'FUNDED', funder, recipient, ms, 'helius' FROM 'data/intel/clean/helius_funding.parquet'
  UNION ALL SELECT 'FUNDED', funder, child, ms, 'grpc_first_in' FROM 'data/intel/clean/grpc_first_funding.parquet'
  UNION ALL SELECT 'PAID_FOR', fee_payer, creator, ms, 'grpc' FROM la WHERE fee_payer <> creator
  UNION ALL SELECT 'PAID_FOR', user, creator, ms, 'cryptohouse' FROM ch WHERE user <> creator
  UNION ALL SELECT 'CREATED', creator, mint, ms, 'grpc' FROM la
  UNION ALL SELECT 'CREATED', creator, mint, ms, 'cryptohouse' FROM ch WHERE mint NOT IN (SELECT mint FROM la)
) TO 'data/intel/ontology/links.tsv' (DELIMITER '\t', HEADER false);

COPY (
  SELECT c.mint, c.creator, la.fee_payer payer, c.create_ms, c.class, coalesce(c.ath_x::VARCHAR, '-'), coalesce(c.liq_ath_x::VARCHAR, '-'), c.migrated::VARCHAR, 'grpc'
  FROM 'data/intel/clean/coin_results.parquet' c LEFT JOIN la USING (mint)
  UNION ALL
  SELECT mint, creator, user, ms, 'no_result', '-', '-', 'false', 'cryptohouse'
  FROM (SELECT DISTINCT ON (mint) * FROM ch ORDER BY mint, ms) WHERE mint NOT IN (SELECT mint FROM la)
) TO 'data/intel/ontology/coins.tsv' (DELIMITER '\t', HEADER false);
