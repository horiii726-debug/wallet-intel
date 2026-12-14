//! Gradient-boosted decision trees for binary labels (Friedman 2001; the XGBoost family used by "Catching the Rug",
//! arXiv 2608.20271). Rust std only. Logistic loss, Newton leaf values, depth-limited regression trees on candidate
//! thresholds (feature quantiles), shrinkage, per-row weights, minimum leaf weight. Deterministic.

#[derive(Clone, Debug)]
enum Node {
    Leaf(f64),
    Split { f: usize, thr: f64, left: Box<Node>, right: Box<Node> },
}

impl Node {
    fn eval(&self, x: &[f64]) -> f64 {
        match self {
            Node::Leaf(v) => *v,
            Node::Split { f, thr, left, right } => if x[*f] <= *thr { left.eval(x) } else { right.eval(x) },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Params {
    pub rounds: usize,
    pub depth: usize,
    pub lr: f64,
    pub min_leaf_hess: f64,
    pub lambda: f64,
    pub n_thresholds: usize,
}

impl Default for Params {
    fn default() -> Self {
        Params { rounds: 100, depth: 2, lr: 0.1, min_leaf_hess: 2.0, lambda: 1.0, n_thresholds: 16 }
    }
}

#[derive(Clone, Debug)]
pub struct Gbdt {
    base: f64,
    lr: f64,
    trees: Vec<Node>,
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

/// candidate thresholds per feature: distinct quantiles of the training values
fn thresholds(x: &[Vec<f64>], f: usize, n: usize) -> Vec<f64> {
    let mut v: Vec<f64> = x.iter().map(|r| r[f]).filter(|v| v.is_finite()).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    v.dedup();
    if v.len() <= n {
        return v.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
    }
    let mut t: Vec<f64> = (1..n).map(|k| v[k * v.len() / n]).collect();
    t.dedup();
    t
}

/// Nodes with at least this many rows search their split on several threads.
const PAR_MIN_ROWS: usize = 20_000;
static THREADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Threads one tree build may use: `set_threads(n)`, else every core this process may use (cgroup limits
/// included, so a 17.5-core container gets 17).
pub fn threads() -> usize {
    match THREADS.load(std::sync::atomic::Ordering::Relaxed) {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get()),
        n => n,
    }
}

/// Limit the threads of one tree build (e.g. 1 when many models are trained side by side).
pub fn set_threads(n: usize) {
    THREADS.store(n, std::sync::atomic::Ordering::Relaxed);
}

/// Bin of a value against a feature's sorted thresholds: k = number of thresholds below the value, so
/// `x <= thr[k]` exactly when `bin(x) <= k`. Not-a-number goes to the last bin (right of every threshold),
/// as `x <= t` is false for it.
fn bin_of(v: f64, ts: &[f64]) -> u16 {
    if v.is_nan() { ts.len() as u16 } else { ts.partition_point(|&t| t < v) as u16 }
}

/// Histogram tree builder (the XGBoost / LightGBM "hist" method): each node sums gradients per bin once
/// (O(rows x features)), then scans the bins, instead of re-reading every row for every threshold. Gives the
/// same candidate splits and the same choice (features, then thresholds ascending, first best gain wins).
fn build(bins: &[Vec<u16>], g: &[f64], h: &[f64], idx: &[usize], thr: &[Vec<f64>], depth: usize, p: &Params) -> Node {
    let (gs, hs): (f64, f64) = idx.iter().fold((0.0, 0.0), |a, &i| (a.0 + g[i], a.1 + h[i]));
    let leaf = Node::Leaf(gs / (hs + p.lambda));
    if depth == 0 || hs < 2.0 * p.min_leaf_hess {
        return leaf;
    }
    let score = |g: f64, h: f64| g * g / (h + p.lambda);
    let parent = score(gs, hs);
    // best split over features lo..hi (features in order, thresholds ascending, first best gain wins)
    let search = |lo: usize, hi: usize| -> Option<(f64, usize, usize)> {
        let mut best: Option<(f64, usize, usize)> = None;
        for (f, ts) in thr.iter().enumerate().take(hi).skip(lo) {
            if ts.is_empty() {
                continue;
            }
            let mut hg = vec![0.0f64; ts.len() + 1];
            let mut hh = vec![0.0f64; ts.len() + 1];
            for &i in idx {
                let b = bins[i][f] as usize;
                hg[b] += g[i];
                hh[b] += h[i];
            }
            let (mut gl, mut hl) = (0.0, 0.0);
            for k in 0..ts.len() {
                gl += hg[k];
                hl += hh[k];
                let (gr, hr) = (gs - gl, hs - hl);
                if hl < p.min_leaf_hess || hr < p.min_leaf_hess {
                    continue;
                }
                let gain = score(gl, hl) + score(gr, hr) - parent;
                if gain > 1e-12 && best.is_none_or(|b| gain > b.0) {
                    best = Some((gain, f, k));
                }
            }
        }
        best
    };
    // Large nodes: features are split over threads (each thread scans its own block of features). Results are
    // merged in feature order with the same "strictly greater gain wins" rule, so the tree is identical.
    let nt = threads().min(thr.len()).max(1);
    let best = if nt > 1 && idx.len() >= PAR_MIN_ROWS {
        let chunk = thr.len().div_ceil(nt);
        let parts: Vec<Option<(f64, usize, usize)>> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..nt).map(|t| s.spawn(move || search(t * chunk, ((t + 1) * chunk).min(thr.len())))).collect();
            hs.into_iter().map(|h| h.join().expect("split search thread")).collect()
        });
        parts.into_iter().flatten().fold(None, |a: Option<(f64, usize, usize)>, b| if a.is_none_or(|a| b.0 > a.0) { Some(b) } else { a })
    } else {
        search(0, thr.len())
    };
    let Some((_, f, k)) = best else { return leaf };
    let (l, r): (Vec<usize>, Vec<usize>) = idx.iter().partition(|&&i| bins[i][f] as usize <= k);
    Node::Split {
        f,
        thr: thr[f][k],
        left: Box::new(build(bins, g, h, &l, thr, depth - 1, p)),
        right: Box::new(build(bins, g, h, &r, thr, depth - 1, p)),
    }
}

impl Gbdt {
    /// y in {0, 1}; w = row weights
    pub fn fit(x: &[Vec<f64>], y: &[bool], w: &[f64], p: &Params) -> Gbdt {
        let n = x.len();
        let ws: f64 = w.iter().sum::<f64>().max(1e-12);
        let pos: f64 = (0..n).filter(|&i| y[i]).map(|i| w[i]).sum::<f64>() / ws;
        let base = (pos.clamp(1e-6, 1.0 - 1e-6) / (1.0 - pos.clamp(1e-6, 1.0 - 1e-6))).ln();
        let nf = x.first().map_or(0, |r| r.len());
        let thr: Vec<Vec<f64>> = (0..nf).map(|f| thresholds(x, f, p.n_thresholds)).collect();
        let bins: Vec<Vec<u16>> = x.iter().map(|r| (0..nf).map(|f| bin_of(r[f], &thr[f])).collect()).collect();
        let mut m = Gbdt { base, lr: p.lr, trees: Vec::new() };
        let mut f_cur = vec![base; n];
        let idx: Vec<usize> = (0..n).collect();
        for _ in 0..p.rounds {
            let mut g = vec![0.0; n];
            let mut h = vec![0.0; n];
            for i in 0..n {
                let pr = sigmoid(f_cur[i]);
                // Newton: leaf = sum(w (y - p)) / sum(w p (1 - p))
                g[i] = w[i] * (y[i] as u8 as f64 - pr);
                h[i] = w[i] * pr * (1.0 - pr);
            }
            let t = build(&bins, &g, &h, &idx, &thr, p.depth, p);
            for i in 0..n {
                f_cur[i] += p.lr * t.eval(&x[i]);
            }
            m.trees.push(t);
        }
        m
    }

