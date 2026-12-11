//! Discrete-time hazard model (Singer & Willett 1993).
//!
//! Person-period rows: one row per (event, time bucket) while the event is still at risk.
//! y = 1 only in the bucket where CREATE happens. Rows stop at CREATE or at the end of
//! observation (censored); unobserved time is never a negative.
//!
//! LOSS (what is minimized):
//!   L(w) = −(1/N) Σ_rows [ y·ln h + (1−y)·ln(1−h) ]  +  (λ/2)·Σ_j w_j²
//!   h = σ(α_bucket + w·x̃),  x̃ = standardized features
//! i.e. Bernoulli log-loss on person-period rows = the exact negative log-likelihood of the
//! discrete-time survival model, plus ridge (L2). Bucket intercepts get a tiny penalty only.
//! Solved by Newton–Raphson with step halving (convex problem, unique minimum).
//!   P(CREATE by H) = 1 − Π_k (1 − h_k)

use crate::linalg;

#[derive(Clone, Debug)]
pub struct PpRow {
    pub event: usize,
    pub bucket: usize,
    pub x: Vec<f64>,
    pub y: f64,
}

/// obs[i] = (time from prediction to CREATE if observed, observed length)
pub fn person_period(obs: &[(Option<f64>, f64)], feats: &[Vec<f64>], edges: &[f64]) -> Vec<PpRow> {
    let mut rows = Vec::new();
    for (i, (&(te, ob), x)) in obs.iter().zip(feats).enumerate() {
        let mut lo = 0.0;
        for (k, &hi) in edges.iter().enumerate() {
            if let Some(te) = te {
                if te <= hi && (te > lo || k == 0) {
                    if te <= ob {
                        rows.push(PpRow { event: i, bucket: k, x: x.clone(), y: 1.0 });
                    }
                    break;
                }
            }
            if hi <= ob {
                rows.push(PpRow { event: i, bucket: k, x: x.clone(), y: 0.0 });
            } else {
                break; // censored inside this bucket
            }
            lo = hi;
        }
    }
    rows
}

pub fn sigmoid(z: f64) -> f64 {
    if z >= 0.0 {
        1.0 / (1.0 + (-z).exp())
    } else {
        let e = z.exp();
        e / (1.0 + e)
    }
}

#[derive(Clone, Debug)]
pub struct Logit {
    pub k: usize,
    pub mean: Vec<f64>,
    pub sd: Vec<f64>,
    pub w: Vec<f64>,
    pub lambda: f64,
    pub iters: usize,
    pub final_loss: f64,
}

impl Logit {
    fn design(&self, x: &[f64], bucket: usize) -> Vec<f64> {
        let mut d = vec![0.0; self.k + x.len()];
        d[bucket] = 1.0;
        for j in 0..x.len() {
            d[self.k + j] = (x[j] - self.mean[j]) / self.sd[j];
        }
        d
    }

    fn penalty(&self, j: usize) -> f64 {
        if j < self.k {
            1e-6
        } else {
            self.lambda
        }
    }

    fn loss(&self, data: &[(Vec<f64>, f64)], w: &[f64]) -> f64 {
        let n = data.len() as f64;
        let mut l = 0.0;
        for (x, y) in data {
            let z: f64 = x.iter().zip(w).map(|(a, b)| a * b).sum();
            let p = sigmoid(z).clamp(1e-15, 1.0 - 1e-15);
            l -= y * p.ln() + (1.0 - y) * (1.0 - p).ln();
        }
        let reg: f64 = w.iter().enumerate().map(|(j, v)| 0.5 * self.penalty(j) * v * v).sum();
        l / n + reg
    }

