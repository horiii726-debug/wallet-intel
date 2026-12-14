#!/bin/bash
# Stage tests on the VPS (owner 14 Dec 2026): build, data tables, then every stage's train / tune / test.
# Logs: /root/wi/logs/*.log ; reports: reports/intel/st/*.md (system folder). Safe to re-run.
set -u
W=/root/wi/system_12dec/wallet_intel
L=/root/wi/logs
mkdir -p $L
cd $W || exit 1
. $HOME/.cargo/env
D="tools/duckdb/duckdb.exe -no-agent"
log() { echo "$(date -u +%H:%M:%S) $*" | tee -a $L/run_all.log; }

log "setup: Linux DuckDB, data links"
cp -f tools/duckdb/duckdb_linux_vps tools/duckdb/duckdb.exe && chmod +x tools/duckdb/duckdb.exe
mkdir -p "C:/Users/horii/wallet_intel/data_grpc_helius_12dec"
ln -sfn /root/wi/gh/data_export "C:/Users/horii/wallet_intel/data_grpc_helius_12dec/grpc_duckdb_parquet"
ln -sfn /root/wi/data_grpc_helius_12dec/helius_ftrace "C:/Users/horii/wallet_intel/data_grpc_helius_12dec/helius_ftrace"
$D -c "SELECT 1" >/dev/null || { log "DuckDB does not run"; exit 1; }

log "build + lint + tests"
cargo clippy --release --manifest-path intel/Cargo.toml --all-targets -- -D warnings > $L/clippy_intel.log 2>&1 || { log "clippy intel FAILED"; tail -30 $L/clippy_intel.log; exit 1; }
cargo clippy --release --manifest-path tools/entity/Cargo.toml --all-targets -- -D warnings > $L/clippy_entity.log 2>&1 || { log "clippy entity FAILED"; tail -30 $L/clippy_entity.log; exit 1; }
cargo test --release --manifest-path intel/Cargo.toml > $L/test_intel.log 2>&1 || { log "tests FAILED"; grep -E "FAILED|panicked" $L/test_intel.log; exit 1; }
cargo build --release --manifest-path intel/Cargo.toml --bin wtrain --bin guard2 > $L/build.log 2>&1 && \
cargo build --release --manifest-path tools/entity/Cargo.toml >> $L/build.log 2>&1 || { log "build FAILED"; exit 1; }
WT=intel/target/release/wtrain; G2=intel/target/release/guard2; ET=tools/entity/target/release
log "tests: $(grep -h 'test result' $L/test_intel.log | awk '{p+=$4; f+=$6} END {print p" passed, "f" failed"}')"

log "data tables"
$D -c ".read tools/entity/ml1_new_wallet.sql" > $L/ml1n_table.log 2>&1 || { log "ml1n table FAILED"; exit 1; }
$D -c ".read tools/entity/guard_stream.sql" > $L/guard_stream.log 2>&1 || { log "guard stream FAILED"; exit 1; }
$D -c ".read tools/entity/ml2_bayes.sql" > $L/ml2_bayes.log 2>&1 || { log "bayes table FAILED"; exit 1; }
CUT=$($D -noheader -list -c "SELECT quantile_disc(ms, 0.5) - 3600000 FROM read_csv('data/intel/entity/ml1n_train.tsv', delim='\t', header=true)")
$ET/pagerank data/intel/entity/fund_links.tsv $CUT data/intel/entity/pagerank.tsv > $L/pagerank.log 2>&1
$D -c ".read tools/entity/ml1n_pagerank.sql" >> $L/pagerank.log 2>&1 || { log "pagerank join FAILED"; exit 1; }
mkdir -p reports/intel/st reports/intel/train/guard

