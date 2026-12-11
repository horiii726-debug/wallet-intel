//! knowneval — honest test of the known-creator watch (`intel::known`, Algorithm 1 path B). Step T2, 1 Dec 2026.
//! Read-only on DuckDB `launches`; writes reports/intel/alg1/known_watch.md and, ONLY when every gate passes,
//! data/intel/models/known_CURRENT.tsv (table refitted on all data; the live sink reads it).
//!
//! Time split: the first 60 % of creates train the table (labels censored at the split, so nothing after it leaks in);
//! the last 40 % are the test. Capture gaps (> 10 min without any create) censor negatives (spec §12.3).
//! Gates (all must pass on the test part, primary horizon 1 h): ≥ 30 positives; Brier better than the constant
//! train-rate baseline; every k bucket with ≥ 30 test examples has |predicted − actual| ≤ 0.10.
//! Recall: a test create is warned when the same wallet's previous create (as-of) lies within the horizon and its p ≥ τ.

use intel::known::{self, Table, K_NAMES};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::Command;
use intel::types::{SLOTS_PER_10MIN, SLOT_S};

const GAP_SLOTS: u64 = SLOTS_PER_10MIN;
/// owner 12 Dec: also 1 day and 6 hours ("not 1 hour, 1 day"); the live table stays the 1 h one
const HORIZONS_S: [u64; 4] = [86_400, 21_600, 3600, 600];

/// Logistic regression on the wallet's create history (`intel::kfeat`) against the bucket table, on the SAME newest
/// 40 % of creates. Installed only when its log-loss is lower with a 95 % interval below 0 (whole wallets resampled).
fn logit_gate(r: &mut String) {
    use intel::kfeat::{self, DevHist, Logit};
    const H: u64 = 3_600_000;
    let creates = kfeat::stored_creates().expect("creates");
    let times: Vec<u64> = creates.iter().map(|c| c.t_ms).collect();
    let gaps = intel::dataset::capture_gaps_ms(times.clone());
    let end = *times.last().expect("no creates");
    let mut ids: HashMap<&str, u32> = HashMap::new();
    let mut hist: Vec<DevHist> = Vec::new();
    let (mut dev, mut x, mut k) = (Vec::new(), Vec::new(), Vec::new());
    for c in &creates {
        let (d, t) = (&c.wallet, &c.t_ms);
        let n = ids.len() as u32;
        let i = *ids.entry(d.as_str()).or_insert(n);
        if hist.len() <= i as usize {
            hist.push(DevHist::default());
        }
        hist[i as usize].push_tx(*t, c.tx);
        dev.push(i);
        x.push(hist[i as usize].full());
        k.push(hist[i as usize].k);
    }
    // y: the same wallet creates again within H; None = not fully observed before `stop`
    let label = |upto: usize, stop: u64| -> Vec<Option<bool>> {
        let mut next = vec![None; upto];
        let mut last: HashMap<u32, usize> = HashMap::new();
        for i in 0..upto {
            if let Some(j) = last.insert(dev[i], i) {
                next[j] = Some(times[i]);
            }
        }
        (0..upto)
            .map(|i| match next[i] {
                Some(n) if n <= stop && n - times[i] <= H => Some(true),
                _ if times[i] + H > stop => None,
                _ if gaps.iter().any(|&(a, b)| a < times[i] + H && b > times[i]) => None,
                _ => Some(false),
            })
            .collect()
    };
    let fit = |lab: &[Option<bool>]| -> Logit {
        let idx: Vec<usize> = (0..lab.len()).filter(|&i| lab[i].is_some()).collect();
        let xs: Vec<Vec<f64>> = idx.iter().map(|&i| x[i].clone()).collect();
        let ys: Vec<bool> = idx.iter().map(|&i| lab[i].unwrap_or(false)).collect();
        Logit::fit(&xs, &ys, &vec![1.0; xs.len()], 1500)
    };
    let cut = creates.len() * 6 / 10;
    let train = label(cut, times[cut]);
    let m = fit(&train);
    // the table fitted on the same train rows
    let (mut pos, mut n) = ([0u64; 5], [0u64; 5]);
    for i in 0..cut {
        if let Some(y) = train[i] {
            let b = known::bucket(k[i]);
            n[b] += 1;
            pos[b] += y as u64;
        }
    }
    let table: [f64; 5] = std::array::from_fn(|b| (pos[b] as f64 + 1.0) / (n[b] as f64 + 2.0));
    let full = label(creates.len(), end);
    let ll = |p: f64, y: bool| -(if y { p } else { 1.0 - p }).max(1e-9).ln();
    // per wallet: (summed log-loss difference, rows), plus the two totals
    let mut per: std::collections::BTreeMap<u32, (f64, f64)> = Default::default();
    let (mut lt, mut lm, mut rows) = (0.0, 0.0, 0.0);
    for i in cut..creates.len() {
        let Some(y) = full[i] else { continue };
        let (a, b) = (ll(m.p(&x[i]), y), ll(table[known::bucket(k[i])], y));
        let e = per.entry(dev[i]).or_default();
        e.0 += a - b;
        e.1 += 1.0;
        lm += a;
        lt += b;
        rows += 1.0;
    }
    // the same calibration rule as the table: per k bucket with >= 30 test rows, |mean predicted - actual| <= 0.10
    let mut cal = [(0.0f64, 0.0f64, 0u64); 5];
    for i in cut..creates.len() {
        let Some(y) = full[i] else { continue };
        let c = &mut cal[known::bucket(k[i])];
        c.0 += m.p(&x[i]);
        c.1 += y as u8 as f64;
        c.2 += 1;
    }
    let worst = cal.iter().filter(|c| c.2 >= 30).map(|c| ((c.0 - c.1) / c.2 as f64).abs()).fold(0.0, f64::max);
    let v: Vec<(f64, f64)> = per.values().copied().collect();
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut d: Vec<f64> = (0..2000)
        .map(|_| {
            let (mut a, mut b) = (0.0, 0.0);
            for _ in 0..v.len() {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                let e = v[(s % v.len() as u64) as usize];
                a += e.0;
                b += e.1;
            }
            a / b.max(1e-12)
        })
        .collect();
    d.sort_by(|a, b| a.total_cmp(b));
    let (lm, lt) = (lm / rows, lt / rows);
    let pass = rows >= 100.0 && lm < lt && d[1949] < 0.0 && worst <= 0.10;
    let _ = writeln!(r, "## Logistic model on the wallet's create history + create-transaction facts (`intel::kfeat`), horizon 60 min\n\nSame train / test split. Test {rows:.0} rows. Log-loss: logistic {lm:.4} vs bucket table {lt:.4}; difference 95 % interval [{:+.4}, {:+.4}]; worst calibration gap per k bucket {worst:.3} (limit 0.10) → **{}**\n", d[50], d[1949], if pass { "PASS" } else { "FAIL" });
    if pass {
        let all = fit(&label(creates.len(), end));
        std::fs::create_dir_all("data/intel/models").expect("dir");
        // a tuned tree model installed by `autotune` is not replaced here
        if !matches!(kfeat::load_current(), Some((kfeat::Scorer::Tree(_), _))) {
            std::fs::write(kfeat::MODEL_PATH, kfeat::to_tsv(&all, H / 1000)).expect("write model");
        }
        let _ = writeln!(r, "Installed: {} (refitted on all data).\n", kfeat::MODEL_PATH);
    } else {
        let _ = std::fs::remove_file(kfeat::MODEL_PATH);
        r.push_str("NOT installed: the bucket table stays in use.\n");
    }
}

