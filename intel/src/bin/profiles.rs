//! profiles — S2.3 creator profiles from stored real data (no RPC).
//!   profiles            build data/intel/profiles/creator_profiles.tsv and DuckDB table `creator_profiles`
//!   profiles check [n]  recount n random creators straight from `launches` (SQL) and compare (gate: all equal)
//! Creator = fee payer of the CREATE tx (the wallet the live sink and G3 use). Launch time = receive time.
//! Outcomes = unified L3 labels (label.rs): live-followed coins from data/intel/labels/coin_labels_L3.tsv
//! (`relabel`), history coins from ftrace funder_coins.tsv (label column; older rows: class column).
//! Rates are smoothed (k + a·p0)/(n + a) with a = 2 and p0 = the rate over all labelled coins, plus the Wilson
//! lower bound and n (spec §6.3). Serial deployer = launches in the last 24 h >= SERIAL_N (measured, see report).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::Command;

use intel::stats::{wilson, Z95};

const DUCK: &str = "tools/duckdb/duckdb.exe";
const DB: &str = "data/intel/live/intel.duckdb";
const OUT: &str = "data/intel/profiles/creator_profiles.tsv";
const A: f64 = 2.0;

fn export(sql: &str, path: &str) -> Vec<Vec<String>> {
    let q = format!("COPY ({sql}) TO '{path}' (DELIMITER '\\t', HEADER false);");
    let ok = Command::new(DUCK).args(["-no-agent", "-readonly", DB, "-c", &q]).output().is_ok_and(|o| o.status.success());
    assert!(ok, "duckdb export failed: {sql}");
    let rows = std::fs::read_to_string(path).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect()).collect();
    let _ = std::fs::remove_file(path);
    rows
}

fn launches_src() -> String {
    let has_files = std::fs::read_dir("data/intel/live/staging/launches").is_ok_and(|mut d| d.next().is_some());
    let stg = "read_csv('data/intel/live/staging/launches/*.tsv', delim='\\t', header=true, all_varchar=true, quote='', escape='', null_padding=true)";
    if has_files {
        format!("(SELECT sig, mint, fee_payer, recv_ms FROM launches UNION ALL BY NAME SELECT sig, mint, fee_payer, recv_ms FROM {stg})")
    } else {
        "launches".into()
    }
}

#[derive(Default, Clone)]
struct P {
    times: Vec<i64>,
    mints: Vec<String>,
    classes: HashMap<&'static str, u32>,
    sells: Vec<f64>,
}

fn class_of(s: &str) -> &'static str {
    match s {
        "moon" | "HEALTHY" | "GRADUATED" => "moon",
        "rug" | "RUG_LIKE" | "DEV_SELF_DUMP" => "rug",
        "quiet" | "QUIET" | "NO_TRADES" => "quiet",
        "down" | "DECLINE" => "down",
        "flat" | "FLAT" => "flat",
        _ => "open",
    }
}

