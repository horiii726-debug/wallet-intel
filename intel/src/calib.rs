//! Isotonic regression by pool-adjacent-violators (Zadrozny & Elkan 2002).

#[derive(Clone, Debug, Default)]
pub struct Iso {
    /// upper score bound of each block
    pub hi: Vec<f64>,
    /// calibrated value of each block (non-decreasing)
    pub val: Vec<f64>,
}

impl Iso {
    pub fn fit(s: &[f64], y: &[bool]) -> Iso {
        let mut idx: Vec<usize> = (0..s.len()).collect();
        idx.sort_by(|&a, &b| s[a].total_cmp(&s[b]));
        // (sum_y, weight, hi)
        let mut blocks: Vec<(f64, f64, f64)> = Vec::new();
        for i in idx {
            let v = if y[i] { 1.0 } else { 0.0 };
            match blocks.last_mut() {
                Some(last) if last.2 == s[i] => {
                    last.0 += v;
                    last.1 += 1.0;
                }
                _ => blocks.push((v, 1.0, s[i])),
            }
            while blocks.len() >= 2 {
                let n = blocks.len();
                let (a, b) = (blocks[n - 2], blocks[n - 1]);
                if a.0 / a.1 > b.0 / b.1 {
                    blocks[n - 2] = (a.0 + b.0, a.1 + b.1, b.2);
                    blocks.pop();
                } else {
                    break;
                }
            }
        }
        // v2: clamp to [0.5/N, 1 − 0.5/N]; a pure 0/1 block would give infinite log loss.
        // Clamping keeps the order, so the fit stays monotone.
        let eps = 0.5 / (s.len().max(1) as f64);
        Iso {
            hi: blocks.iter().map(|b| b.2).collect(),
            val: blocks.iter().map(|b| (b.0 / b.1).clamp(eps, 1.0 - eps)).collect(),
        }
    }

    pub fn predict(&self, s: f64) -> f64 {
        if self.val.is_empty() {
            return s;
        }
        let i = self.hi.partition_point(|&h| h < s);
        self.val[i.min(self.val.len() - 1)]
    }
}

/// Platt scaling: p' = σ(a·logit(p) + b), fitted by Newton on log loss (2 parameters, stable on
/// small validation sets).
#[derive(Clone, Copy, Debug)]
pub struct Platt {
    pub a: f64,
    pub b: f64,
}

fn logit(p: f64) -> f64 {
    let p = p.clamp(1e-6, 1.0 - 1e-6);
    (p / (1.0 - p)).ln()
}

