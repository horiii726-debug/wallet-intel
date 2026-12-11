#!/bin/bash
# every 30 minutes: data cleaning + coin labels (relabel) + coin fate + ML retraining (autotune, installs only if tests pass) + RAM list + live accuracy + simulation
cd /workspace/wallet_intel; B=./target/release; n=0
while true; do
  sleep 1800; n=$((n+1))
  { echo "=== $(date -u)"; $B/clean all; $B/dq; $B/relabel; $B/cprofile; $B/exitbt > /dev/null; $B/execml > /dev/null; $B/autotune; $B/knowneval > /dev/null; $B/knownprofit > /dev/null; $B/execcards; $B/predeval; $B/simreport; } >> logs/periodic.log 2>&1
  { echo "# Status live $(date -u)"; for f in reports/intel/dq/latest.md reports/intel/ml/autotune.md reports/intel/ml/corong.md reports/intel/ml/predeval.md reports/intel/sim/sim_report.md; do [ -f $f ] && { echo; cat $f; }; done; } > reports/intel/live/LIVE_STATUS.md
done