log "stage 4 (ML-1 new wallets) and stage 6 (ML-2) training, side by side"
FE2=wallet_creates_prior,person_coins,person_wallets,person_results,person_good_share,person_rug_share,person_gap_min,dev_sell_med_s,dev_sell_lt60_share,ath_med,ath_best
FEB=$FE2,rug_bayes,good_bayes,rug_wilson_lo,good_wilson_lo
H1=$(head -1 data/intel/entity/ml1n_train.tsv | tr '\t' '\n' | grep -vxE 'ms|y|f' | paste -sd,)
H1NOFAC=$(echo $H1 | tr ',' '\n' | grep -vxE 's_same_amt_1h|sol_round01|sol_round1' | paste -sd,)
(
  WTRAIN_GROUP=f $WT data/intel/entity/ml1n_train.tsv 3600000 reports/intel/st/ml1n_base $H1 > $L/ml1n_base.log 2>&1
  WTRAIN_GROUP=f WTRAIN_SHUFFLE=7 $WT data/intel/entity/ml1n_train.tsv 3600000 reports/intel/st/ml1n_shuffled $H1 > $L/ml1n_shuf.log 2>&1
  WTRAIN_GROUP=f $WT data/intel/entity/ml1n_train.tsv 3600000 reports/intel/st/ml1n_no_factory $H1NOFAC > $L/ml1n_nofac.log 2>&1
  WTRAIN_GROUP=f $WT data/intel/entity/ml1n_train2.tsv 3600000 reports/intel/st/ml1n_pagerank > $L/ml1n_pr.log 2>&1
) &
(
  WTRAIN_APPLY=data/intel/entity/ml2r_rug.tsv $WT data/intel/entity/ml2r_rug.tsv 3600000 reports/intel/train/guard/pre_rug $FE2 > $L/pre_rug.log 2>&1
  WTRAIN_APPLY=data/intel/entity/ml2r_rise.tsv $WT data/intel/entity/ml2r_rise.tsv 3600000 reports/intel/train/guard/pre_rise $FE2 > $L/pre_rise.log 2>&1
  WTRAIN_APPLY=data/intel/entity/ml2r_rug_b.tsv $WT data/intel/entity/ml2r_rug_b.tsv 3600000 reports/intel/st/ml2_rug_bayes $FEB > $L/rug_b.log 2>&1
  WTRAIN_APPLY=data/intel/entity/ml2r_rise_b.tsv $WT data/intel/entity/ml2r_rise_b.tsv 3600000 reports/intel/st/ml2_rise_bayes $FEB > $L/rise_b.log 2>&1
  WTRAIN_APPLY=data/intel/entity/ml2r_rug_b.tsv $WT data/intel/entity/ml2r_rug_b.tsv 3600000 reports/intel/st/ml2_rug_base $FE2 > $L/rug_base.log 2>&1
  for m in ml2_rug_base ml2_rug_bayes; do
    $D -c "SET VARIABLE scores = 'reports/intel/st/$m.apply.tsv'; .read tools/entity/ml2_selective.sql" > reports/intel/st/${m}_selective.md 2>&1
  done
) &
wait
log "stage 9 (position guard): base, then A/B with input groups switched off"
$G2 > $L/guard2_base.log 2>&1
GUARD2_DROP=kal_ GUARD2_TAG=no_kalman $G2 > $L/guard2_nokal.log 2>&1 &
GUARD2_DROP=h_,vs_dev_,s_to_dev GUARD2_TAG=no_dev_history $G2 > $L/guard2_nodev.log 2>&1 &
GUARD2_DROP=hawkes,buy_int,sell_int GUARD2_TAG=no_hawkes $G2 > $L/guard2_nohawkes.log 2>&1 &
GUARD2_DROP=pre_ GUARD2_TAG=no_prelaunch $G2 > $L/guard2_nopre.log 2>&1 &
wait
log "stage 10: market-change alarm + data completeness (kill switch)"
$D -c "COPY (SELECT (create_ms // 3600000) * 3600000 hour_ms, count(*) coins, sum((class IN ('moon','migrated'))::INT) rise, sum((class = 'rug')::INT) rug FROM 'data/intel/clean/coin_results.parquet' WHERE class IN ('moon','migrated','rug','dead','flat') GROUP BY 1 ORDER BY 1) TO 'data/intel/entity/hourly_outcomes.tsv' (DELIMITER '\t', HEADER true)" > $L/cusum.log 2>&1
$ET/cusum data/intel/entity/hourly_outcomes.tsv reports/intel/st/cusum.md >> $L/cusum.log 2>&1
$D -c ".mode markdown" -c "SELECT * FROM read_csv('data/intel/clean/dq_hours.tsv', delim='\t', header=true) LIMIT 1" > reports/intel/st/dq_hours_head.md 2>&1
log "DONE"
