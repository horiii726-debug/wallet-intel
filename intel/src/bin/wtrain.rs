//! wtrain — walk-forward trainer for any tabular label (owner 14 Dec 2026), std only.
//! Used for ML-1 (who creates a coin) and ML-2 (is the coin good), same rules for both.
//!
//! Input TSV with a header: `ms` (event time), `y` (0/1), then numeric feature columns (`-` or empty = missing,
//! stored as NaN and sent to the left by every split... so missing is replaced by -1e9, a value no feature uses).
//! Split by time: oldest 50 % = train, next 20 % = validation (settings chosen here, then calibration fitted here),
//! newest 30 % = test, never seen before the final numbers. A PURGE gap after train and after validation drops rows
//! whose label window could overlap the next part.
//!
//! Usage: `wtrain FILE PURGE_MS OUT_PREFIX [feature,feature,...]` (default: every column but ms and y)
//! Output: OUT_PREFIX.md (metrics), OUT_PREFIX.model (trees), OUT_PREFIX.test.tsv (ms, y, p on the test part)
use intel::calib::{CalKind, Calibrator};
use intel::gbdt::{Gbdt, Params};
use std::fmt::Write as _;

fn logloss(p: &[f64], y: &[bool]) -> f64 {
    p.iter().zip(y).map(|(&q, &t)| { let q = q.clamp(1e-6, 1.0 - 1e-6); if t { -q.ln() } else { -(1.0 - q).ln() } }).sum::<f64>() / p.len().max(1) as f64
}

