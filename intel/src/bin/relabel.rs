//! relabel — S1 / K7: recompute the unified L3 label (label.rs) for every stored live coin from the stored
//! s3 trades (DuckDB `trades`), no RPC. Output data/intel/labels/coin_labels_L3.tsv + an FNV-1a hash of it (a rerun
//! on the same data must print the same hash). Coins without stored trades are written as `NO_STORED_TRADES`.
//! Run from wallet_intel/: relabel

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::process::Command;

const DUCK: &str = "tools/duckdb/duckdb.exe";
const DB: &str = "data/intel/live/intel.duckdb";
use intel::types::SLOT_S;

fn export(sql: &str, path: &str) -> Vec<Vec<String>> {
    let q = format!("COPY ({sql}) TO '{path}' (DELIMITER '\\t', HEADER false);");
    let ok = Command::new(DUCK).args(["-no-agent", "-readonly", DB, "-c", &q]).output().is_ok_and(|o| o.status.success());
    assert!(ok, "duckdb export failed: {sql}");
    let rows = std::fs::read_to_string(path).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect()).collect();
    let _ = std::fs::remove_file(path);
    rows
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

fn main() {
    let c = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").expect("config")).expect("config");
    let lp = intel::label::LabelParams::from_config(&c).expect("label config");
    let horizon = c.get_f64("live_watch_s").expect("live_watch_s");
    let fc = intel::live_sink::FamCfg::from_config(&c).expect("fam config");
    let _ = std::fs::create_dir_all("data/intel/labels");
    // one row per mint: create slot, dev, old FINAL classes (if a FINAL row exists)
    let coins = export(
        "SELECT mint, min(TRY_CAST(create_slot AS BIGINT)), min(dev), max(CASE WHEN event='FINAL' THEN peak_x END), max(CASE WHEN event='FINAL' THEN last_x END), max(CASE WHEN event='FINAL' THEN n_trades END), max((event='FINAL')::INT), max((event='MOON')::INT) FROM coin_outcome GROUP BY mint ORDER BY mint",
        "data/intel/labels/_coins.tsv",
    );
    let trades = export(
        "SELECT mint, TRY_CAST(slot AS BIGINT) s, TRY_CAST(tx_index AS BIGINT) i, TRY_CAST(top AS BIGINT) t, \"user\", is_buy, price_num, price_den, liq_lamports FROM trades WHERE mint IN (SELECT mint FROM coin_outcome) ORDER BY mint, s, i, t",
        "data/intel/labels/_trades.tsv",
    );
    let mut by: HashMap<&str, Vec<&Vec<String>>> = HashMap::new();
    for t in &trades {
        by.entry(t[0].as_str()).or_default().push(t);
    }
    let mut out = String::from("mint\tcreate_slot\tlabel_L3\tclass_L3\tis_mature\tn_trades\tliquid_peak_x\traw_peak_x\tlast_x\tmax_liq_sol\tlast_liq_sol\tdrained\tcrash\tdev_first_sell_s\told_final_class\tlabel_version\n");
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut changed: BTreeMap<String, u64> = BTreeMap::new();
    for row in &coins {
        let (mint, cs, dev) = (row[0].as_str(), row[1].parse::<i64>().unwrap_or(0), row[2].as_str());
        let old = if row[6] == "1" {
            let f = |s: &str| s.parse::<f64>().ok();
            let (pk, last, n) = (f(&row[3]), f(&row[4]), row[5].parse::<u32>().unwrap_or(0));
            // old live rule (classify_final + MOON event), for the comparison column only
            if row[7] == "1" || pk.is_some_and(|p| p >= fc.moon_x) {
                "moon"
            } else if last.is_some_and(|l| l <= fc.rug_last_x) {
                "rug"
            } else if n <= fc.quiet_max_trades {
                "quiet"
            } else if last.is_some_and(|l| l < fc.down_last_x) {
                "down"
            } else {
                "flat"
            }
        } else {
            "-"
        };
        let Some(ts) = by.get(mint) else {
            let _ = writeln!(out, "{mint}\t{cs}\tNO_STORED_TRADES\t-\t-\t0\t-\t-\t-\t-\t-\t-\t-\t-\t{old}\t{}", intel::label::LABEL_VERSION);
            *counts.entry("NO_STORED_TRADES".into()).or_default() += 1;
            continue;
        };
        let mut acc = intel::label::Acc::default();
        let mut last_slot = cs;
        for t in ts {
            let s: i64 = t[1].parse().unwrap_or(cs);
            let (num, den) = (t[6].parse::<f64>().unwrap_or(0.0), t[7].parse::<f64>().unwrap_or(0.0));
            if den <= 0.0 {
                continue;
            }
            let age = (s - cs) as f64 * SLOT_S;
            if age > horizon {
                continue;
            }
            last_slot = last_slot.max(s);
            let liq = t[8].parse::<f64>().map(|l| l / 1e9).unwrap_or(f64::NAN);
            acc.push(age, num / den, liq, t[4] == dev, t[5] == "true" || t[5] == "1", &lp);
        }
        // a coin is followed for the whole watch window; matured only if its FINAL row exists
        let age = if row[6] == "1" { horizon } else { (last_slot - cs) as f64 * SLOT_S };
        let o = acc.finish(false, age, horizon, &lp);
        let l = o.label.unwrap_or(intel::label::Label::Open);
        let x = |v: Option<f64>| v.map_or("-".into(), |v| format!("{v:.3}"));
        let _ = writeln!(
            out,
            "{mint}\t{cs}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{}\t{:.3}\t{}\t{old}\t{}",
            l.name(),
            l.class(),
            o.is_mature as u8,
            o.n_trades,
            x(o.peak_x),
            x(o.raw_peak_x),
            x(o.last_x),
            o.max_liq,
            o.last_liq,
            o.drained as u8,
            o.crash,
            o.dev_first_sell_s.map_or("-".into(), |v| format!("{v:.1}")),
            intel::label::LABEL_VERSION
        );
        *counts.entry(l.name().into()).or_default() += 1;
        if old != "-" && old != l.class() {
            *changed.entry(format!("{old}->{}", l.class())).or_default() += 1;
        }
    }
    std::fs::write("data/intel/labels/coin_labels_L3.tsv", &out).unwrap();
    println!("relabel: {} coins, {} stored trades, labels {:?}", coins.len(), trades.len(), counts);
    println!("old live class -> L3 class changes (matured coins): {changed:?}");
    println!("hash {:016x} data/intel/labels/coin_labels_L3.tsv", fnv(&out));
}