    pub fn predict(&self, x: &[f64]) -> f64 {
        sigmoid(self.base + self.lr * self.trees.iter().map(|t| t.eval(x)).sum::<f64>())
    }

    /// one header line, then one line per tree (pre-order: `S feature threshold` or `L value`)
    pub fn to_text(&self) -> String {
        fn walk(n: &Node, out: &mut Vec<String>) {
            match n {
                Node::Leaf(v) => out.push(format!("L {v}")),
                Node::Split { f, thr, left, right } => {
                    out.push(format!("S {f} {thr}"));
                    walk(left, out);
                    walk(right, out);
                }
            }
        }
        let mut s = format!("gbdt {} {} {}\n", self.base, self.lr, self.trees.len());
        for t in &self.trees {
            let mut v = Vec::new();
            walk(t, &mut v);
            s.push_str(&v.join(";"));
            s.push('\n');
        }
        s
    }

    /// None on any malformed part or a feature index >= `n_feats`
    pub fn from_text(s: &str, n_feats: usize) -> Option<Gbdt> {
        fn node<'a>(it: &mut impl Iterator<Item = &'a str>, n_feats: usize, depth: usize) -> Option<Node> {
            let p: Vec<&str> = it.next()?.split(' ').collect();
            match p.as_slice() {
                ["L", v] => Some(Node::Leaf(v.parse().ok()?)),
                ["S", f, thr] if depth < 32 => {
                    let (f, thr) = (f.parse().ok().filter(|&f| f < n_feats)?, thr.parse().ok()?);
                    let left = Box::new(node(it, n_feats, depth + 1)?);
                    let right = Box::new(node(it, n_feats, depth + 1)?);
                    Some(Node::Split { f, thr, left, right })
                }
                _ => None,
            }
        }
        let mut lines = s.lines();
        let h: Vec<&str> = lines.next()?.split(' ').collect();
        let ["gbdt", base, lr, n] = h.as_slice() else { return None };
        let trees: Vec<Node> = lines.map(|l| node(&mut l.split(';'), n_feats, 0)).collect::<Option<_>>()?;
        (trees.len() == n.parse::<usize>().ok()?).then_some(Gbdt { base: base.parse().ok()?, lr: lr.parse().ok()?, trees })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// the previous builder: re-reads every row for every threshold (reference for the histogram builder)
    fn build_naive(x: &[Vec<f64>], g: &[f64], h: &[f64], idx: &[usize], thr: &[Vec<f64>], depth: usize, p: &Params) -> Node {
        let (gs, hs): (f64, f64) = idx.iter().fold((0.0, 0.0), |a, &i| (a.0 + g[i], a.1 + h[i]));
        let leaf = Node::Leaf(gs / (hs + p.lambda));
        if depth == 0 || hs < 2.0 * p.min_leaf_hess {
            return leaf;
        }
        let score = |g: f64, h: f64| g * g / (h + p.lambda);
        let parent = score(gs, hs);
        let mut best: Option<(f64, usize, f64)> = None;
        for (f, ts) in thr.iter().enumerate() {
            for &t in ts {
                let (mut gl, mut hl) = (0.0, 0.0);
                for &i in idx {
                    if x[i][f] <= t {
                        gl += g[i];
                        hl += h[i];
                    }
                }
                let (gr, hr) = (gs - gl, hs - hl);
                if hl < p.min_leaf_hess || hr < p.min_leaf_hess {
                    continue;
                }
                let gain = score(gl, hl) + score(gr, hr) - parent;
                if gain > 1e-12 && best.is_none_or(|b| gain > b.0) {
                    best = Some((gain, f, t));
                }
            }
        }
        let Some((_, f, t)) = best else { return leaf };
        let (l, r): (Vec<usize>, Vec<usize>) = idx.iter().partition(|&&i| x[i][f] <= t);
        Node::Split { f, thr: t, left: Box::new(build_naive(x, g, h, &l, thr, depth - 1, p)), right: Box::new(build_naive(x, g, h, &r, thr, depth - 1, p)) }
    }

