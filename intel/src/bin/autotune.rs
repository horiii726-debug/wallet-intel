//! autotune: the system trains, tunes, checks and installs its own predictors. Nothing is picked by hand.
//! For each task: time split; every setting is compared on a validation slice inside TRAIN; the winner is judged once
//! on the newest data against the installed model (or the base rate), with a shuffled-label leak check and three
//! walk-forward blocks. A model is installed only when every gate passes. Rerun it whenever there is more data.
//!
//! 11 Dec (owner): everything starts from a transfer A -> B.
//!   ML-1 (Algorithm 1): will B create a coin, with NO 60 minute limit. The horizon target is `ml1_horizon_s` in
//!        config/intel.toml; the longest horizon the recorded data can check is used until the target is reachable.
//!   ML-2 (Algorithm 2): given A's record (`netfeat::report`), will B's coin rise >= 2x? Picks who goes into RAM.
//!   ML-3 (Algorithm 4): ML-2's inputs + what the create transaction shows: BUY or not. Its threshold is chosen on
//!        simulated profit, and it is installed only when the simulated profit on the newest data is above 0.
#![allow(clippy::needless_range_loop, clippy::type_complexity, clippy::too_many_arguments)]

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use intel::alg4::{self, TreeModel};
use intel::gbdt::{Gbdt, Params};
use intel::kfeat::Logit;

/// round-trip cost assumed in the profit simulation (fees + slippage)
const COST: f64 = 0.02;
/// gap left out before each ML-1 split (purging)
const PURGE_MS: u64 = 3_600_000;

#[derive(Clone)]
struct Set { x: Vec<Vec<f64>>, y: Vec<bool>, w: Vec<f64>, fw: Vec<f64>, who: Vec<String>, t: Vec<u64>, train: Vec<usize>, fit: Vec<usize>, val: Vec<usize>, test: Vec<usize>, fin: Vec<usize>, shift: f64, h_ms: u64, trees_only: bool, calib: bool }

#[derive(Clone, Copy)]
enum Cfg { Logistic(usize), Tree(usize, usize, f64, f64, f64) }

impl Cfg {
    fn name(&self) -> String {
        match self {
            Cfg::Logistic(i) => format!("logistik {i} langkah"),
            Cfg::Tree(d, r, lr, h, l) => format!("pohon depth {d}, {r} pohon, lr {lr}, min_leaf {h}, lambda {l}"),
        }
    }
}

enum Fit { L(Logit), T(Gbdt) }

fn fit(s: &Set, c: Cfg, idx: &[usize], y: Option<&[bool]>) -> Fit {
    let x: Vec<Vec<f64>> = idx.iter().map(|&i| s.x[i].clone()).collect();
    let y: Vec<bool> = y.map_or_else(|| idx.iter().map(|&i| s.y[i]).collect(), <[bool]>::to_vec);
    let w: Vec<f64> = idx.iter().map(|&i| s.fw[i]).collect();
    match c {
        Cfg::Logistic(iters) => Fit::L(Logit::fit(&x, &y, &w, iters)),
        Cfg::Tree(depth, rounds, lr, min_leaf_hess, lambda) => Fit::T(Gbdt::fit(&x, &y, &w, &Params { rounds, depth, lr, min_leaf_hess, lambda, n_thresholds: 24 })),
    }
}
fn unshift(p: f64, sh: f64) -> f64 {
    if sh == 0.0 { return p; }
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    1.0 / (1.0 + (-((p / (1.0 - p)).ln() - sh)).exp())
}
/// owner 11 Dec: Platt calibration fitted on the validation slice (model trained on the fit slice only). The ML-1
/// trees ranked better than the installed model but their probabilities were far off; (a, b) maps
/// logit p -> a * logit p + b, stored in the model file so the live capture applies the same mapping.
fn platt(s: &Set, idx: &[usize], p: &[f64]) -> (f64, f64) {
    let z: Vec<f64> = p.iter().map(|&p| { let p = p.clamp(1e-9, 1.0 - 1e-9); (p / (1.0 - p)).ln() }).collect();
    let (mut a, mut b) = (1.0f64, 0.0f64);
    for _ in 0..100 {
        let (mut ga, mut gb, mut haa, mut hab, mut hbb) = (0.0, 0.0, 1e-9, 0.0, 1e-9);
        for (k, &i) in idx.iter().enumerate() {
            let q = 1.0 / (1.0 + (-(a * z[k] + b)).exp());
            let e = s.w[i] * (q - f64::from(u8::from(s.y[i])));
            let h = s.w[i] * q * (1.0 - q);
            ga += e * z[k];
            gb += e;
            haa += h * z[k] * z[k];
            hab += h * z[k];
            hbb += h;
        }
        let det = haa * hbb - hab * hab;
        if det.abs() < 1e-18 {
            break;
        }
        let (da, db) = ((hbb * ga - hab * gb) / det, (haa * gb - hab * ga) / det);
        a -= da;
        b -= db;
        if da.abs() + db.abs() < 1e-10 {
            break;
        }
    }
    if a.is_finite() && b.is_finite() { (a, b) } else { (1.0, 0.0) }
}
fn calibrate(p: f64, c: (f64, f64)) -> f64 {
    intel::pcreate::calibrate(p, c)
}
fn score(s: &Set, m: &Fit, idx: &[usize]) -> Vec<f64> {
    idx.iter().map(|&i| unshift(match m { Fit::L(m) => m.p(&s.x[i]), Fit::T(m) => m.predict(&s.x[i]) }, s.shift)).collect()
}
fn loss(p: f64, y: bool) -> f64 {
    -(if y { p } else { 1.0 - p }).clamp(1e-9, 1.0).ln()
}
fn logloss(s: &Set, idx: &[usize], p: &[f64]) -> f64 {
    idx.iter().zip(p).map(|(&i, &p)| s.w[i] * loss(p, s.y[i])).sum::<f64>() / idx.iter().map(|&i| s.w[i]).sum::<f64>().max(1e-12)
}
/// (AUC, average precision), weighted
fn ranks(s: &Set, idx: &[usize], p: &[f64]) -> (f64, f64) {
    let mut o: Vec<usize> = (0..p.len()).collect();
    o.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
    let (mut tp, mut fp, mut auc, mut ap, mut i) = (0.0, 0.0, 0.0, 0.0, 0);
    while i < o.len() {
        let (mut dt, mut df, v) = (0.0, 0.0, p[o[i]]);
        while i < o.len() && p[o[i]] == v {
            let r = idx[o[i]];
            if s.y[r] { dt += s.w[r] } else { df += s.w[r] }
            i += 1;
        }
        auc += df * (tp + dt / 2.0);
        tp += dt;
        fp += df;
        ap += dt * tp / (tp + fp);
    }
    (auc / (tp * fp).max(1e-12), ap / tp.max(1e-12))
}
fn xorshift(r: &mut u64) -> u64 {
    *r ^= *r << 13;
    *r ^= *r >> 7;
    *r ^= *r << 17;
    *r
}
/// 95 % interval of (log-loss new - old), resampling whole funders
/// 95 % range of the log-loss change (bootstrap by sender)
fn ci(s: &Set, idx: &[usize], new: &[f64], old: &[f64]) -> (f64, f64) {
    ci_k(s, idx, new, old, 1)
}

