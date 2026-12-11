//! CatBoost hazard path (spec §6.6, §7): export person-period pools for the official CatBoost C++
//! binary, and the learning-curve check that decides whether CatBoost may be tried at all.
//! The binary is not on this machine; training/inference parity (≤ 1e-5) is checked once it is.

use std::fs;
use std::path::Path;

use crate::hazard::{Logit, PpRow};
use crate::stats;

/// TSV pool: label, bucket, features. `cd` file marks column 0 as Label.
pub fn export_pool(rows: &[PpRow], names: &[&str], dir: &Path, name: &str) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut s = String::new();
    for r in rows {
        s.push_str(&format!("{}\t{}", r.y, r.bucket));
        for x in &r.x {
            s.push_str(&format!("\t{x}"));
        }
        s.push('\n');
    }
    fs::write(dir.join(format!("{name}.tsv")), s)?;
    let mut cd = String::from("0\tLabel\n1\tNum\tbucket\n");
    for (i, n) in names.iter().enumerate() {
        cd.push_str(&format!("{}\tNum\t{n}\n", i + 2));
    }
    fs::write(dir.join(format!("{name}.cd")), cd)
}

/// Learning curve of the logistic hazard: validation log loss when trained on growing shares of
/// the training events. CatBoost is considered only if positives ≥ `min_pos` AND the curve is still
/// improving at 100% (last step gain > `min_gain`).
pub fn learning_curve(train: &[PpRow], val_obs: &dyn Fn(&Logit) -> f64, k: usize, nf: usize, shares: &[f64], min_pos: usize, min_gain: f64) -> (Vec<(f64, f64)>, bool, usize) {
    let mut ev: Vec<usize> = train.iter().map(|r| r.event).collect();
    ev.sort_unstable();
    ev.dedup();
    let pos = train.iter().filter(|r| r.y > 0.5).count();
    let mut curve = Vec::new();
    for &s in shares {
        let cut = ev.get(((ev.len() as f64 * s) as usize).saturating_sub(1)).copied().unwrap_or(0);
        let sub: Vec<PpRow> = train.iter().filter(|r| r.event <= cut).cloned().collect();
        let m = Logit::fit(&sub, k, nf, 1e-2, 50);
        curve.push((s, val_obs(&m)));
    }
    let improving = curve.len() >= 2 && curve[curve.len() - 2].1 - curve[curve.len() - 1].1 > min_gain;
    let _ = stats::Z95;
    (curve, pos >= min_pos && improving, pos)
}
