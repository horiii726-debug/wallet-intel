#!/bin/bash
# export every DuckDB table to zstd Parquet, split into files under 80 MB (GitHub limit is 100 MB per file)
cd /workspace/wallet_intel
D=./tools/duckdb/duckdb.exe
DB=data/intel/live/intel.duckdb
mkdir -p data_export
for t in $($D -no-agent -readonly -noheader -list $DB -c "SELECT table_name FROM duckdb_tables() ORDER BY 1"); do
  rm -rf data_export/$t
  $D -no-agent -readonly $DB -c "COPY $t TO 'data_export/$t' (FORMAT parquet, COMPRESSION zstd, FILE_SIZE_BYTES '80MB', PER_THREAD_OUTPUT false)" && echo "$t ok" || echo "$t FAILED"
done
echo EXPORT_DONE
