//! As-of features of a creator wallet at one of its CREATEs (Algorithm 1 path B). One implementation for the
//! offline test (`acclab`) and the live sink, so training and serving cannot drift apart.
//!
//! Every value uses only creates at or before the current one. Times are receive times in ms (wall clock, not slots).

pub const N: usize = 13;
pub const NAMES: [&str; N] = [
    "log_k",
    "has_prev",
    "log_prev_gap_s",
    "log_mean_gap_s",
    "log_min_gap_s",
    "log_med5_gap_s",
    "log_n_10m",
    "log_n_1h",
    "log_age_s",
    "share_gap_le_1h",
    "share_gap_le_10m",
    "log_prev_over_mean",
    "log_max5_gap_s",
];

/// facts of the create transaction itself, known the moment the create is seen (featlab 11 Dec: the only add-on
/// group that beat the history features in all three later time blocks)
pub const NT: usize = 6;
pub const TX_NAMES: [&str; NT] = ["tx_mayhem", "tx_non_sol_quote", "tx_n_signers", "tx_user_not_payer", "tx_creator_not_payer", "tx_log_index"];

pub fn tx_feats(mayhem: bool, non_sol_quote: bool, n_signers: usize, user_not_payer: bool, creator_not_payer: bool, tx_index: u64) -> [f64; NT] {
    [mayhem as u8 as f64, non_sol_quote as u8 as f64, n_signers as f64, user_not_payer as u8 as f64, creator_not_payer as u8 as f64, (tx_index as f64).ln_1p()]
}

/// model column name (history features, then create-transaction features)
fn name(j: usize) -> &'static str {
    if j < N { NAMES[j] } else { TX_NAMES[j - N] }
}

/// one stored create
pub struct Stored {
    pub wallet: String,
    pub t_ms: u64,
    pub tx: [f64; NT],
}

/// recent create times kept per wallet (bounds memory; the windows above never need more)
const KEEP: usize = 64;

#[derive(Clone, Debug, Default)]
pub struct DevHist {
    pub k: u32,
    first_ms: u64,
    recent: Vec<u64>,
    n_le_1h: u32,
    n_le_10m: u32,
    min_gap_ms: u64,
    /// create-transaction features of the latest create
    tx: [f64; NT],
}

impl DevHist {
    /// record the next create of this wallet (call in time order)
    pub fn push(&mut self, t_ms: u64) {
        if let Some(&prev) = self.recent.last() {
            let gap = t_ms.saturating_sub(prev);
            self.n_le_1h += (gap <= 3_600_000) as u32;
            self.n_le_10m += (gap <= 600_000) as u32;
            self.min_gap_ms = if self.k == 1 { gap } else { self.min_gap_ms.min(gap) };
        } else {
            self.first_ms = t_ms;
        }
        self.k += 1;
        self.recent.push(t_ms);
        if self.recent.len() > KEEP {
            self.recent.remove(0);
        }
    }

    /// `push` plus the facts of that create transaction
    pub fn push_tx(&mut self, t_ms: u64, tx: [f64; NT]) {
        self.push(t_ms);
        self.tx = tx;
    }

    /// the model columns: `feats` then the latest create's transaction features
    pub fn full(&self) -> Vec<f64> {
        self.feats().iter().chain(self.tx.iter()).copied().collect()
    }