/// owner 12 Dec (SOP): the same range when `k` things are compared at once: Bonferroni, 1 - 0.05 / k (Dunn 1961)
fn ci_k(s: &Set, idx: &[usize], new: &[f64], old: &[f64], k: usize) -> (f64, f64) {
    let mut per: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for (k, &i) in idx.iter().enumerate() {
        let e = per.entry(&s.who[i]).or_default();
        e.0 += s.w[i] * (loss(new[k], s.y[i]) - loss(old[k], s.y[i]));
        e.1 += s.w[i];
    }
    let v: Vec<(f64, f64)> = per.into_values().collect();
    let mut r = 0x9E37_79B9_7F4A_7C15u64;
    let mut d: Vec<f64> = (0..4000).map(|_| {
        let (mut a, mut b) = (0.0, 0.0);
        for _ in 0..v.len() {
            let e = v[(xorshift(&mut r) % v.len() as u64) as usize];
            a += e.0;
            b += e.1;
        }
        a / b.max(1e-12)
    }).collect();
    d.sort_by(|a, b| a.total_cmp(b));
    let e = ((d.len() as f64 * 0.025 / k.max(1) as f64) as usize).min(d.len() / 2);
    (d[e], d[d.len() - 1 - e])
}

fn grid(trees_only: bool) -> Vec<Cfg> {
    let mut g: Vec<Cfg> = if trees_only { vec![] } else { [300, 600, 1200, 3000, 6000].iter().map(|&i| Cfg::Logistic(i)).collect() };
    for d in [2, 3, 4, 5] {
        for r in [40, 80, 150, 300] {
            for lr in [0.03, 0.08] {
                for h in [3.0, 10.0] {
                    for l in [1.0, 5.0] {
                        g.push(Cfg::Tree(d, r, lr, h, l));
                    }
                }
            }
        }
    }
    // owner 11 Dec: search thousands of settings. Random tree settings (fixed seed: the same list every run). The
    // choice is made on the validation slice only; the unseen test rows still judge the winner, so a bigger search
    // cannot pass the gates by luck on test.
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
    let mut u = || (xorshift(&mut rng) % 1_000_000) as f64 / 1_000_000.0;
    for _ in 0..RANDOM_SETTINGS {
        let d = 1 + (u() * 6.0) as usize; // depth 1..6
        let r = (20.0 * 30f64.powf(u())) as usize; // 20..600 trees
        let lr = 0.01 * 30f64.powf(u()); // 0.01..0.3
        let h = (2.0 * 20f64.powf(u())).round(); // min leaf 2..40
        let l = 0.1 * 300f64.powf(u()); // lambda 0.1..30
        g.push(Cfg::Tree(d, r, lr, h, l));
    }
    g
}

/// random tree settings tried on top of the fixed grid
const RANDOM_SETTINGS: usize = 2000;

/// validation log-loss of every config, in parallel
fn search(s: &Set) -> Vec<(f64, Cfg)> {
    let g = grid(s.trees_only);
    let cores = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let mut out: Vec<(f64, usize)> = std::thread::scope(|sc| {
        let h: Vec<_> = (0..cores).map(|c| {
            let g = &g;
            sc.spawn(move || g.iter().enumerate().skip(c).step_by(cores).map(|(k, &cfg)| (logloss(s, &s.val, &score(s, &fit(s, cfg, &s.fit, None), &s.val)), k)).collect::<Vec<_>>())
        }).collect();
        h.into_iter().flat_map(|h| h.join().expect("thread")).collect()
    });
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|(v, k)| (v, g[k])).collect()
}

struct Verdict { pass: bool, cfg: Cfg, cal: (f64, f64), p_test: Vec<f64> }

/// tune, then judge the winner against `old` (same test rows)
fn tune(s: &Set, name: &str, old_name: &str, old: &[f64], r: &mut String) -> Verdict {
    let found = search(s);
    let (vll, cfg) = found[0];
    let cal = if s.calib { platt(s, &s.val, &score(s, &fit(s, cfg, &s.fit, None), &s.val)) } else { (1.0, 0.0) };
    let m = fit(s, cfg, &s.train, None);
    let p: Vec<f64> = score(s, &m, &s.test).into_iter().map(|q| calibrate(q, cal)).collect();
    let (ll, ll_old) = (logloss(s, &s.test, &p), logloss(s, &s.test, old));
    let (lo, hi) = ci(s, &s.test, &p, old);
    let (auc, ap) = ranks(s, &s.test, &p);
    let (oauc, oap) = ranks(s, &s.test, old);
    let npos = s.test.iter().filter(|&&i| s.y[i]).count();
    let _ = writeln!(r, "\n## {name}\n\n{} settings tried. Best on validation: **{}** (validation log-loss {vll:.5}){}.\n", found.len(), cfg.name(), if s.calib { format!("; calibration from validation: a {:.3}, b {:+.3}", cal.0, cal.1) } else { String::new() });
    let _ = writeln!(r, "| test data ({} rows, {npos} events) | log-loss | AUC | PR-AUC |\n|---|--:|--:|--:|\n| {old_name} | {ll_old:.5} | {oauc:.3} | {oap:.3} |\n| tuned | {ll:.5} | {auc:.3} | {ap:.3} |\n\nLog-loss change (95 %): [{lo:+.5}, {hi:+.5}] (below 0 = better)", s.test.len());
    // leak check: shuffled training labels
    let mut sh: Vec<bool> = s.train.iter().map(|&i| s.y[i]).collect();
    let mut rng = 0x1234_5678_9ABC_DEF1u64;
    let mut aucs = Vec::new();
    for _ in 0..10 {
        for i in (1..sh.len()).rev() {
            sh.swap(i, (xorshift(&mut rng) % (i as u64 + 1)) as usize);
        }
        aucs.push(ranks(s, &s.test, &score(s, &fit(s, cfg, &s.train, Some(&sh)), &s.test)).0);
    }
    let leak = aucs.iter().sum::<f64>() / aucs.len() as f64;
    // walk-forward: train on everything whose label was known before each later block
    let n = s.t.len();
    let all: Vec<usize> = { let mut v: Vec<usize> = s.train.iter().chain(&s.test).copied().collect(); v.sort_unstable(); v };
    let mut folds = Vec::new();
    for f in [0.40, 0.55, 0.70] {
        let a = (n as f64 * f) as usize;
        let b = if f > 0.6 { n } else { (n as f64 * (f + 0.15)) as usize };
        let tr: Vec<usize> = all.iter().copied().filter(|&i| i < a && s.t[i] + s.h_ms <= s.t[a]).collect();
        let te: Vec<usize> = all.iter().copied().filter(|&i| i >= a && i < b).collect();
        let pos = tr.iter().filter(|&&i| s.y[i]).count();
        if tr.len() < 50 || pos < 5 || te.is_empty() {
            folds.push(None);
            continue;
        }
        let base = logloss(s, &te, &score(s, &fit(s, Cfg::Logistic(1200), &tr, None), &te));
        let pc: Vec<f64> = score(s, &fit(s, cfg, &tr, None), &te).into_iter().map(|q| calibrate(q, cal)).collect();
        folds.push(Some(logloss(s, &te, &pc) - base));
    }
    let ran = folds.iter().flatten().count();
    let won = folds.iter().flatten().filter(|&&d| d <= 1e-9).count();
    let pass = hi < 0.0 && (leak - 0.5).abs() <= 0.1 && ran >= 2 && won * 3 >= ran * 2;
    let fs: Vec<String> = folds.iter().map(|f| f.map_or("not enough data".into(), |d| format!("{d:+.5}"))).collect();
    let _ = writeln!(r, "\n- leak check (labels shuffled 10 times): mean AUC {leak:.3} (must be 0.4 - 0.6)\n- 3 time slices, change vs plain logistic: {} (better in {won} of {ran} testable)\n- passes the accuracy test: **{}**", fs.join(", "), if pass { "YES" } else { "NO" });
    Verdict { pass, cfg, cal, p_test: p }
}

