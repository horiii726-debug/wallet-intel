#!/bin/bash
# Algoritma 2 lewat RPC (Helius): menunggu HELIUS_RPC_URL di .rpc.env, lalu menelusuri antrean funder_queue terus-menerus
cd /workspace/wallet_intel; B=./target/release
until grep -q "^HELIUS_RPC_URL=" .rpc.env; do sleep 60; done
echo "$(date -u) Helius terpasang, mulai ftrace" >> logs/ftrace.log
$B/ftrace index >> logs/ftrace.log 2>&1
while true; do $B/ftrace loop 5 60 >> logs/ftrace.log 2>&1; sleep 30; done