    pub fn fit(rows: &[PpRow], k: usize, nf: usize, lambda: f64, max_iter: usize) -> Logit {
        let n = rows.len().max(1) as f64;
        let mut mean = vec![0.0; nf];
        let mut sd = vec![0.0; nf];
        for r in rows {
            for j in 0..nf {
                mean[j] += r.x[j] / n;
            }
        }
        for r in rows {
            for j in 0..nf {
                sd[j] += (r.x[j] - mean[j]).powi(2) / n;
            }
        }
        for s in &mut sd {
            *s = if *s > 1e-12 { s.sqrt() } else { 1.0 };
        }
        let mut m = Logit { k, mean, sd, w: vec![0.0; k + nf], lambda, iters: 0, final_loss: f64::NAN };
        // init bucket intercepts at the empirical bucket hazard
        for b in 0..k {
            let (mut c, mut s) = (0.0, 0.0);
            for r in rows.iter().filter(|r| r.bucket == b) {
                c += 1.0;
                s += r.y;
            }
            let h = ((s + 0.5) / (c + 1.0)).clamp(1e-6, 1.0 - 1e-6);
            m.w[b] = (h / (1.0 - h)).ln();
        }
        let data: Vec<(Vec<f64>, f64)> = rows.iter().map(|r| (m.design(&r.x, r.bucket), r.y)).collect();
        let d = k + nf;
        let mut cur = m.loss(&data, &m.w);
        for it in 0..max_iter {
            let mut g = vec![0.0; d];
            let mut h = vec![vec![0.0; d]; d];
            for (x, y) in &data {
                let z: f64 = x.iter().zip(&m.w).map(|(a, b)| a * b).sum();
                let p = sigmoid(z);
                let r = p - y;
                let s = p * (1.0 - p);
                for a in 0..d {
                    if x[a] == 0.0 {
                        continue;
                    }
                    g[a] += r * x[a];
                    for b in 0..d {
                        h[a][b] += s * x[a] * x[b];
                    }
                }
            }
            for a in 0..d {
                g[a] = g[a] / n + m.penalty(a) * m.w[a];
                for b in 0..d {
                    h[a][b] /= n;
                }
                h[a][a] += m.penalty(a);
            }
            let Some(step) = linalg::solve(h, g) else { break };
            let mut t = 1.0;
            let mut accepted = None;
            while t > 1e-8 {
                let cand: Vec<f64> = m.w.iter().zip(&step).map(|(w, s)| w - t * s).collect();
                let l = m.loss(&data, &cand);
                if l <= cur + 1e-15 {
                    accepted = Some((cand, l));
                    break;
                }
                t *= 0.5;
            }
            m.iters = it + 1;
            match accepted {
                Some((w, l)) => {
                    let improved = cur - l;
                    m.w = w;
                    cur = l;
                    if improved < 1e-12 {
                        break;
                    }
                }
                None => break,
            }
        }
        m.final_loss = cur;
        m
    }

    pub fn hazard(&self, x: &[f64], bucket: usize) -> f64 {
        let d = self.design(x, bucket);
        sigmoid(d.iter().zip(&self.w).map(|(a, b)| a * b).sum())
    }

    pub fn p_by(&self, x: &[f64], n_buckets: usize) -> f64 {
        let mut surv = 1.0;
        for b in 0..n_buckets.min(self.k) {
            surv *= 1.0 - self.hazard(x, b);
        }
        1.0 - surv
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn person_period_censoring() {
        let edges = [10.0, 20.0, 30.0];
        // event at 15 -> rows b0 (y0), b1 (y1)
        // no event, observed 25 -> rows b0, b1 (y0), b2 censored (no row)
        // event at 25 but observed only to 18 -> b0 only
        let rows = person_period(
            &[(Some(15.0), 30.0), (None, 25.0), (Some(25.0), 18.0)],
            &[vec![0.0], vec![0.0], vec![0.0]],
            &edges,
        );
        let r: Vec<(usize, usize, f64)> = rows.iter().map(|r| (r.event, r.bucket, r.y)).collect();
        assert_eq!(r, vec![(0, 0, 0.0), (0, 1, 1.0), (1, 0, 0.0), (1, 1, 0.0), (2, 0, 0.0)]);
    }

    #[test]
    fn logit_recovers_signal_and_shuffle_kills_it() {
        let mut rng = Rng::new(1);
        let mut rows = Vec::new();
        for i in 0..3000 {
            let x = rng.normal();
            let p = sigmoid(-1.0 + 2.0 * x);
            rows.push(PpRow { event: i, bucket: 0, x: vec![x], y: if rng.bern(p) { 1.0 } else { 0.0 } });
        }
        let m = Logit::fit(&rows, 1, 1, 1e-4, 50);
        let w_raw = m.w[1] / m.sd[0];
        assert!((w_raw - 2.0).abs() < 0.3, "w={w_raw}");
        let mut ys: Vec<f64> = rows.iter().map(|r| r.y).collect();
        rng.shuffle(&mut ys);
        for (r, y) in rows.iter_mut().zip(ys) {
            r.y = y;
        }
        let ms = Logit::fit(&rows, 1, 1, 1e-4, 50);
        assert!((ms.w[1] / ms.sd[0]).abs() < 0.3);
    }
}