/// alert precision at fixed targets, threshold chosen on validation only
fn precision_table(s: &Set, cfg: Cfg, cal: (f64, f64), p_test: &[f64], r: &mut String) {
    let pv: Vec<f64> = score(s, &fit(s, cfg, &s.fit, None), &s.val).into_iter().map(|q| calibrate(q, cal)).collect();
    let mut o: Vec<usize> = (0..pv.len()).collect();
    o.sort_by(|&a, &b| pv[b].total_cmp(&pv[a]));
    let pos_w: f64 = s.test.iter().filter(|&&i| s.y[i]).map(|&i| s.w[i]).sum();
    r.push_str("\n| target precision | precision on test | events caught |\n|--:|--:|--:|\n");
    for target in [0.5, 0.9, 0.95] {
        let (mut tp, mut fp, mut thr) = (0.0, 0.0, None);
        for (k, &j) in o.iter().enumerate() {
            let i = s.val[j];
            if s.y[i] { tp += s.w[i] } else { fp += s.w[i] }
            if (k + 1 == o.len() || pv[o[k + 1]] != pv[j]) && tp / (tp + fp) >= target {
                thr = Some(pv[j]);
            }
        }
        let Some(th) = thr else { let _ = writeln!(r, "| {:.0} % | not reached | - |", target * 100.0); continue };
        let (mut tp, mut fp) = (0.0, 0.0);
        for (k, &i) in s.test.iter().enumerate() {
            if p_test[k] >= th { if s.y[i] { tp += s.w[i] } else { fp += s.w[i] } }
        }
        let _ = writeln!(r, "| {:.0} % | {:.1} % | {:.1} % |", target * 100.0, 100.0 * tp / (tp + fp).max(1e-12), 100.0 * tp / pos_w.max(1e-12));
    }
}

fn cfg_cut(s: &Set) -> (usize, usize) {
    (s.train.len(), s.test.len())
}

// ---------------------------------------------------------------- ML-1

fn installed_horizon_ms(cur: &Option<intel::pcreate::Model>) -> u64 {
    cur.as_ref()
        .and_then(|m| std::fs::read_to_string(&m.file).ok())
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("horizon_s ").and_then(|v| v.trim().parse::<u64>().ok())))
        .map_or(3_600_000, |s| if s == 0 { u64::MAX } else { s * 1000 })
}

fn ml1_set(ds: &intel::dataset::Dataset, h: u64) -> Set {
    let r = &ds.rows;
    let n = r.len();
    let cut = n * 7 / 10;
    let k = cut * 3 / 4;
    Set {
        x: r.iter().map(|e| e.x.clone()).collect(),
        y: r.iter().map(|e| e.y > 0.5).collect(),
        w: r.iter().map(|e| e.w).collect(),
        // positives the live window stored are all kept, sampled rows (negatives, late positives) are 1 in wneg:
        // fit late positives with their sample weight; the ln(wneg) shift then corrects the negatives
        fw: r.iter().map(|e| if e.y > 0.5 { e.w } else { 1.0 }).collect(),
        who: r.iter().map(|e| e.funder.clone()).collect(),
        t: r.iter().map(|e| e.t).collect(),
        // purge (Lopez de Prado, Advances in Financial ML 2018, ch. 7): rows in the last hour before a split are left
        // out of the side before it, so no label still being decided sits next to the rows it is judged on
        // (99.7 % of creates come within 60 minutes of the transfer)
        train: (0..cut).filter(|&i| r[i].t.saturating_add(PURGE_MS) <= r.get(cut).map_or(u64::MAX, |e| e.t)).collect(),
        fit: (0..k).filter(|&i| r[i].t.saturating_add(PURGE_MS) <= r.get(k).map_or(u64::MAX, |e| e.t)).collect(),
        val: (k..cut).filter(|&i| r[i].t.saturating_add(PURGE_MS) <= r.get(cut).map_or(u64::MAX, |e| e.t)).collect(),
        // owner 12 Dec (SOP): test = 70-85 %, the newest 15 % is a final holdout used once (Dwork et al., Science 2015)
        test: (cut..n * 85 / 100).collect(),
        fin: (n * 85 / 100..n).collect(),
        shift: 100f64.ln(),
        // no-limit mode: walk-forward folds use every older row (its label is read from all data)
        h_ms: if h == u64::MAX { 0 } else { h },
        trees_only: false,
        calib: true,
    }
}

fn hname(h: u64) -> String {
    if h == u64::MAX {
        return "no time limit".into();
    }
    match h / 60_000 {
        m if m < 60 => format!("{m} min"),
        m if m < 1440 => format!("{} h", m / 60),
        m => format!("{} hari", m / 1440),
    }
}

