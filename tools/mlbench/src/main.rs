//! mlbench (owner 12 Dec): which learner predicts best on OUR rows: our own GBDT (intel::gbdt), CatBoost (official
//! CLI, GPU) or XGBoost (official C library, GPU)? Every learner gets the SAME rows, the SAME time folds and the SAME
//! tuning budget. Read-only: nothing is installed.
//!
//! Protocol (time order, never shuffled):
//!  - the newest 50 % of rows is cut into 5 blocks; each block is tested once by a model trained only on OLDER rows
//!    (expanding window, walk-forward; rows within the purge gap before a block are left out)
//!  - inside each training part, the newest 25 % is an inner validation slice: every setting of every learner is
//!    fitted on the rest and judged there (log-loss); the best setting is refitted on the whole training part
//!    (nested time-series cross-validation: Bergmeir & Benitez 2012; Varma & Simon 2006)
//!  - pooled out-of-fold predictions -> log-loss, AUC, PR-AUC, accuracy, precision; 95 % intervals of the log-loss
//!    change are bootstrapped by sender (cluster bootstrap)
//!
//! Usage: mlbench ml1|ml2   (data: data/intel/ml/ml1_rows.csv, ml2_rows.csv written by `autotune export`)

use intel::gbdt::{Gbdt, Params};
use std::collections::BTreeMap;
use std::ffi::{CStr, CString};
use std::fmt::Write as _;
use std::os::raw::{c_char, c_float, c_int, c_void};
use std::process::Command;

const CATBOOST: &str = "/workspace/ml_tools/catboost/catboost";
const WORK: &str = "/tmp/mlbench";

// ---------------------------------------------------------------- XGBoost C API (libxgboost, official)
type Handle = *mut c_void;
#[link(name = "xgboost")]
extern "C" {
    fn XGBGetLastError() -> *const c_char;
    fn XGDMatrixCreateFromMat(data: *const c_float, nrow: u64, ncol: u64, missing: c_float, out: *mut Handle) -> c_int;
    fn XGDMatrixSetFloatInfo(h: Handle, field: *const c_char, array: *const c_float, len: u64) -> c_int;
    fn XGDMatrixFree(h: Handle) -> c_int;
    fn XGBoosterCreate(dmats: *const Handle, len: u64, out: *mut Handle) -> c_int;
    fn XGBoosterSetParam(h: Handle, name: *const c_char, value: *const c_char) -> c_int;
    fn XGBoosterUpdateOneIter(h: Handle, iter: c_int, dtrain: Handle) -> c_int;
    fn XGBoosterPredictFromDMatrix(h: Handle, dm: Handle, config: *const c_char, out_shape: *mut *const u64, out_dim: *mut u64, out_result: *mut *const c_float) -> c_int;
    fn XGBoosterFree(h: Handle) -> c_int;
}

fn xg(rc: c_int) {
    if rc != 0 {
        // SAFETY: XGBoost returns a valid C string describing the last error
        let e = unsafe { CStr::from_ptr(XGBGetLastError()) }.to_string_lossy().into_owned();
        panic!("xgboost: {e}");
    }
}

struct DMat(Handle);
impl DMat {
    fn new(x: &[&[f64]], y: &[f32], w: &[f32]) -> DMat {
        let ncol = x.first().map_or(0, |r| r.len());
        let flat: Vec<f32> = x.iter().flat_map(|r| r.iter().map(|&v| v as f32)).collect();
        let mut h: Handle = std::ptr::null_mut();
        // SAFETY: flat holds nrow * ncol floats; labels / weights hold nrow floats; XGBoost copies them
        unsafe {
            xg(XGDMatrixCreateFromMat(flat.as_ptr(), x.len() as u64, ncol as u64, f32::NAN, &mut h));
            let (l, wt) = (CString::new("label").unwrap(), CString::new("weight").unwrap());
            xg(XGDMatrixSetFloatInfo(h, l.as_ptr(), y.as_ptr(), y.len() as u64));
            xg(XGDMatrixSetFloatInfo(h, wt.as_ptr(), w.as_ptr(), w.len() as u64));
        }
        DMat(h)
    }
}
impl Drop for DMat {
    fn drop(&mut self) {
        // SAFETY: handle created by XGDMatrixCreateFromMat, freed once
        unsafe { XGDMatrixFree(self.0) };
    }
}
struct Booster(Handle);
impl Booster {
    fn train(d: &DMat, params: &[(&str, String)], rounds: usize) -> Booster {
        let mut h: Handle = std::ptr::null_mut();
        // SAFETY: one valid DMatrix handle; params are NUL-terminated strings that outlive the call
        unsafe {
            xg(XGBoosterCreate(&d.0, 1, &mut h));
            for (k, v) in params {
                let (k, v) = (CString::new(*k).unwrap(), CString::new(v.as_str()).unwrap());
                xg(XGBoosterSetParam(h, k.as_ptr(), v.as_ptr()));
            }
            for i in 0..rounds {
                xg(XGBoosterUpdateOneIter(h, i as c_int, d.0));
            }
        }
        Booster(h)
    }
    fn predict(&self, d: &DMat, n: usize, end: usize) -> Vec<f64> {
        let cfg = CString::new(format!("{{\"type\": 0, \"training\": false, \"iteration_begin\": 0, \"iteration_end\": {end}, \"strict_shape\": false}}")).unwrap();
        let (mut shape, mut dim, mut res): (*const u64, u64, *const c_float) = (std::ptr::null(), 0, std::ptr::null());
        // SAFETY: XGBoost owns the result buffer (n floats for binary:logistic) until the next call on this booster
        unsafe {
            xg(XGBoosterPredictFromDMatrix(self.0, d.0, cfg.as_ptr(), &mut shape, &mut dim, &mut res));
            std::slice::from_raw_parts(res, n).iter().map(|&v| f64::from(v)).collect()
        }
    }
}
impl Drop for Booster {
    fn drop(&mut self) {
        // SAFETY: handle created by XGBoosterCreate, freed once
        unsafe { XGBoosterFree(self.0) };
    }
}

