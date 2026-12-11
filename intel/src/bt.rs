//! Backtest protocol helpers (04 §2, §4.5, §5, §6, §7): PR-AUC, Brier skill, equal-count
//! reliability, day-block bootstrap, threshold rule, confusion per day, PSI, quintile tables,
//! beta-binomial prior strength, seeded k-means.

use crate::rng::Rng;
use crate::stats::{self, wilson, Z95};

/// average precision (step-wise PR-AUC)
pub fn pr_auc(p: &[f64], y: &[bool]) -> Option<f64> {
    let npos = y.iter().filter(|&&v| v).count();
    if npos == 0 {
        return None;
    }
    let mut idx: Vec<usize> = (0..p.len()).collect();
    idx.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
    let (mut tp, mut ap) = (0usize, 0.0);
    for (rank, &i) in idx.iter().enumerate() {
        if y[i] {
            tp += 1;
            ap += tp as f64 / (rank + 1) as f64;
        }
    }
    Some(ap / npos as f64)
}

pub fn brier_skill(p: &[f64], y: &[bool], base: &[f64]) -> f64 {
    let b = stats::brier(base, y);
    if b <= 0.0 {
        return f64::NAN;
    }
    1.0 - stats::brier(p, y) / b
}

/// 10 equal-count bins: (mean predicted, observed rate, n)
pub fn reliability_eq(p: &[f64], y: &[bool], bins: usize) -> Vec<(f64, f64, usize)> {
    let mut idx: Vec<usize> = (0..p.len()).collect();
    idx.sort_by(|&a, &b| p[a].total_cmp(&p[b]));
    let n = idx.len();
    (0..bins)
        .filter_map(|b| {
            let (s, e) = (b * n / bins, (b + 1) * n / bins);
            if e <= s {
                return None;
            }
            let part = &idx[s..e];
            let mp = part.iter().map(|&i| p[i]).sum::<f64>() / part.len() as f64;
            let obs = part.iter().filter(|&&i| y[i]).count() as f64 / part.len() as f64;
            Some((mp, obs, part.len()))
        })
        .collect()
}

pub fn ece_eq(p: &[f64], y: &[bool], bins: usize) -> f64 {
    let n = p.len().max(1) as f64;
    reliability_eq(p, y, bins).iter().map(|(mp, o, k)| *k as f64 / n * (mp - o).abs()).sum()
}

/// Day-block bootstrap (resample whole days). `stat` gets the selected item indices.
pub fn day_bootstrap(days: &[u64], stat: &dyn Fn(&[usize]) -> f64, n_boot: usize, seed: u64) -> (f64, f64) {
    let mut ud: Vec<u64> = days.to_vec();
    ud.sort_unstable();
    ud.dedup();
    if ud.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let by_day: Vec<Vec<usize>> = ud.iter().map(|d| (0..days.len()).filter(|&i| days[i] == *d).collect()).collect();
    let mut rng = Rng::new(seed);
    let mut vals = Vec::with_capacity(n_boot);
    for _ in 0..n_boot {
        let mut sel = Vec::new();
        for _ in 0..ud.len() {
            sel.extend_from_slice(&by_day[rng.below(ud.len() as u64) as usize]);
        }
        let v = stat(&sel);
        if v.is_finite() {
            vals.push(v);
        }
    }
    (stats::quantile(&vals, 0.025).unwrap_or(f64::NAN), stats::quantile(&vals, 0.975).unwrap_or(f64::NAN))
}

/// 04 §5.4: lowest threshold whose precision Wilson LB ≥ max(3·base, 0.30) and candidates/day ≥ min_per_day
pub fn threshold_rule(p: &[f64], y: &[bool], n_days: f64, base: f64, min_per_day: f64) -> Option<f64> {
    let need = (3.0 * base).max(0.30);
    (1..100).map(|i| i as f64 / 100.0).find(|&tau| {
        let sel: Vec<usize> = (0..p.len()).filter(|&i| p[i] >= tau).collect();
        let k = sel.iter().filter(|&&i| y[i]).count();
        sel.len() as f64 / n_days.max(1e-9) >= min_per_day && wilson(k as f64, sel.len() as f64, Z95).0 >= need
    })
}

