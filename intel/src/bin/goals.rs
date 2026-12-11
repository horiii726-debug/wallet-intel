//! goals [out.md]: measures goals G1-G10 of docs/wallet_intel/10_MISSION_GOALS_AND_PLAN.md on the real stored
//! data (DuckDB + staging + program logs). Never estimates: a goal without data is "not measurable yet (reason)".
//! Default output reports/intel/goals/day_<yyyymmdd>.md (S10.4 daily table); S0 writes baseline.md.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::Command;

use intel::grpc_live::now_ms;
use intel::stats::{wilson, Z95};

const DUCK: &str = "tools/duckdb/duckdb.exe";
const DB: &str = "data/intel/live/intel.duckdb";

/// DuckDB source for table `t`: loaded table ∪ staging files (None if neither exists)
fn src(t: &str) -> Option<String> {
    intel::clean::src(t) // K19: one data scope (table + clean staging) for dq, goals and ML
}

/// one-row query → numbers (empty when it failed; the error text is kept for the report)
fn q(sql: &str, errs: &mut Vec<String>) -> Vec<f64> {
    match Command::new(DUCK).args(["-no-agent", "-readonly", "-noheader", "-csv", DB, "-c", sql]).output() {
        Ok(o) => {
            let out = String::from_utf8_lossy(&o.stdout);
            let e = String::from_utf8_lossy(&o.stderr);
            if !e.trim().is_empty() {
                errs.push(e.lines().next().unwrap_or("").chars().take(200).collect());
            }
            out.lines().next().map(|l| l.split(',').map(|x| x.trim().parse().unwrap_or(f64::NAN)).collect()).unwrap_or_default()
        }
        Err(e) => {
            errs.push(e.to_string());
            vec![]
        }
    }
}

fn ci(k: f64, n: f64) -> String {
    let (a, b) = wilson(k, n, Z95);
    format!("{k:.0}/{n:.0} = {:.3} [95 % CI {a:.3}, {b:.3}]", if n > 0.0 { k / n } else { 0.0 })
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    if v.is_empty() {
        return f64::NAN;
    }
    v[((v.len() - 1) as f64 * p).round() as usize]
}

/// capture logs of a day: per-minute lag values and the last sink summary line
fn capture_logs(day_prefix_ms: (u64, u64)) -> (Vec<f64>, Vec<String>, Vec<f64>) {
    let (mut lags, mut sink, mut qmax) = (Vec::new(), Vec::new(), Vec::new());
    let Ok(rd) = std::fs::read_dir("reports/intel/live") else { return (lags, sink, qmax) };
    let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("capture_detect") && n.to_string_lossy().ends_with("_stdout.txt"))).collect();
    files.sort();
    for f in files {
        let Ok(t) = std::fs::read_to_string(&f) else { continue };
        let mut in_day = false;
        for l in t.lines() {
            let mut it = l.split_whitespace();
            let Some(ts) = it.next().and_then(|x| x.parse::<u64>().ok()) else {
                if l.starts_with("- sink: ") && in_day {
                    sink.push(l.to_string());
                }
                continue;
            };
            if ts < day_prefix_ms.0 || ts >= day_prefix_ms.1 {
                continue;
            }
            in_day = true;
            let w: Vec<&str> = l.split_whitespace().collect();
            for (i, x) in w.iter().enumerate() {
                if *x == "lag_s" {
                    if let Some(v) = w.get(i + 1).and_then(|v| v.parse().ok()) {
                        lags.push(v);
                    }
                }
                if *x == "qmax" {
                    if let Some(v) = w.get(i + 1).and_then(|v| v.parse().ok()) {
                        qmax.push(v);
                    }
                }
            }
        }
    }
    (lags, sink, qmax)
}

