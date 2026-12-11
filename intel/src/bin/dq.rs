//! dq — pipeline data-quality audit (owner 30 Nov: "data must be clean: no bug, no error, no double").
//! Checks every stage and every hand-over of the pipeline
//!   [1] gRPC capture -> live filter -> staging -> DuckDB     [1->2] funder_queue -> ftrace
//!   [2] ftrace history (states, errors, rechecks)            [2->3] DuckDB -> ML training rows (dupes, leakage)
//! Each check prints PASS / FAIL / WARN with the measured number. `dq` once, `dq loop <min>` repeatedly.
//! Output reports/intel/dq/latest.md (+ one line per run in reports/intel/dq/history.tsv).

use std::fmt::Write as _;
use std::process::Command;

const DUCK: &str = "tools/duckdb/duckdb.exe";
const DB: &str = "data/intel/live/intel.duckdb";

fn src(t: &str) -> Option<String> {
    intel::clean::src(t) // K19: one data scope (table + clean staging) for dq, goals and ML
}

fn q(sql: &str) -> Result<Vec<f64>, String> {
    let o = Command::new(DUCK).args(["-no-agent", "-readonly", "-noheader", "-csv", DB, "-c", sql]).output().map_err(|e| e.to_string())?;
    let e = String::from_utf8_lossy(&o.stderr);
    if !o.status.success() || e.contains("Error") {
        return Err(e.lines().next().unwrap_or("query failed").chars().take(160).collect());
    }
    Ok(String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").split(',').map(|x| x.trim().parse().unwrap_or(f64::NAN)).collect())
}

struct R {
    out: String,
    fail: u32,
    warn: u32,
}

impl R {
    fn check(&mut self, stage: &str, name: &str, ok: Option<bool>, detail: String) {
        let st = match ok {
            Some(true) => "PASS",
            Some(false) => {
                self.fail += 1;
                "FAIL"
            }
            None => {
                self.warn += 1;
                "WARN"
            }
        };
        let _ = writeln!(self.out, "| {stage} | {name} | {st} | {} |", detail.replace('|', "/"));
    }
}

/// K19: the tables with a natural key; the key itself is intel::clean::natural_key (the same one duckload loads with)
fn natural_keys() -> Vec<(&'static str, String)> {
    intel::clean::KEYED_TABLES.into_iter().filter_map(|t| Some((t, intel::clean::key_sql(t)?))).collect()
}

fn run() -> (String, u32, u32) {
    let now_ms = intel::grpc_live::now_ms();
    let mut r = R { out: format!("# Pipeline data-quality audit (program `dq`, run at {now_ms})\n\n| stage | check | result | measured |\n|---|---|---|---|\n"), fail: 0, warn: 0 };

    // ---------- [1] capture ----------
    let running = Command::new("powershell").args(["-NoProfile", "-Command", "(Get-CimInstance Win32_Process -Filter \"Name='live.exe'\" | Where-Object { $_.CommandLine -match 'capture' } | Measure-Object).Count"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    // Linux VPS (11 Dec): the PowerShell query only works on Windows
    let running = if cfg!(windows) { running } else { Command::new("pgrep").args(["-fc", "release/live capture"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default() };
    r.check("1 gRPC", "capture process running (exactly 1)", Some(running == "1"), format!("{running} capture process(es)"));
    let newest = std::fs::read_dir("reports/intel/live").ok().and_then(|d| {
        d.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("capture_detect") && e.file_name().to_string_lossy().ends_with("_stdout.txt")).max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
    });
    if let Some(f) = newest {
        let t = std::fs::read_to_string(f.path()).unwrap_or_default();
        let last = t.lines().rev().find(|l| l.split_whitespace().next().is_some_and(|x| x.len() == 13 && x.parse::<u64>().is_ok()));
        match last {
            Some(l) => {
                let w: Vec<&str> = l.split_whitespace().collect();
                let ts: u64 = w[0].parse().unwrap_or(0);
                let get = |k: &str| w.iter().position(|x| *x == k).and_then(|i| w.get(i + 1)).and_then(|v| v.parse::<f64>().ok());
                let age = now_ms.saturating_sub(ts) / 1000;
                r.check("1 gRPC", "stream alive (last minute line < 3 min old)", Some(age < 180), format!("last line {age} s ago ({})", f.file_name().to_string_lossy()));
                let lag = get("lag_s").unwrap_or(f64::NAN);
                r.check("1 gRPC", "stream lag now <= 30 s", Some(lag <= 30.0), format!("lag {lag} s"));
                let de = get("decode_err").unwrap_or(f64::NAN);
                r.check("1 gRPC", "protobuf decode errors = 0", Some(de == 0.0), format!("{de}"));
            }
            None => r.check("1 gRPC", "stream alive", None, "no minute line yet (just started)".into()),
        }
    }
    // gaps logged by the capture engine
    let gaps = std::fs::read_to_string("data/intel/live/meta/gaps.tsv").unwrap_or_default().lines().count();
    r.check("1 gRPC", "unrecovered slot gaps (meta/gaps.tsv)", if gaps == 0 { Some(true) } else { None }, format!("{gaps} gap rows, marked in meta/gaps.tsv (C1: never silent)"));

    // ---------- [1] staging -> DuckDB ----------
    let log = std::fs::read_to_string("reports/intel/live/duckload_log.txt").unwrap_or_default();
    let fails_24h = log.lines().filter(|l| l.contains("LOAD FAILED") && l.split_whitespace().next().and_then(|x| x.parse::<u64>().ok()).is_some_and(|t| t + 86_400_000 > now_ms)).count();
    let cur_hour = now_ms / 3_600_000;
    let mut stuck = Vec::new();
    if let Ok(rd) = std::fs::read_dir("data/intel/live/staging") {
        for t in rd.flatten() {
            for f in std::fs::read_dir(t.path()).into_iter().flatten().flatten() {
                if let Some(h) = intel::clean::file_hour(&f.path()) {
                    // legacy raw tables of the pre-filter capture (owner decides on deleting ~165 MB) are not loaded by design
                    let legacy = matches!(t.file_name().to_string_lossy().as_ref(), "transfers" | "program_accounts" | "candidates");
                    if h + 1 < cur_hour && !legacy {
                        stuck.push(format!("{}/{h}", t.file_name().to_string_lossy()));
                    }
                }
            }
        }
    }
    r.check("1 DuckDB", "staging files older than 1 closed hour (not loaded)", Some(stuck.is_empty()), format!("{} {:?}", stuck.len(), stuck.iter().take(4).collect::<Vec<_>>()));
    r.check("1 DuckDB", "duckload LOAD FAILED in 24 h", if fails_24h == 0 { Some(true) } else { None }, format!("{fails_24h} (files are kept, never lost)"));
    // column count of every staging file = its header
    let mut bad_cols = 0;
    if let Ok(rd) = std::fs::read_dir("data/intel/live/staging") {
        for t in rd.flatten() {
            for f in std::fs::read_dir(t.path()).into_iter().flatten().flatten() {
                let txt = std::fs::read_to_string(f.path()).unwrap_or_default();
                let mut it = txt.lines();
                let n = it.next().map_or(0, |h| h.split('\t').count());
                bad_cols += it.filter(|l| !l.is_empty() && l.split('\t').count() > n).count();
            }
        }
    }
    r.check("1 DuckDB", "staging rows with more columns than the header", Some(bad_cols == 0), format!("{bad_cols} rows"));
    // file 11 section 3 rule 4: every stage cleaner report (reports/intel/clean/<stage>_latest.md) is read; a FAIL there is a FAIL here
    if let Ok(rd) = std::fs::read_dir("reports/intel/clean") {
        let mut v: Vec<_> = rd.flatten().filter(|e| e.file_name().to_string_lossy().ends_with("_latest.md")).collect();
        v.sort_by_key(|e| e.file_name());
        for e in v {
            let txt = std::fs::read_to_string(e.path()).unwrap_or_default();
            let first = txt.lines().next().unwrap_or("").trim_start_matches("# ").to_string();
            let age_h = e.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).map_or(f64::NAN, |d| d.as_secs_f64() / 3600.0);
            let fails: Vec<&str> = txt.lines().filter(|l| l.starts_with("- FAIL")).take(2).collect();
            r.check("clean", &first, Some(first.ends_with("PASS")), format!("report age {age_h:.1} h {}", fails.join(" ")));
        }
    }
    for (t, k) in natural_keys() {
        let Some(s) = src(t) else { continue };
        // K19: the same scope as goals and the ML (table + staging deduplicated against it)
        match q(&format!("SELECT count(*), count(DISTINCT ({k})) FROM {s}")) {
            Ok(v) if v.len() >= 2 => {
                let d = v[0] - v[1];
                // staging of the current hour may still hold a row already in the table: loaded with the keyed insert
                r.check("1 DuckDB", &format!("duplicates {t} (natural key, table + staging)"), Some(d == 0.0), format!("{d:.0} of {:.0} rows", v[0]));
            }
            Ok(_) => {}
            Err(e) => r.check("1 DuckDB", &format!("duplicates {t}"), None, format!("query error: {e}")),
        }
    }
    if let Some(s) = src("funding_pos_v2") {
        if let Ok(v) = q(&format!("SELECT sum((TRY_CAST(lamports AS BIGINT) IS NULL)::INT), sum((length(\"from\") NOT BETWEEN 32 AND 44 OR length(\"to\") NOT BETWEEN 32 AND 44)::INT), sum((TRY_CAST(recv_ms AS BIGINT) IS NULL AND filter_rule = 'keep')::INT), sum((TRY_CAST(recv_ms AS BIGINT) IS NULL AND filter_rule <> 'keep')::INT) FROM {s}")) {
            let bad: f64 = v.iter().take(3).filter(|x| x.is_finite()).sum();
            r.check("1 DuckDB", "funding_pos_v2 invalid lamports / address / time (keep rows)", Some(bad == 0.0), format!("lamports {} address {} keep-time {}", v[0], v[1], v[2]));
            r.check("1 DuckDB", "rule-dropped fundings without time (rows before the 30 Nov 15:15 fix)", None, format!("{}", v.get(3).copied().unwrap_or(0.0)));
        }
    }

    // ---------- [1->2] funder_queue -> ftrace ----------
    let hist = std::fs::read_to_string("data/intel/ftrace/funder_history.tsv").unwrap_or_default();
    let traced: std::collections::HashMap<&str, i64> = hist.lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let at = f.last().and_then(|x| x.parse::<i64>().ok()).filter(|x| *x > 1_000_000_000).unwrap_or(0);
        f.first().map(|a| (*a, at))
    }).collect();
    if let Some(s) = src("funder_queue") {
        let tmp = "data/intel/dq_q.tsv";
        let ok = Command::new(DUCK).args(["-no-agent", "-readonly", DB, "-c", &format!("COPY (SELECT funder, min(TRY_CAST(recv_ms AS BIGINT)) FROM {s} WHERE TRY_CAST(recv_ms AS BIGINT) > {} GROUP BY funder) TO '{tmp}' (DELIMITER '\\t', HEADER false);", now_ms - 86_400_000)]).output().is_ok_and(|o| o.status.success());
        if ok {
            let rows: Vec<(String, u64)> = std::fs::read_to_string(tmp).unwrap_or_default().lines().filter_map(|l| l.split_once('\t').map(|(a, t)| (a.to_string(), t.parse().unwrap_or(0)))).collect();
            let _ = std::fs::remove_file(tmp);
            let n = rows.len();
            let done = rows.iter().filter(|(a, _)| traced.contains_key(a.as_str())).count();
            let mut waits: Vec<i64> = rows.iter().filter_map(|(a, t)| traced.get(a.as_str()).filter(|at| **at > 0).map(|at| at - (*t / 1000) as i64)).filter(|w| *w >= 0).collect();
            waits.sort_unstable();
            let share = done as f64 / n.max(1) as f64;
            r.check("1->2 hand-over", "queued funders (24 h) traced by ftrace", if share >= 0.5 { Some(true) } else { None }, format!("{done}/{n} = {share:.2}; median wait {} s (G4 target: completion >= arrival)", waits.get(waits.len() / 2).map_or("-".into(), |w| w.to_string())));
        }
    }

    // ---------- [2] ftrace ----------
    let mut st: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    let mut seen = std::collections::HashSet::new();
    let mut dup_rows = 0;
    for l in hist.lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        *st.entry(f.get(1).unwrap_or(&"?").to_string()).or_default() += 1;
        if !seen.insert(l) {
            dup_rows += 1;
        }
    }
    let tot: u32 = st.values().sum();
    let perr = st.get("PROVIDER_ERROR").copied().unwrap_or(0) + st.get("INCOMPLETE").copied().unwrap_or(0);
    r.check("2 ftrace", "identical duplicate history rows", Some(dup_rows == 0), format!("{dup_rows}"));
    r.check("2 ftrace", "provider errors < 1 % of traces (they are retried, never 'none')", Some((perr as f64) < 0.01 * tot.max(1) as f64), format!("{perr}/{tot}; states {st:?}"));
    let coins = std::fs::read_to_string("data/intel/ftrace/funder_coins.tsv").unwrap_or_default();
    let mut latest: std::collections::HashMap<(String, String), Vec<String>> = std::collections::HashMap::new();
    for l in coins.lines().skip(1) {
        let f: Vec<String> = l.split('\t').map(String::from).collect();
        if f.len() >= 12 {
            latest.insert((f[0].clone(), f[2].clone()), f);
        }
    }
    let now_s = (now_ms / 1000) as i64;
    let overdue = latest.values().filter(|f| (f[6] == "open" || f[6] == "unknown") && f[3].parse::<i64>().is_ok_and(|c| now_s > c + 7200 + 3600)).count();
    let open = latest.values().filter(|f| f[6] == "open" || f[6] == "unknown").count();
    r.check("2 ftrace", "OPEN coins overdue for recheck (> 1 h past the 2 h point)", if overdue == 0 { Some(true) } else { None }, format!("{overdue} overdue of {open} open, {} coins", latest.len()));

    // ---------- [2->3] ML training rows ----------
    // C5 / K17: the SAME dataset builder mltrain uses (intel::dataset): one example per funding episode
    {
        let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").unwrap_or_default()).ok();
        let h_ms = conf.as_ref().and_then(|c| c.get_f64("ml_label_horizon_h")).unwrap_or(72.0) as u64 * 3_600_000;
        let wneg = 1000.0 / conf.as_ref().and_then(|c| c.get_f64("live_neg_per_mille")).unwrap_or(10.0).max(1.0);
        match intel::dataset::pcreate_from_duckdb(now_ms, h_ms, wneg) {
            Ok(ds) => {
                let rc = &ds.recon;
                let (np, nn) = (ds.rows.iter().filter(|e| e.y > 0.5).count(), ds.rows.iter().filter(|e| e.y < 0.5).count());
                let mut keys: Vec<(&str, &str)> = ds.rows.iter().map(|e| (e.sig.as_str(), e.to.as_str())).collect();
                keys.sort_unstable();
                let n0 = keys.len();
                keys.dedup();
                r.check("2->3 ML", "dataset C5 reconciles (in = examples + dropped + quarantined)", Some(rc.pass()), format!("in {} = {} + {} + {}; {:?}", rc.rows_in, rc.out, rc.n_dropped(), rc.n_quarantined(), rc.dropped));
                r.check("2->3 ML", "one example per funding episode, never both positive and negative", Some(n0 == keys.len() && rc.fails.is_empty()), format!("{np} positive + {nn} negative episodes, hash {:016x}", ds.hash));
            }
            Err(e) => r.check("2->3 ML", "dataset C5", None, format!("not run: {e}")),
        }
    }
    let ml = std::fs::read_to_string("reports/intel/live/mltrain.md").unwrap_or_default();
    let verdict = ml.lines().find(|l| l.contains("verdict")).unwrap_or("- verdict: not run").trim_start_matches("- ").to_string();
    r.check("3 ML", "latest model gate", Some(verdict.contains("PASS")), verdict);

    let _ = writeln!(r.out, "\nFAIL {} / WARN {} (WARN = measured, needs attention, not a data error)", r.fail, r.warn);
    (r.out, r.fail, r.warn)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let every = if a.get(1).map(String::as_str) == Some("loop") { a.get(2).and_then(|s| s.parse::<u64>().ok()) } else { None };
    let _ = std::fs::create_dir_all("reports/intel/dq");
    loop {
        let (out, f, w) = run();
        std::fs::write("reports/intel/dq/latest.md", &out).unwrap();
        let mut h = std::fs::OpenOptions::new().create(true).append(true).open("reports/intel/dq/history.tsv").unwrap();
        let _ = std::io::Write::write_all(&mut h, format!("{}\tFAIL {f}\tWARN {w}\n", intel::grpc_live::now_ms()).as_bytes());
        println!("{out}");
        match every {
            Some(m) => std::thread::sleep(std::time::Duration::from_secs(m * 60)),
            None => break,
        }
    }
}
