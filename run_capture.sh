#!/bin/bash
# Algorithm 1 (gRPC) backup: started by the watchdog only if capture has been down >= 2 minutes. Never starts 2 captures.
cd /workspace/wallet_intel; B=./target/release
while true; do
  if ! pgrep -f "target/release/live capture" >/dev/null; then $B/live capture 720 detectfull >> logs/capture.log 2>&1; echo "$(date -u) capture restart (penjaga)" >> logs/capture.log; fi
  sleep 5
done
