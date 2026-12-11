//! Absorbing Markov chain baseline (Kemeny & Snell 1960). N = (I − Q)^-1, B = N·R, t = N·1.
//! Transient: FUNDED_FRESH, FORWARDED, PUMP_INTERACTION, IDLE. Absorbing: CREATE, EXPIRED.

use crate::linalg;

pub const FUNDED: u8 = 0;
pub const FORWARDED: u8 = 1;
pub const PUMP: u8 = 2;
pub const IDLE: u8 = 3;
pub const CREATE: u8 = 4;
pub const EXPIRED: u8 = 5;
pub const NT: usize = 4;
pub const NS: usize = 6;

#[derive(Clone, Debug, Default)]
pub struct Counts {
    pub c: [[f64; NS]; NT],
}

impl Counts {
    pub fn add_path(&mut self, path: &[u8]) {
        for w in path.windows(2) {
            let (a, b) = (w[0] as usize, w[1] as usize);
            if a < NT && b < NS {
                self.c[a][b] += 1.0;
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Absorb {
    /// absorption probabilities, rows = transient, cols = absorbing
    pub b: Vec<Vec<f64>>,
    /// expected steps before absorption
    pub steps: Vec<f64>,
}

pub fn absorb(q: &[Vec<f64>], r: &[Vec<f64>]) -> Option<Absorb> {
    let n = q.len();
    let i_q: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| (if i == j { 1.0 } else { 0.0 }) - q[i][j])
                .collect()
        })
        .collect();
    let nm = linalg::inverse(&i_q)?;
    let m = r.first().map_or(0, |x| x.len());
    let mut b = vec![vec![0.0; m]; n];
    let mut steps = vec![0.0; n];
    for i in 0..n {
        for j in 0..n {
            steps[i] += nm[i][j];
            for k in 0..m {
                b[i][k] += nm[i][j] * r[j][k];
            }
        }
    }
    Some(Absorb { b, steps })
}

/// Dirichlet(alpha) smoothing on every row, then absorption.
pub fn from_counts(c: &Counts, alpha: f64) -> Option<Absorb> {
    let mut q = vec![vec![0.0; NT]; NT];
    let mut r = vec![vec![0.0; NS - NT]; NT];
    for i in 0..NT {
        let tot: f64 = c.c[i].iter().sum::<f64>() + alpha * NS as f64;
        if tot <= 0.0 {
            return None;
        }
        for j in 0..NS {
            let p = (c.c[i][j] + alpha) / tot;
            if j < NT {
                q[i][j] = p;
            } else {
                r[i][j - NT] = p;
            }
        }
    }
    absorb(&q, &r)
}

/// P(eventually CREATE | FUNDED_FRESH)
pub fn p_create(c: &Counts, alpha: f64) -> f64 {
    from_counts(c, alpha).map_or(0.0, |a| a.b[FUNDED as usize][0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_computed_example() {
        // Q = [[0, .5], [.25, 0]], R = [[.3, .2], [.5, .25]]
        // N = [[8/7, 4/7], [2/7, 8/7]]; B = [[4.4/7, 2.6/7], [4.6/7, 2.4/7]]; t = [12/7, 10/7]
        let q = vec![vec![0.0, 0.5], vec![0.25, 0.0]];
        let r = vec![vec![0.3, 0.2], vec![0.5, 0.25]];
        let a = absorb(&q, &r).unwrap();
        let e = 1e-12;
        assert!((a.b[0][0] - 4.4 / 7.0).abs() < e);
        assert!((a.b[0][1] - 2.6 / 7.0).abs() < e);
        assert!((a.b[1][0] - 4.6 / 7.0).abs() < e);
        assert!((a.b[1][1] - 2.4 / 7.0).abs() < e);
        assert!((a.steps[0] - 12.0 / 7.0).abs() < e);
        assert!((a.steps[1] - 10.0 / 7.0).abs() < e);
        assert!((a.b[0][0] + a.b[0][1] - 1.0).abs() < e);
    }

    #[test]
    fn counts_shift_probability() {
        let mut c = Counts::default();
        for _ in 0..20 {
            c.add_path(&[FUNDED, CREATE]);
        }
        c.add_path(&[FUNDED, FORWARDED, EXPIRED]);
        let p = p_create(&c, 0.5);
        assert!(p > 0.7 && p < 1.0, "{p}");
        let empty = p_create(&Counts::default(), 0.5);
        assert!((empty - 0.5).abs() < 1e-9, "{empty}");
    }
}
