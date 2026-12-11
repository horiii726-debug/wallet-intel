#!/bin/bash
# The whole system: nohup setsid ./run_live.sh &   (from /workspace/wallet_intel)
cd /workspace/wallet_intel; mkdir -p logs reports/intel/live; B=./target/release
( while true; do $B/live capture 720 detectfull >> logs/capture.log 2>&1; echo "$(date -u) capture restart" >> logs/capture.log; sleep 5; done ) &
( $B/duckload 10 >> logs/duckload.log 2>&1 ) &
./run_ftrace.sh &
exec ./run_periodic.sh