// ---------------------------------------------------------------- data
struct Data {
    t: Vec<u64>,
    group: Vec<u32>,
    y: Vec<bool>,
    /// weight used to FIT (ML-1: sampled negatives 1, positives their weight)
    fw: Vec<f64>,
    /// weight used to JUDGE (ML-1: sampled negatives count 100 = the real population)
    ew: Vec<f64>,
    ret: Vec<f64>,
    x: Vec<Vec<f64>>,
    names: Vec<String>,
    /// log-odds shift of the 1-in-100 negative sample (King & Zeng 2001); 0 for ML-2
    shift: f64,
    purge_ms: u64,
}

fn load(task: &str, track_only: bool) -> Data {
    let path = format!("/workspace/wallet_intel/data/intel/ml/{task}_rows.csv");
    let s = std::fs::read_to_string(&path).expect("rows csv (run: autotune export)");
    let mut lines = s.lines();
    let head: Vec<&str> = lines.next().expect("header").split(',').collect();
    let ml2 = task == "ml2";
    let first = if ml2 { 6 } else { 4 };
    let mut d = Data { t: vec![], group: vec![], y: vec![], fw: vec![], ew: vec![], ret: vec![], x: vec![], names: head[first..].iter().map(|s| s.to_string()).collect(), shift: if ml2 { 0.0 } else { 100f64.ln() }, purge_ms: if ml2 { 3 * 3_600_000 } else { 3_600_000 } };
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        if ml2 && track_only && f[5] != "1" {
            continue;
        }
        let y = f[2] == "1";
        let w: f64 = f[3].parse().unwrap_or(1.0);
        d.t.push(f[0].parse().expect("t"));
        d.group.push(f[1].parse().expect("group"));
        d.y.push(y);
        d.fw.push(if ml2 { 1.0 } else if y { w } else { 1.0 });
        d.ew.push(if ml2 { 1.0 } else { w });
        d.ret.push(if ml2 { f[4].parse().unwrap_or(0.0) } else { 0.0 });
        d.x.push(f[first..].iter().map(|v| v.parse::<f64>().unwrap_or(f64::NAN)).collect());
    }
    d
}

fn unshift(p: f64, sh: f64) -> f64 {
    if sh == 0.0 {
        return p;
    }
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    1.0 / (1.0 + (-((p / (1.0 - p)).ln() - sh)).exp())
}

fn ll(p: f64, y: bool) -> f64 {
    -(if y { p } else { 1.0 - p }).clamp(1e-9, 1.0).ln()
}

fn logloss(d: &Data, idx: &[usize], p: &[f64]) -> f64 {
    idx.iter().zip(p).map(|(&i, &q)| d.ew[i] * ll(q, d.y[i])).sum::<f64>() / idx.iter().map(|&i| d.ew[i]).sum::<f64>().max(1e-12)
}

