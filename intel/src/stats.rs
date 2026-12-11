//! Statistics: Wilson interval, shrinkage, decay, quantiles, ranks, Brier, log loss, AUC, ECE.

pub const Z95: f64 = 1.959_963_984_540_054;

/// Wilson score interval (Wilson 1927). Works with weighted (non-integer) counts.
pub fn wilson(k: f64, n: f64, z: f64) -> (f64, f64) {
    if n <= 0.0 {
        return (0.0, 1.0);
    }
    let p = (k / n).clamp(0.0, 1.0);
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denom;
    let half = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / denom;
    ((center - half).max(0.0), (center + half).min(1.0))
}

/// Empirical-Bayes shrunk rate (k + a·p0)/(n + a).
pub fn shrunk_rate(k: f64, n: f64, a: f64, p0: f64) -> f64 {
    if n + a <= 0.0 {
        return p0;
    }
    (k + a * p0) / (n + a)
}

/// w = 0.5^(age / half_life)
pub fn decay_weight(age: f64, half_life: f64) -> f64 {
    if half_life <= 0.0 {
        1.0
    } else {
        0.5f64.powf(age.max(0.0) / half_life)
    }
}

pub fn quantile_sorted(s: &[f64], q: f64) -> Option<f64> {
    if s.is_empty() {
        return None;
    }
    let pos = q.clamp(0.0, 1.0) * (s.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    Some(s[lo] + (s[hi] - s[lo]) * (pos - lo as f64))
}

pub fn quantile(v: &[f64], q: f64) -> Option<f64> {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    quantile_sorted(&s, q)
}

pub fn median(v: &[f64]) -> Option<f64> {
    quantile(v, 0.5)
}

/// Average ranks (1-based), ties get the mean rank.
pub fn ranks(v: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..v.len()).collect();
    idx.sort_by(|&a, &b| v[a].total_cmp(&v[b]));
    let mut r = vec![0.0; v.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && v[idx[j + 1]] == v[idx[i]] {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for &k in &idx[i..=j] {
            r[k] = avg;
        }
        i = j + 1;
    }
    r
}

pub fn pearson(x: &[f64], y: &[f64]) -> Option<f64> {
    let n = x.len();
    if n < 2 || n != y.len() {
        return None;
    }
    let mx = x.iter().sum::<f64>() / n as f64;
    let my = y.iter().sum::<f64>() / n as f64;
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for i in 0..n {
        sxy += (x[i] - mx) * (y[i] - my);
        sxx += (x[i] - mx).powi(2);
        syy += (y[i] - my).powi(2);
    }
    if sxx <= 0.0 || syy <= 0.0 {
        return None;
    }
    Some(sxy / (sxx * syy).sqrt())
}

pub fn spearman(x: &[f64], y: &[f64]) -> Option<f64> {
    pearson(&ranks(x), &ranks(y))
}

pub fn brier(p: &[f64], y: &[bool]) -> f64 {
    if p.is_empty() {
        return f64::NAN;
    }
    p.iter()
        .zip(y)
        .map(|(&p, &y)| (p - if y { 1.0 } else { 0.0 }).powi(2))
        .sum::<f64>()
        / p.len() as f64
}

pub fn log_loss(p: &[f64], y: &[bool]) -> f64 {
    if p.is_empty() {
        return f64::NAN;
    }
    p.iter()
        .zip(y)
        .map(|(&p, &y)| {
            let p = p.clamp(1e-15, 1.0 - 1e-15);
            if y {
                -p.ln()
            } else {
                -(1.0 - p).ln()
            }
        })
        .sum::<f64>()
        / p.len() as f64
}

/// ROC AUC via Mann–Whitney U with average ranks.
pub fn auc(s: &[f64], y: &[bool]) -> Option<f64> {
    let n1 = y.iter().filter(|&&v| v).count();
    let n0 = y.len() - n1;
    if n1 == 0 || n0 == 0 {
        return None;
    }
    let r = ranks(s);
    let sum: f64 = r.iter().zip(y).filter(|(_, &v)| v).map(|(r, _)| r).sum();
    Some((sum - (n1 * (n1 + 1)) as f64 / 2.0) / (n1 as f64 * n0 as f64))
}

#[derive(Clone, Debug)]
pub struct RelBin {
    pub lo: f64,
    pub hi: f64,
    pub n: usize,
    pub mean_p: f64,
    pub frac_pos: f64,
}

pub fn reliability(p: &[f64], y: &[bool], bins: usize) -> Vec<RelBin> {
    let mut out: Vec<RelBin> = (0..bins)
        .map(|b| RelBin {
            lo: b as f64 / bins as f64,
            hi: (b + 1) as f64 / bins as f64,
            n: 0,
            mean_p: 0.0,
            frac_pos: 0.0,
        })
        .collect();
    for (&pp, &yy) in p.iter().zip(y) {
        let b = ((pp * bins as f64) as usize).min(bins - 1);
        out[b].n += 1;
        out[b].mean_p += pp;
        if yy {
            out[b].frac_pos += 1.0;
        }
    }
    for b in &mut out {
        if b.n > 0 {
            b.mean_p /= b.n as f64;
            b.frac_pos /= b.n as f64;
        }
    }
    out
}

/// Expected calibration error (equal-width bins).
pub fn ece(p: &[f64], y: &[bool], bins: usize) -> f64 {
    if p.is_empty() {
        return f64::NAN;
    }
    let n = p.len() as f64;
    reliability(p, y, bins)
        .iter()
        .map(|b| b.n as f64 / n * (b.mean_p - b.frac_pos).abs())
        .sum()
}

pub fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wilson_known_value() {
        // k=5, n=10, z=1.96: (0.2366, 0.7634)
        let (lo, hi) = wilson(5.0, 10.0, Z95);
        assert!((lo - 0.2366).abs() < 1e-3, "{lo}");
        assert!((hi - 0.7634).abs() < 1e-3, "{hi}");
        // 1-of-1 never looks perfect
        let (lo1, _) = wilson(1.0, 1.0, Z95);
        assert!(lo1 < 0.25);
    }

    #[test]
    fn shrink_and_decay() {
        assert!((shrunk_rate(1.0, 1.0, 4.0, 0.1) - 0.28).abs() < 1e-12);
        assert!((decay_weight(10.0, 10.0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn ranks_ties_and_auc() {
        assert_eq!(ranks(&[3.0, 1.0, 3.0]), vec![2.5, 1.0, 2.5]);
        assert_eq!(auc(&[0.1, 0.9], &[false, true]), Some(1.0));
        assert_eq!(auc(&[0.5, 0.5], &[false, true]), Some(0.5));
    }

    #[test]
    fn quantile_interp() {
        assert_eq!(quantile(&[1.0, 2.0, 3.0, 4.0], 0.5), Some(2.5));
    }

    #[test]
    fn ece_perfect() {
        let p = vec![0.0, 1.0];
        let y = vec![false, true];
        assert!(ece(&p, &y, 10) < 1e-12);
    }
}