    #[test]
    fn threaded_split_search_gives_the_same_trees() {
        let x: Vec<Vec<f64>> = (0..30_000).map(|i| vec![(i % 97) as f64, ((i * 7) % 13) as f64, ((i * 31) % 101) as f64 / 7.0]).collect();
        let y: Vec<bool> = (0..30_000).map(|i| (i % 97) > 40 && (i * 7) % 13 < 9 || (i * 31) % 101 < 5).collect();
        let w = vec![1.0; x.len()];
        let p = Params { rounds: 5, depth: 4, ..Default::default() };
        set_threads(1);
        let one = Gbdt::fit(&x, &y, &w, &p);
        set_threads(3);
        let many = Gbdt::fit(&x, &y, &w, &p);
        set_threads(0);
        assert_eq!(one.to_text(), many.to_text());
    }

    #[test]
    fn histogram_builder_matches_the_naive_builder() {
        // random-ish data with repeated values, a missing-value marker (-1e9) and NaN
        let mut s: u64 = 12345;
        let mut rnd = move || { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) as f64 / (1u64 << 31) as f64 };
        let x: Vec<Vec<f64>> = (0..3000).map(|i| {
            let a = (rnd() * 50.0).floor();
            let b = if i % 13 == 0 { -1e9 } else { rnd() };
            let c = if i % 17 == 0 { f64::NAN } else { rnd() * 3.0 };
            vec![a, b, c]
        }).collect();
        let y: Vec<bool> = x.iter().map(|r| (r[0] > 25.0) ^ (r[1] > 0.6) || r[2].is_nan()).collect();
        let p = Params { rounds: 1, depth: 4, lr: 0.3, min_leaf_hess: 2.0, lambda: 1.0, n_thresholds: 16 };
        let thr: Vec<Vec<f64>> = (0..3).map(|f| thresholds(&x, f, p.n_thresholds)).collect();
        let bins: Vec<Vec<u16>> = x.iter().map(|r| (0..3).map(|f| bin_of(r[f], &thr[f])).collect()).collect();
        let g: Vec<f64> = y.iter().map(|&t| t as u8 as f64 - 0.4).collect();
        let h = vec![0.24; x.len()];
        let idx: Vec<usize> = (0..x.len()).collect();
        let fast = build(&bins, &g, &h, &idx, &thr, p.depth, &p);
        let slow = build_naive(&x, &g, &h, &idx, &thr, p.depth, &p);
        assert!(x.iter().all(|r| (fast.eval(r) - slow.eval(r)).abs() < 1e-9));
    }