impl Platt {
    pub fn fit(s: &[f64], y: &[bool]) -> Platt {
        let (mut a, mut b) = (1.0f64, 0.0f64);
        let lam = 1e-4;
        for _ in 0..50 {
            let (mut ga, mut gb, mut haa, mut hab, mut hbb) = (lam * (a - 1.0), lam * b, lam, 0.0, lam);
            for (&si, &yi) in s.iter().zip(y) {
                let x = logit(si);
                let p = crate::hazard::sigmoid(a * x + b);
                let r = p - if yi { 1.0 } else { 0.0 };
                let w = p * (1.0 - p);
                ga += r * x;
                gb += r;
                haa += w * x * x;
                hab += w * x;
                hbb += w;
            }
            let det = haa * hbb - hab * hab;
            if det.abs() < 1e-12 {
                break;
            }
            let da = (hbb * ga - hab * gb) / det;
            let db = (haa * gb - hab * ga) / det;
            a -= da;
            b -= db;
            if da.abs() + db.abs() < 1e-10 {
                break;
            }
        }
        Platt { a, b }
    }
    pub fn predict(&self, s: f64) -> f64 {
        crate::hazard::sigmoid(self.a * logit(s) + self.b)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalKind {
    Identity,
    Platt,
    Isotonic,
}

#[derive(Clone, Debug)]
pub enum Calibrator {
    Identity,
    Platt(Platt),
    Isotonic(Iso),
}

impl Calibrator {
    pub fn fit(kind: CalKind, s: &[f64], y: &[bool]) -> Calibrator {
        match kind {
            CalKind::Identity => Calibrator::Identity,
            CalKind::Platt => Calibrator::Platt(Platt::fit(s, y)),
            CalKind::Isotonic => Calibrator::Isotonic(Iso::fit(s, y)),
        }
    }
    pub fn predict(&self, s: f64) -> f64 {
        match self {
            Calibrator::Identity => s,
            Calibrator::Platt(p) => p.predict(s),
            Calibrator::Isotonic(i) => i.predict(s),
        }
    }
}

/// Pre-registered selection rule (validation days only, never the holdout): k-fold cross-validated
/// log loss; a more complex calibrator wins only if it beats the simpler one by > `margin`.
/// Order of simplicity: Identity < Platt < Isotonic. Returns (choice, cv losses).
pub fn select(s: &[f64], y: &[bool], folds: usize, seed: u64, margin: f64) -> (CalKind, Vec<(CalKind, f64)>) {
    let mut idx: Vec<usize> = (0..s.len()).collect();
    crate::rng::Rng::new(seed).shuffle(&mut idx);
    let kinds = [CalKind::Identity, CalKind::Platt, CalKind::Isotonic];
    let mut losses = Vec::new();
    for k in kinds {
        let mut tot = 0.0;
        let mut n = 0usize;
        for f in 0..folds.max(2) {
            let (mut ts, mut ty, mut vs, mut vy) = (vec![], vec![], vec![], vec![]);
            for (j, &i) in idx.iter().enumerate() {
                if j % folds.max(2) == f {
                    vs.push(s[i]);
                    vy.push(y[i]);
                } else {
                    ts.push(s[i]);
                    ty.push(y[i]);
                }
            }
            let c = Calibrator::fit(k, &ts, &ty);
            let p: Vec<f64> = vs.iter().map(|&x| c.predict(x)).collect();
            tot += crate::stats::log_loss(&p, &vy) * vs.len() as f64;
            n += vs.len();
        }
        losses.push((k, tot / n.max(1) as f64));
    }
    let mut best = losses[0];
    for &l in &losses[1..] {
        if l.1 < best.1 - margin {
            best = l;
        }
    }
    (best.0, losses)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pav_merges_violators() {
        let iso = Iso::fit(&[1.0, 2.0, 3.0, 4.0], &[true, false, true, true]);
        // equal means stay separate blocks; 1.0 is clamped to 1 − 0.5/4
        assert_eq!(iso.val, vec![0.5, 0.875, 0.875]);
        assert_eq!(iso.predict(1.5), 0.5);
        assert_eq!(iso.predict(3.5), 0.875);
        assert_eq!(iso.predict(99.0), 0.875);
        for w in iso.val.windows(2) {
            assert!(w[0] <= w[1]);
        }
    }

    #[test]
    fn platt_fixes_overconfidence_and_select_prefers_simple() {
        // scores are overconfident: true p = 0.5 * score
        let mut rng = crate::rng::Rng::new(3);
        let s: Vec<f64> = (0..4000).map(|_| rng.range(0.05, 0.95)).collect();
        let y: Vec<bool> = s.iter().map(|&p| rng.bern(0.5 * p)).collect();
        let pl = Platt::fit(&s, &y);
        assert!((pl.predict(0.8) - 0.4).abs() < 0.08, "{}", pl.predict(0.8));
        let (k, _) = select(&s, &y, 5, 1, 0.002);
        assert_ne!(k, CalKind::Identity);
        // already calibrated scores: identity must win (simplest within margin)
        let y2: Vec<bool> = s.iter().map(|&p| rng.bern(p)).collect();
        assert_eq!(select(&s, &y2, 5, 1, 0.002).0, CalKind::Identity);
    }
}