fn ml1(raws: &intel::dataset::Raws, end: u64, target_ms: u64, now: u64, r: &mut String) -> intel::dataset::Dataset {
    // owner 11 Dec: ml1_horizon_s = 0 -> no time limit at all (one label: created at any time after the transfer)
    let target_ms = if target_ms == 0 { u64::MAX } else { target_ms };
    let mut ladder: Vec<u64> = if target_ms == u64::MAX { vec![] } else { [1u64, 2, 3, 6, 12, 24, 48, 72, 168, 720].iter().map(|h| h * 3_600_000).filter(|&h| h < target_ms).collect() };
    ladder.push(target_ms);
    let _ = writeln!(r, "\n## ML-1 (Algorithm 1): will wallet B that received SOL create a coin? (no 60-minute limit)\n\nTarget horizon: **{}** (`ml1_horizon_s` in config/intel.toml). A horizon the captured data cannot check is not used.\n\n| horizon | rows | created (from sampled transfers, after 60 min) | did not create | test: created / not | usable |\n|---|--:|--:|--:|--:|---|", hname(target_ms));
    let mut best: Option<(u64, intel::dataset::Dataset)> = None;
    let mut widest: Option<intel::dataset::Dataset> = None;
    for &h in &ladder {
        let ds = raws.build(end + 1, h, 100.0);
        let n = ds.rows.len();
        let cut = n * 7 / 10;
        let pos = |a: usize, b: usize| ds.rows[a..b].iter().filter(|e| e.y > 0.5).count();
        let late = ds.rows.iter().filter(|e| e.y > 0.5 && e.w > 1.0).count();
        let (tp, tn) = (pos(cut, n), (n - cut) - pos(cut, n));
        let ok = pos(0, cut) >= 60 && tp >= 30 && tn >= 100;
        let _ = writeln!(r, "| {} | {n} | {} ({late}) | {} | {tp} / {tn} | {} |", hname(h), pos(0, n), n - pos(0, n), if ok { "yes" } else { "not yet (too little data)" });
        if ok {
            best = Some((h, ds));
        } else if widest.is_none() || h == target_ms {
            widest = Some(ds);
        }
    }
    let Some((h, ds)) = best else {
        r.push_str("\nNo horizon can be tested: the old model stays.\n");
        return widest.expect("ladder");
    };
    if h < target_ms {
        let _ = writeln!(r, "\nUsing horizon **{}**: the captured data is not long enough for {} yet. As capture grows, run again; the horizon rises by itself.", hname(h), hname(target_ms));
    }
    let s = ml1_set(&ds, h);
    let cur = intel::pcreate::Model::load_current();
    let cur_h = installed_horizon_ms(&cur);
    let (old_name, old): (String, Vec<f64>) = match &cur {
        Some(m) if cur_h == h => ("terpasang sekarang".into(), s.test.iter().map(|&i| m.score(&ds.rows[i].x)).collect()),
        _ => (format!("plain logistic (installed model was trained for {})", hname(cur_h)), score(&s, &fit(&s, Cfg::Logistic(3000), &s.train, None), &s.test)),
    };
    // owner 11 Dec: featlab B winner (Isolation Forest of the 44 features, fitted on the oldest rows only) is tested
    // A/B before use: A = 44 features, B = A + forest score; B is installed only when it beats A on unseen data
    drift_alarm(&s, &intel::pcreate::FEATS, r);
    let forest = intel::iforest::IForest::fit(&s.fit.iter().map(|&i| s.x[i].clone()).collect::<Vec<_>>());
    let mut sb = ml1_set(&ds, h);
    sb.x = sb.x.iter().map(|x| forest.extend(x)).collect();
    let va = tune(&s, &format!("ML-1 at horizon {} (A: 44 features)", hname(h)), &old_name, &old, r);
    let vb = tune(&sb, "ML-1 feature test B: + Isolation Forest (feature-lab winner)", "A: 44 features", &va.p_test, r);
    let use_if = vb.pass;
    let _ = writeln!(r, "\n- **Isolation Forest passes** (B better than A on test data): **{}**", if use_if { "YES -> used" } else { "NO -> not used" });
    let (s, v) = if use_if { let v = tune(&sb, &format!("ML-1 at horizon {} + Isolation Forest", hname(h)), &old_name, &old, r); (sb, v) } else { (s, va) };
    let (s, v) = match rule_tests(&s, &v, None, r) {
        Some((name, sw)) => {
            let v2 = tune(&sw, &format!("ML-1 + aturan latih: {name}"), &old_name, &old, r);
            let _ = writeln!(r, "\n- rule **{name}** used: **{}**", if v2.pass { "YES" } else { "NO (full gate not passed)" });
            if v2.pass { (sw, v2) } else { (s, v) }
        }
        None => (s, v),
    };
    precision_table(&s, v.cfg, v.cal, &v.p_test, r);
    let _ = writeln!(r, "\nPreviously installed file: {} (horizon {})", cur.as_ref().map_or("none yet".to_string(), |m| m.file.clone()), hname(cur_h));
    let old_fin: Vec<f64> = match &cur {
        Some(m) if cur_h == h => s.fin.iter().map(|&i| m.score(&ds.rows[i].x)).collect(),
        _ => score(&s, &fit(&s, Cfg::Logistic(3000), &s.train, None), &s.fin),
    };
    let (hold_ok, _) = holdout(&s, &v, &old_fin, r);
    if !v.pass || !hold_ok {
        r.push_str("Decision: **NOT installed** (the old one stays).\n");
    } else if let Fit::T(g) = fit(&s, v.cfg, &s.train, None) {
        let prior = s.train.iter().map(|&i| s.w[i] * s.y[i] as u8 as f64).sum::<f64>() / s.train.iter().map(|&i| s.w[i]).sum::<f64>();
        let path = format!("data/intel/models/p_create_gbdt_{now}.txt");
        let text = if use_if {
            format!("model p_create gbdt {now}\nprior {prior}\nshift {}\ncalib {} {}\nhorizon_s {}\nfeatures {}\nextra iforest_score\ntrees\n{}\n{}", s.shift, v.cal.0, v.cal.1, if h == u64::MAX { 0 } else { h / 1000 }, intel::pcreate::FEATS.join(","), g.to_text().trim_end(), forest.to_text())
        } else {
            format!("model p_create gbdt {now}\nprior {prior}\nshift {}\ncalib {} {}\nhorizon_s {}\nfeatures {}\ntrees\n{}", s.shift, v.cal.0, v.cal.1, if h == u64::MAX { 0 } else { h / 1000 }, intel::pcreate::FEATS.join(","), g.to_text())
        };
        assert!(intel::pcreate::Model::parse(&path, &text).is_some(), "model file does not read back");
        std::fs::write(&path, text).expect("write");
        std::fs::write("data/intel/models/CURRENT", &path).expect("write CURRENT");
        let _ = writeln!(r, "Decision: **INSTALL**. Written: {path} and CURRENT points to it");
    } else {
        r.push_str("Pemenang logistik: gunakan `mltrain once`.\n");
    }
    // ML-2/3 learn from every create the widest horizon saw
    widest.unwrap_or(ds)
}

// ---------------------------------------------------------------- ML-2 / ML-3