/// "creator fundings by verdict [("above_max", 58), ...]" → map
fn verdict_counts(sink: &str) -> HashMap<String, f64> {
    let mut m = HashMap::new();
    if let Some(i) = sink.find("creator fundings by verdict [") {
        let rest = &sink[i + 29..];
        let body = &rest[..rest.find(']').unwrap_or(rest.len())];
        for part in body.split("), (") {
            let p = part.trim_matches(|c| c == '(' || c == ')');
            if let Some((k, v)) = p.split_once(", ") {
                m.insert(k.trim_matches('"').to_string(), v.trim().parse().unwrap_or(0.0));
            }
        }
    }
    m
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let now = now_ms();
    // local day = UTC+7 (owner's clock)
    let tz = 7 * 3_600_000;
    let day0 = (now + tz) / 86_400_000 * 86_400_000 - tz;
    let days = (day0 + tz) / 86_400_000;
    let (y, mo, d) = civil(days as i64);
    let out = args.get(1).cloned().unwrap_or_else(|| format!("reports/intel/goals/day_{y:04}{mo:02}{d:02}.md"));
    let _ = std::fs::create_dir_all("reports/intel/goals");
    let mut errs = Vec::new();
    let mut r = format!("# Goals G1-G10 — measured {y:04}-{mo:02}-{d:02} (run at {now}, program `goals`)\n\nAll numbers from stored real data; day = local (UTC+7) {y:04}-{mo:02}-{d:02}.\n\n| # | Metric | Now | Target | Status |\n|---|---|---|---|---|\n");
    let day_sql = format!("CAST(recv_ms AS BIGINT) >= {day0} AND CAST(recv_ms AS BIGINT) < {}", day0 + 86_400_000);

    // ---- G1 clean data
    let open = std::fs::read_to_string("data/intel/ftrace/funder_coins.tsv").map(|t| {
        // latest row per (funder, recipient, mint): a recheck appends the updated row (cleaner C3)
        let mut last: HashMap<String, Vec<String>> = HashMap::new();
        for l in t.lines().skip(1) {
            let f: Vec<String> = l.split('\t').map(String::from).collect();
            last.insert(f.iter().take(3).cloned().collect::<Vec<_>>().join("|"), f);
        }
        (last.values().filter(|f| f.get(6).is_some_and(|c| c == "open")).count(), last.len())
    });
    // K19: the same tables, keys (intel::clean::natural_key) and scope (intel::clean::src) as dq
    let dup = {
        let mut tot = 0.0;
        for t in intel::clean::KEYED_TABLES {
            if let (Some(s), Some(k)) = (src(t), intel::clean::key_sql(t)) {
                tot += q(&format!("SELECT count(*) - count(DISTINCT ({k})) FROM {s}"), &mut errs).first().copied().unwrap_or(0.0);
            }
        }
        vec![tot]
    };
    let g1 = format!(
        "OPEN history coins {}; duplicate rows (all keyed tables, natural keys, table + staging) {}; known bugs open: K2 K5 K6 K9-K15 (K1 K3 K4 K7 K8 fixed 30 Nov); rerun hash not measured",
        open.as_ref().map_or("n/a".into(), |(o, n)| format!("{o}/{n}")),
        dup.first().map_or("n/a".into(), |v| format!("{v:.0}"))
    );
    let _ = writeln!(r, "| G1 | clean data | {g1} | 0 bugs, 0 dup, 100 % OPEN rechecked | NOT MET |");

    // ---- G2 coverage of creator fundings
    let (lags, sink, qmax) = capture_logs((day0, day0 + 86_400_000));
    let mut agg: HashMap<String, f64> = HashMap::new();
    for s in &sink {
        for (k, v) in verdict_counts(s) {
            *agg.entry(k).or_default() += v;
        }
    }
    let g2 = Some(agg).filter(|m| !m.is_empty()).map(|m| {
        let tot: f64 = m.values().sum();
        let keep = m.get("keep").copied().unwrap_or(0.0) + m.get("hold").copied().unwrap_or(0.0);
        let mut parts: Vec<_> = m.iter().map(|(k, v)| format!("{k} {v:.0}")).collect();
        parts.sort();
        (keep, tot, parts.join(", "))
    });
    match &g2 {
        Some((k, n, p)) => {
            let _ = writeln!(r, "| G2 | creator fundings KEEP/HOLD (finished capture runs today, summed) | {} ({p}) | ≥ 0.70 | {} |", ci(*k, *n), if *n > 0.0 && k / n >= 0.7 { "MET (1 day)" } else { "NOT MET" });
        }
        None => {
            let _ = writeln!(r, "| G2 | creator fundings KEEP/HOLD | not measurable yet (no finished capture summary today) | ≥ 0.70 | - |");
        }
    }

    // ---- G3 creators with a profile at birth (own earlier launch in store, or a family link)
    if let (Some(la), Some(fl)) = (src("launches"), src("family_links")) {
        let v = q(
            &format!(
                "WITH l AS (SELECT DISTINCT mint, creator, CAST(slot AS BIGINT) s, CAST(recv_ms AS BIGINT) recv_ms FROM {la}),
                 d AS (SELECT * FROM l WHERE {day_sql}),
                 f AS (SELECT DISTINCT mint FROM {fl})
                 SELECT count(*), sum((EXISTS (SELECT 1 FROM l l2 WHERE l2.creator = d.creator AND l2.s < d.s) OR d.mint IN (SELECT mint FROM f))::INT),
                        sum((EXISTS (SELECT 1 FROM l l2 WHERE l2.creator = d.creator AND l2.s < d.s))::INT), sum((d.mint IN (SELECT mint FROM f))::INT) FROM d"
            ),
            &mut errs,
        );
        if v.len() >= 4 && v[0] > 0.0 {
            let _ = writeln!(r, "| G3 | CREATEs today whose creator had a profile at birth (own earlier launch in store or family link) | {} (own {:.0}, family {:.0}) | ≥ 0.60 | {} |", ci(v[1], v[0]), v[2], v[3], if v[1] / v[0] >= 0.6 { "MET (1 day)" } else { "NOT MET" });
        } else {
            let _ = writeln!(r, "| G3 | creator profiled at birth | not measurable yet (no launches today) | ≥ 0.60 | - |");
        }
    }

    // ---- G4 history keeps up: arrivals (funder_queue) vs traced (ftrace log)
    let arr = src("funder_queue").map(|s| q(&format!("SELECT count(DISTINCT funder) / greatest(1, (max(CAST(recv_ms AS BIGINT)) - min(CAST(recv_ms AS BIGINT))) / 60000.0) FROM {s} WHERE {day_sql}"), &mut errs)).unwrap_or_default();
    let traced = ftrace_rate();
    let _ = writeln!(
        r,
        "| G4 | traced funders/min vs arriving/min | traced {} vs arriving {}; oldest queue age not logged yet | traced ≥ arriving (priority items); oldest < 10 min | NOT MET |",
        traced.map_or("n/a".into(), |v| format!("{v:.1}")),
        arr.first().map_or("n/a".into(), |v| format!("{v:.1}"))
    );

    // ---- G5 WATCH real (eval logic of `live eval 60`)
    if let (Some(sc), Some(ng), Some(la)) = (src("scores"), src("transfers_neg_v2"), src("launches")) {
        let h = 3_600_000u64;
        let base = |t: &str, w: &str| {
            format!(
                "WITH l AS (SELECT CAST(recv_ms AS BIGINT) t, fee_payer, \"user\", creator FROM {la}),
                 w AS (SELECT DISTINCT \"to\" b, CAST(recv_ms AS BIGINT) t FROM {t} WHERE {w} AND CAST(recv_ms AS BIGINT) + {h} <= {now})
                 SELECT count(*), sum((EXISTS (SELECT 1 FROM l WHERE (l.fee_payer=w.b OR l.\"user\"=w.b OR l.creator=w.b) AND l.t > w.t AND l.t <= w.t + {h}))::INT) FROM w"
            )
        };
        let w = q(&base(&sc, "verdict='WATCH'"), &mut errs);
        let b = q(&base(&ng, "true"), &mut errs);
        if w.len() >= 2 && b.len() >= 2 {
            let (wl, _) = wilson(w[1], w[0], Z95);
            let (_, bu) = wilson(b[1], b[0], Z95);
            let met = wl >= 0.30 && wl >= 3.0 * (b[1] / b[0].max(1.0));
            let _ = writeln!(r, "| G5 | WATCH recipients that create ≤ 60 min (all stored days) | WATCH {}; base {} (base UB {bu:.3}) | LB ≥ 0.30 and ≥ 3 × base | {} |", ci(w[1], w[0]), ci(b[1], b[0]), if met { "MET" } else { "NOT MET" });
        }
    }

    // ---- G6 SKIP list
    let _ = writeln!(r, "| G6 | bad share of SKIP-family coins | not measurable yet (no SKIP verdict exists before S4) | LB > base UB | - |");

    // ---- G7 p_create top-100 (newest model test, from mltrain)
    let ml = std::fs::read_to_string("reports/intel/live/mltrain.md").unwrap_or_default();
    let g7 = ml.lines().find(|l| l.starts_with("- TEST")).map(|l| l.trim_start_matches("- ").to_string()).unwrap_or_else(|| "not run".into());
    let _ = writeln!(r, "| G7 | p_create precision top 100 (newest 30 % test, prior-corrected) | {} | ≥ 0.20 and beats champion | NOT MET (no champion/challenger yet) |", g7.replace('|', "/"));

    // ---- G8 p_good
    let _ = writeln!(r, "| G8 | realistic good rate of WATCH-family coins | not measurable yet (no realistic 'good' label before S8; 30 Nov peek: ATH ≥ 2x 11/205, ATH-only label) | LB > base UB (≥ 100 good coins) | - |");

    // ---- G9 lag
    if !lags.is_empty() {
        let mut l2 = lags.clone();
        let (p50, p95, mx) = (pct(&mut l2, 0.5), pct(&mut l2, 0.95), l2.last().copied().unwrap_or(f64::NAN));
        let qm = qmax.iter().copied().fold(0.0, f64::max);
        let _ = writeln!(r, "| G9 | gRPC lag (per-minute samples today) | n {} p50 {p50:.0} s, p95 {p95:.0} s, max {mx:.0} s; reader queue max {qm:.0}; RAM lookup not measured | p95 ≤ 5 s; lookup < 1 ms | {} |", lags.len(), if p95 <= 5.0 { "MET (1 day)" } else { "NOT MET" });
    }

    // ---- G10
    let _ = writeln!(r, "| G10 | best named segment precision | not measurable yet (segments defined in S9) | ≥ 0.90 with n and CI | - |");

    if !errs.is_empty() {
        let _ = writeln!(r, "\nquery errors (first 5):\n```\n{}\n```", errs.iter().take(5).cloned().collect::<Vec<_>>().join("\n"));
    }
    std::fs::write(&out, &r).unwrap();
    println!("{r}\nwritten {out}");
}

/// funders traced per minute in the newest complete-enough ftrace round ("k/200 Ns" lines of the loop log)
fn ftrace_rate() -> Option<f64> {
    let mut best: Option<(u64, f64, f64)> = None; // (file mtime order, k, secs)
    let rd = std::fs::read_dir("reports/intel/live").ok()?;
    let mut files: Vec<_> = rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("ftrace_loop")).map(|e| (e.metadata().and_then(|m| m.modified()).ok(), e.path())).collect();
    files.sort_by_key(|x| x.0);
    let (_, f) = files.last()?;
    let t = std::fs::read_to_string(f).ok()?;
    for l in t.lines() {
        let mut w = l.split_whitespace();
        let (Some(a), Some(b)) = (w.next(), w.next()) else { continue };
        let (Some((k, _)), Some(s)) = (a.split_once('/'), b.strip_suffix('s')) else { continue };
        if let (Ok(k), Ok(s)) = (k.parse::<f64>(), s.parse::<f64>()) {
            if k >= 20.0 && s > 0.0 {
                best = Some((0, k, s));
            }
        }
    }
    best.map(|(_, k, s)| k / s * 60.0)
}

/// days since 1970-01-01 → (y, m, d) (Howard Hinnant's civil_from_days)
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_788), (2026, 12, 1));
    }
    #[test]
    fn verdict_parse() {
        let m = verdict_counts(r#"- sink: x | creator fundings by verdict [("above_max", 58), ("keep", 484)] | y"#);
        assert_eq!(m["keep"], 484.0);
        assert_eq!(m["above_max"], 58.0);
    }
}
