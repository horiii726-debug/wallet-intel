#!/bin/bash
# Watchdog (cron every minute): checks every wallet_intel program; restarts the ones that died. Never kills anything.
cd /workspace/wallet_intel || exit 0
exec 9>/tmp/wallet_watchdog2.lock; flock -n 9 || exit 0
B=./target/release; L=logs/watchdog.log
up() { pgrep -f "$1" >/dev/null; }
start() { echo "$(date -u) $1 mati -> dinyalakan lagi" >> $L; nohup setsid bash -c "$2" >/dev/null 2>&1 </dev/null 9>&- & }
# Algoritma 1: rekaman gRPC (loop-nya restart sendiri dalam 5 detik; penjaga turun tangan kalau mati >= 2 menit)
if up "target/release/live capture"; then rm -f /tmp/wallet_cap_down
elif [ -f /tmp/wallet_cap_down ]; then rm -f /tmp/wallet_cap_down; up "run_live.sh" || up "run_capture.sh" || start "rekaman gRPC (Algoritma 1)" "./run_capture.sh"
else touch /tmp/wallet_cap_down; fi
# load into DuckDB every 10 minutes
up "target/release/duckload" || start "duckload (simpan ke DuckDB)" "$B/duckload 10 >> logs/duckload.log 2>&1"
# Algoritma 2: penelusuran riwayat lewat Helius
up "run_ftrace.sh" || start "penelusur Helius (Algoritma 2)" "./run_ftrace.sh"
# every 30 minutes: data cleaning, ML-1/ML-2 retrain + test, RAM list, accuracy, simulation
up "run_periodic.sh" || start "ML + reports every 30 minutes" "./run_periodic.sh"