fn q(sql: &str) -> Vec<Vec<String>> {
    // DuckDB allows one writer: while duckload / another job holds the lock, wait and retry (up to 5 minutes)
    for i in 0..100 {
        let o = std::process::Command::new(intel::clean::DUCK).args(["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", intel::clean::DB, "-c", sql]).output().expect("duckdb");
        if o.status.success() {
            return String::from_utf8_lossy(&o.stdout).lines().map(|l| l.split('\t').map(|v| v.trim_matches('"').to_string()).collect()).collect();
        }
        let e = String::from_utf8_lossy(&o.stderr);
        assert!(e.contains("lock") && i < 99, "{e}");
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
    unreachable!()
}

/// our fast trade on each followed coin (owner 11 Dec: in quickly in the create's block, out before the dev dumps; a
/// rug that never rose is the loss to avoid), with the exit exitbt chose (`trade_label::active_exit`)
/// -> (mint -> (profitable, net return), mint -> net return)
fn trade_outcomes(r: &mut String) -> (HashMap<String, (bool, f64)>, HashMap<String, f64>) {
    let coins = intel::trade_label::load().expect("coin price paths");
    let (x, src) = intel::trade_label::active_exit();
    let nets = intel::trade_label::results(&coins, x);
    let m: HashMap<String, (bool, f64)> = nets.iter().map(|(k, &v)| (k.clone(), (v > 0.0, v))).collect();
    let win = m.values().filter(|v| v.0).count();
    let runner = if x.frac < 1.0 { format!("sell {:.0} % at TP, trail the rest until {:.0} % below the peak or the dev sells", x.frac * 100.0, x.trail * 100.0) } else { "sell all at TP".into() };
    let _ = writeln!(r, "\nML-2 label = **our fast trade is profitable** (buy in block 0, right after the dev's buy; TP {}x if liquidity allows, {runner}; before TP exit as soon as the dev sells: {}; delay {} s; wallets with no sell history held max {} s; stop-loss {}; costs 2 %; setting: {src}): {} coins fully watched, {} tradable, {win} profitable ({:.1} %).", x.tp, x.dev_trigger, x.buffer, x.hold, x.stop, coins.len(), m.len(), win as f64 * 100.0 / m.len().max(1) as f64);
    (m, nets)
}

/// (count, mean, 95 % interval of the mean) of the trade returns of `ix`
fn mean_ci(rows: &[CRow], ix: &[usize]) -> (usize, f64, f64, f64) {
    let n = ix.len();
    if n == 0 {
        return (0, 0.0, 0.0, 0.0);
    }
    let m = ix.iter().map(|&i| rows[i].ret).sum::<f64>() / n as f64;
    let sd = (ix.iter().map(|&i| (rows[i].ret - m).powi(2)).sum::<f64>() / (n.max(2) - 1) as f64).sqrt();
    let h = 1.96 * sd / (n as f64).sqrt();
    (n, m, m - h, m + h)
}

/// the RAM guard (owner 11 Dec): senders whose earlier coins lost money for OUR fast trade (counted through the
/// parent wallet too) stay out of RAM. Thresholds are searched on the older 70 % of the coins and checked on the newer
/// 30 %: the guard BLOCKS only when there >= 30 coins are rejected and their 95 % interval lies below the mean of the
/// coins it lets through; otherwise it is written as a shadow (counted, not blocking). Returns the training rows: the
/// coins an active guard lets through, else all.
fn ram_guard(net: &intel::netfeat::NetIndex, rows: Vec<CRow>, r: &mut String) -> Vec<CRow> {
    use intel::netfeat::RamGuard;
    let hist: Vec<intel::netfeat::History> = rows.iter().map(|e| net.history(&e.funder, &e.to, e.t)).collect();
    let mut no_parent = net.clone();
    no_parent.parent.clear();
    let rec_np = rows.iter().filter(|e| no_parent.history(&e.funder, &e.to, e.t).closed > 0).count();
    let (rec, rec_tr) = (hist.iter().filter(|h| h.closed > 0).count(), hist.iter().filter(|h| h.trades > 0).count());
    let n = rows.len();
    let cut = n * 7 / 10;
    let split = |g: &RamGuard, a: usize, b: usize| -> (Vec<usize>, Vec<usize>) { (a..b).partition(|&i| !g.rejects(&hist[i])) };
    let mut best: Option<(f64, RamGuard)> = None;
    for min_trades in 1..=5 {
        for max_mean in [-0.3, -0.2, -0.1, -0.05, 0.0] {
            let g = RamGuard { min_trades, max_mean, active: false };
            let (p, f) = split(&g, 0, cut);
            let m = mean_ci(&rows, &p).1;
            if p.len() >= 20 && f.len() >= 5 && best.is_none_or(|b| m > b.0) {
                best = Some((m, g));
            }
        }
    }
    let _ = writeln!(r, "\n## RAM guard (Algorithm 2): track record = profit of our trades on the sender's old coins\n\n{n} training coins. With a track record (old coins already finished): **{rec}** (without parent-wallet history: {rec_np}); with our trade results: {rec_tr}. Chosen on old data ({cut} coins), checked on new data ({}).\n\n| guard | new data: passed | mean passed [95 %] | rejected | mean rejected [95 %] |\n|---|--:|--:|--:|--:|", n - cut);
    let mut active = None;
    for (name, g) in [("default", Some(RamGuard::default())), ("search result", best.map(|b| b.1))] {
        let Some(g) = g else { continue };
        let (p, f) = split(&g, cut, n);
        let (a, b) = (mean_ci(&rows, &p), mean_ci(&rows, &f));
        let _ = writeln!(r, "| {name}: >= {} old trades, mean <= {:+.0} % | {} | {:+.1} % [{:+.1}, {:+.1}] | {} | {:+.1} % [{:+.1}, {:+.1}] |", g.min_trades, g.max_mean * 100.0, a.0, a.1 * 100.0, a.2 * 100.0, a.3 * 100.0, b.0, b.1 * 100.0, b.2 * 100.0, b.3 * 100.0);
        if name == "search result" {
            active = Some((g, b.0 >= 30 && b.3 < a.1));
        }
    }
    let (g, ok) = active.unwrap_or((RamGuard::default(), false));
    let g = RamGuard { active: ok, ..g };
    let _ = std::fs::write(intel::netfeat::RAM_GUARD_PATH, format!("min_trades\t{}\nmax_trade_mean\t{}\nactive\t{}\n", g.min_trades, g.max_mean, g.active));
    let _ = writeln!(r, "\n**Guard: >= {} old trades with mean <= {:+.0} % -> {}**", g.min_trades, g.max_mean * 100.0, if g.active { "ACTIVE: blocking (passed the new-data check)" } else { "shadow mode: not blocking yet (needs >= 30 rejected coins in new data and their upper 95 % bound below the passed mean)" });
    let short = |s: &str| if s.len() > 8 { format!("{}..{}", &s[..4], &s[s.len() - 4..]) } else { s.to_string() };
    let _ = writeln!(r, "\nCoins REJECTED by this guard (all data, time order; for evaluation):\n\n| sender | recipient | coin | old coins finished | rose >= 2x | rug without rise | old trades | mean old trade | our trade on this coin |\n|---|---|---|--:|--:|--:|--:|--:|--:|");
    for (e, h) in rows.iter().zip(&hist).filter(|(_, h)| g.rejects(h)) {
        let _ = writeln!(r, "| {} | {} | {} | {} | {} | {} | {} | {:+.1} % | {:+.1} % |", short(&e.funder), short(&e.to), short(&e.mint), h.closed, h.rose, h.rug_no_rise, h.trades, h.trade_mean * 100.0, e.ret * 100.0);
    }
    if g.active {
        rows.into_iter().zip(&hist).filter(|(_, h)| !g.rejects(h)).map(|(e, _)| e).collect()
    } else {
        rows
    }
}

/// best threshold on (p, return): the largest total simulated return with >= 5 buys; None when no threshold earns
fn pick_threshold(p: &[f64], ret: &[f64]) -> Option<f64> {
    let mut o: Vec<usize> = (0..p.len()).collect();
    o.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
    let (mut sum, mut best) = (0.0, None::<(f64, f64)>);
    for (k, &i) in o.iter().enumerate() {
        sum += ret[i];
        let tie = k + 1 < o.len() && p[o[k + 1]] == p[i];
        if !tie && k + 1 >= 5 && sum > 0.0 && best.is_none_or(|b| sum > b.0) {
            best = Some((sum, p[i]));
        }
    }
    best.map(|b| b.1)
}

/// (buys, mean return, wins, 95 % interval of the mean return)
fn trades(p: &[f64], ret: &[f64], thr: f64) -> (usize, f64, usize, (f64, f64)) {
    let v: Vec<f64> = p.iter().zip(ret).filter(|(p, _)| **p >= thr).map(|(_, r)| *r).collect();
    if v.is_empty() {
        return (0, 0.0, 0, (0.0, 0.0));
    }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let mut rng = 0xC0FF_EE12_3456_789Au64;
    let mut d: Vec<f64> = (0..2000).map(|_| (0..v.len()).map(|_| v[(xorshift(&mut rng) % v.len() as u64) as usize]).sum::<f64>() / v.len() as f64).collect();
    d.sort_by(|a, b| a.total_cmp(b));
    (v.len(), mean, v.iter().filter(|r| **r > 0.0).count(), (d[49], d[1949]))
}

#[allow(clippy::too_many_arguments)]
fn coin_task(s: &Set, ret: &[f64], name: &str, features: Vec<String>, path: &str, shadow: Option<&str>, need_profit: bool, now: u64, r: &mut String) {
    let base = s.train.iter().filter(|&&i| s.y[i]).count() as f64 / s.train.len().max(1) as f64;
    let old = vec![base.clamp(1e-6, 1.0 - 1e-6); s.test.len()];
    let v0 = tune(s, name, "no model (old mean)", &old, r);
    // owner 11 Dec: the same training rules as ML-1, tested A/B on the same unseen coins
    let (s_rule, v) = match rule_tests(s, &v0, Some(ret), r) {
        Some((rn, sw)) => {
            let v2 = tune(&sw, &format!("{name} + training rule: {rn}"), "no model (old mean)", &old, r);
            let _ = writeln!(r, "\n- rule **{rn}** used: **{}**", if v2.pass { "YES" } else { "NO (full gate not passed)" });
            if v2.pass { (sw, v2) } else { (s.clone(), v0) }
        }
        None => (s.clone(), v0),
    };
    let s = &s_rule;
    let pv = score(s, &fit(s, v.cfg, &s.fit, None), &s.val);
    let rv: Vec<f64> = s.val.iter().map(|&i| ret[i]).collect();
    let rt: Vec<f64> = s.test.iter().map(|&i| ret[i]).collect();
    let all_t = trades(&vec![1.0; rt.len()], &rt, 0.0);
    let _ = writeln!(r, "\nProfit simulation (fast trade as in the label above; costs {:.0} %):\n\n| method | buys | mean profit per buy | wins | 95 % |\n|---|--:|--:|--:|---|\n| buy every test coin | {} | {:+.1} % | {} | [{:+.1} %, {:+.1} %] |", COST * 100.0, all_t.0, all_t.1 * 100.0, all_t.2, all_t.3 .0 * 100.0, all_t.3 .1 * 100.0);
    // shadow: the newest candidate is always saved, so its live predictions can be checked before it passes.
    // It never decides RAM (execcards only reports it); its threshold is the validation one, or 1.0 (nobody).
    if let Some(sp) = shadow {
        let idx: Vec<usize> = { let mut v: Vec<usize> = s.train.iter().chain(&s.test).copied().collect(); v.sort_unstable(); v };
        if let Fit::T(g) = fit(s, v.cfg, &idx, None) {
            let m = TreeModel { name: format!("SHADOW {now} (passed test: {})", if v.pass { "yes" } else { "no" }), features: features.clone(), threshold: pick_threshold(&pv, &rv).unwrap_or(1.0), info: format!("rows {} pass {}", idx.len(), v.pass), g };
            if TreeModel::parse(&m.to_text()).is_some() {
                let _ = std::fs::write(sp, m.to_text());
                let _ = writeln!(r, "\n- shadow model saved to {sp} (only to watch its predictions; it does not decide RAM)");
            }
        }
    }
    let Some(thr) = pick_threshold(&pv, &rv) else {
        let _ = writeln!(r, "\nNo threshold is profitable on validation data. Decision: **NOT installed**.");
        return;
    };
    let t = trades(&v.p_test, &rt, thr);
    let _ = writeln!(r, "| model choice (threshold {thr:.3} from validation) | {} | {:+.1} % | {} | [{:+.1} %, {:+.1} %] |", t.0, t.1 * 100.0, t.2, t.3 .0 * 100.0, t.3 .1 * 100.0);
    let profit_ok = t.0 >= 10 && t.3 .0 > 0.0;
    if need_profit {
        let _ = writeln!(r, "\n- profit condition: at least 10 buys on test data and lower 95 % bound above 0: **{}**", if profit_ok { "YES" } else { "NO" });
    }
    let (hold_ok, pf) = holdout(s, &v, &vec![base.clamp(1e-6, 1.0 - 1e-6); s.fin.len()], r);
    let rf: Vec<f64> = s.fin.iter().map(|&i| ret[i]).collect();
    let tf = trades(&pf, &rf, thr);
    let hold_profit = tf.0 < 5 || tf.1 > 0.0;
    let _ = writeln!(r, "- final holdout: model buys {} coins, mean profit {:+.1} % (buy all {:+.1} %) -> **{}**", tf.0, tf.1 * 100.0, trades(&vec![1.0; rf.len()], &rf, 0.0).1 * 100.0, if hold_profit { "passed" } else { "NOT passed" });
    if !v.pass || !hold_ok || (need_profit && (!profit_ok || !hold_profit)) {
        let _ = writeln!(r, "- decision: **NOT installed**");
        return;
    }
    let idx: Vec<usize> = { let mut v: Vec<usize> = s.train.iter().chain(&s.test).copied().collect(); v.sort_unstable(); v };
    let Fit::T(g) = fit(s, v.cfg, &idx, None) else { unreachable!("trees only") };
    let m = TreeModel { name: format!("{} {now}", path.rsplit('/').next().unwrap_or(path)), features, threshold: thr, info: format!("rows {} test_buys {} test_mean_return {:.4}", idx.len(), t.0, t.1), g };
    assert!(TreeModel::parse(&m.to_text()).is_some(), "model file does not read back");
    std::fs::write(path, m.to_text()).expect("write model");
    let _ = writeln!(r, "- decision: **INSTALL** -> {path}");
}

fn coin_models(ds: &intel::dataset::Dataset, now: u64, r: &mut String) {
    let (out, nets) = trade_outcomes(r);
    // ML-2 decides after Algorithm 2, so the sender report uses the same history: our stream + the Helius traces +
    // parent wallets + our simulated trade on every earlier coin
    let mut net = intel::netfeat::NetIndex::with_ftrace().expect("network index");
    net.add_trade_results(nets);
    // one row per coin: the first funding into its creator (rows are in time order); label = our fast trade on it
    let mut seen = std::collections::HashSet::new();
    let rows: Vec<CRow> = ds.rows.iter().filter(|e| e.y > 0.5 && out.contains_key(&e.mint) && seen.insert(e.mint.clone())).map(|e| CRow { funder: e.funder.clone(), to: e.to.clone(), t: e.t, sol: e.sol, mint: e.mint.clone(), good: out[&e.mint].0, ret: out[&e.mint].1 }).collect();
    let rows = ram_guard(&net, rows, r);
    let n = rows.len();
    let _ = writeln!(r, "\n## ML-2: is our fast trade on a coin from that wallet profitable? (decides RAM; in RAM = buy at once)\n\n{n} tradable coins from wallets that received a transfer ({} profitable). Coins found by the Helius trace go into the sender report card.", rows.iter().filter(|e| e.good).count());
    if n < 60 {
        r.push_str("Too few to train (minimum 60). Nothing installed.\n");
        return;
    }
    let rep: Vec<Vec<f64>> = rows.iter().map(|e| net.report(&e.funder, &e.to, e.t, e.sol)).collect();
    let ret: Vec<f64> = rows.iter().map(|e| e.ret).collect();
    // new features (owner 11 Dec) are tested first: the sender's trade record is used only when the model WITH it
    // beats the model WITHOUT it on the unseen test rows; otherwise it is switched off (0)
    let k = intel::netfeat::REP_NAMES.len() - 3;
    let base: Vec<Vec<f64>> = rep.iter().map(|x| x.iter().enumerate().map(|(j, &v)| if j < k { v } else { 0.0 }).collect()).collect();
    let (sb, sf) = (coin_set(&rows, base), coin_set(&rows, rep));
    let _ = writeln!(r, "Latih {} / uji {} coin (urut waktu).", cfg_cut(&sb).0, cfg_cut(&sb).1);
    let mean = sb.train.iter().filter(|&&i| sb.y[i]).count() as f64 / sb.train.len().max(1) as f64;
    let vb = tune(&sb, "ML-2 feature test A: report card without trade track record", "no model (old mean)", &vec![mean.clamp(1e-6, 1.0 - 1e-6); sb.test.len()], r);
    let vf = tune(&sf, "ML-2 feature test B: + our trade track record (sender's and parent wallets' old coins)", "A: without trade track record", &vb.p_test, r);
    let _ = writeln!(r, "\n- **trade track record passes** (B better than A on test data): **{}** -> {}", if vf.pass { "YES" } else { "NO" }, if vf.pass { "used" } else { "off (not used by the model)" });
    coin_task(if vf.pass { &sf } else { &sb }, &ret, "ML-2 (Algorithm 2): sender report card -> into RAM (= buy at once) or not", alg4::ml2_names(), alg4::ML2_PATH, Some(alg4::ML2_SHADOW_PATH), true, now, r);
}

/// one training coin for ML-2 / ML-3
#[derive(Clone)]
struct CRow {
    funder: String,
    to: String,
    t: u64,
    sol: f64,
    mint: String,
    good: bool,
    ret: f64,
}

/// time-ordered split: train 70 % (fit 3/4, validation 1/4), test the newest 30 %
fn coin_set(rows: &[CRow], x: Vec<Vec<f64>>) -> Set {
    let n = rows.len();
    let cut = n * 7 / 10;
    let k = cut * 3 / 4;
    Set {
        x,
        y: rows.iter().map(|e| e.good).collect(),
        w: vec![1.0; n],
        fw: vec![1.0; n],
        who: rows.iter().map(|e| e.funder.clone()).collect(),
        t: rows.iter().map(|e| e.t).collect(),
        // purge (Lopez de Prado 2018): coins whose trade could still be open at a split (3 h) stay out of the side before it
        train: (0..cut).filter(|&i| rows[i].t.saturating_add(3 * 3_600_000) <= rows.get(cut).map_or(u64::MAX, |e| e.t)).collect(),
        fit: (0..k).filter(|&i| rows[i].t.saturating_add(3 * 3_600_000) <= rows.get(k).map_or(u64::MAX, |e| e.t)).collect(),
        val: (k..cut).filter(|&i| rows[i].t.saturating_add(3 * 3_600_000) <= rows.get(cut).map_or(u64::MAX, |e| e.t)).collect(),
        test: (cut..n * 85 / 100).collect(),
        fin: (n * 85 / 100..n).collect(),
        shift: 0.0,
        h_ms: 3 * 3_600_000,
        trees_only: true,
        calib: false,
    }
}

fn main() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("clock").as_secs();
    let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").expect("config/intel.toml")).expect("config parse");
    let target_ms = (conf.get_f64("ml1_horizon_s").unwrap_or(172_800.0) * 1000.0) as u64;
    let mut r = format!("# autotune {now}: the system trains, tests and installs by itself\n\nFlow: transfer A -> B (Algorithm 1) -> report card of sender A (Algorithm 2) -> ML -> list in RAM -> create on ShredStream (Algorithm 4).\n");
    std::fs::create_dir_all("data/intel/models").expect("dir");
    let end = q("SELECT max(TRY_CAST(recv_ms AS BIGINT)) FROM launches")[0][0].parse::<u64>().expect("no creates");
    let raws = intel::dataset::pcreate_raws().expect("export");
    if std::env::args().nth(1).as_deref() == Some("export") {
        export_sets(&raws, end);
        return;
    }
    let ds = ml1(&raws, end, target_ms, now, &mut r);
    coin_models(&ds, now, &mut r);
    std::fs::create_dir_all("reports/intel/ml").expect("dir");
    std::fs::write("reports/intel/ml/autotune.md", &r).expect("report");
    println!("{r}");
}

