//! Isolation Forest (owner 11 Dec: featlab B winner for ML-1, 3 of 3 time slices). An unsupervised anomaly score of
//! the 44 ML-1 features: a transfer whose feature mix is rare gets a high score. It is fitted on training rows only
//! and stored inside the ML-1 model file, so training and the live capture compute the same value.

/// one isolation tree: leaf = number of sample rows that reached it
#[derive(Clone, Debug, PartialEq)]
pub enum Tree {
    Leaf(usize),
    Split(usize, f64, Box<Tree>, Box<Tree>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct IForest {
    pub trees: Vec<Tree>,
    pub sample: usize,
}

pub const N_TREES: usize = 100;
pub const SAMPLE: usize = 256;
const MAX_DEPTH: usize = 8;

/// average path length of an unsuccessful search in a binary tree of n rows (0.5772 kept as in featlab, so the
/// tested scores are reproduced exactly)
#[allow(clippy::approx_constant)]
pub fn c_of(n: usize) -> f64 {
    if n <= 1 {
        0.0
    } else {
        2.0 * ((n as f64 - 1.0).ln() + 0.5772) - 2.0 * (n as f64 - 1.0) / n as f64
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn unit(&mut self) -> f64 {
        (self.next() % 1_000_000) as f64 / 1e6
    }
}

fn grow(x: &[Vec<f64>], idx: Vec<usize>, depth: usize, r: &mut Rng) -> Tree {
    if depth >= MAX_DEPTH || idx.len() <= 1 {
        return Tree::Leaf(idx.len());
    }
    let d = x[0].len();
    for _ in 0..d {
        let f = r.below(d);
        let (lo, hi) = idx.iter().fold((f64::MAX, f64::MIN), |a, &i| (a.0.min(x[i][f]), a.1.max(x[i][f])));
        if hi > lo {
            let s = lo + r.unit() * (hi - lo);
            let (a, b): (Vec<usize>, Vec<usize>) = idx.into_iter().partition(|&i| x[i][f] <= s);
            return Tree::Split(f, s, Box::new(grow(x, a, depth + 1, r)), Box::new(grow(x, b, depth + 1, r)));
        }
    }
    Tree::Leaf(idx.len())
}

fn path(t: &Tree, x: &[f64], d: f64) -> f64 {
    match t {
        Tree::Leaf(n) => d + c_of(*n),
        Tree::Split(f, s, a, b) => path(if x.get(*f).copied().unwrap_or(0.0) <= *s { a } else { b }, x, d + 1.0),
    }
}

impl IForest {
    /// fit on the given rows (same algorithm and seed as featlab: 100 trees of 256 sampled rows, depth 8)
    pub fn fit(x: &[Vec<f64>]) -> IForest {
        let mut r = Rng(99);
        let trees = if x.is_empty() {
            vec![]
        } else {
            (0..N_TREES).map(|_| grow(x, (0..SAMPLE).map(|_| r.below(x.len())).collect(), 0, &mut r)).collect()
        };
        IForest { trees, sample: SAMPLE }
    }

    /// anomaly score in (0, 1]: about 0.5 for a normal row, near 1 for a rare one
    pub fn score(&self, x: &[f64]) -> f64 {
        if self.trees.is_empty() {
            return 0.5;
        }
        let h = self.trees.iter().map(|t| path(t, x, 0.0)).sum::<f64>() / self.trees.len() as f64;
        2f64.powf(-h / c_of(self.sample))
    }

    /// the row with the forest score appended (the ML-1 tree model is trained on this)
    pub fn extend(&self, x: &[f64]) -> Vec<f64> {
        let mut v = x.to_vec();
        v.push(self.score(x));
        v
    }

    /// text: `iforest <sample> <n_trees>` then one line per tree in pre-order (`L n` / `S feature threshold`)
    pub fn to_text(&self) -> String {
        fn walk(t: &Tree, out: &mut String) {
            match t {
                Tree::Leaf(n) => out.push_str(&format!(" L {n}")),
                Tree::Split(f, s, a, b) => {
                    out.push_str(&format!(" S {f} {s}"));
                    walk(a, out);
                    walk(b, out);
                }
            }
        }
        let mut s = format!("iforest {} {}\n", self.sample, self.trees.len());
        for t in &self.trees {
            let mut line = String::new();
            walk(t, &mut line);
            s.push_str(line.trim_start());
            s.push('\n');
        }
        s
    }

    pub fn from_text(s: &str, n_feats: usize) -> Option<IForest> {
        fn node<'a>(it: &mut impl Iterator<Item = &'a str>, n_feats: usize, depth: usize) -> Option<Tree> {
            if depth > 64 {
                return None;
            }
            match it.next()? {
                "L" => Some(Tree::Leaf(it.next()?.parse().ok()?)),
                "S" => {
                    let f: usize = it.next()?.parse().ok()?;
                    let v: f64 = it.next()?.parse().ok()?;
                    if f >= n_feats || !v.is_finite() {
                        return None;
                    }
                    let a = node(it, n_feats, depth + 1)?;
                    let b = node(it, n_feats, depth + 1)?;
                    Some(Tree::Split(f, v, Box::new(a), Box::new(b)))
                }
                _ => None,
            }
        }
        let mut lines = s.lines();
        let head: Vec<&str> = lines.next()?.split(' ').collect();
        if head.len() != 3 || head[0] != "iforest" {
            return None;
        }
        let sample: usize = head[1].parse().ok()?;
        let n: usize = head[2].parse().ok()?;
        let mut trees = Vec::with_capacity(n);
        for _ in 0..n {
            let l = lines.next()?;
            let mut it = l.split(' ');
            trees.push(node(&mut it, n_feats, 0)?);
            if it.next().is_some() {
                return None;
            }
        }
        Some(IForest { trees, sample })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rare_row_scores_higher_and_text_round_trips() {
        // 500 ordinary rows near (0, 0) and one far away
        let mut r = Rng(7);
        let x: Vec<Vec<f64>> = (0..500).map(|_| vec![r.unit(), r.unit()]).collect();
        let f = IForest::fit(&x);
        assert_eq!(f.trees.len(), N_TREES);
        let (normal, rare) = (f.score(&[0.5, 0.5]), f.score(&[50.0, -50.0]));
        assert!(rare > normal + 0.1, "rare {rare} normal {normal}");
        assert!((0.0..=1.0).contains(&normal) && (0.0..=1.0).contains(&rare));
        let back = IForest::from_text(&f.to_text(), 2).unwrap();
        assert_eq!(back, f);
        assert_eq!(back.score(&[0.3, 0.9]), f.score(&[0.3, 0.9]));
        assert_eq!(f.extend(&[0.3, 0.9]).len(), 3);
        // a feature index beyond the row width is refused
        assert!(IForest::from_text(&f.to_text(), 1).is_none() || f.trees.iter().all(|t| matches!(t, Tree::Leaf(_))));
        // same rows, same forest (fixed seed): training and live agree
        assert_eq!(IForest::fit(&x), f);
    }
}
