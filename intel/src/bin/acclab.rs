//! acclab — accuracy lab (11 Dec 2026). Does anything beat the installed predictors on data NOT used for fitting?
//! Read-only on DuckDB. Report reports/intel/ml/acclab.md.
//!   A. known creator ("will this wallet create again within H?"): bucket table (installed) vs logistic vs GBDT vs
//!      logistic+GBDT average, on the as-of features of `intel::kfeat`.
//!   B. p_create (funding -> create): logistic (installed family) vs GBDT vs average, same 44 features, same rows.
//! Rules: time split only; every setting (tree depth, rounds, thresholds) is chosen on the newest part of TRAIN;
//! the test part never chooses anything. Differences carry a 95 % interval (resampling whole wallets / funders).

#![allow(clippy::needless_range_loop)]

use std::collections::HashMap;
use std::fmt::Write as _;

use intel::gbdt::{Gbdt, Params};
use intel::kfeat::{DevHist, Logit};

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}
fn logit(p: f64) -> f64 {
    let p = p.clamp(1e-9, 1.0 - 1e-9);
    (p / (1.0 - p)).ln()
}

// ---------------------------------------------------------------- weighted metrics
#[derive(Clone, Copy)]
struct M {
    ll: f64,
    brier: f64,
    auc: f64,
    ap: f64,
}

fn ll_one(p: f64, y: bool) -> f64 {
    let p = p.clamp(1e-9, 1.0 - 1e-9);
    if y {
        -p.ln()
    } else {
        -(1.0 - p).ln()
    }
}

fn metrics(p: &[f64], y: &[bool], w: &[f64]) -> M {
    let ws: f64 = w.iter().sum();
    let (mut ll, mut br) = (0.0, 0.0);
    for i in 0..p.len() {
        ll += w[i] * ll_one(p[i], y[i]);
        br += w[i] * (p[i] - y[i] as u8 as f64).powi(2);
    }
    let mut ord: Vec<usize> = (0..p.len()).collect();
    ord.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
    let wp: f64 = (0..p.len()).filter(|&i| y[i]).map(|i| w[i]).sum();
    let wn = ws - wp;
    // walk groups of equal score from the highest: ties count half in AUC and enter precision together
    let (mut tp, mut fp, mut auc, mut ap, mut i) = (0.0, 0.0, 0.0, 0.0, 0);
    while i < ord.len() {
        let mut j = i;
        let (mut gp, mut gn) = (0.0, 0.0);
        while j < ord.len() && p[ord[j]] == p[ord[i]] {
            if y[ord[j]] {
                gp += w[ord[j]];
            } else {
                gn += w[ord[j]];
            }
            j += 1;
        }
        auc += gp * (wn - fp - gn / 2.0);
        tp += gp;
        fp += gn;
        if tp + fp > 0.0 {
            ap += gp * tp / (tp + fp);
        }
        i = j;
    }
    M { ll: ll / ws, brier: br / ws, auc: auc / (wp * wn).max(1e-12), ap: ap / wp.max(1e-12) }
}

/// 95 % interval of (log-loss of `new` - log-loss of `base`), resampling whole groups. Below 0 = `new` is better.
fn boot_ll_diff(new: &[f64], base: &[f64], y: &[bool], w: &[f64], group: &[u32]) -> (f64, f64) {
    let mut per: HashMap<u32, (f64, f64)> = HashMap::new();
    for i in 0..y.len() {
        let e = per.entry(group[i]).or_default();
        e.0 += w[i] * (ll_one(new[i], y[i]) - ll_one(base[i], y[i]));
        e.1 += w[i];
    }
    let mut keys: Vec<u32> = per.keys().copied().collect();
    keys.sort_unstable();
    let v: Vec<(f64, f64)> = keys.iter().map(|k| per[k]).collect();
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
    (d[50], d[1949])
}