/// weighted (AUC, average precision)
fn ranks(d: &Data, idx: &[usize], p: &[f64]) -> (f64, f64) {
    let mut o: Vec<usize> = (0..p.len()).collect();
    o.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
    let (mut tp, mut fp, mut auc, mut ap, mut i) = (0.0, 0.0, 0.0, 0.0, 0);
    while i < o.len() {
        let (mut dt, mut df, v) = (0.0, 0.0, p[o[i]]);
        while i < o.len() && p[o[i]] == v {
            let r = idx[o[i]];
            if d.y[r] { dt += d.ew[r] } else { df += d.ew[r] }
            i += 1;
        }
        auc += df * (tp + dt / 2.0);
        tp += dt;
        fp += df;
        ap += dt * tp / (tp + fp);
    }
    (auc / (tp * fp).max(1e-12), ap / tp.max(1e-12))
}

// ---------------------------------------------------------------- learners
#[derive(Clone, Debug)]
enum Cfg {
    Base,
    Ours { depth: usize, rounds: usize, lr: f64, leaf: f64, lambda: f64 },
    /// `extra`: further CatBoost CLI flags (random strength, bagging temperature, ...)
    Cat { depth: usize, lr: f64, l2: f64, iters: usize, extra: Vec<String> },
    /// `extra`: further XGBoost parameters (subsample, colsample_bytree, gamma, alpha, ...)
    Xgb { depth: usize, eta: f64, mcw: f64, lambda: f64, rounds: usize, extra: Vec<(String, String)> },
}

impl Cfg {
    fn name(&self) -> String {
        match self {
            Cfg::Base => "base rate".into(),
            Cfg::Ours { depth, rounds, lr, leaf, lambda } => format!("ours depth {depth}, {rounds} trees, lr {lr}, min_leaf {leaf}, lambda {lambda}"),
            Cfg::Cat { depth, lr, l2, iters, extra } => format!("CatBoost depth {depth}, lr {lr}, l2 {l2}, {iters} trees {}", extra.join(" ")),
            Cfg::Xgb { depth, eta, mcw, lambda, rounds, extra } => format!("XGBoost depth {depth}, eta {eta}, min_child_weight {mcw}, lambda {lambda}, {rounds} trees {}", extra.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ")),
        }
    }
}

/// owner 12 Dec: "thousands of simulations": `n` random settings per learner from wide ranges (random search,
/// Bergstra & Bengio, JMLR 2012). The choice is still made on the inner validation only, so the out-of-fold
/// numbers stay honest however many settings are tried.
fn wide(kind: &str, n: usize) -> Vec<Cfg> {
    let mut s = 0x2545_F491_4F6C_DD1Du64 ^ kind.len() as u64;
    let mut pick = |k: usize| -> usize {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s % k as u64) as usize
    };
    let mut g = vec![];
    for _ in 0..n {
        match kind {
            "ours" => {
                let (d, r, lr, leaf, lam) = ([1, 2, 3, 4, 5], [50, 100, 200, 400, 800], [0.01, 0.02, 0.05, 0.1, 0.2], [1.0, 3.0, 5.0, 10.0, 20.0, 40.0], [0.0, 0.5, 1.0, 3.0, 10.0]);
                g.push(Cfg::Ours { depth: d[pick(5)], rounds: r[pick(5)], lr: lr[pick(5)], leaf: leaf[pick(6)], lambda: lam[pick(5)] });
            }
            "cat" => {
                let (d, lr, l2, rs, bt) = ([2, 3, 4, 5, 6, 7, 8, 10], [0.01, 0.03, 0.05, 0.1, 0.2], [0.5, 1.0, 3.0, 5.0, 10.0, 30.0], ["0.5", "1", "2", "5"], ["0", "0.5", "1", "3"]);
                let extra = vec!["--random-strength".to_string(), rs[pick(4)].to_string(), "--bagging-temperature".to_string(), bt[pick(4)].to_string()];
                g.push(Cfg::Cat { depth: d[pick(8)], lr: lr[pick(5)], l2: l2[pick(6)], iters: 2000, extra });
            }
            "xgb" => {
                let (d, eta, mcw, lam) = ([2, 3, 4, 5, 6, 7, 8], [0.01, 0.03, 0.05, 0.1, 0.2, 0.3], [0.5, 1.0, 3.0, 5.0, 10.0, 20.0], [0.0, 1.0, 3.0, 10.0, 30.0]);
                let (alpha, sub, col, gamma) = (["0", "0.1", "1", "5"], ["0.5", "0.7", "0.8", "1"], ["0.5", "0.7", "0.8", "1"], ["0", "0.1", "0.5", "1", "3"]);
                let extra = vec![("alpha".to_string(), alpha[pick(4)].to_string()), ("subsample".to_string(), sub[pick(4)].to_string()), ("colsample_bytree".to_string(), col[pick(4)].to_string()), ("gamma".to_string(), gamma[pick(5)].to_string())];
                g.push(Cfg::Xgb { depth: d[pick(7)], eta: eta[pick(6)], mcw: mcw[pick(6)], lambda: lam[pick(5)], rounds: 1000, extra });
            }
            _ => return vec![Cfg::Base],
        }
    }
    g
}