    /// features as of the latest pushed create
    pub fn feats(&self) -> [f64; N] {
        let mut x = [0.0; N];
        let Some(&now) = self.recent.last() else { return x };
        let ln_s = |ms: u64| (ms as f64 / 1000.0).ln_1p();
        let n = self.recent.len();
        let mut gaps: Vec<u64> = (n.saturating_sub(6) + 1..n).map(|i| self.recent[i].saturating_sub(self.recent[i - 1])).collect();
        let prev = gaps.last().copied();
        gaps.sort_unstable();
        let past = (self.k - 1) as f64;
        let age = now.saturating_sub(self.first_ms);
        let within = |w: u64| self.recent.iter().filter(|&&t| now.saturating_sub(t) <= w).count() as f64;
        x[0] = (self.k as f64).ln();
        x[6] = within(600_000).ln_1p();
        x[7] = within(3_600_000).ln_1p();
        x[8] = ln_s(age);
        // Beta(1,1)-smoothed share of this wallet's past gaps that were short
        x[9] = (self.n_le_1h as f64 + 1.0) / (past + 2.0);
        x[10] = (self.n_le_10m as f64 + 1.0) / (past + 2.0);
        if let Some(prev) = prev {
            let mean = age as f64 / past;
            x[1] = 1.0;
            x[2] = ln_s(prev);
            x[3] = ln_s(mean as u64);
            x[4] = ln_s(self.min_gap_ms);
            x[5] = ln_s(gaps[gaps.len() / 2]);
            x[11] = (prev as f64 / mean.max(1.0)).ln_1p();
            x[12] = ln_s(gaps[gaps.len() - 1]);
        }
        x
    }
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

/// L2 logistic regression on standardized columns, weighted rows, full-batch gradient descent (deterministic)
#[derive(Clone, Debug, PartialEq)]
pub struct Logit {
    pub w: Vec<f64>,
    pub mu: Vec<f64>,
    pub sd: Vec<f64>,
    pub b: f64,
}

impl Logit {
    pub fn fit(x: &[Vec<f64>], y: &[bool], w: &[f64], iters: usize) -> Logit {
        let (n, d) = (x.len(), x[0].len());
        let mu: Vec<f64> = (0..d).map(|j| x.iter().map(|r| r[j]).sum::<f64>() / n as f64).collect();
        let sd: Vec<f64> = (0..d).map(|j| (x.iter().map(|r| (r[j] - mu[j]).powi(2)).sum::<f64>() / n as f64).sqrt().max(1e-6)).collect();
        let z: Vec<Vec<f64>> = x.iter().map(|r| (0..d).map(|j| (r[j] - mu[j]) / sd[j]).collect()).collect();
        let ws: f64 = w.iter().sum();
        let (mut c, mut b) = (vec![0.0; d], 0.0);
        for _ in 0..iters {
            let (mut g, mut gb) = (vec![0.0; d], 0.0);
            for i in 0..n {
                let e = (sigmoid(b + (0..d).map(|j| c[j] * z[i][j]).sum::<f64>()) - y[i] as u8 as f64) * w[i];
                for j in 0..d {
                    g[j] += e * z[i][j];
                }
                gb += e;
            }
            for j in 0..d {
                c[j] -= 0.5 * (g[j] / ws + 1e-3 * c[j]);
            }
            b -= 0.5 * gb / ws;
        }
        Logit { w: c, mu, sd, b }
    }

    pub fn p(&self, x: &[f64]) -> f64 {
        sigmoid(self.b + (0..self.w.len()).map(|j| self.w[j] * (x[j] - self.mu[j]) / self.sd[j]).sum::<f64>())
    }
}

/// the installed scorer: logistic weights or boosted trees over the same columns
#[derive(Clone, Debug)]
pub enum Scorer {
    Logit(Logit),
    Tree(crate::gbdt::Gbdt),
}

impl Scorer {
    pub fn p(&self, x: &[f64]) -> f64 {
        match self {
            Scorer::Logit(m) => m.p(x),
            Scorer::Tree(g) => g.predict(x),
        }
    }
}

/// all model column names, in order
pub fn columns() -> String {
    (0..N + NT).map(name).collect::<Vec<_>>().join(",")
}

pub fn tree_to_text(g: &crate::gbdt::Gbdt, horizon_s: u64) -> String {
    format!("horizon_s\t{horizon_s}\ncolumns\t{}\ntrees\n{}", columns(), g.to_text())
}

/// the installed known-creator model (written by `knowneval` only when it beats the bucket table on unseen data)
pub const MODEL_PATH: &str = "data/intel/models/known_logit_CURRENT.tsv";

pub fn to_tsv(m: &Logit, horizon_s: u64) -> String {
    let mut s = format!("horizon_s\t{horizon_s}\nintercept\t{}\n", m.b);
    for j in 0..N + NT {
        s.push_str(&format!("{}\t{}\t{}\t{}\n", name(j), m.w[j], m.mu[j], m.sd[j]));
    }
    s
}

/// (model, horizon_s); None unless every feature of this build has a finite weight
pub fn parse(txt: &str) -> Option<(Scorer, u64)> {
    if let Some((head, trees)) = txt.split_once("\ntrees\n") {
        let get = |k: &str| head.lines().find_map(|l| l.strip_prefix(k));
        if get("columns\t")? != columns() {
            return None;
        }
        return Some((Scorer::Tree(crate::gbdt::Gbdt::from_text(trees, N + NT)?), get("horizon_s\t")?.parse().ok()?));
    }
    let (mut h, mut b) = (None, None);
    let mut m = Logit { w: vec![f64::NAN; N + NT], mu: vec![0.0; N + NT], sd: vec![1.0; N + NT], b: 0.0 };
    for l in txt.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        match f.as_slice() {
            ["horizon_s", v] => h = v.parse().ok(),
            ["intercept", v] => b = v.parse().ok(),
            [col, w, mu, sd] => {
                let j = (0..N + NT).find(|&j| name(j) == *col)?;
                (m.w[j], m.mu[j], m.sd[j]) = (w.parse().ok()?, mu.parse().ok()?, sd.parse().ok()?);
            }
            _ => {}
        }
    }
    m.b = b?;
    m.w.iter().all(|w| w.is_finite()).then_some((Scorer::Logit(m), h?))
}