/// smallest threshold whose precision on (p, y) is at least `target` (None: no threshold reaches it)
fn threshold_for(p: &[f64], y: &[bool], target: f64) -> Option<f64> {
    let mut ord: Vec<usize> = (0..p.len()).collect();
    ord.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
    let (mut tp, mut best) = (0usize, None);
    for (n, &i) in ord.iter().enumerate() {
        tp += y[i] as usize;
        let last_of_tie = n + 1 == ord.len() || p[ord[n + 1]] != p[i];
        if last_of_tie && n + 1 >= 30 && tp as f64 / (n + 1) as f64 >= target {
            best = Some(p[i]);
        }
    }
    best
}

fn query(sql: &str) -> Vec<Vec<String>> {
    let o = std::process::Command::new(intel::clean::DUCK).args(["-no-agent", "-readonly", "-csv", "-noheader", intel::clean::DB, "-c", sql]).output().expect("duckdb");
    assert!(o.status.success(), "duckdb: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).lines().map(|l| l.split(',').map(str::to_string).collect()).collect()
}

// ================================================================ A. known creator
struct Create {
    dev: u32,
    t: u64,
    x: Vec<f64>,
    k: u32,
}

/// y: the same wallet creates again within h. None = not fully observed before `end` (censored).
fn labels(c: &[Create], h: u64, end: u64, gaps: &[(u64, u64)]) -> Vec<Option<bool>> {
    let mut next: Vec<Option<u64>> = vec![None; c.len()];
    let mut last: HashMap<u32, usize> = HashMap::new();
    for (i, e) in c.iter().enumerate() {
        if let Some(j) = last.insert(e.dev, i) {
            next[j] = Some(e.t);
        }
    }
    c.iter()
        .zip(&next)
        .map(|(e, n)| match n {
            Some(n) if *n <= end && n - e.t <= h => Some(true),
            _ if e.t + h > end => None,
            _ if gaps.iter().any(|&(a, b)| a < e.t + h && b > e.t) => None,
            _ => Some(false),
        })
        .collect()
}

/// the installed method: smoothed rate per number-of-creates bucket
fn bucket_table(c: &[Create], lab: &[Option<bool>], idx: &[usize]) -> [f64; 5] {
    let (mut pos, mut n) = ([0u64; 5], [0u64; 5]);
    for &i in idx {
        if let Some(y) = lab[i] {
            let b = intel::known::bucket(c[i].k);
            n[b] += 1;
            pos[b] += y as u64;
        }
    }
    std::array::from_fn(|b| (pos[b] as f64 + 1.0) / (n[b] as f64 + 2.0))
}

struct Fitted {
    table: [f64; 5],
    logit: Logit,
    gbdt: Gbdt,
    cfg: String,
}

const NAMES_A: [&str; 4] = ["bucket table (installed)", "logistic", "GBDT", "logistic + GBDT"];

impl Fitted {
    fn p(&self, c: &Create) -> [f64; 4] {
        let (l, g) = (self.logit.p(&c.x), self.gbdt.predict(&c.x));
        [self.table[intel::known::bucket(c.k)], l, g, sigmoid((logit(l) + logit(g)) / 2.0)]
    }
}

fn known_creator(r: &mut String) {
    let rows = query("SELECT any_value(fee_payer), min(TRY_CAST(recv_ms AS BIGINT)) t FROM launches WHERE mint IS NOT NULL AND fee_payer IS NOT NULL GROUP BY mint HAVING t IS NOT NULL ORDER BY t, any_value(sig)");
    let mut ids: HashMap<String, u32> = HashMap::new();
    let mut hist: Vec<DevHist> = Vec::new();
    let mut c: Vec<Create> = Vec::new();
    for row in &rows {
        let (Some(d), Some(t)) = (row.first(), row.get(1).and_then(|x| x.parse::<u64>().ok())) else { continue };
        let n = ids.len() as u32;
        let dev = *ids.entry(d.clone()).or_insert(n);
        if hist.len() <= dev as usize {
            hist.push(DevHist::default());
        }
        let h = &mut hist[dev as usize];
        h.push(t);
        c.push(Create { dev, t, x: h.feats().to_vec(), k: h.k });
    }
    let times: Vec<u64> = c.iter().map(|e| e.t).collect();
    let gaps = intel::dataset::capture_gaps_ms(times.clone());
    let end = *times.last().expect("no creates");
    let cut = c.len() * 6 / 10;
    let vstart = cut * 3 / 4;
    let (split, vsplit) = (c[cut].t, c[vstart].t);
    let _ = writeln!(r, "## A. Known creator: will this wallet create again within H?\n\n{} creates, {} wallets; {:.1} h of wall time, {} capture gaps. Train = oldest 60 %, test = newest 40 % ({} creates).\n",
        c.len(), ids.len(), (end - times[0]) as f64 / 3_600_000.0, gaps.len(), c.len() - cut);

    for h_ms in [3_600_000u64, 600_000] {
        let fit = |idx: &[usize], lab: &[Option<bool>], p: &Params| -> (Logit, Gbdt) {
            let keep: Vec<usize> = idx.iter().copied().filter(|&i| lab[i].is_some()).collect();
            let x: Vec<Vec<f64>> = keep.iter().map(|&i| c[i].x.clone()).collect();
            let y: Vec<bool> = keep.iter().map(|&i| lab[i].unwrap_or(false)).collect();
            let w = vec![1.0; x.len()];
            (Logit::fit(&x, &y, &w, 1500), Gbdt::fit(&x, &y, &w, p))
        };
        // ---- settings chosen inside train: fit on the older part, score the newest quarter of train
        let sub: Vec<usize> = (0..vstart).collect();
        let sub_lab = labels(&c[..vstart], h_ms, vsplit, &gaps);
        let train_lab = labels(&c[..cut], h_ms, split, &gaps);
        let val: Vec<usize> = (vstart..cut).filter(|&i| train_lab[i].is_some()).collect();
        let vy: Vec<bool> = val.iter().map(|&i| train_lab[i].unwrap_or(false)).collect();
        let vw = vec![1.0; val.len()];
        let mut best: Option<(f64, Params, Fitted)> = None;
        for depth in [2, 3, 4] {
            for rounds in [50, 120, 250] {
                let p = Params { rounds, depth, lr: 0.08, min_leaf_hess: 5.0, lambda: 2.0, n_thresholds: 32 };
                let (logit_m, gbdt) = fit(&sub, &sub_lab, &p);
                let ll = metrics(&val.iter().map(|&i| gbdt.predict(&c[i].x)).collect::<Vec<_>>(), &vy, &vw).ll;
                if best.as_ref().is_none_or(|b| ll < b.0) {
                    let f = Fitted { table: bucket_table(&c, &sub_lab, &sub), logit: logit_m, gbdt, cfg: format!("depth {depth}, {rounds} trees") };
                    best = Some((ll, p, f));
                }
            }
        }
        let (_, params, vfit) = best.expect("fit");
        let vp: Vec<[f64; 4]> = val.iter().map(|&i| vfit.p(&c[i])).collect();
        // ---- final fit on all of train
        let all_train: Vec<usize> = (0..cut).collect();
        let (logit_m, gbdt) = fit(&all_train, &train_lab, &params);
        let fin = Fitted { table: bucket_table(&c, &train_lab, &all_train), logit: logit_m, gbdt, cfg: vfit.cfg.clone() };
        let all_p: Vec<[f64; 4]> = c.iter().map(|e| fin.p(e)).collect();
        let full = labels(&c, h_ms, end, &gaps);
        let test: Vec<usize> = (cut..c.len()).filter(|&i| full[i].is_some()).collect();
        let ty: Vec<bool> = test.iter().map(|&i| full[i].unwrap_or(false)).collect();
        let tw = vec![1.0; test.len()];
        let group: Vec<u32> = test.iter().map(|&i| c[i].dev).collect();
        let seen: std::collections::HashSet<u32> = c[..cut].iter().map(|e| e.dev).collect();
        let col = |m: usize| -> Vec<f64> { test.iter().map(|&i| all_p[i][m]).collect() };
        let base = col(0);
        let _ = writeln!(r, "### H = {} min ({}) \n\nTest {} labelled, {:.1} % positive. GBDT setting chosen on train: {}.\n",
            h_ms / 60_000, if h_ms == 3_600_000 { "main" } else { "short" }, test.len(), 100.0 * ty.iter().filter(|&&y| y).count() as f64 / ty.len() as f64, fin.cfg);
        r.push_str("| model | log-loss | Brier | AUC | PR-AUC | log-loss change vs installed (95 %) | AUC wallets unseen in train |\n|---|--:|--:|--:|--:|---|--:|\n");
        for m in 0..4 {
            let p = col(m);
            let mt = metrics(&p, &ty, &tw);
            let (lo, hi) = boot_ll_diff(&p, &base, &ty, &tw, &group);
            let un: Vec<usize> = (0..test.len()).filter(|&j| !seen.contains(&group[j])).collect();
            let um = metrics(&un.iter().map(|&j| p[j]).collect::<Vec<_>>(), &un.iter().map(|&j| ty[j]).collect::<Vec<_>>(), &vec![1.0; un.len()]);
            let ch = if m == 0 { "-".to_string() } else { format!("[{lo:+.4}, {hi:+.4}]") };
            let _ = writeln!(r, "| {} | {:.4} | {:.4} | {:.3} | {:.3} | {ch} | {:.3} ({} rows) |", NAMES_A[m], mt.ll, mt.brier, mt.auc, mt.ap, um.auc, un.len());
        }
        // ---- "only act when very sure": threshold fixed on validation, then measured on test
        r.push_str("\n| model | target precision | threshold (from train) | test precision | test alerts | test creates warned |\n|---|--:|--:|--:|--:|--:|\n");
        let n_test_creates = c.len() - cut;
        for m in 0..4 {
            for target in [0.90, 0.95, 0.98] {
                let Some(tau) = threshold_for(&vp.iter().map(|v| v[m]).collect::<Vec<_>>(), &vy, target) else {
                    let _ = writeln!(r, "| {} | {:.0} % | not reachable | - | - | - |", NAMES_A[m], 100.0 * target);
                    continue;
                };
                let al: Vec<bool> = test.iter().zip(&ty).filter(|(&i, _)| all_p[i][m] >= tau).map(|(_, &y)| y).collect();
                let mut last: HashMap<u32, usize> = HashMap::new();
                let mut warned = 0usize;
                for (i, e) in c.iter().enumerate() {
                    if let Some(j) = last.insert(e.dev, i) {
                        warned += (i >= cut && e.t - c[j].t <= h_ms && all_p[j][m] >= tau) as usize;
                    }
                }
                let _ = writeln!(r, "| {} | {:.0} % | {tau:.3} | {:.1} % | {} | {:.1} % |", NAMES_A[m], 100.0 * target,
                    100.0 * al.iter().filter(|&&y| y).count() as f64 / al.len().max(1) as f64, al.len(), 100.0 * warned as f64 / n_test_creates as f64);
            }
        }
        r.push('\n');
    }
}

// ================================================================ B. p_create
const NAMES_B: [&str; 3] = ["logistic (installed family)", "GBDT", "logistic + GBDT"];

#[derive(Clone, Copy)]
struct Cfg {
    weighted: bool,
    depth: usize,
    rounds: usize,
    lambda: f64,
}

/// GBDT p_create: either case-control weights in the fit, or unweighted fit + prior correction of the odds
fn gbdt_p(x: &[Vec<f64>], y: &[bool], w: &[f64], c: Cfg, wneg: f64) -> impl Fn(&[f64]) -> f64 {
    let mean = w.iter().sum::<f64>() / w.len() as f64;
    let wu: Vec<f64> = if c.weighted { w.iter().map(|v| v / mean).collect() } else { vec![1.0; w.len()] };
    let p = Params { rounds: c.rounds, depth: c.depth, lr: 0.08, min_leaf_hess: if c.weighted { 0.01 } else { 3.0 }, lambda: c.lambda, n_thresholds: 24 };
    let m = Gbdt::fit(x, y, &wu, &p);
    let shift = if c.weighted { 0.0 } else { wneg.ln() };
    move |r: &[f64]| sigmoid(logit(m.predict(r)) - shift)
}

struct Fold {
    m: [M; 3],
    ci: [(f64, f64); 2],
    top: [(usize, f64); 3],
    cfg: String,
    n_pos: usize,
}

fn fold(rows: &[intel::dataset::Ex], train_end: usize, test_end: usize, wneg: f64) -> Fold {
    let x: Vec<Vec<f64>> = rows.iter().map(|e| e.x.clone()).collect();
    let y: Vec<bool> = rows.iter().map(|e| e.y > 0.5).collect();
    let w: Vec<f64> = rows.iter().map(|e| e.w).collect();
    let v = train_end * 8 / 10;
    // logistic: number of steps chosen on the newest 20 % of train
    let mut iters = (0.0f64, f64::INFINITY);
    for it in [300usize, 600, 1200, 2500, 5000] {
        let m = Logit::fit(&x[..v], &y[..v], &w[..v], it);
        let ll = metrics(&x[v..train_end].iter().map(|r| m.p(r)).collect::<Vec<_>>(), &y[v..train_end], &w[v..train_end]).ll;
        if ll < iters.1 {
            iters = (it as f64, ll);
        }
    }
    let mut best: Option<(f64, Cfg)> = None;
    for weighted in [false, true] {
        for depth in [1, 2, 3] {
            for rounds in [40, 100, 200] {
                for lambda in [1.0, 10.0] {
                    let c = Cfg { weighted, depth, rounds, lambda };
                    let m = gbdt_p(&x[..v], &y[..v], &w[..v], c, wneg);
                    let ll = metrics(&x[v..train_end].iter().map(|r| m(r)).collect::<Vec<_>>(), &y[v..train_end], &w[v..train_end]).ll;
                    if best.is_none_or(|b| ll < b.0) {
                        best = Some((ll, c));
                    }
                }
            }
        }
    }
    let c = best.expect("cfg").1;
    let lm = Logit::fit(&x[..train_end], &y[..train_end], &w[..train_end], iters.0 as usize);
    let gm = gbdt_p(&x[..train_end], &y[..train_end], &w[..train_end], c, wneg);
    let t = train_end..test_end;
    let lp: Vec<f64> = x[t.clone()].iter().map(|r| lm.p(r)).collect();
    let gp: Vec<f64> = x[t.clone()].iter().map(|r| gm(r)).collect();
    let ep: Vec<f64> = lp.iter().zip(&gp).map(|(&a, &b)| sigmoid((logit(a) + logit(b)) / 2.0)).collect();
    let (ty, tw) = (&y[t.clone()], &w[t.clone()]);
    let mut fid: HashMap<&str, u32> = HashMap::new();
    let group: Vec<u32> = rows[t].iter().map(|e| {
        let n = fid.len() as u32;
        *fid.entry(e.funder.as_str()).or_insert(n)
    }).collect();
    let all = [&lp, &gp, &ep];
    // top-100 by score: positives found, and precision once the negative sampling is undone
    let top = all.map(|p| {
        let mut ord: Vec<usize> = (0..p.len()).collect();
        ord.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
        let tp = ord.iter().take(100).filter(|&&i| ty[i]).count();
        let fp: f64 = ord.iter().take(100).filter(|&&i| !ty[i]).map(|&i| tw[i]).sum();
        (tp, tp as f64 / (tp as f64 + fp).max(1e-12))
    });
    Fold {
        m: all.map(|p| metrics(p, ty, tw)),
        ci: [boot_ll_diff(&gp, &lp, ty, tw, &group), boot_ll_diff(&ep, &lp, ty, tw, &group)],
        top,
        cfg: format!("logistic {} steps; GBDT {} depth {} trees {} lambda {}", iters.0, if c.weighted { "weighted" } else { "prior-corrected" }, c.depth, c.rounds, c.lambda),
        n_pos: ty.iter().filter(|&&v| v).count(),
    }
}

fn p_create(r: &mut String) {
    let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").expect("config")).expect("config");
    let wneg = 1000.0 / conf.get_f64("live_neg_per_mille").unwrap_or(10.0).max(1.0);
    let h_ms = (conf.get_f64("ml_label_horizon_h").unwrap_or(72.0) * 3_600_000.0) as u64;
    let ds = intel::dataset::pcreate_from_duckdb(intel::grpc_live::now_ms(), h_ms, wneg).expect("dataset");
    assert!(ds.recon.pass(), "dataset cleaner failed: {:?}", ds.recon.fails);
    let rows = ds.rows;
    let n = rows.len();
    let _ = writeln!(r, "## B. p_create (funding -> create within {} h)\n\n{n} rows ({} positive), negatives weighted {wneg}. Dataset hash {:016x}.\n", h_ms / 3_600_000, rows.iter().filter(|e| e.y > 0.5).count(), ds.hash);
    let folds = [("walk 1", n * 4 / 10, n * 6 / 10), ("walk 2", n * 6 / 10, n * 8 / 10), ("walk 3", n * 8 / 10, n), ("main (newest 30 %)", n * 7 / 10, n)];
    r.push_str("| fold | model | log-loss | PR-AUC | AUC | top-100: creators found | top-100 precision (corrected) | log-loss change vs logistic (95 %) |\n|---|---|--:|--:|--:|--:|--:|---|\n");
    let mut cfgs = String::new();
    for (name, a, b) in folds {
        let f = fold(&rows, a, b, wneg);
        for m in 0..3 {
            let ch = if m == 0 { "-".to_string() } else { format!("[{:+.5}, {:+.5}]", f.ci[m - 1].0, f.ci[m - 1].1) };
            let _ = writeln!(r, "| {name} ({} pos) | {} | {:.5} | {:.4} | {:.3} | {} | {:.1} % | {ch} |", f.n_pos, NAMES_B[m], f.m[m].ll, f.m[m].ap, f.m[m].auc, f.top[m].0, 100.0 * f.top[m].1);
        }
        let _ = writeln!(cfgs, "- {name}: {}", f.cfg);
    }
    let _ = writeln!(r, "\nSettings chosen inside train:\n{cfgs}");
    diagnose(r, &rows, wneg);
}


/// Is the GBDT gain real? (1) which features it leans on (log-loss rise when one column is shuffled on the test rows),
/// (2) value rate per class (a column filled for one class only would be a sampling artefact), (3) the gain with the
/// most-used feature groups removed.
fn diagnose(r: &mut String, rows: &[intel::dataset::Ex], wneg: f64) {
    use intel::pcreate::{FEATS, N_BASE};
    let n = rows.len();
    let cut = n * 7 / 10;
    let x: Vec<Vec<f64>> = rows.iter().map(|e| e.x.clone()).collect();
    let y: Vec<bool> = rows.iter().map(|e| e.y > 0.5).collect();
    let w: Vec<f64> = rows.iter().map(|e| e.w).collect();
    let cfg = Cfg { weighted: false, depth: 3, rounds: 200, lambda: 1.0 };
    let (ty, tw) = (&y[cut..], &w[cut..]);
    let m = gbdt_p(&x[..cut], &y[..cut], &w[..cut], cfg, wneg);
    let base: Vec<f64> = x[cut..].iter().map(|v| m(v)).collect();
    let base_ll = metrics(&base, ty, tw).ll;
    let mut imp: Vec<(f64, usize)> = (0..FEATS.len())
        .map(|j| {
            let mut col: Vec<f64> = x[cut..].iter().map(|v| v[j]).collect();
            let mut s = 0x2545_F491_4F6C_DD1Du64;
            for i in (1..col.len()).rev() {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                col.swap(i, (s % (i as u64 + 1)) as usize);
            }
            let p: Vec<f64> = x[cut..].iter().zip(&col).map(|(v, &c)| { let mut v = v.clone(); v[j] = c; m(&v) }).collect();
            (metrics(&p, ty, tw).ll - base_ll, j)
        })
        .collect();
    imp.sort_by(|a, b| b.0.total_cmp(&a.0));
    r.push_str("## C. Is the GBDT gain real?\n\nFeatures GBDT leans on (main split). `non-zero` = share of rows where the column is not 0, per class.\n\n| feature | log-loss rise when shuffled | non-zero in positives | non-zero in negatives |\n|---|--:|--:|--:|\n");
    let nz = |j: usize, c: bool| { let v: Vec<&Vec<f64>> = x.iter().zip(&y).filter(|(_, &t)| t == c).map(|(v, _)| v).collect(); 100.0 * v.iter().filter(|v| v[j] != 0.0).count() as f64 / v.len().max(1) as f64 };
    for &(d, j) in imp.iter().take(10) {
        let _ = writeln!(r, "| {} | {d:+.5} | {:.1} % | {:.1} % |", FEATS[j], nz(j, true), nz(j, false));
    }
    r.push_str("\nSame comparison with feature groups removed (main split, test = newest 30 %):\n\n| removed | logistic log-loss | logistic AUC | GBDT log-loss | GBDT AUC |\n|---|--:|--:|--:|--:|\n");
    let idx = |name: &str| FEATS.iter().position(|f| *f == name).unwrap_or(usize::MAX);
    let groups: [(&str, Vec<usize>); 4] = [
        ("nothing", vec![]),
        ("time of day and missing flags", ["hour_sin", "cu_price_missing", "cu_limit_missing", "a_since_prev_missing", "a_funded_unknown"].iter().map(|f| idx(f)).collect()),
        ("compute-unit price / limit", ["log_cu_price", "log_cu_limit", "cu_price_missing", "cu_limit_missing"].iter().map(|f| idx(f)).collect()),
        ("all 14 network features", (N_BASE..FEATS.len()).collect()),
    ];
    for (name, drop) in groups {
        let xd: Vec<Vec<f64>> = x.iter().map(|v| v.iter().enumerate().map(|(j, &a)| if drop.contains(&j) { 0.0 } else { a }).collect()).collect();
        let lm = Logit::fit(&xd[..cut], &y[..cut], &w[..cut], 5000);
        let gm = gbdt_p(&xd[..cut], &y[..cut], &w[..cut], cfg, wneg);
        let a = metrics(&xd[cut..].iter().map(|v| lm.p(v)).collect::<Vec<_>>(), ty, tw);
        let b = metrics(&xd[cut..].iter().map(|v| gm(v)).collect::<Vec<_>>(), ty, tw);
        let _ = writeln!(r, "| {name} | {:.5} | {:.3} | {:.5} | {:.3} |", a.ll, a.auc, b.ll, b.auc);
    }
}

fn main() {
    let mut r = String::from("# acclab — what beats the installed predictors on unseen data?\n\nLower log-loss / Brier is better; a 95 % interval entirely below 0 means better than the installed method.\n\n");
    known_creator(&mut r);
    p_create(&mut r);
    std::fs::create_dir_all("reports/intel/ml").expect("dir");
    std::fs::write("reports/intel/ml/acclab.md", &r).expect("write report");
    println!("{r}");
}