/// owner 11 Dec: training rules from the literature, each tested A/B on the same unseen test rows against the chosen
/// model; a rule is kept only when its 95 % range of the log-loss change is below 0 and the full gate passes again
///  - recency weighting for concept drift (Gama et al., "A survey on concept drift adaptation", ACM CSUR 2014)
///  - dropping likely mislabelled negatives found out-of-fold (Frenay & Verleysen, IEEE TNNLS 2014)
fn rule_tests(s: &Set, v: &Verdict, ret: Option<&[f64]>, r: &mut String) -> Option<(String, Set)> {
    let _ = writeln!(r, "\n### Training rules from papers (A/B on the same test data)\n\n| rule | test log-loss | test AUC | test PR-AUC | change vs chosen model (95 %, Bonferroni-corrected) | result |\n|---|--:|--:|--:|---|---|");
    let (bauc, bap) = ranks(s, &s.test, &v.p_test);
    let _ = writeln!(r, "| chosen model (no new rule) | {:.5} | {bauc:.3} | {bap:.3} | - | - |", logloss(s, &s.test, &v.p_test));
    let t_cut = s.t[s.test[0]];
    let mut cands: Vec<(String, Set)> = Vec::new();
    for hours in [12.0f64, 48.0] {
        let mut sv = s.clone();
        for i in 0..sv.fw.len() {
            let age = t_cut.saturating_sub(sv.t[i]) as f64 / 3.6e6;
            sv.fw[i] *= (-age / hours).exp().max(1e-3);
        }
        cands.push((format!("newer data weighted more (tau {hours} h; Gama 2014)"), sv));
    }
    // owner 12 Dec (SOP): ML-2 learns from how BIG each win / loss was, not only yes / no: every coin weighs its
    // |return| (example-dependent cost-sensitive learning: Elkan, IJCAI 2001; Bahnsen et al. 2015)
    if let Some(ret) = ret {
        let mut sv = s.clone();
        let m = s.train.iter().map(|&i| ret[i].abs().clamp(0.02, 3.0)).sum::<f64>() / s.train.len().max(1) as f64;
        for i in 0..sv.fw.len() {
            sv.fw[i] = ret[i].abs().clamp(0.02, 3.0) / m.max(1e-9);
        }
        cands.push(("weight = size of each coin's win/loss (cost-sensitive, Elkan 2001)".to_string(), sv));
    }
    // out-of-fold scores on the training rows (two time halves); negatives in the top 0.5 % are dropped
    let half = s.train.len() / 2;
    let (a, b) = (&s.train[..half], &s.train[half..]);
    let mut oof = vec![0.0; s.t.len()];
    for (fit_on, pred_on) in [(a, b), (b, a)] {
        let p = score(s, &fit(s, v.cfg, fit_on, None), pred_on);
        for (k, &i) in pred_on.iter().enumerate() {
            oof[i] = p[k];
        }
    }
    let mut neg: Vec<f64> = s.train.iter().filter(|&&i| !s.y[i]).map(|&i| oof[i]).collect();
    neg.sort_by(|x, y| x.total_cmp(y));
    if let Some(&thr) = neg.get(neg.len() * 995 / 1000) {
        let drop: std::collections::HashSet<usize> = s.train.iter().copied().filter(|&i| !s.y[i] && oof[i] > thr).collect();
        let mut sv = s.clone();
        sv.train.retain(|i| !drop.contains(i));
        sv.fit.retain(|i| !drop.contains(i));
        sv.val.retain(|i| !drop.contains(i));
        cands.push((format!("drop {} negatives that may be mislabelled (Frenay 2014)", drop.len()), sv));
    }
    let n_cands = cands.len();
    let mut best: Option<(f64, String, Set)> = None;
    for (name, sv) in cands {
        let p: Vec<f64> = score(&sv, &fit(&sv, v.cfg, &sv.train, None), &s.test).into_iter().map(|q| calibrate(q, v.cal)).collect();
        let (lo, hi) = ci_k(s, &s.test, &p, &v.p_test, n_cands);
        let (auc, ap) = ranks(s, &s.test, &p);
        let ll = logloss(s, &s.test, &p);
        let _ = writeln!(r, "| {name} | {ll:.5} | {auc:.3} | {ap:.3} | [{lo:+.5}, {hi:+.5}] | {} |", if hi < 0.0 { "**menang**" } else { "kalah / sama -> dibuang" });
        if hi < 0.0 && best.as_ref().is_none_or(|b| ll < b.0) {
            best = Some((ll, name, sv));
        }
    }
    best.map(|(_, n, s)| (n, s))
}

