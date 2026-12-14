#!/usr/bin/env bash
# Generic resumable CryptoHouse window puller (owner 14 Dec 2026, VPS).
# Usage (from wallet_intel/): tools/entity/pull_windows.sh SQL OUT_DIR LOG START END WINDOW_S
# One query per UTC window; the SQL template has {T0} / {T1}. A window splits in half on the row limit or a
# timeout; errors retry with growing waits (the service allows 120 queries per hour).
set -u
SQL=$1 OUT=$2 LOG=$3 W=$6
URL="https://crypto-clickhouse.clickhouse.com/?user=crypto"
mkdir -p "$OUT" "$(dirname "$LOG")"
start=$(date -u -d "$4" +%s); end=$(date -u -d "$5" +%s)
pull() {
  local t0=$1 len=$2 f a b
  f="$OUT/$(date -u -d "@$t0" +%Y%m%d_%H%M%S)_${len}.tsv"
  [ -f "$f" ] && return 0
  a=$(date -u -d "@$t0" "+%Y-%m-%d %H:%M:%S"); b=$(date -u -d "@$((t0 + len))" "+%Y-%m-%d %H:%M:%S")
  for try in 1 2 3 4 5 6; do
    sed "s/{T0}/$a/g; s/{T1}/$b/g" "$SQL" | curl -s -m 150 "$URL" --data-binary @- > "$f.tmp"
    if grep -q "__exception__\|DB::Exception\|Code: [0-9]" "$f.tmp"; then
      if grep -q "TOO_MANY_ROWS_OR_BYTES\|TIMEOUT_EXCEEDED" "$f.tmp" && [ "$len" -gt 300 ]; then
        rm -f "$f.tmp"; echo "$(date -u +%T) split $a ($len s)" >> "$LOG"
        pull "$t0" $((len / 2)) && pull $((t0 + len / 2)) $((len / 2)); return $?
      fi
      echo "$(date -u +%T) error $a try $try: $(grep -o "Code: [0-9]*[^(]*" "$f.tmp" | head -1)" >> "$LOG"
      sleep $((try * 60)); continue
    fi
    mv "$f.tmp" "$f"; echo "$(date -u +%T) ok $a $(wc -l < "$f") rows" >> "$LOG"; return 0
  done
  rm -f "$f.tmp"; echo "$(date -u +%T) FAILED $a" >> "$LOG"; return 1
}
t=$start
while [ "$t" -lt "$end" ]; do
  ls "$OUT"/$(date -u -d "@$t" +%Y%m%d_%H%M%S)_*.tsv >/dev/null 2>&1 || pull "$t" "$W"
  t=$((t + W))
done
echo "$(date -u +%T) PULL_DONE" >> "$LOG"