fn grid(kind: &str) -> Vec<Cfg> {
    let n: usize = std::env::var("MLBENCH_WIDE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    if n > 0 {
        let per = match kind { "ours" => n * 2, "cat" => n / 5, _ => n };
        return wide(kind, per.max(1));
    }
    let mut g = vec![];
    match kind {
        "ours" => {
            for depth in [2, 3, 4] {
                for rounds in [100, 300] {
                    for lr in [0.05, 0.1] {
                        for leaf in [5.0, 20.0] {
                            g.push(Cfg::Ours { depth, rounds, lr, leaf, lambda: 1.0 });
                        }
                    }
                }
            }
        }
        "cat" => {
            for depth in [4, 6, 8] {
                for lr in [0.03, 0.1] {
                    for l2 in [1.0, 3.0, 10.0] {
                        g.push(Cfg::Cat { depth, lr, l2, iters: 2000, extra: vec![] });
                    }
                }
            }
        }
        "xgb" => {
            for depth in [3, 5, 7] {
                for eta in [0.05, 0.15] {
                    for mcw in [1.0, 10.0] {
                        for lambda in [1.0, 10.0] {
                            g.push(Cfg::Xgb { depth, eta, mcw, lambda, rounds: 1500, extra: vec![] });
                        }
                    }
                }
            }
        }
        _ => g.push(Cfg::Base),
    }
    g
}

struct Ctx {
    cat_task: &'static str,
}

