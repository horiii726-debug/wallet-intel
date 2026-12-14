#!/usr/bin/env bash
# Pull Pump.fun creates from the free public CryptoHouse SQL, one small UTC window per query.
# Usage (from wallet_intel/): tools/entity/pull_creates.sh "2026-12-04 09:00:00" "2026-12-12 00:00:00"
# Output: data/intel/cryptohouse/creates/<start>.tsv (sig, ms, mint, user, creator). Kept apart from gRPC and Helius data.
# Resumable: a window whose file exists and has no error marker is skipped.
# Service limits seen 13 Dec 2026: 60 s per query, 2,000 result rows, 10 billion rows read.
set -u
URL="https://crypto-clickhouse.clickhouse.com/?user=crypto"
SQL="tools/entity/cryptohouse_creates.sql"
OUT="data/intel/cryptohouse/creates"
LOG="logs/pull_creates.log"
mkdir -p "$OUT" logs
start=$(date -u -d "$1" +%s)
end=$(date -u -d "$2" +%s)

pull() { # $1 = window start (epoch s), $2 = length (s); splits in half on a row-limit or timeout error
  local t0=$1 len=$2
  local f="$OUT/$(date -u -d "@$t0" +%Y%m%d_%H%M%S)_${len}.tsv"
  local a b
  a=$(date -u -d "@$t0" '+%Y-%m-%d %H:%M:%S')
  b=$(date -u -d "@$((t0 + len))" '+%Y-%m-%d %H:%M:%S')
  for try in 1 2 3 4; do
    sed "s/{T0}/$a/g; s/{T1}/$b/g" "$SQL" | curl -s -m 150 "$URL" --data-binary @- > "$f.tmp"
    if grep -q "__exception__\|DB::Exception" "$f.tmp"; then
      if grep -q "TOO_MANY_ROWS_OR_BYTES\|TIMEOUT_EXCEEDED" "$f.tmp" && [ "$len" -gt 300 ]; then
        rm -f "$f.tmp"
        echo "$(date -u +%T) split $a ($len s)" >> "$LOG"
        pull "$t0" $((len / 2)) && pull $((t0 + len / 2)) $((len / 2))
        return $?
      fi
      echo "$(date -u +%T) error $a try $try: $(grep -o 'Code: [0-9]*[^(]*' "$f.tmp" | head -1)" >> "$LOG"
      sleep $((try * 30))
      continue
    fi
    mv "$f.tmp" "$f"
    echo "$(date -u +%T) ok $a $(wc -l < "$f") creates" >> "$LOG"
    return 0
  done
  rm -f "$f.tmp"
  echo "$(date -u +%T) FAILED $a" >> "$LOG"
  return 1
}

t=$start
while [ "$t" -lt "$end" ]; do
  done_file=$(ls "$OUT"/$(date -u -d "@$t" +%Y%m%d_%H%M%S)_*.tsv 2>/dev/null | head -1)
  if [ -z "$done_file" ]; then
    pull "$t" 1800
  fi
  t=$((t + 1800))
done
echo "$(date -u +%T) PULL_DONE" >> "$LOG"