/// (day, TP, FP, FN, TN)
pub fn confusion_per_day(p: &[f64], y: &[bool], day: &[u64], tau: f64) -> Vec<(u64, usize, usize, usize, usize)> {
    let mut ds: Vec<u64> = day.to_vec();
    ds.sort_unstable();
    ds.dedup();
    ds.into_iter()
        .map(|d| {
            let (mut tp, mut fp, mut fnn, mut tn) = (0, 0, 0, 0);
            for i in (0..p.len()).filter(|&i| day[i] == d) {
                match (p[i] >= tau, y[i]) {
                    (true, true) => tp += 1,
                    (true, false) => fp += 1,
                    (false, true) => fnn += 1,
                    (false, false) => tn += 1,
                }
            }
            (d, tp, fp, fnn, tn)
        })
        .collect()
}

/// Population stability index of `b` against the decile bins of `a`
pub fn psi(a: &[f64], b: &[f64]) -> f64 {
    if a.len() < 10 || b.is_empty() {
        return f64::NAN;
    }
    let mut edges: Vec<f64> = (1..10).filter_map(|q| stats::quantile(a, q as f64 / 10.0)).collect();
    edges.dedup();
    let bin = |x: f64| edges.partition_point(|&e| e < x);
    let nb = edges.len() + 1;
    let hist = |v: &[f64]| {
        let mut h = vec![0.0; nb];
        for &x in v {
            h[bin(x)] += 1.0;
        }
        let n = v.len() as f64;
        h.iter().map(|c| (c / n).max(1e-4)).collect::<Vec<f64>>()
    };
    let (ha, hb) = (hist(a), hist(b));
    ha.iter().zip(&hb).map(|(pa, pb)| (pb - pa) * (pb / pa).ln()).sum()
}

/// 5 quantile buckets: (lo, hi, n, positives)
pub fn quintiles(x: &[f64], y: &[bool]) -> Vec<(f64, f64, usize, usize)> {
    let mut idx: Vec<usize> = (0..x.len()).collect();
    idx.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
    let n = idx.len();
    (0..5)
        .filter_map(|b| {
            let (s, e) = (b * n / 5, (b + 1) * n / 5);
            if e <= s {
                return None;
            }
            let part = &idx[s..e];
            Some((x[part[0]], x[*part.last().unwrap()], part.len(), part.iter().filter(|&&i| y[i]).count()))
        })
        .collect()
}