/// fit on `tr`, predict `te`; with `val` (inner validation) returns also the best number of rounds found there.
/// Predictions are on the REAL scale (shift undone).
fn run(cx: &Ctx, d: &Data, c: &Cfg, tr: &[usize], te: &[usize], val: Option<&[usize]>) -> (Vec<f64>, Cfg) {
    let rows = |ix: &[usize]| -> Vec<&[f64]> { ix.iter().map(|&i| d.x[i].as_slice()).collect() };
    match c {
        Cfg::Base => {
            let p = tr.iter().filter(|&&i| d.y[i]).map(|&i| d.fw[i]).sum::<f64>() / tr.iter().map(|&i| d.fw[i]).sum::<f64>().max(1e-12);
            (vec![unshift(p.clamp(1e-6, 1.0 - 1e-6), d.shift); te.len()], c.clone())
        }
        Cfg::Ours { depth, rounds, lr, leaf, lambda } => {
            let x: Vec<Vec<f64>> = tr.iter().map(|&i| d.x[i].iter().map(|v| if v.is_nan() { 0.0 } else { *v }).collect()).collect();
            let y: Vec<bool> = tr.iter().map(|&i| d.y[i]).collect();
            let w: Vec<f64> = tr.iter().map(|&i| d.fw[i]).collect();
            let m = Gbdt::fit(&x, &y, &w, &Params { rounds: *rounds, depth: *depth, lr: *lr, min_leaf_hess: *leaf, lambda: *lambda, n_thresholds: 24 });
            let p = te.iter().map(|&i| unshift(m.predict(&d.x[i].iter().map(|v| if v.is_nan() { 0.0 } else { *v }).collect::<Vec<_>>()), d.shift)).collect();
            (p, c.clone())
        }
        Cfg::Xgb { depth, eta, mcw, lambda, rounds, extra } => {
            let lab = |ix: &[usize]| -> Vec<f32> { ix.iter().map(|&i| f32::from(u8::from(d.y[i]))).collect() };
            let wt = |ix: &[usize]| -> Vec<f32> { ix.iter().map(|&i| d.fw[i] as f32).collect() };
            let dtr = DMat::new(&rows(tr), &lab(tr), &wt(tr));
            let mut params = vec![("objective", "binary:logistic".to_string()), ("device", "cuda".to_string()), ("tree_method", "hist".to_string()), ("max_depth", depth.to_string()), ("eta", eta.to_string()), ("min_child_weight", mcw.to_string()), ("lambda", lambda.to_string()), ("seed", "7".to_string()), ("verbosity", "0".to_string())];
            for (k, v) in extra {
                params.push((k.as_str(), v.clone()));
            }
            for (k, v) in [("subsample", "0.8"), ("colsample_bytree", "0.8")] {
                if !extra.iter().any(|e| e.0 == k) {
                    params.push((k, v.to_string()));
                }
            }
            let b = Booster::train(&dtr, &params, *rounds);
            let mut best = *rounds;
            if let Some(v) = val {
                let dv = DMat::new(&rows(v), &lab(v), &wt(v));
                let mut bl = f64::MAX;
                for end in (10..=*rounds).step_by(10) {
                    let p: Vec<f64> = b.predict(&dv, v.len(), end).into_iter().map(|q| unshift(q, d.shift)).collect();
                    let l = logloss(d, v, &p);
                    if l < bl {
                        bl = l;
                        best = end;
                    }
                }
            }
            let dte = DMat::new(&rows(te), &lab(te), &wt(te));
            let p = b.predict(&dte, te.len(), best).into_iter().map(|q| unshift(q, d.shift)).collect();
            (p, Cfg::Xgb { depth: *depth, eta: *eta, mcw: *mcw, lambda: *lambda, rounds: best, extra: extra.clone() })
        }
        Cfg::Cat { depth, lr, l2, iters, extra } => {
            let dir = format!("{WORK}/cat{}", std::process::id());
            std::fs::create_dir_all(&dir).expect("work dir");
            let write = |name: &str, ix: &[usize]| {
                let mut s = String::new();
                for &i in ix {
                    let _ = write!(s, "{}\t{}", u8::from(d.y[i]), d.fw[i]);
                    for v in &d.x[i] {
                        if v.is_nan() { s.push_str("\tnan") } else { let _ = write!(s, "\t{v}"); }
                    }
                    s.push('\n');
                }
                std::fs::write(format!("{dir}/{name}"), s).expect("pool");
            };
            let mut cd = String::from("0\tLabel\n1\tWeight\n");
            for (j, nm) in d.names.iter().enumerate() {
                let _ = writeln!(cd, "{}\tNum\t{}", j + 2, nm);
            }
            std::fs::write(format!("{dir}/cd"), cd).expect("cd");
            write("train.tsv", tr);
            write("test.tsv", te);
            let mut args: Vec<String> = ["fit", "--learn-set", &format!("{dir}/train.tsv"), "--column-description", &format!("{dir}/cd"), "--loss-function", "Logloss", "--task-type", cx.cat_task, "--depth", &depth.to_string(), "--learning-rate", &lr.to_string(), "--l2-leaf-reg", &l2.to_string(), "--iterations", &iters.to_string(), "--random-seed", "7", "-m", &format!("{dir}/model.bin"), "--train-dir", &format!("{dir}/info"), "--logging-level", "Silent"].iter().map(|s| s.to_string()).collect();
            if cx.cat_task == "CPU" {
                args.extend(["--thread-count".to_string(), "32".to_string()]);
            }
            args.extend(extra.iter().cloned());
            if let Some(v) = val {
                write("val.tsv", v);
                args.extend(["--test-set", &format!("{dir}/val.tsv"), "--od-type", "Iter", "--od-wait", "100", "--use-best-model", "true"].iter().map(|s| s.to_string()));
            }
            let st = Command::new(CATBOOST).args(&args).output().expect("catboost");
            assert!(st.status.success(), "catboost fit: {}", String::from_utf8_lossy(&st.stderr));
            let mut best = *iters;
            if val.is_some() {
                // best iteration on the inner validation = number of trees the saved model kept
                let te_err = std::fs::read_to_string(format!("{dir}/info/test_error.tsv")).unwrap_or_default();
                let errs: Vec<f64> = te_err.lines().skip(1).filter_map(|l| l.split('\t').nth(1).and_then(|v| v.parse().ok())).collect();
                if let Some((k, _)) = errs.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)) {
                    best = k + 1;
                }
            }
            let out = Command::new(CATBOOST).args(["calc", "--input-path", &format!("{dir}/test.tsv"), "--column-description", &format!("{dir}/cd"), "-m", &format!("{dir}/model.bin"), "--output-path", &format!("{dir}/pred.tsv"), "--prediction-type", "Probability"]).output().expect("catboost calc");
            assert!(out.status.success(), "catboost calc: {}", String::from_utf8_lossy(&out.stderr));
            let pred = std::fs::read_to_string(format!("{dir}/pred.tsv")).expect("pred");
            let p: Vec<f64> = pred.lines().skip(1).map(|l| unshift(l.split('\t').next_back().and_then(|v| v.parse().ok()).unwrap_or(0.5), d.shift)).collect();
            assert_eq!(p.len(), te.len(), "catboost prediction count");
            (p, Cfg::Cat { depth: *depth, lr: *lr, l2: *l2, iters: best, extra: extra.clone() })
        }
    }
}

