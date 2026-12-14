//! wtrain — walk-forward trainer for any tabular label (owner 14 Dec 2026), std only.
//! Used for ML-1 (who creates a coin) and ML-2 (is the coin good), same rules for both.
//!
//! Input TSV with a header: `ms` (event time), `y` (0/1), then numeric feature columns (`-` or empty = missing,
//! stored as NaN and sent to the left by every split... so missing is replaced by -1e9, a value no feature uses).
//! Split by time: oldest 50 % = train, next 20 % = validation (settings chosen here, then calibration fitted here),
//! newest 30 % = test, never seen before the final numbers. A PURGE gap after train and after validation drops rows
//! whose label window could overlap the next part.
//!
//! Usage: `wtrain FILE PURGE_MS OUT_PREFIX [feature,feature,...]` (default: every column but ms, y and the group)
//! Output: OUT_PREFIX.md (metrics), OUT_PREFIX.model (trees), OUT_PREFIX.test.tsv (ms, y, p on the test part)
//!
//! Memorising checks (owner 14 Dec: "jangan cuma hafal"), all printed in the report:
//! - train AUC next to test AUC: a large gap means the model memorised the training rows;
//! - `WTRAIN_SHUFFLE=seed`: labels of train and validation are shuffled before training; test AUC must then be
//!   about 0.5, otherwise information leaks through the features or the split;
//! - `WTRAIN_GROUP=column` (text, e.g. the funding wallet): test results again for groups never seen in train,
//!   so a known wallet cannot be recognised from memory;
//! - top-k precision on test, the measure used when only the best-ranked rows are acted on.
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
    let group_name = std::env::var("WTRAIN_GROUP").ok();
    let ig = group_name.as_deref().map(col);
    // WTRAIN_WEIGHT=column: row weight for training (cost-sensitive: e.g. |return| so a missed 10x costs more than a
    // missed flat coin). Weights are clamped to [0.05, 20]; validation and test metrics stay unweighted.
    let iw = std::env::var("WTRAIN_WEIGHT").ok().map(|c| col(&c));
    let feats: Vec<usize> = match a.get(4) {
        Some(list) => list.split(',').map(col).collect(),
        None => (0..head.len()).filter(|&i| i != ims && i != iy && Some(i) != ig).collect(),
    };
    type Row = (i64, bool, Vec<f64>, String, f64, String);
    let mut rows: Vec<Row> = lines.filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let ms = f.get(ims)?.parse().ok()?;
        let y = matches!(*f.get(iy)?, "1" | "true");
        let x = feats.iter().map(|&i| f.get(i).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(-1e9)).collect();
        let g = ig.and_then(|i| f.get(i)).unwrap_or(&"").to_string();
        let key = f.first().unwrap_or(&"").to_string();
        let wt = iw.and_then(|i| f.get(i)).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).map_or(1.0, |v| v.clamp(0.05, 20.0));
        Some((ms, y, x, g, wt, key))
    }).collect();
    rows.sort_by_key(|r| r.0);
    let n = rows.len();
    let (a_end, b_end) = (n * 50 / 100, n * 70 / 100);
    let t_a = rows[a_end].0;
    let t_b = rows[b_end].0;
    let shuffle_seed: Option<u64> = std::env::var("WTRAIN_SHUFFLE").ok().and_then(|s| s.parse().ok());
    if let Some(seed) = shuffle_seed {
        // Fisher-Yates on the labels of train + validation only (rows before t_b); test labels stay true.
        let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut next = move || { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); s >> 33 };
        let m = rows.iter().filter(|r| r.0 < t_b).count();
        for i in (1..m).rev() {
            let j = (next() % (i as u64 + 1)) as usize;
            let (yi, yj) = (rows[i].1, rows[j].1);
            rows[i].1 = yj;
            rows[j].1 = yi;
        }
    }
    let part = |lo: i64, hi: i64| -> Vec<&Row> { rows.iter().filter(|r| r.0 >= lo && r.0 < hi).collect() };
    let train: Vec<_> = rows.iter().filter(|r| r.0 < t_a - purge).collect();
    let val = part(t_a, t_b - purge);
    let test = part(t_b, i64::MAX);
    let xy = |s: &[&Row]| -> (Vec<Vec<f64>>, Vec<bool>) { (s.iter().map(|r| r.2.clone()).collect(), s.iter().map(|r| r.1).collect()) };
    let (xtr, ytr) = xy(&train);
    let wtr: Vec<f64> = train.iter().map(|r| r.4).collect();
    let (xva, yva) = xy(&val);
    let (xte, yte) = xy(&test);
    let base = ytr.iter().filter(|&&b| b).count() as f64 / ytr.len().max(1) as f64;

    // settings chosen on validation log-loss; every setting is trained at the same time on its own thread
    // (one thread per tree build), then the first lowest log-loss in grid order wins, as before.
    let mut grid = Vec::new();
    for depth in [2, 3, 4] {
        for rounds in [100, 300] {
            for lr in [0.05, 0.1] {
                for mlh in [2.0, 10.0] {
                    grid.push(Params { rounds, depth, lr, min_leaf_hess: mlh, lambda: 1.0, n_thresholds: 32 });
                }
            }
        }
    }
    let cores = intel::gbdt::threads();
    intel::gbdt::set_threads(1);
    let w = wtr.clone();
    let lls: Vec<f64> = std::thread::scope(|s| {
        let (xtr, ytr, xva, yva, w) = (&xtr, &ytr, &xva, &yva, &w);
        let hs: Vec<_> = grid.iter().map(|p| s.spawn(move || {
            let m = Gbdt::fit(xtr, ytr, w, p);
            let pv: Vec<f64> = xva.iter().map(|x| m.predict(x)).collect();
            logloss(&pv, yva)
        })).collect();
        hs.into_iter().map(|h| h.join().expect("grid thread")).collect()
    });
    intel::gbdt::set_threads(cores);
    let mut best: Option<(f64, Params)> = None;
    for (ll, p) in lls.into_iter().zip(grid) {
        if best.as_ref().is_none_or(|b| ll < b.0) { best = Some((ll, p)); }
    }
    let (val_ll, params) = best.unwrap();
    let model = Gbdt::fit(&xtr, &ytr, &wtr, &params);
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
    // memorising checks
    let ptr_raw: Vec<f64> = xtr.iter().map(|x| model.predict(x)).collect();
    let (auc_tr, auc_te) = (auc(&ptr_raw, &ytr), auc(&pte_raw, &yte));
    writeln!(r, "\n| Memorising check | value |\n|---|--:|\n| labels shuffled before training | {} |\n| AUC on train rows | {auc_tr:.3} |\n| AUC on test rows | {auc_te:.3} |\n| gap (train − test) | {:.3} |", shuffle_seed.map_or("no".to_string(), |s| format!("yes, seed {s} (test AUC must be ≈ 0.5)")), auc_tr - auc_te).unwrap();
    let topk = |p: &[f64], y: &[bool]| -> String {
        let mut o: Vec<(f64, bool)> = p.iter().copied().zip(y.iter().copied()).collect();
        o.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        [10usize, 25, 50, 100, 200, 500].iter().filter(|&&k| k <= o.len()).map(|&k| {
            let h = o[..k].iter().filter(|v| v.1).count();
            format!("| top {k} | {h} | {:.1} % |", 100.0 * h as f64 / k as f64)
        }).collect::<Vec<_>>().join("\n")
    };
    writeln!(r, "\n| Test ranked by p | right | precision |\n|---|--:|--:|\n{}", topk(&pte, &yte)).unwrap();
    if let Some(gn) = &group_name {
        let seen: std::collections::HashSet<&str> = train.iter().map(|r| r.3.as_str()).collect();
        let idx: Vec<usize> = (0..test.len()).filter(|&i| !seen.contains(test[i].3.as_str())).collect();
        let (pu, yu): (Vec<f64>, Vec<bool>) = idx.iter().map(|&i| (pte[i], yte[i])).unzip();
        let pu_raw: Vec<f64> = idx.iter().map(|&i| pte_raw[i]).collect();
        writeln!(r, "\n**Test rows whose `{gn}` never appears in train:** {} rows, {} positives, AUC {:.3}.\n\n| Unseen {gn}, ranked by p | right | precision |\n|---|--:|--:|\n{}",
            yu.len(), yu.iter().filter(|&&b| b).count(), auc(&pu_raw, &yu), topk(&pu, &yu)).unwrap();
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
    // WTRAIN_GROUPFOLD=k (owner: "acak datanya"): shuffle by GROUP (dev), not by row. Every group goes to one of k
    // folds (hash of the group name); each fold is scored by a model trained on the other k-1 folds with the
    // settings chosen above, so every row gets an out-of-fold score from a model that never saw its dev.
    // Writes OUT.oof.tsv (key, y, p) and adds the out-of-fold metrics to the report.
    if let Some(k) = std::env::var("WTRAIN_GROUPFOLD").ok().and_then(|s| s.parse::<u64>().ok()).filter(|&k| k >= 2) {
        let fold = |g: &str| -> u64 { g.bytes().fold(1469598103934665603u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211)) % k };
        let folds: Vec<u64> = rows.iter().map(|r| fold(&r.3)).collect();
        let mut oof = vec![0.0f64; rows.len()];
        for f in 0..k {
            let tr: Vec<usize> = (0..rows.len()).filter(|&i| folds[i] != f).collect();
            let x: Vec<Vec<f64>> = tr.iter().map(|&i| rows[i].2.clone()).collect();
            let y: Vec<bool> = tr.iter().map(|&i| rows[i].1).collect();
            let w: Vec<f64> = tr.iter().map(|&i| rows[i].4).collect();
            let m = Gbdt::fit(&x, &y, &w, &params);
            for i in (0..rows.len()).filter(|&i| folds[i] == f) { oof[i] = m.predict(&rows[i].2); }
        }
        let ys: Vec<bool> = rows.iter().map(|r| r.1).collect();
        let b = ys.iter().filter(|&&v| v).count() as f64 / ys.len() as f64;
        writeln!(r, "
**Group {k}-fold (shuffled by `{}`), every row scored by a model that never saw its group:** rows {}, AUC {:.3}, log-loss {:.5} vs no model {:.5}.",
            group_name.as_deref().unwrap_or("-"), rows.len(), auc(&oof, &ys), logloss(&oof, &ys), logloss(&vec![b; ys.len()], &ys)).unwrap();
        let mut o = String::from("key	y	p
");
        for (row, p) in rows.iter().zip(&oof) { writeln!(o, "{}	{}	{p:.6}", row.5, row.1 as u8).unwrap(); }
        std::fs::write(format!("{}.oof.tsv", a[3]), o).expect("write oof");
        std::fs::write(format!("{}.md", a[3]), &r).expect("write md");
    }
    print!("{r}");
}
