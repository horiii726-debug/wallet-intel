//! predeval — does the live prediction work? (owner 30 Nov; K28 fixed, file 11 R2). Measured on the live tables:
//!   A. precision: of the recipients scored p_create >= tau BEFORE any create, how many created a coin within the
//!      horizon H after their first score >= tau (launches: fee payer / creator / user), vs the base rate
//!   B. lead time: create time - FIRST score >= tau of that recipient (not the first score at any p)
//!   C. generalization: A on the later half of the data for funders never seen in the earlier half
//! Look-ahead lock (K28): only scores BEFORE the recipient's create count (a score after the create is ignored);
//! censoring: a recipient whose horizon has not closed yet (first score >= tau + H > now) is left out, per H.
//! Weights: every recipient once; a recipient seen only through the hash sample (p < sim_p_track) gets the weight of
//! its sampled row (1000 / sample_per_mille) in the base rate. Times are receive times (chain slot times are not
//! stored for ml_scores yet: K29).
//! Output reports/intel/ml/predeval.md.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::Command;

use intel::stats::{wilson, Z95};

/// one scored row of a recipient: (receive ms, p, weight, funder)
type Score = (u64, f64, f64, String);

/// K28 core for ONE recipient at threshold tau and horizon h: None = never scored >= tau before a create, or censored.
/// Some((created within h, lead ms, first time >= tau, weight, funder)).
pub fn eval_recipient(scores: &[Score], creates: &[u64], tau: f64, h: u64, now: u64) -> Option<(bool, u64, u64, f64, String)> {
    // the first create after the first score (any p): scores after it are ignored (they saw the create)
    let first_score = scores.iter().map(|s| s.0).min()?;
    let ct = creates.iter().copied().filter(|t| *t > first_score).min();
    let before: Vec<&Score> = scores.iter().filter(|s| ct.is_none_or(|c| s.0 < c)).collect();
    let hit = before.iter().filter(|s| s.1 >= tau).min_by_key(|s| s.0)?;
    let t_tau = hit.0;
    let created = ct.is_some_and(|c| c > t_tau && c <= t_tau + h);
    if !created && t_tau + h > now {
        return None; // horizon still open: censored
    }
    let w = before.iter().map(|s| s.2).fold(1.0, f64::max);
    Some((created, ct.filter(|_| created).map_or(0, |c| c - t_tau), t_tau, w, hit.3.clone()))
}

fn export(sql: &str, path: &str) -> Vec<Vec<String>> {
    let q = format!("COPY ({sql}) TO '{path}' (DELIMITER '\\t', HEADER false);");
    let o = Command::new(intel::clean::DUCK).args(["-no-agent", "-readonly", intel::clean::DB, "-c", &q]).output().expect("duckdb");
    if !o.status.success() {
        eprintln!("export failed: {}", String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or(""));
    }
    let r = std::fs::read_to_string(path).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect()).collect();
    let _ = std::fs::remove_file(path);
    r
}

fn q(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() - 1) as f64 * p).round() as usize]
}