fn purge(d: &Data, ix: impl Iterator<Item = usize>, before: u64) -> Vec<usize> {
    ix.filter(|&i| d.t[i].saturating_add(d.purge_ms) <= before).collect()
}

/// nested walk-forward: pooled out-of-fold predictions of one learner family, plus the chosen setting per fold
/// Platt scaling (Platt 1999): fit p -> sigmoid(a * logit p + b) on the inner validation predictions, weighted by
/// the judging weights, so an over-confident learner is pulled back to honest probabilities
fn platt(d: &Data, idx: &[usize], p: &[f64]) -> (f64, f64) {
    let z: Vec<f64> = p.iter().map(|&q| { let q = q.clamp(1e-9, 1.0 - 1e-9); (q / (1.0 - q)).ln() }).collect();
    let (mut a, mut b) = (1.0f64, 0.0f64);
    for _ in 0..100 {
        let (mut ga, mut gb, mut haa, mut hab, mut hbb) = (0.0, 0.0, 1e-9, 0.0, 1e-9);
        for (k, &i) in idx.iter().enumerate() {
            let q = 1.0 / (1.0 + (-(a * z[k] + b)).exp());
            let e = d.ew[i] * (q - f64::from(u8::from(d.y[i])));
            let h = d.ew[i] * q * (1.0 - q);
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

fn apply_platt(p: f64, c: (f64, f64)) -> f64 {
    let q = p.clamp(1e-9, 1.0 - 1e-9);
    1.0 / (1.0 + (-(c.0 * (q / (1.0 - q)).ln() + c.1)).exp())
}

/// returns (raw pooled predictions, Platt-calibrated pooled predictions)
fn bench(cx: &Ctx, d: &Data, kind: &str, folds: &[(Vec<usize>, Vec<usize>)], log: &mut String) -> (Vec<f64>, Vec<f64>) {
    let (mut pooled, mut pooled_cal) = (vec![], vec![]);
    for (f, (tr, te)) in folds.iter().enumerate() {
        let cut = tr.len() * 3 / 4;
        let inner_fit = purge(d, tr[..cut].iter().copied(), d.t[tr[cut]]);
        let inner_val: Vec<usize> = tr[cut..].to_vec();
        let mut best: Option<(f64, Cfg, Vec<f64>)> = None;
        for c in grid(kind) {
            let (p, tuned) = run(cx, d, &c, &inner_fit, &inner_val, Some(&inner_val));
            let l = logloss(d, &inner_val, &p);
            if best.as_ref().is_none_or(|b| l < b.0) {
                best = Some((l, tuned, p));
            }
        }
        let (vl, c, pv) = best.expect("grid");
        let cal = if kind == "base" { (1.0, 0.0) } else { platt(d, &inner_val, &pv) };
        let (p, _) = run(cx, d, &c, tr, te, None);
        let pc: Vec<f64> = p.iter().map(|&q| apply_platt(q, cal)).collect();
        let _ = writeln!(log, "| {kind} | {} | {} | {vl:.5} | {} (Platt a {:.3}, b {:+.3}) | {:.5} / calibrated {:.5} |", f + 1, tr.len(), c.name(), cal.0, cal.1, logloss(d, te, &p), logloss(d, te, &pc));
        pooled.extend(p);
        pooled_cal.extend(pc);
    }
    (pooled, pooled_cal)
}

/// 95 % interval of the pooled log-loss change new - old, resampling whole senders (Bonferroni over k comparisons)
fn boot(d: &Data, idx: &[usize], new: &[f64], old: &[f64], k: usize) -> (f64, f64) {
    let mut per: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    for (j, &i) in idx.iter().enumerate() {
        let e = per.entry(d.group[i]).or_default();
        e.0 += d.ew[i] * (ll(new[j], d.y[i]) - ll(old[j], d.y[i]));
        e.1 += d.ew[i];
    }
    let v: Vec<(f64, f64)> = per.into_values().collect();
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    let mut r: Vec<f64> = (0..4000)
        .map(|_| {
            let (mut a, mut b) = (0.0, 0.0);
            for _ in 0..v.len() {
                let e = v[(next() % v.len() as u64) as usize];
                a += e.0;
                b += e.1;
            }
            a / b.max(1e-12)
        })
        .collect();
    r.sort_by(|a, b| a.total_cmp(b));
    let e = ((r.len() as f64 * 0.025 / k.max(1) as f64) as usize).min(r.len() / 2);
    (r[e], r[r.len() - 1 - e])
}

/// owner 12 Dec "find the root cause": learning curve. Fixed test = the newest 25 % (purged). Train on only the
/// newest 1/8, 1/4, 1/2 and all of the older rows (same tuning as bench: settings chosen on the newest 25 % of the
/// training part). If the test log-loss keeps falling as rows are added, more data is what the model lacks.
fn curve(cx: &Ctx, task: &str) {
    let sets: Vec<(&str, Data)> = if task == "ml2" { vec![("all coins", load("ml2", false)), ("coins whose sender has a track record", load("ml2", true))] } else { vec![("all rows", load("ml1", false))] };
    let mut r = format!("# Learning curve {task}: does more training data help?\n\nTest = newest 25 % (never used for training or tuning). Training = the newest part of the older rows.\n");
    for (label, d) in &sets {
        let n = d.t.len();
        let a = n * 3 / 4;
        let te: Vec<usize> = (a..n).collect();
        let older = purge(d, 0..a, d.t[a]);
        let npos = te.iter().filter(|&&i| d.y[i]).count();
        let _ = writeln!(r, "\n## {task}: {label}\n\n{n} rows; test {} rows ({npos} positives).\n\n| training rows | learner | test log-loss | vs base rate | AUC |\n|--:|---|--:|--:|--:|", te.len());
        for div in [8usize, 4, 2, 1] {
            let tr: Vec<usize> = older[older.len() - older.len() / div..].to_vec();
            // the inner fit part (older 3/4, purged before the inner validation) must not be empty
            let cut = tr.len() * 3 / 4;
            let fit = if cut < tr.len() { purge(d, tr[..cut].iter().copied(), d.t[tr[cut]]).len() } else { 0 };
            if tr.len() < 40 || fit < 30 {
                let _ = writeln!(r, "| {} | (skipped: only {fit} rows left to fit after the purge gap) | - | - | - |", tr.len());
                continue;
            }
            let mut log = String::new();
            let folds = vec![(tr.clone(), te.clone())];
            let (pb, _) = bench(cx, d, "base", &folds, &mut log);
            let lb = logloss(d, &te, &pb);
            for kind in ["ours", "xgb"] {
                let (p, _) = bench(cx, d, kind, &folds, &mut log);
                let l = logloss(d, &te, &p);
                let _ = writeln!(r, "| {} | {kind} | {l:.5} | {:+.5} | {:.3} |", tr.len(), l - lb, ranks(d, &te, &p).0);
            }
            let _ = writeln!(r, "| {} | base rate | {lb:.5} | 0 | 0.500 |", tr.len());
            eprintln!("curve {task} {label} {} rows done", tr.len());
        }
    }
    let out = format!("/workspace/wallet_intel/reports/intel/ml/learning_curve_{task}.md");
    std::fs::write(&out, &r).expect("report");
    println!("{r}");
}

fn main() {
    let task = std::env::args().nth(1).unwrap_or_else(|| "ml2".into());
    std::fs::create_dir_all(WORK).expect("work");
    // CatBoost on the GPU when its CUDA build runs on this card, otherwise on 32 CPU threads
    let probe = Command::new(CATBOOST).args(["fit", "--help"]).output();
    let cx = Ctx { cat_task: if std::env::var("CAT_CPU").is_ok() || probe.is_err() { "CPU" } else { "GPU" } };
    if task == "curve" {
        let t = std::env::args().nth(2).unwrap_or_else(|| "ml2".into());
        curve(&cx, &t);
        return;
    }
    let sets: Vec<(&str, Data)> = if task == "ml2" { vec![("all coins", load("ml2", false)), ("coins whose sender has a track record", load("ml2", true))] } else { vec![("all rows", load("ml1", false))] };
    let mut r = format!("# mlbench {task}: our GBDT vs CatBoost vs XGBoost (same rows, same time folds, same tuning)\n\nNested walk-forward: the newest 50 % is cut into 5 blocks, each tested once by a model trained only on older rows; settings are chosen on the newest 25 % of each training part. CatBoost task type: {}. XGBoost: CUDA.\n", cx.cat_task);
    for (label, d) in &sets {
        let n = d.t.len();
        let start = n / 2;
        let folds: Vec<(Vec<usize>, Vec<usize>)> = (0..5)
            .map(|f| {
                let a = start + (n - start) * f / 5;
                let b = start + (n - start) * (f + 1) / 5;
                (purge(d, 0..a, d.t[a]), (a..b).collect())
            })
            .collect();
        let te: Vec<usize> = folds.iter().flat_map(|f| f.1.clone()).collect();
        let npos = te.iter().filter(|&&i| d.y[i]).count();
        let _ = writeln!(r, "\n## {task}: {label}\n\n{n} rows, {} tested out-of-fold ({npos} positives).\n\n| learner | fold | train rows | chosen setting | inner val log-loss | fold test log-loss |\n|---|--:|--:|---|--:|--:|", te.len());
        let mut res: Vec<(&str, Vec<f64>)> = vec![];
        for (kind, name, cname) in [("base", "base rate (no model)", ""), ("ours", "our GBDT", "our GBDT + Platt"), ("cat", "CatBoost", "CatBoost + Platt"), ("xgb", "XGBoost", "XGBoost + Platt")] {
            let t0 = std::time::Instant::now();
            let (p, pc) = bench(&cx, d, kind, &folds, &mut r);
            eprintln!("{task} {label} {name}: {:.0} s", t0.elapsed().as_secs_f64());
            res.push((name, p));
            if !cname.is_empty() {
                res.push((cname, pc));
            }
        }
        let _ = writeln!(r, "\n| learner | log-loss | AUC | PR-AUC | accuracy (p >= 0.5) | change vs base rate [95 %, Bonferroni k=6] | change vs our GBDT [95 %] |\n|---|--:|--:|--:|--:|---|---|");
        for (name, p) in &res {
            let (auc, ap) = ranks(d, &te, p);
            let acc = te.iter().zip(p).map(|(&i, &q)| d.ew[i] * f64::from(u8::from((q >= 0.5) == d.y[i]))).sum::<f64>() / te.iter().map(|&i| d.ew[i]).sum::<f64>();
            let vb = if *name == res[0].0 { "-".to_string() } else { let (lo, hi) = boot(d, &te, p, &res[0].1, 6); format!("[{lo:+.5}, {hi:+.5}]") };
            let vo = if *name == res[0].0 || *name == res[1].0 { "-".to_string() } else { let (lo, hi) = boot(d, &te, p, &res[1].1, 5); format!("[{lo:+.5}, {hi:+.5}]") };
            let _ = writeln!(r, "| {name} | {:.5} | {auc:.3} | {ap:.3} | {:.1} % | {vb} | {vo} |", logloss(d, &te, p), acc * 100.0);
        }
        // precision: of the rows a learner rates highest, how many are really positive
        let _ = writeln!(r, "\n| learner | right among top 10 % | right among top 25 % | right among p >= 0.5 (count) |\n|---|--:|--:|--:|");
        for (name, p) in &res {
            let mut o: Vec<usize> = (0..te.len()).collect();
            o.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
            let prec = |k: usize| -> f64 { let s = &o[..k.max(1)]; s.iter().map(|&j| d.ew[te[j]] * f64::from(u8::from(d.y[te[j]]))).sum::<f64>() / s.iter().map(|&j| d.ew[te[j]]).sum::<f64>().max(1e-12) };
            let hi: Vec<usize> = (0..te.len()).filter(|&j| p[j] >= 0.5).collect();
            let ph = if hi.is_empty() { "-".to_string() } else { format!("{:.1} % ({})", 100.0 * hi.iter().map(|&j| d.ew[te[j]] * f64::from(u8::from(d.y[te[j]]))).sum::<f64>() / hi.iter().map(|&j| d.ew[te[j]]).sum::<f64>(), hi.len()) };
            let _ = writeln!(r, "| {name} | {:.1} % | {:.1} % | {ph} |", prec(te.len() / 10) * 100.0, prec(te.len() / 4) * 100.0);
        }
        if task == "ml2" {
            // our fast-trade profit when buying only the top part of each learner's ranking
            let _ = writeln!(r, "\n| learner | buy all: mean return | buy top 50 %: mean | buy top 25 %: mean | buy top 10 %: mean |\n|---|--:|--:|--:|--:|");
            for (name, p) in &res {
                let mut o: Vec<usize> = (0..te.len()).collect();
                o.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
                let m = |k: usize| -> f64 { let s = &o[..k.max(1)]; s.iter().map(|&j| d.ret[te[j]]).sum::<f64>() / s.len() as f64 * 100.0 };
                if *name == res[0].0 { let _ = writeln!(r, "| {name} | {:+.1} % | - | - | - |", m(te.len())); continue; }
                let _ = writeln!(r, "| {name} | {:+.1} % | {:+.1} % | {:+.1} % | {:+.1} % |", m(te.len()), m(te.len() / 2), m(te.len() / 4), m(te.len() / 10));
            }
        }
    }
    let tag = std::env::var("MLBENCH_WIDE").map(|n| format!("_wide{n}")).unwrap_or_default();
    let out = format!("/workspace/wallet_intel/reports/intel/ml/mlbench_{task}{tag}.md");
    std::fs::write(&out, &r).expect("report");
    println!("{r}");
}