const SERIAL_N: usize = 3;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("check") {
        check(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20));
        return;
    }
    let _ = std::fs::create_dir_all("data/intel/profiles");
    let now = (intel::grpc_live::now_ms() / 1000) as i64;
    let rows = export(&format!("SELECT sig, any_value(mint), any_value(fee_payer), min(TRY_CAST(recv_ms AS BIGINT)) // 1000 FROM {} GROUP BY sig", launches_src()), "data/intel/profiles/_l.tsv");
    let mut ps: HashMap<String, P> = HashMap::new();
    let mut creator_of: HashMap<String, String> = HashMap::new();
    for r in &rows {
        let (Some(m), Some(c), Some(t)) = (r.get(1), r.get(2), r.get(3).and_then(|x| x.parse::<i64>().ok())) else { continue };
        let p = ps.entry(c.clone()).or_default();
        p.times.push(t);
        p.mints.push(m.clone());
        creator_of.insert(m.clone(), c.clone());
    }
    // outcomes: L3 labels (live coins), then ftrace history coins (latest row per mint)
    let mut label: HashMap<String, (&'static str, Option<f64>)> = HashMap::new();
    for l in std::fs::read_to_string("data/intel/labels/coin_labels_L3.tsv").unwrap_or_default().lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() > 13 && f[4] == "1" {
            label.insert(f[0].to_string(), (class_of(f[2]), f[13].parse().ok()));
        }
    }
    for l in std::fs::read_to_string("data/intel/ftrace/funder_coins.tsv").unwrap_or_default().lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 12 {
            let cl = f.get(14).map_or(class_of(f[6]), |x| class_of(x));
            if cl != "open" {
                label.entry(f[2].to_string()).or_insert((cl, f[10].parse().ok()));
            }
        }
    }
    let (mut n_lab, mut n_rug, mut n_moon) = (0f64, 0f64, 0f64);
    for (m, (cl, ds)) in &label {
        let Some(c) = creator_of.get(m) else { continue };
        let p = ps.get_mut(c).unwrap();
        *p.classes.entry(cl).or_default() += 1;
        if let Some(s) = ds {
            p.sells.push(*s);
        }
        n_lab += 1.0;
        n_rug += (*cl == "rug") as u8 as f64;
        n_moon += (*cl == "moon") as u8 as f64;
    }
    let (p0_rug, p0_moon) = (if n_lab > 0.0 { n_rug / n_lab } else { 0.0 }, if n_lab > 0.0 { n_moon / n_lab } else { 0.0 });
    let mut out = String::from("creator\tlaunches\tlaunches_24h\tlaunches_7d\tfirst_s\tlast_s\tmedian_interval_s\tlabelled\tmoon\trug\tquiet\tdown\tflat\trug_rate_smoothed\trug_lb\tmoon_rate_smoothed\tmoon_lb\tdev_first_sell_med_s\tserial_deployer\tdev_first_sell_min_s\tn_sell_obs\n");
    let mut keys: Vec<String> = ps.keys().cloned().collect();
    keys.sort();
    let mut per24: Vec<usize> = Vec::new();
    for c in &keys {
        let p = ps.get_mut(c).unwrap();
        p.times.sort_unstable();
        let n24 = p.times.iter().filter(|t| **t >= now - 86_400).count();
        let n7 = p.times.iter().filter(|t| **t >= now - 7 * 86_400).count();
        per24.push(n24);
        let mut iv: Vec<i64> = p.times.windows(2).map(|w| w[1] - w[0]).collect();
        iv.sort_unstable();
        p.sells.sort_by(|a, b| a.total_cmp(b));
        let g = |k: &str| p.classes.get(k).copied().unwrap_or(0) as f64;
        let lab = g("moon") + g("rug") + g("quiet") + g("down") + g("flat");
        let sm = |k: f64, p0: f64| (k + A * p0) / (lab + A);
        let _ = writeln!(
            out,
            "{c}\t{}\t{n24}\t{n7}\t{}\t{}\t{}\t{lab}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}",
            p.times.len(),
            p.times[0],
            p.times[p.times.len() - 1],
            iv.get(iv.len() / 2).map_or("-".into(), |v| v.to_string()),
            g("moon"),
            g("rug"),
            g("quiet"),
            g("down"),
            g("flat"),
            sm(g("rug"), p0_rug),
            wilson(g("rug"), lab, Z95).0,
            sm(g("moon"), p0_moon),
            wilson(g("moon"), lab, Z95).0,
            p.sells.get(p.sells.len() / 2).map_or("-".into(), |v| format!("{v:.1}")),
            (n24 >= SERIAL_N) as u8,
            p.sells.first().map_or("-".into(), |v| format!("{v:.1}")),
            p.sells.len()
        );
    }
    std::fs::write(OUT, &out).unwrap();
    // serial-deployer threshold evidence: creators and creates by launches in the last 24 h
    let mut rep = format!("# creator profiles ({} creators, {} creates, {} labelled coins; p0 rug {p0_rug:.3}, p0 moon {p0_moon:.3})\n\n| launches in 24 h | creators | creates |\n|---|---|---|\n", ps.len(), rows.len(), n_lab);
    for (lo, hi) in [(1usize, 1usize), (2, 2), (3, 4), (5, 9), (10, 49), (50, usize::MAX)] {
        let cr = per24.iter().filter(|n| **n >= lo && **n <= hi).count();
        let cre: usize = per24.iter().filter(|n| **n >= lo && **n <= hi).sum();
        let _ = writeln!(rep, "| {lo}{} | {cr} | {cre} |", if hi == usize::MAX { "+".to_string() } else if hi == lo { String::new() } else { format!("-{hi}") });
    }
    let _ = writeln!(rep, "\nserial_deployer = launches_24h >= {SERIAL_N}.");
    let _ = std::fs::create_dir_all("reports/intel/profiles");
    std::fs::write("reports/intel/profiles/creator_profiles.md", &rep).unwrap();
    println!("{rep}");
    let p = OUT.replace('\\', "/");
    let sql = format!("CREATE OR REPLACE TABLE creator_profiles AS SELECT * FROM read_csv('{p}', delim='\\t', header=true, all_varchar=true, quote='', escape='');");
    let ok = (0..5).any(|_| {
        let r = Command::new(DUCK).args(["-no-agent", DB, "-c", &sql]).output().is_ok_and(|o| o.status.success());
        if !r {
            std::thread::sleep(std::time::Duration::from_secs(3)); // duckload busy
        }
        r
    });
    println!("written {OUT}; DuckDB table creator_profiles loaded: {ok}");
}

/// recount `n` random creators (deterministic pick) straight from SQL and compare with the profile file
fn check(n: usize) {
    let txt = std::fs::read_to_string(OUT).expect("run `profiles` first");
    let rows: Vec<Vec<&str>> = txt.lines().skip(1).map(|l| l.split('\t').collect()).collect();
    let mut rng = intel::rng::Rng::new(20261130);
    let (mut ok, mut bad) = (0, 0);
    for _ in 0..n.min(rows.len()) {
        let r = &rows[rng.below(rows.len() as u64) as usize];
        let got = export(&format!("SELECT count(*), min(t), max(t) FROM (SELECT sig, min(TRY_CAST(recv_ms AS BIGINT)) // 1000 t FROM {} WHERE fee_payer = '{}' GROUP BY sig)", launches_src(), r[0]), "data/intel/profiles/_c.tsv");
        let g = got.first().cloned().unwrap_or_default();
        let same = g.first().map(String::as_str) == Some(r[1]) && g.get(1).map(String::as_str) == Some(r[4]) && g.get(2).map(String::as_str) == Some(r[5]);
        if same {
            ok += 1;
        } else {
            bad += 1;
            println!("MISMATCH {}: profile launches {} first {} last {} vs SQL {:?}", r[0], r[1], r[4], r[5], g);
        }
    }
    println!("profiles check: {ok} equal, {bad} different (of {} random creators)", ok + bad);
}
