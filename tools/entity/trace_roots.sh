#!/usr/bin/env bash
# Algorithm 2, chained first-funder trace (owner 14 Dec 2026): who first put SOL into a wallet, then who funded
# that funder, and so on, up to the main dev wallet. Bulk and free: CryptoHouse public SQL, no account.
#
# One backward sweep over time: each 30-min window asks for every pending wallet at once
# ("balance went from 0 to > 0 in this window"), in chunks of 3,000 wallets (query size limit).
# A funder found in a window becomes pending with its own "before" time, so older windows find its funder too:
# every hop in one sweep.
#
# Usage (from wallet_intel/): tools/entity/trace_roots.sh SEEDS "END UTC" "START UTC"
#   SEEDS = TSV: wallet <tab> before_ms   (find funding strictly before this time)
# Output: data/intel/roots/edges.tsv = child, signature, ms, funder, balance_after (lamports, as the service stores it), hop
# A chain stops at: hop 8; a funder that funded > HUB_LIMIT traced wallets (exchange / bot); or no funding inside
# the swept period (an old wallet with its own history = the main wallet). Resumable (sweep_at.txt).
set -u
URL="https://crypto-clickhouse.clickhouse.com/?user=crypto"
DIR="data/intel/roots"; LOG="logs/trace_roots.log"
MAX_HOP=8; HUB_LIMIT=30; STEP=1800; CHUNK=3000
# a wallet not funded within LOOKBACK before its use is an old wallet with its own history = a main wallet
LOOKBACK_MS=$((3 * 86400 * 1000))
mkdir -p "$DIR" logs
seeds=$1; t_end=$(date -u -d "$2" +%s); t_start=$(date -u -d "$3" +%s)
pend="$DIR/pending.tsv"; edges="$DIR/edges.tsv"; state="$DIR/sweep_at.txt"
[ -f "$pend" ] || awk -F'\t' '{ if (!($1 in s) || $2 > s[$1]) s[$1]=$2 } END { for (w in s) print w"\t"s[w]"\t0" }' "$seeds" > "$pend"
touch "$edges"
t=$(cat "$state" 2>/dev/null || echo "$t_end")
while [ "$t" -gt "$t_start" ]; do
  w0=$((t - STEP)); a=$(date -u -d "@$w0" '+%Y-%m-%d %H:%M:%S'); b=$(date -u -d "@$t" '+%Y-%m-%d %H:%M:%S')
  awk -F'\t' -v ws=$((w0 * 1000)) -v lb=$LOOKBACK_MS 'FILENAME==ARGV[1] {done[$1]=1; next} !($1 in done) && $2 > ws && $2 - ws <= lb {print $1}' "$edges" "$pend" > "$DIR/todo.txt"
  : > "$DIR/win.tsv"; failed=0
  if [ -s "$DIR/todo.txt" ]; then
    split -l $CHUNK -d "$DIR/todo.txt" "$DIR/chunk_"
    for c in "$DIR"/chunk_*; do
      list=$(sed "s/.*/'&'/" "$c" | paste -sd,)
      q="SELECT bc.1, signature, toUnixTimestamp64Milli(block_timestamp), arrayFirst(x -> x.2 > x.3, balance_changes).1, toString(bc.3) FROM solana.transactions_non_voting ARRAY JOIN balance_changes AS bc WHERE block_timestamp >= '$a' AND block_timestamp < '$b' AND bc.1 IN ($list) AND bc.2 = 0 AND bc.3 > 0 FORMAT TSV"
      ok=0
      for try in 1 2 3 4; do
        printf '%s' "$q" | curl -s -m 150 "$URL" --data-binary @- > "$DIR/q.tmp"
        if grep -q "DB::Exception\|__exception__" "$DIR/q.tmp"; then
          echo "$(date -u +%T) error $a try $try: $(grep -o 'Code: [0-9]*[^(]*' "$DIR/q.tmp" | head -1)" >> "$LOG"; sleep $((try * 30))
        else ok=1; break; fi
      done
      [ $ok = 1 ] && cat "$DIR/q.tmp" >> "$DIR/win.tsv" || failed=1
      rm -f "$c"
    done
    # earliest funding per child in this window, with its hop
    awk -F'\t' 'FILENAME==ARGV[1] {hop[$1]=$3; next} NF>=5 { if (!($1 in bt) || $3 < bt[$1]) { best[$1]=$0; bt[$1]=$3 } } END { for (c in best) print best[c]"\t"hop[c] }' "$pend" "$DIR/win.tsv" >> "$edges"
    # new funders become pending one hop up, unless hub, max hop, or already pending
    awk -F'\t' -v maxhop=$MAX_HOP -v hub=$HUB_LIMIT '
      FILENAME==ARGV[1] { known[$1]=1; next }
      { cnt[$4]++; if ($6 + 1 <= maxhop && (!($4 in cand) || $3 < cand[$4])) { cand[$4]=$3; h[$4]=$6+1 } }
      END { for (f in cand) if (!(f in known) && cnt[f] <= hub && f != "") print f"\t"cand[f]"\t"h[f] }' "$pend" "$edges" >> "$pend"
  fi
  [ $failed = 1 ] && echo "$(date -u +%T) PARTIAL $a (a chunk failed)" >> "$LOG"
  echo "$(date -u +%T) ok $a todo $(wc -l < "$DIR/todo.txt") found $(wc -l < "$DIR/win.tsv") | edges $(wc -l < "$edges") pending $(wc -l < "$pend")" >> "$LOG"
  t=$w0; echo "$t" > "$state"
done
echo "$(date -u +%T) SWEEP_DONE" >> "$LOG"