/// Lanczos ln Γ(x), x > 0
pub fn ln_gamma(x: f64) -> f64 {
    const G: [f64; 9] = [0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = G[0];
    let t = x + 7.5;
    for (i, g) in G.iter().enumerate().skip(1) {
        a += g / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

fn ln_beta(a: f64, b: f64) -> f64 {
    ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b)
}

/// 04 §4.5: prior strength `a` maximising the beta-binomial marginal likelihood over families
/// (k_i good of n_i closed coins), prior mean p0; grid search on log scale. Falls back to the
/// method of moments when the likelihood is flat at the grid edge. Returns (a, method).
pub fn beta_binomial_a(fams: &[(f64, f64)], p0: f64) -> (f64, &'static str) {
    let p0 = p0.clamp(1e-4, 1.0 - 1e-4);
    let ll = |a: f64| -> f64 {
        let (al, be) = (a * p0, a * (1.0 - p0));
        fams.iter().map(|&(k, n)| ln_beta(k + al, n - k + be) - ln_beta(al, be)).sum()
    };
    let grid: Vec<f64> = (0..=60).map(|i| 10f64.powf(-1.0 + i as f64 * 0.075)).collect(); // 0.1 .. 3162
    let (mut best, mut ba) = (f64::NEG_INFINITY, grid[0]);
    for &a in &grid {
        let v = ll(a);
        if v > best {
            best = v;
            ba = a;
        }
    }
    if ba > grid[0] && ba < *grid.last().unwrap() {
        return (ba, "beta-binomial ML");
    }
    // method of moments: Var(p_i) = p0(1−p0)/(a+1) (ignoring binomial noise)
    let ps: Vec<f64> = fams.iter().filter(|x| x.1 >= 2.0).map(|&(k, n)| k / n).collect();
    if ps.len() < 3 {
        return (ba, "beta-binomial ML (grid edge)");
    }
    let m = ps.iter().sum::<f64>() / ps.len() as f64;
    let v = ps.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (ps.len() - 1) as f64;
    if v <= 0.0 {
        return (ba, "beta-binomial ML (grid edge)");
    }
    ((p0 * (1.0 - p0) / v - 1.0).max(0.1), "method of moments")
}

/// Seeded k-means (exploration only, 04 §7.3). Returns (assignments, inertia).
pub fn kmeans(x: &[Vec<f64>], k: usize, seed: u64, iters: usize) -> (Vec<usize>, f64) {
    if x.is_empty() || k == 0 {
        return (vec![], 0.0);
    }
    let mut rng = Rng::new(seed);
    let mut c: Vec<Vec<f64>> = (0..k).map(|_| x[rng.below(x.len() as u64) as usize].clone()).collect();
    let d2 = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| (p - q).powi(2)).sum::<f64>();
    let mut asg = vec![0usize; x.len()];
    for _ in 0..iters {
        for (i, xi) in x.iter().enumerate() {
            asg[i] = (0..k).min_by(|&a, &b| d2(xi, &c[a]).total_cmp(&d2(xi, &c[b]))).unwrap();
        }
        for (j, cj) in c.iter_mut().enumerate() {
            let mem: Vec<&Vec<f64>> = x.iter().zip(&asg).filter(|(_, &a)| a == j).map(|(v, _)| v).collect();
            if !mem.is_empty() {
                for (d, cd) in cj.iter_mut().enumerate() {
                    *cd = mem.iter().map(|v| v[d]).sum::<f64>() / mem.len() as f64;
                }
            }
        }
    }
    let inertia = x.iter().zip(&asg).map(|(xi, &a)| d2(xi, &c[a])).sum();
    (asg, inertia)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lgamma_and_pr_auc() {
        assert!((ln_gamma(5.0) - 24f64.ln()).abs() < 1e-10);
        assert!((ln_gamma(0.5) - std::f64::consts::PI.sqrt().ln()).abs() < 1e-10);
        assert_eq!(pr_auc(&[0.9, 0.1], &[true, false]), Some(1.0));
        assert!((pr_auc(&[0.9, 0.8, 0.1], &[false, true, true]).unwrap() - (0.5 + 2.0 / 3.0) / 2.0).abs() < 1e-12);
    }
    #[test]
    fn threshold_and_psi() {
        let p: Vec<f64> = (0..100).map(|i| i as f64 / 100.0).collect();
        let y: Vec<bool> = (0..100).map(|i| i >= 50).collect();
        // 30 Nov fix: the old assertion (0.3 < t <= 0.5) contradicted the documented rule (LOWEST threshold whose
        // Wilson LB >= max(3·base, 0.30)); with base 0.1 already tau 0.01 passes (50/99, LB 0.41). Check the rule:
        // t passes, the next lower grid step fails, and a stricter base moves t up.
        let lb_at = |tau: f64, need: f64| {
            let sel: Vec<usize> = (0..p.len()).filter(|&i| p[i] >= tau).collect();
            let k = sel.iter().filter(|&&i| y[i]).count();
            sel.len() as f64 >= 10.0 && wilson(k as f64, sel.len() as f64, Z95).0 >= need
        };
        let t = threshold_rule(&p, &y, 1.0, 0.1, 10.0).unwrap();
        assert!((t - 0.01).abs() < 1e-9, "{t}");
        let t2 = threshold_rule(&p, &y, 1.0, 0.22, 10.0).unwrap();
        assert!(lb_at(t2, 0.66) && !lb_at(t2 - 0.01, 0.66) && t2 > 0.2 && t2 < 0.5, "{t2}");
        assert!(psi(&p, &p).abs() < 1e-9);
        let shifted: Vec<f64> = p.iter().map(|x| x + 0.5).collect();
        assert!(psi(&p, &shifted) > 0.25);
    }
    #[test]
    fn beta_binomial_recovers_heterogeneity() {
        // homogeneous families → large a; very heterogeneous → small a
        let homo: Vec<(f64, f64)> = (0..200).map(|_| (5.0, 10.0)).collect();
        let het: Vec<(f64, f64)> = (0..200).map(|i| (if i % 2 == 0 { 0.0 } else { 10.0 }, 10.0)).collect();
        let (a_h, _) = beta_binomial_a(&homo, 0.5);
        let (a_x, _) = beta_binomial_a(&het, 0.5);
        assert!(a_h > 100.0 && a_x < 1.0, "{a_h} {a_x}");
    }
    #[test]
    fn kmeans_two_blobs() {
        let x: Vec<Vec<f64>> = (0..40).map(|i| vec![if i < 20 { 0.0 } else { 10.0 } + (i % 3) as f64 * 0.1]).collect();
        let (a, _) = kmeans(&x, 2, 3, 20);
        assert!(a[..20].iter().all(|&v| v == a[0]) && a[20..].iter().all(|&v| v == a[20]) && a[0] != a[20]);
    }
}