    #[test]
    fn learns_an_interaction_a_line_cannot() {
        // y = (a > 0.5) XOR (b > 0.5): no single linear score separates it
        let mut x = Vec::new();
        let mut y = Vec::new();
        for i in 0..400 {
            let a = (i % 20) as f64 / 20.0;
            let b = (i / 20) as f64 / 20.0;
            x.push(vec![a, b]);
            y.push((a > 0.5) ^ (b > 0.5));
        }
        let w = vec![1.0; x.len()];
        let m = Gbdt::fit(&x, &y, &w, &Params { rounds: 200, depth: 2, lr: 0.3, ..Default::default() });
        let acc = x.iter().zip(&y).filter(|(r, &t)| (m.predict(r) > 0.5) == t).count() as f64 / x.len() as f64;
        assert!(acc > 0.95, "accuracy {acc}");
    }

    #[test]
    fn text_round_trip_keeps_predictions() {
        let x: Vec<Vec<f64>> = (0..60).map(|i| vec![(i % 7) as f64, (i % 11) as f64]).collect();
        let y: Vec<bool> = (0..60).map(|i| (i % 7) > 3).collect();
        let m = Gbdt::fit(&x, &y, &vec![1.0; 60], &Params { rounds: 20, ..Default::default() });
        let back = Gbdt::from_text(&m.to_text(), 2).expect("parse");
        assert!(x.iter().all(|r| back.predict(r) == m.predict(r)));
        assert!(Gbdt::from_text(&m.to_text(), 1).is_none() || m.to_text().lines().skip(1).all(|l| !l.contains("S 1 ")));
    }

    #[test]
    fn constant_label_gives_the_base_rate() {
        let x: Vec<Vec<f64>> = (0..50).map(|i| vec![i as f64]).collect();
        let y: Vec<bool> = (0..50).map(|i| i % 5 == 0).collect();
        let m = Gbdt::fit(&x, &y, &vec![1.0; 50], &Params { rounds: 0, ..Default::default() });
        assert!((m.predict(&[3.0]) - 0.2).abs() < 1e-9);
    }

    #[test]
    fn weights_shift_the_prediction() {
        let x = vec![vec![0.0]; 10];
        let y: Vec<bool> = (0..10).map(|i| i < 5).collect();
        let w: Vec<f64> = (0..10).map(|i| if i < 5 { 3.0 } else { 1.0 }).collect();
        let m = Gbdt::fit(&x, &y, &w, &Params { rounds: 0, ..Default::default() });
        assert!((m.predict(&[0.0]) - 0.75).abs() < 1e-9);
    }
}