fn main() {
    let now = intel::clean::obs_end_ms().map_or(intel::grpc_live::now_ms(), |e| e.min(intel::grpc_live::now_ms())); // censor at the end of observation
    let (Some(ms), Some(la)) = (intel::clean::src("ml_scores"), intel::clean::src("launches")) else {
        println!("predeval: not run (ml_scores / launches not available)");
        return;
    };
    let _ = std::fs::create_dir_all("data/intel/ml");
    let mut by_b: HashMap<String, Vec<Score>> = HashMap::new();
    for r in export(&format!("SELECT \"to\", TRY_CAST(recv_ms AS BIGINT), TRY_CAST(p_create AS DOUBLE), 1000.0 / TRY_CAST(coalesce(sample_per_mille, '1000') AS DOUBLE), \"from\" FROM {ms} WHERE TRY_CAST(recv_ms AS BIGINT) IS NOT NULL"), "data/intel/ml/_pe_s.tsv") {
        if r.len() < 5 {
            continue;
        }
        let (Ok(t), Ok(p)) = (r[1].parse::<u64>(), r[2].parse::<f64>()) else { continue };
        by_b.entry(r[0].clone()).or_default().push((t, p, r[3].parse().unwrap_or(1.0), r[4].clone()));
    }
    let mut cr: HashMap<String, Vec<u64>> = HashMap::new();
    for r in export(&format!("SELECT TRY_CAST(recv_ms AS BIGINT), fee_payer, creator, \"user\" FROM {la} WHERE TRY_CAST(recv_ms AS BIGINT) IS NOT NULL"), "data/intel/ml/_pe_l.tsv") {
        let Some(t) = r.first().and_then(|x| x.parse::<u64>().ok()) else { continue };
        for w in r.iter().skip(1) {
            if by_b.contains_key(w) {
                cr.entry(w.clone()).or_default().push(t);
            }
        }
    }
    let empty = Vec::new();
    let mut rep = format!("# Live prediction check (A precision, B lead time, C generalization) — run at {now}\n\nK28 rules: only scores BEFORE the recipient's create; lead time from the FIRST score >= tau; created = within horizon H after that score; recipients whose H has not closed are censored (left out). {} scored recipients.\n", by_b.len());
    for (hname, h) in [("1 h", 3_600_000u64), ("24 h", 86_400_000), ("72 h (owner horizon)", 259_200_000)] {
        // base rate: every recipient at tau 0, weighted by its sampling weight
        let base: Vec<_> = by_b.iter().filter_map(|(b, s)| eval_recipient(s, cr.get(b).unwrap_or(&empty), 0.0, h, now)).collect();
        let (bw, bk) = base.iter().fold((0.0, 0.0), |a, r| (a.0 + r.3, a.1 + r.3 * r.0 as u8 as f64));
        let br = if bw > 0.0 { bk / bw } else { f64::NAN };
        let _ = writeln!(rep, "\n## Horizon H = {hname}\n\nbase rate (all scored recipients with a closed horizon, sampling-weighted): {:.2} % of {} recipients\n\n### A. Did the predicted wallets create a coin within H?\n\n| p_create >= | recipients (closed H) | created | precision [95 % CI] | lift |\n|---|---|---|---|---|", 100.0 * br, base.len());
        let mut leads: Vec<(f64, Vec<f64>)> = Vec::new();
        for tau in [0.05, 0.1, 0.3, 0.5, 0.7] {
            let v: Vec<_> = by_b.iter().filter_map(|(b, s)| eval_recipient(s, cr.get(b).unwrap_or(&empty), tau, h, now)).collect();
            let (n, k) = (v.len() as f64, v.iter().filter(|r| r.0).count() as f64);
            let (lo, hi) = wilson(k, n, Z95);
            let _ = writeln!(rep, "| {tau} | {n:.0} | {k:.0} | {:.1} % [{:.1}-{:.1} %]{} | {:.1}x |", 100.0 * k / n.max(1.0), 100.0 * lo, 100.0 * hi, if k < 30.0 { " (too few: < 30 created)" } else { "" }, if br > 0.0 { (k / n.max(1.0)) / br } else { f64::NAN });
            leads.push((tau, v.iter().filter(|r| r.0).map(|r| r.1 as f64 / 1000.0).collect()));
        }
        let _ = writeln!(rep, "\n### B. Lead time (create - first score >= tau)\n\n| p_create >= | creators | median | p10 | p90 | >= 3 s before |\n|---|---|---|---|---|---|");
        for (tau, mut l) in leads {
            let n3 = l.iter().filter(|x| **x >= 3.0).count();
            let _ = writeln!(rep, "| {tau} | {} | {:.0} s | {:.0} s | {:.0} s | {n3} |", l.len(), q(&mut l, 0.5), q(&mut l, 0.1), q(&mut l, 0.9));
        }
        // C: later half, funders unseen in the earlier half
        let all: Vec<_> = by_b.iter().filter_map(|(b, s)| eval_recipient(s, cr.get(b).unwrap_or(&empty), 0.1, h, now)).collect();
        let (t0, t1) = all.iter().fold((u64::MAX, 0u64), |a, r| (a.0.min(r.2), a.1.max(r.2)));
        let mid = t0 / 2 + t1 / 2;
        let early: std::collections::HashSet<&str> = by_b.values().flatten().filter(|s| s.0 < mid).map(|s| s.3.as_str()).collect();
        let _ = writeln!(rep, "\n### C. Later half, funders never seen in the earlier half\n\n| p_create >= | recipients | created | precision [95 % CI] |\n|---|---|---|---|");
        for tau in [0.1, 0.3, 0.5] {
            let v: Vec<_> = by_b.iter().filter_map(|(b, s)| eval_recipient(s, cr.get(b).unwrap_or(&empty), tau, h, now)).filter(|r| r.2 >= mid && !early.contains(r.4.as_str())).collect();
            let (n, k) = (v.len() as f64, v.iter().filter(|r| r.0).count() as f64);
            let (lo, hi) = wilson(k, n, Z95);
            let _ = writeln!(rep, "| {tau} | {n:.0} | {k:.0} | {:.1} % [{:.1}-{:.1} %]{} |", 100.0 * k / n.max(1.0), 100.0 * lo, 100.0 * hi, if k < 30.0 { " (too few)" } else { "" });
        }
    }
    let _ = std::fs::create_dir_all("reports/intel/ml");
    std::fs::write("reports/intel/ml/predeval.md", &rep).unwrap();
    println!("{rep}");
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(t: u64, p: f64) -> Score {
        (t, p, 1.0, "F".into())
    }
    #[test]
    fn k28_scores_after_the_create_are_ignored_and_lead_is_from_first_hit() {
        let h = 3_600_000;
        let now = 100_000_000;
        // scored 0.02 at t=1000, 0.4 at t=5000, created at t=9000, scored 0.9 after the create (must be ignored)
        let sc = vec![s(1000, 0.02), s(5000, 0.4), s(20_000, 0.9)];
        let r = eval_recipient(&sc, &[9000], 0.3, h, now).unwrap();
        assert!(r.0);
        assert_eq!(r.1, 4000); // from the first score >= 0.3, not from t=1000
        assert!(eval_recipient(&sc, &[9000], 0.7, h, now).is_none(), "0.9 came after the create");
        // truncation: deleting everything after the create gives the same answer
        let cut: Vec<Score> = sc.iter().filter(|x| x.0 <= 9000).cloned().collect();
        assert_eq!(eval_recipient(&cut, &[9000], 0.3, h, now).map(|r| (r.0, r.1)), Some((r.0, r.1)));
        // created after the horizon -> not created; open horizon -> censored
        assert!(!eval_recipient(&[s(1000, 0.5)], &[1000 + h + 1], 0.3, h, now).unwrap().0);
        assert!(eval_recipient(&[s(now - 10, 0.5)], &[], 0.3, h, now).is_none());
    }
}