/// owner 12 Dec (SOP: a final holdout used once): the newest 15 % is never used to pick anything; the chosen model
/// (fit on TRAIN only) must not be worse than the old one there (Dwork et al., "The reusable holdout", Science 2015)
fn holdout(s: &Set, v: &Verdict, old_fin: &[f64], r: &mut String) -> (bool, Vec<f64>) {
    if s.fin.is_empty() {
        return (true, vec![]);
    }
    let p: Vec<f64> = score(s, &fit(s, v.cfg, &s.train, None), &s.fin).into_iter().map(|q| calibrate(q, v.cal)).collect();
    let (ll, llo) = (logloss(s, &s.fin, &p), logloss(s, &s.fin, old_fin));
    let npos = s.fin.iter().filter(|&&i| s.y[i]).count();
    let auc = if npos > 0 && npos < s.fin.len() { format!("{:.3}", ranks(s, &s.fin, &p).0) } else { "-".into() };
    let ok = ll <= llo;
    let _ = writeln!(r, "- final holdout (newest 15 %, {} rows, {npos} events, used once): log-loss {ll:.5} vs old {llo:.5}, AUC {auc} -> **{}**", s.fin.len(), if ok { "passed" } else { "NOT passed" });
    (ok, p)
}

/// owner 12 Dec (SOP: monitoring): population stability index of every feature, training rows vs the newest rows
/// (PSI > 0.25 = the data changed a lot: retrain / check the capture). An alarm file is written when any PSI > 0.25.
fn drift_alarm(s: &Set, names: &[&str], r: &mut String) {
    let new: Vec<usize> = s.test.iter().chain(&s.fin).copied().collect();
    let mut out: Vec<(f64, String)> = Vec::new();
    for (j, name) in names.iter().enumerate() {
        let mut base: Vec<f64> = s.train.iter().map(|&i| s.x[i][j]).collect();
        if base.len() < 50 || new.len() < 50 {
            continue;
        }
        base.sort_by(|a, b| a.total_cmp(b));
        let mut cuts: Vec<f64> = (1..10).map(|q| base[q * base.len() / 10]).collect();
        cuts.dedup();
        let bin = |v: f64| cuts.partition_point(|c| *c < v);
        let nb = cuts.len() + 1;
        let (mut a, mut b) = (vec![0.0; nb], vec![0.0; nb]);
        for &v in &base {
            a[bin(v)] += 1.0;
        }
        for &i in &new {
            b[bin(s.x[i][j])] += 1.0;
        }
        let (na, nn) = (base.len() as f64, new.len() as f64);
        let psi: f64 = (0..nb)
            .map(|k| {
                let (p, q) = ((a[k] / na).max(1e-4), (b[k] / nn).max(1e-4));
                (q - p) * (q / p).ln()
            })
            .sum();
        out.push((psi, name.to_string()));
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    let bad: Vec<String> = out.iter().filter(|x| x.0 > 0.25).map(|x| format!("{} {:.2}", x.1, x.0)).collect();
    let top: Vec<String> = out.iter().take(5).map(|x| format!("{} {:.2}", x.1, x.0)).collect();
    let _ = writeln!(r, "\n### Data drift alarm (feature PSI, training data vs newest data)\n\nLargest PSI: {}. Alarm limit 0.25: **{}**", top.join(", "), if bad.is_empty() { "ok".to_string() } else { format!("ALARM, {} features changed: {}", bad.len(), bad.join(", ")) });
    let path = "reports/intel/ml/drift_alarm.txt";
    if bad.is_empty() {
        let _ = std::fs::remove_file(path);
    } else {
        let _ = std::fs::write(path, format!("ML-1 data drift ALARM: {}\n", bad.join(", ")));
    }
}

/// owner 12 Dec: `autotune export` writes the exact ML-1 and ML-2 training rows (time order, same as autotune uses)
/// to data/intel/ml/ml1_rows.csv and ml2_rows.csv, so outside learners (CatBoost, XGBoost) are compared on the same
/// rows and the same time splits. Columns: t, group (sender), y, w, ret (ML-2 only), track (ML-2 only), features.
fn export_sets(raws: &intel::dataset::Raws, end: u64) {
    let ds = raws.build(end + 1, u64::MAX, 100.0);
    let head1: Vec<String> = intel::pcreate::FEATS.iter().map(|s| s.to_string()).collect();
    let mut s = format!("t,group,y,w,{}\n", head1.join(","));
    let mut ids: HashMap<String, usize> = HashMap::new();
    for e in &ds.rows {
        let n = ids.len();
        let g = *ids.entry(e.funder.clone()).or_insert(n);
        let x: Vec<String> = e.x.iter().map(|v| format!("{v}")).collect();
        let _ = writeln!(s, "{},{g},{},{},{}", e.t, u8::from(e.y > 0.5), e.w, x.join(","));
    }
    std::fs::create_dir_all("data/intel/ml").expect("dir");
    std::fs::write("data/intel/ml/ml1_rows.csv", &s).expect("ml1 csv");
    let mut r = String::new();
    let (out, nets) = trade_outcomes(&mut r);
    let mut net = intel::netfeat::NetIndex::with_ftrace().expect("network index");
    net.add_trade_results(nets);
    let mut seen = std::collections::HashSet::new();
    let rows: Vec<&intel::dataset::Ex> = ds.rows.iter().filter(|e| e.y > 0.5 && out.contains_key(&e.mint) && seen.insert(e.mint.clone())).collect();
    let mut s = format!("t,group,y,w,ret,track,{}\n", intel::netfeat::REP_NAMES.join(","));
    let mut ids: HashMap<String, usize> = HashMap::new();
    for e in &rows {
        let n = ids.len();
        let g = *ids.entry(e.funder.clone()).or_insert(n);
        let (good, ret) = out[&e.mint];
        let track = u8::from(net.history(&e.funder, &e.to, e.t).closed > 0);
        let x: Vec<String> = net.report(&e.funder, &e.to, e.t, e.sol).iter().map(|v| format!("{v}")).collect();
        let _ = writeln!(s, "{},{g},{},1,{ret},{track},{}", e.t, u8::from(good), x.join(","));
    }
    std::fs::write("data/intel/ml/ml2_rows.csv", &s).expect("ml2 csv");
    println!("ml1 rows {} ml2 rows {} (with track record {})", ds.rows.len(), rows.len(), s.lines().skip(1).filter(|l| l.split(',').nth(5) == Some("1")).count());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_needs_profit_and_five_buys() {
        let p = [0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3];
        assert_eq!(pick_threshold(&p, &[1.0, 1.0, -0.5, 1.0, 0.2, -1.0, -1.0]), Some(0.5));
        assert_eq!(pick_threshold(&p, &[-1.0; 7]), None);
        assert_eq!(pick_threshold(&p[..4], &[1.0; 4]), None); // fewer than 5 buys
        let t = trades(&p, &[1.0, -1.0, 1.0, -1.0, 1.0, 1.0, 1.0], 0.55);
        assert_eq!((t.0, t.2), (4, 2));
        assert_eq!(t.1, 0.0);
    }
}