fn auc(p: &[f64], y: &[bool]) -> f64 {
    let mut v: Vec<(f64, bool)> = p.iter().copied().zip(y.iter().copied()).collect();
    v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let (mut rank_sum, mut npos, mut i) = (0.0, 0.0, 0);
    while i < v.len() {
        let mut j = i;
        while j < v.len() && v[j].0 == v[i].0 { j += 1; }
        let avg = (i + j + 1) as f64 / 2.0;
        for item in &v[i..j] { if item.1 { rank_sum += avg; npos += 1.0; } }
        i = j;
    }
    let nneg = v.len() as f64 - npos;
    if npos == 0.0 || nneg == 0.0 { return 0.5; }
    (rank_sum - npos * (npos + 1.0) / 2.0) / (npos * nneg)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 {
        eprintln!("usage: wtrain FILE PURGE_MS OUT_PREFIX [features]");
        std::process::exit(2);
    }
    let purge: i64 = a[2].parse().expect("PURGE_MS");
    let txt = std::fs::read_to_string(&a[1]).expect("read FILE");
    let mut lines = txt.lines();
    let head: Vec<&str> = lines.next().expect("header").split('\t').collect();
    let col = |n: &str| head.iter().position(|h| *h == n).unwrap_or_else(|| panic!("column {n} missing"));
    let (ims, iy) = (col("ms"), col("y"));
    let feats: Vec<usize> = match a.get(4) {
        Some(list) => list.split(',').map(col).collect(),
        None => (0..head.len()).filter(|&i| i != ims && i != iy).collect(),
    };
    let mut rows: Vec<(i64, bool, Vec<f64>)> = lines.filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let ms = f.get(ims)?.parse().ok()?;
        let y = matches!(*f.get(iy)?, "1" | "true");
        let x = feats.iter().map(|&i| f.get(i).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(-1e9)).collect();
        Some((ms, y, x))
    }).collect();
    rows.sort_by_key(|r| r.0);
    let n = rows.len();
    let (a_end, b_end) = (n * 50 / 100, n * 70 / 100);
    let t_a = rows[a_end].0;
    let t_b = rows[b_end].0;
    let part = |lo: i64, hi: i64| -> Vec<&(i64, bool, Vec<f64>)> { rows.iter().filter(|r| r.0 >= lo && r.0 < hi).collect() };
    let train: Vec<_> = rows.iter().filter(|r| r.0 < t_a - purge).collect();
    let val = part(t_a, t_b - purge);
    let test = part(t_b, i64::MAX);
    let xy = |s: &[&(i64, bool, Vec<f64>)]| -> (Vec<Vec<f64>>, Vec<bool>) { (s.iter().map(|r| r.2.clone()).collect(), s.iter().map(|r| r.1).collect()) };
    let (xtr, ytr) = xy(&train);
    let (xva, yva) = xy(&val);
    let (xte, yte) = xy(&test);
    let base = ytr.iter().filter(|&&b| b).count() as f64 / ytr.len().max(1) as f64;

    // settings chosen on validation log-loss
    let mut best: Option<(f64, Params)> = None;
    for depth in [2, 3, 4] {
        for rounds in [100, 300] {
            for lr in [0.05, 0.1] {
                for mlh in [2.0, 10.0] {
                    let p = Params { rounds, depth, lr, min_leaf_hess: mlh, lambda: 1.0, n_thresholds: 32 };
                    let m = Gbdt::fit(&xtr, &ytr, &vec![1.0; ytr.len()], &p);
                    let pv: Vec<f64> = xva.iter().map(|x| m.predict(x)).collect();
                    let ll = logloss(&pv, &yva);
                    if best.as_ref().is_none_or(|b| ll < b.0) { best = Some((ll, p)); }
                }
            }
        }
    }
    let (val_ll, params) = best.unwrap();
    let model = Gbdt::fit(&xtr, &ytr, &vec![1.0; ytr.len()], &params);
    let sva: Vec<f64> = xva.iter().map(|x| model.predict(x)).collect();
    let cal = Calibrator::fit(CalKind::Platt, &sva, &yva);
    let pte: Vec<f64> = xte.iter().map(|x| cal.predict(model.predict(x))).collect();
    let pte_raw: Vec<f64> = xte.iter().map(|x| model.predict(x)).collect();
    let base_te = vec![base; yte.len()];

    let mut r = String::new();
    let names: Vec<&str> = feats.iter().map(|&i| head[i]).collect();
    writeln!(r, "# wtrain: {}\n", a[1]).unwrap();
    writeln!(r, "Rows {n}: train {} (to {t_a}), validation {}, test {} (from {t_b}, newest 30 %). Purge {} s. Features: {}.\n", train.len(), val.len(), test.len(), purge / 1000, names.join(", ")).unwrap();
    writeln!(r, "Settings chosen on validation: depth {}, rounds {}, lr {}, min_leaf_hess {} (validation log-loss {val_ll:.5}).\n", params.depth, params.rounds, params.lr, params.min_leaf_hess).unwrap();
    let pos_te = yte.iter().filter(|&&b| b).count();
    writeln!(r, "| Test (newest 30 %) | value |\n|---|--:|\n| rows / positives | {} / {pos_te} |\n| log-loss, no model (train base rate {base:.4}) | {:.5} |\n| log-loss, model (calibrated) | {:.5} |\n| log-loss, model (raw) | {:.5} |\n| AUC | {:.3} |\n", yte.len(), logloss(&base_te, &yte), logloss(&pte, &yte), logloss(&pte_raw, &yte), auc(&pte_raw, &yte)).unwrap();
    writeln!(r, "| Threshold p ≥ | flagged | right | precision | recall |\n|--:|--:|--:|--:|--:|").unwrap();
    for th in [0.3, 0.5, 0.6, 0.7, 0.8, 0.9] {
        let f = pte.iter().filter(|&&p| p >= th).count();
        let h = pte.iter().zip(&yte).filter(|(&p, &t)| p >= th && t).count();
        writeln!(r, "| {th} | {f} | {h} | {:.1} % | {:.1} % |", 100.0 * h as f64 / f.max(1) as f64, 100.0 * h as f64 / pos_te.max(1) as f64).unwrap();
    }
    std::fs::write(format!("{}.md", a[3]), &r).expect("write md");
    std::fs::write(format!("{}.model", a[3]), model.to_text()).expect("write model");
    let mut t = String::from("ms\ty\tp\n");
    for (row, p) in test.iter().zip(&pte) { writeln!(t, "{}\t{}\t{p:.6}", row.0, row.1 as u8).unwrap(); }
    std::fs::write(format!("{}.test.tsv", a[3]), t).expect("write test");
    // WTRAIN_APPLY=file: score another TSV with the same feature columns (first column = key), write OUT.apply.tsv
    if let Ok(ap) = std::env::var("WTRAIN_APPLY") {
        let at = std::fs::read_to_string(&ap).expect("read apply file");
        let mut al = at.lines();
        let ah: Vec<&str> = al.next().expect("apply header").split('\t').collect();
        let idx: Vec<usize> = names.iter().map(|n| ah.iter().position(|h| h == n).unwrap_or_else(|| panic!("apply file lacks {n}"))).collect();
        let mut o = String::from("key\tp\n");
        for l in al {
            let f: Vec<&str> = l.split('\t').collect();
            let x: Vec<f64> = idx.iter().map(|&i| f.get(i).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(-1e9)).collect();
            writeln!(o, "{}\t{:.6}", f[0], cal.predict(model.predict(&x))).unwrap();
        }
        std::fs::write(format!("{}.apply.tsv", a[3]), o).expect("write apply");
    }
    print!("{r}");
}