fn main() {
    let o = Command::new(intel::clean::DUCK)
        .args(["-no-agent", "-readonly", "-csv", "-noheader", intel::clean::DB, "-c",
            "SELECT any_value(fee_payer), min(TRY_CAST(slot AS BIGINT)) s FROM launches WHERE mint IS NOT NULL AND fee_payer IS NOT NULL GROUP BY mint HAVING s IS NOT NULL ORDER BY s"])
        .output()
        .expect("duckdb");
    assert!(o.status.success(), "duckdb: {}", String::from_utf8_lossy(&o.stderr));
    let mut ids: HashMap<String, u32> = HashMap::new();
    let mut ev: Vec<(u32, u64)> = Vec::new();
    for l in String::from_utf8_lossy(&o.stdout).lines() {
        let Some((d, s)) = l.rsplit_once(',') else { continue };
        let Ok(s) = s.trim().parse::<u64>() else { continue };
        let n = ids.len() as u32;
        ev.push((*ids.entry(d.to_string()).or_insert(n), s));
    }
    let slots: Vec<u64> = ev.iter().map(|e| e.1).collect();
    let g = known::gaps(&slots, GAP_SLOTS);
    let end = *slots.last().expect("no launches");
    let cut_i = ev.len() * 6 / 10;
    let split = ev[cut_i].1;

    let mut r = String::from("# Known-creator watch — held-out test (step T2)\n\n");
    let _ = writeln!(r, "Program `knowneval` (rules in its header). Creates {}, wallets {}, capture gaps > 10 min: {} (total {:.0} min).",
        ev.len(), ids.len(), g.len(), g.iter().map(|x| (x.1 - x.0) as f64 * SLOT_S / 60.0).sum::<f64>());
    let _ = writeln!(r, "Train = first {} creates (labels censored at the split), test = last {}.\n", cut_i, ev.len() - cut_i);

    let mut install: Option<Table> = None;
    for &h in &HORIZONS_S {
        let hs = (h as f64 / SLOT_S) as u64; // slots
        let train_lab = known::label(&ev[..cut_i], hs, split, &g);
        let t = Table::fit(&train_lab, h);
        let all_lab = known::label(&ev, hs, end, &g);
        let test: Vec<(u32, bool)> = all_lab[cut_i..].iter().filter_map(|&(k, y)| y.map(|y| (k, y))).collect();
        let n_pos = test.iter().filter(|x| x.1).count();
        let base = train_lab.iter().filter_map(|x| x.1).map(|y| y as u8 as f64).sum::<f64>() / train_lab.iter().filter(|x| x.1.is_some()).count().max(1) as f64;
        let brier = test.iter().map(|&(k, y)| (t.p(k) - y as u8 as f64).powi(2)).sum::<f64>() / test.len().max(1) as f64;
        let brier0 = test.iter().map(|&(_, y)| (base - y as u8 as f64).powi(2)).sum::<f64>() / test.len().max(1) as f64;
        let _ = writeln!(r, "## Horizon {} min\n", h / 60);
        let _ = writeln!(r, "Test: {} labelled examples ({} censored), {} positives. Brier {:.4} vs constant baseline {:.4} (train rate {:.3}).\n",
            test.len(), all_lab[cut_i..].len() - test.len(), n_pos, brier, brier0, base);
        r.push_str("| k (creates so far) | train n | predicted p | test n | test actual | |diff| |\n|---|--:|--:|--:|--:|--:|\n");
        let mut calib_ok = true;
        for (b, name) in K_NAMES.iter().enumerate() {
            let tb: Vec<bool> = test.iter().filter(|x| known::bucket(x.0) == b).map(|x| x.1).collect();
            let act = tb.iter().filter(|&&y| y).count() as f64 / tb.len().max(1) as f64;
            let d = (t.p[b] - act).abs();
            if tb.len() >= 30 && d > 0.10 {
                calib_ok = false;
            }
            let _ = writeln!(r, "| {name} | {} | {:.3} | {} | {:.3} | {:.3} |", t.n[b], t.p[b], tb.len(), act, d);
        }
        // alerts and recall at thresholds
        r.push_str("\n| τ | alerts (test) | precision | test creates warned (recall) | median lead s |\n|--:|--:|--:|--:|--:|\n");
        for tau in [0.0, 0.3, 0.5, 0.7, 0.8] {
            let al: Vec<bool> = test.iter().filter(|x| t.p(x.0) >= tau).map(|x| x.1).collect();
            let prec = al.iter().filter(|&&y| y).count() as f64 / al.len().max(1) as f64;
            let mut last: HashMap<u32, (u64, u32)> = HashMap::new();
            let (mut warned, mut lead) = (0usize, Vec::new());
            for (i, &(d, s)) in ev.iter().enumerate() {
                if i >= cut_i {
                    if let Some(&(ps, pk)) = last.get(&d) {
                        if s - ps <= hs && t.p(pk) >= tau {
                            warned += 1;
                            lead.push((s - ps) as f64 * SLOT_S);
                        }
                    }
                }
                let k = last.get(&d).map_or(0, |x| x.1) + 1;
                last.insert(d, (s, k));
            }
            lead.sort_by(|a, b| a.total_cmp(b));
            let med = lead.get(lead.len() / 2).copied().unwrap_or(f64::NAN);
            let _ = writeln!(r, "| {tau:.1} | {} | {:.3} | {} of {} = {:.1} % | {:.0} |", al.len(), prec, warned, ev.len() - cut_i, 100.0 * warned as f64 / (ev.len() - cut_i) as f64, med);
        }
        let pass = n_pos >= 30 && brier < brier0 && calib_ok;
        let _ = writeln!(r, "\nGates: positives ≥ 30 {} · Brier < baseline {} · calibration ≤ 0.10 {} → **{}**\n",
            n_pos >= 30, brier < brier0, calib_ok, if pass { "PASS" } else { "FAIL" });
        if h == 3600 && pass {
            install = Some(Table::fit(&known::label(&ev, hs, end, &g), h));
        }
    }
    r.push_str("Reference (reports/intel/alg1/recall.md): the funding path caught 11.6 % of all creates with a clean funding; ");
    r.push_str("its candidates hold about 0.25 creators per 100.\n\n");
    match &install {
        Some(t) => {
            let _ = std::fs::create_dir_all("data/intel/models");
            std::fs::write("data/intel/models/known_CURRENT.tsv", t.to_tsv()).expect("write model");
            r.push_str("Installed: data/intel/models/known_CURRENT.tsv (1 h table refitted on all data).\n");
        }
        None => r.push_str("NOT installed: the 1 h gates failed.\n"),
    }
    logit_gate(&mut r);
    let _ = std::fs::create_dir_all("reports/intel/alg1");
    std::fs::write("reports/intel/alg1/known_watch.md", &r).expect("write report");
    print!("{r}");
}