pub fn load_current() -> Option<(Scorer, u64)> {
    parse(&std::fs::read_to_string(MODEL_PATH).ok()?)
}

/// every stored create (one per mint), oldest first
pub fn stored_creates() -> Result<Vec<Stored>, String> {
    let o = crate::clean::duck_output(&["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", crate::clean::DB, "-c",
            "SELECT any_value(fee_payer), min(TRY_CAST(recv_ms AS BIGINT)) t, any_value(CAST(mayhem AS VARCHAR)), any_value(CAST(non_sol_quote AS VARCHAR)), any_value(signers), any_value(\"user\"), any_value(creator), any_value(tx_index) FROM launches WHERE mint IS NOT NULL AND fee_payer IS NOT NULL GROUP BY mint HAVING t IS NOT NULL ORDER BY t, any_value(sig)"])
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).chars().take(300).collect());
    }
    Ok(String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| {
            let r: Vec<&str> = l.split('\t').map(|v| v.trim_matches('"')).collect();
            let [w, t, mayhem, non_sol, signers, user, creator, tx_index] = r.as_slice() else { return None };
            let tx = tx_feats(*mayhem == "true", *non_sol == "true", signers.split(',').count(), user != w, creator != w, tx_index.parse().unwrap_or(0));
            Some(Stored { wallet: w.to_string(), t_ms: t.parse().ok()?, tx })
        })
        .collect())
}

/// each wallet's history from the stored creates (the live sink starts from this)
pub fn load_history() -> Result<std::collections::HashMap<String, DevHist>, String> {
    let mut m: std::collections::HashMap<String, DevHist> = Default::default();
    for c in stored_creates()? {
        m.entry(c.wallet).or_default().push_tx(c.t_ms, c.tx);
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_use_only_past_creates() {
        let mut h = DevHist::default();
        h.push(1_000);
        let first = h.feats();
        assert_eq!(first[0], 0.0);
        assert_eq!(first[1], 0.0);
        h.push(61_000);
        let second = h.feats();
        assert_eq!(second[1], 1.0);
        assert!((second[2] - 60f64.ln_1p()).abs() < 1e-12);
        assert!((second[9] - 2.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn history_is_bounded() {
        let mut h = DevHist::default();
        for i in 0..1000u64 {
            h.push(i * 1000);
        }
        assert_eq!(h.k, 1000);
        assert!(h.recent.len() <= KEEP);
    }
}

#[cfg(test)]
mod model_tests {
    use super::*;

    #[test]
    fn model_file_round_trips() {
        let x: Vec<Vec<f64>> = (0..40).map(|i| (0..N + NT).map(|j| ((i + j) % 7) as f64).collect()).collect();
        let y: Vec<bool> = (0..40).map(|i| i % 3 == 0).collect();
        let m = Logit::fit(&x, &y, &vec![1.0; 40], 50);
        let (back, h) = parse(&to_tsv(&m, 3600)).expect("parse");
        assert_eq!(h, 3600);
        assert!((back.p(&x[0]) - m.p(&x[0])).abs() < 1e-12);
        assert!(parse("horizon_s\t3600\nintercept\t0\n").is_none());
    }
}
