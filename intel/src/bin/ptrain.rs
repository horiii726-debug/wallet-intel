//! ptrain — OFFLINE model for "will recipient R of a SOL transfer A → R create a Pump.fun coin within 48 h?".
//! 0 RPC calls: it only reads files written by `cdata`. Every feature is computed AS-OF the transfer time (DQ10).
//!
//!   ptrain rep [expand_file]     transfer-first rows (`cdata expand`): the funder's track record as-of t
//!                                (recipients before t, which of them were KNOWN creators before t, repeats, bursts).
//!   ptrain pattern [pre_file]    case-control rows (`cdata pre`): shape of the funding transfer; probability
//!                                for live use = prior correction with the base rate π of random fresh fundings.
//!
//! Loss (what training minimises) = Bernoulli log-loss + L2 ridge, Newton–Raphson (intel::hazard::Logit, 1 bucket
//! = plain logistic regression). λ is picked by funder-grouped CV on the TRAIN part only. A model is judged ONLY on
//! held-out days / held-out funders, against the base rate and the step-1 rule (09 §6.2). A small TRAIN loss is not
//! a result (with 0.6 % positives, "always 0.006" already has log-loss ≈ 0.036).

use intel::hazard::{Logit, PpRow};
use intel::stats::{self, wilson, Z95};
use std::collections::HashMap;
use std::fmt::Write as _;

const H: i64 = 3600;
const W: i64 = 48 * H;
const A0: f64 = 20.0; // shrink strength of the conversion rate
const P0: f64 = 0.006; // prior conversion (09 §1: ≈ 0.6 % of recipients create); fixed, never fitted on test
/// recipient prior-tx count is cut at 20 for EVERY row (bug fix 29 Nov): positives count it from the 100 signatures before
/// the CREATE (a lower bound when that list is full), negatives directly; every cut row has >= 20, so min(n, 20) is exact.
const B_CAP: f64 = 20.0;
const LAMBDAS: [f64; 5] = [0.001, 0.01, 0.1, 1.0, 10.0];
const ODIR: &str = "data/intel/onchain";
const MDIR: &str = "data/intel/ml";
const RDIR: &str = "reports/intel/ml";

struct Ds {
    name: String,
    names: Vec<&'static str>,
    x: Vec<Vec<f64>>,
    y: Vec<bool>,
    day: Vec<i64>,
    grp: Vec<String>,
    /// step-1 rule probability (rep: shrunk conversion of the funder as-of t)
    rule: Option<Vec<f64>>,
    /// case-control: base rate of the target population (prior correction); None = rows are a random sample
    pi: Option<f64>,
    notes: Vec<String>,
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn fit(ds: &Ds, idx: &[usize], lambda: f64) -> Logit {
    let rows: Vec<PpRow> = idx.iter().map(|&i| PpRow { event: i, bucket: 0, x: ds.x[i].clone(), y: ds.y[i] as u8 as f64 }).collect();
    Logit::fit(&rows, 1, ds.names.len(), lambda, 50)
}

fn logloss(p: &[f64], y: &[bool]) -> f64 {
    stats::log_loss(p, y)
}

/// λ by funder-grouped 3-fold CV inside the train part (folds without positives are skipped)
fn pick_lambda(ds: &Ds, tr: &[usize]) -> (f64, Vec<(f64, f64)>) {
    let mut res = Vec::new();
    for &l in &LAMBDAS {
        let (mut s, mut c) = (0.0, 0);
        for f in 0..3u64 {
            let (a, b): (Vec<usize>, Vec<usize>) = tr.iter().partition(|&&i| fnv(&ds.grp[i]).rotate_left(17) % 3 != f);
            if !a.iter().any(|&i| ds.y[i]) || !b.iter().any(|&i| ds.y[i]) {
                continue;
            }
            let m = fit(ds, &a, l);
            let p: Vec<f64> = b.iter().map(|&i| m.hazard(&ds.x[i], 0)).collect();
            let y: Vec<bool> = b.iter().map(|&i| ds.y[i]).collect();
            s += logloss(&p, &y);
            c += 1;
        }
        res.push((l, if c > 0 { s / c as f64 } else { f64::NAN }));
    }
    let best = res.iter().filter(|x| x.1.is_finite()).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(1.0, |x| x.0);
    (best, res)
}

fn ci(k: usize, n: usize) -> String {
    if n == 0 {
        return "0/0".into();
    }
    let (lo, hi) = wilson(k as f64, n as f64, Z95);
    format!("{k}/{n} = {:.1} % [{:.1}, {:.1}]", 100.0 * k as f64 / n as f64, 100.0 * lo, 100.0 * hi)
}

fn f3(v: Option<f64>) -> String {
    v.filter(|x| x.is_finite()).map_or("-".into(), |x| format!("{x:.3}"))
}

/// one metrics row: log-loss, Brier skill vs base, AUC, PR-AUC, precision in the top 1 % and top 10 scored rows
fn metrics(p: &[f64], y: &[bool], base: f64) -> String {
    let bl = vec![base; p.len()];
    let ll = logloss(p, y);
    let llb = logloss(&bl, y);
    let bs = intel::bt::brier_skill(p, y, &bl);
    let mut o: Vec<usize> = (0..p.len()).collect();
    o.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
    let top = |k: usize| {
        let k = k.max(1).min(o.len());
        ci(o[..k].iter().filter(|&&i| y[i]).count(), k)
    };
    format!("{ll:.4} | {:+.1} % | {:.4} | {} | {} | {} | {}", 100.0 * (llb - ll) / llb, bs, f3(stats::auc(p, y)), f3(intel::bt::pr_auc(p, y)), top(p.len() / 100), top(10))
}

fn split_eval(ds: &Ds, r: &mut String, title: &str, tr: &[usize], te: &[usize]) {
    let pos = |v: &[usize]| v.iter().filter(|&&i| ds.y[i]).count();
    let fun = |v: &[usize]| v.iter().map(|&i| ds.grp[i].as_str()).collect::<std::collections::HashSet<_>>().len();
    let _ = writeln!(r, "### {title}\n\ntrain rows {} (positives {}, funders {}), test rows {} (positives {}, funders {}).\n", tr.len(), pos(tr), fun(tr), te.len(), pos(te), fun(te));
    if pos(tr) < 3 || pos(te) == 0 || tr.len() == pos(tr) {
        let _ = writeln!(r, "**Not enough positives to train or to test** (needs ≥ 3 in train and ≥ 1 in test). No result.\n");
        return;
    }
    let base = (pos(tr) as f64 + 0.5) / (tr.len() as f64 + 1.0);
    let (lam, cv) = pick_lambda(ds, tr);
    let m = fit(ds, tr, lam);
    let yt: Vec<bool> = te.iter().map(|&i| ds.y[i]).collect();
    let ptr: Vec<f64> = tr.iter().map(|&i| m.hazard(&ds.x[i], 0)).collect();
    let ytr: Vec<bool> = tr.iter().map(|&i| ds.y[i]).collect();
    let pl: Vec<f64> = te.iter().map(|&i| m.hazard(&ds.x[i], 0)).collect();
    let cvs: Vec<String> = cv.iter().map(|(l, v)| format!("{l}: {}", f3(Some(*v)))).collect();
    let _ = writeln!(r, "λ = {lam} (train CV log-loss {}). Train log-loss {:.4} (in-sample, not a result) vs test {:.4}.\n", cvs.join(", "), logloss(&ptr, &ytr), logloss(&pl, &yt));
    let _ = writeln!(r, "| model (test) | log-loss | gain vs base | Brier skill | AUC | PR-AUC | top 1 % precision | top 10 precision |\n|---|---|---|---|---|---|---|---|");
    let _ = writeln!(r, "| base rate {base:.4} | {} |", metrics(&vec![base; te.len()], &yt, base));
    if let Some(rule) = &ds.rule {
        let pr: Vec<f64> = te.iter().map(|&i| rule[i]).collect();
        let _ = writeln!(r, "| rule: funder conversion as-of t (09 §6.2 step 1) | {} |", metrics(&pr, &yt, base));
    }
    let _ = writeln!(r, "| logistic (L2) | {} |", metrics(&pl, &yt, base));
    if stats::auc(&pl, &yt).is_some_and(|a| a > 0.9) {
        let _ = writeln!(r, "\n**DQ12 alarm: test AUC > 0.9 — treated as a bug / leak until disproven.**");
    }
    let _ = writeln!(r);
}

fn run(ds: Ds) {
    let _ = std::fs::create_dir_all(MDIR);
    let _ = std::fs::create_dir_all(RDIR);
    let n = ds.y.len();
    let npos = ds.y.iter().filter(|&&v| v).count();
    let mut r = String::new();
    let _ = writeln!(r, "# ptrain {} — P(recipient creates a coin within 48 h | transfer A → R)\n", ds.name);
    let _ = writeln!(r, "Offline, 0 RPC calls. Loss = log-loss + L2 (Newton). Judged on held-out data only.\n");
    for nt in &ds.notes {
        let _ = writeln!(r, "- {nt}");
    }
    let _ = writeln!(r, "\nRows {n}, positives {}, funders {}.\n", ci(npos, n), ds.grp.iter().collect::<std::collections::HashSet<_>>().len());
    // positives per day
    let mut pd: std::collections::BTreeMap<i64, (usize, usize)> = Default::default();
    for i in 0..n {
        let e = pd.entry(ds.day[i]).or_default();
        e.0 += 1;
        e.1 += ds.y[i] as usize;
    }
    let _ = writeln!(r, "| day (unix/86400) | rows | positives |\n|---|---|---|");
    for (d, (a, b)) in &pd {
        let _ = writeln!(r, "| {d} | {a} | {b} |");
    }
    let _ = writeln!(r, "\n## Held-out tests\n");
    // time split: first days with ≈ 60 % of rows = train
    let days: Vec<i64> = pd.keys().copied().collect();
    let mut cum = 0;
    let mut cut = *days.last().unwrap_or(&0);
    for (d, (a, _)) in &pd {
        cum += a;
        if cum as f64 >= 0.6 * n as f64 {
            cut = *d + 1;
            break;
        }
    }
    let all: Vec<usize> = (0..n).collect();
    let tg = |i: usize| fnv(&ds.grp[i]).is_multiple_of(3);
    let (tr, te): (Vec<usize>, Vec<usize>) = all.iter().partition(|&&i| ds.day[i] < cut);
    split_eval(&ds, &mut r, &format!("1. time split (train days < {cut}, test days ≥ {cut}; same funders may appear in both)"), &tr, &te);
    let (te2, tr2): (Vec<usize>, Vec<usize>) = all.iter().partition(|&&i| tg(i));
    split_eval(&ds, &mut r, "2. funder-disjoint (1/3 of funders by hash held out; any day)", &tr2, &te2);
    let tr3: Vec<usize> = all.iter().copied().filter(|&i| ds.day[i] < cut && !tg(i)).collect();
    let te3: Vec<usize> = all.iter().copied().filter(|&i| ds.day[i] >= cut && tg(i)).collect();
    split_eval(&ds, &mut r, "3. H4 forward test: later days AND unseen funders (the answer to \"can the algorithm tell them apart\")", &tr3, &te3);
    // final model on all rows (for later live scoring), coefficients on standardised features
    if npos >= 3 && npos < n {
        let (lam, _) = pick_lambda(&ds, &all);
        let m = fit(&ds, &all, lam);
        let sample_odds = npos as f64 / (n - npos) as f64;
        let offset = ds.pi.map_or(0.0, |pi| (sample_odds / (pi / (1.0 - pi))).ln());
        let mut mt = format!("# ptrain {} model; p = sigmoid(w0 - offset + Σ w_j (x_j - mean_j) / sd_j)\nlambda\t{lam}\noffset\t{offset}\nw0\t{}\n", ds.name, m.w[0]);
        let _ = writeln!(r, "## Model on all rows (λ = {lam}{})\n\n| feature | mean | sd | weight (per sd) |\n|---|---|---|---|", ds.pi.map_or(String::new(), |pi| format!(", prior correction π = {pi:.5}, offset {offset:.3}")));
        for (j, nm) in ds.names.iter().enumerate() {
            let _ = writeln!(r, "| {nm} | {:.4} | {:.4} | {:+.3} |", m.mean[j], m.sd[j], m.w[1 + j]);
            let _ = writeln!(mt, "{nm}\t{}\t{}\t{}", m.mean[j], m.sd[j], m.w[1 + j]);
        }
        std::fs::write(format!("{MDIR}/{}_model.tsv", ds.name), mt).unwrap();
    }
    let path = format!("{RDIR}/{}_model.md", ds.name);
    std::fs::write(&path, &r).unwrap();
    println!("{r}\nwritten {path}");
}

// ---------------------------------------------------------------- rep: transfer-first funder record as-of t

#[derive(Clone)]
struct Ev {
    t: i64,
    lam: u64,
    fresh: bool,
    y: bool,
    ct: Option<i64>,
}

const REP_NAMES: [&str; 12] = ["ln_sol", "r_fresh", "round_0.1", "ln1p_prior_recips", "ln1p_known_creators", "conv_shrunk", "exact_repeat_creator_amt", "ln1p_prior_same_amt", "ln1p_gap_prev_s", "creator_last_24h", "hour_sin", "hour_cos"];

/// features of event `e` from the funder's events; uses ONLY events strictly before e.t, and a prior recipient counts
/// as a creator only if its CREATE happened before e.t (known at that time)
fn rep_feats(list: &[Ev], e: &Ev) -> Vec<f64> {
    let prior: Vec<&Ev> = list.iter().filter(|p| p.t < e.t).collect();
    let known: Vec<&Ev> = prior.iter().copied().filter(|p| p.y && p.ct.is_some_and(|c| c < e.t)).collect();
    let (n, k) = (prior.len() as f64, known.len() as f64);
    let rep = known.iter().any(|p| p.lam.abs_diff(e.lam) <= 1_000_000);
    let same = prior.iter().filter(|p| p.lam.abs_diff(e.lam) <= 1_000_000).count();
    let gap = prior.iter().map(|p| e.t - p.t).min().unwrap_or(W).min(W);
    let recent = known.iter().any(|p| e.t - p.ct.unwrap() <= 24 * H);
    let h = ((e.t % 86400) as f64 / 86400.0) * std::f64::consts::TAU;
    vec![(e.lam as f64 / 1e9).ln(), e.fresh as u8 as f64, e.lam.is_multiple_of(100_000_000) as u8 as f64, n.ln_1p(), k.ln_1p(), (k + A0 * P0) / (n + A0), rep as u8 as f64, (same as f64).ln_1p(), (gap as f64).ln_1p(), recent as u8 as f64, h.sin(), h.cos()]
}

fn rep(file: String) {
    let txt = std::fs::read_to_string(&file).expect("expand file");
    // keep the last contiguous block of rows per funder (resume re-writes a funder; DQ9)
    let mut blocks: HashMap<String, Vec<Vec<String>>> = HashMap::new();
    let mut prev = String::new();
    for l in txt.lines().filter(|l| !l.is_empty()) {
        let f: Vec<String> = l.split('\t').map(String::from).collect();
        if f.len() < 13 {
            continue;
        }
        if f[0] != prev {
            blocks.insert(f[0].clone(), Vec::new());
            prev = f[0].clone();
        }
        blocks.get_mut(&f[0]).unwrap().push(f);
    }
    let (mut imin, mut imax) = (i64::MAX, i64::MIN);
    for l in std::fs::read_to_string("data/intel/creators/index.tsv").expect("CREATE index").lines() {
        if let Some(t) = l.split('\t').nth(1).and_then(|s| s.parse::<i64>().ok()) {
            imin = imin.min(t);
            imax = imax.max(t);
        }
    }
    let mut st: HashMap<String, usize> = HashMap::new();
    let mut by_a: Vec<(String, Vec<Ev>)> = Vec::new();
    for (a, rows) in blocks {
        *st.entry(rows[0][12].clone()).or_default() += 1;
        if rows[0][12] != "ok" {
            continue; // busy / incomplete / rpc_error → no rows (DQ2)
        }
        let mut v: Vec<Ev> = rows.iter().filter(|f| f[1] != "-").map(|f| Ev { t: f[4].parse().unwrap_or(0), lam: f[3].parse().unwrap_or(0), fresh: f[2] == "1", y: f[5] == "1", ct: f[10].parse().ok() }).collect();
        v.sort_by_key(|e| e.t);
        by_a.push((a, v));
    }
    by_a.sort_by(|a, b| a.0.cmp(&b.0));
    let mut ds = Ds { name: "rep".into(), names: REP_NAMES.to_vec(), x: vec![], y: vec![], day: vec![], grp: vec![], rule: Some(vec![]), pi: None, notes: vec![] };
    let (mut cens, mut trunc_bad, mut n_ev) = (0, 0, 0);
    for (a, v) in &by_a {
        for e in v {
            n_ev += 1;
            // label closed only if [t, t + 48 h] lies inside the CREATE index window
            if e.t < imin || e.t + W > imax {
                cens += 1;
                continue;
            }
            let x = rep_feats(v, e);
            // DQ10 truncation test: drop everything after t → identical features
            let cut: Vec<Ev> = v.iter().filter(|p| p.t <= e.t).cloned().collect();
            if rep_feats(&cut, e) != x {
                trunc_bad += 1;
            }
            ds.rule.as_mut().unwrap().push(x[5]);
            ds.x.push(x);
            ds.y.push(e.y);
            ds.day.push(e.t / 86400);
            ds.grp.push(a.clone());
        }
    }
    let mut sv: Vec<_> = st.into_iter().collect();
    sv.sort();
    ds.notes.push(format!("input `{file}`: funders by status {sv:?}; only `ok` funders are used (busy / incomplete get no rows, DQ2)"));
    ds.notes.push(format!("events {n_ev}; label not closed (outside CREATE index window {imin}..{imax}) {cens} → dropped"));
    ds.notes.push(format!("DQ10 truncation test (features recomputed after deleting all later rows): {trunc_bad} mismatches (must be 0)"));
    ds.notes.push("label = recipient created within 48 h (CREATE index + decoded creator, `cdata expand`); funder history = expand window (its sampled fundings ± 48 h, ≤ 20 recipients), not the full 30-day record".into());
    ds.notes.push("NOT in this data yet: main wallet M above relays (trace-up), outcomes of the funder's earlier coins (no 48 h outcome closes inside a 4-day window)".into());
    run(ds);
}

// ---------------------------------------------------------------- pattern: case-control from `cdata pre`

const PAT_NAMES: [&str; 12] = ["ln_sol", "round_0.1", "ln1p_out_in_tx", "ln1p_fresh_in_tx", "ln1p_same_amt_in_tx", "has_create_account", "ln1p_A_prior_txs", "ln1p_A_age_h", "A_prior_capped", "ln1p_B_prior_txs", "hour_sin", "hour_cos"];

fn pattern(file: String) {
    let txt = std::fs::read_to_string(&file).expect("pre file");
    let mut st: HashMap<String, usize> = HashMap::new();
    let mut ds = Ds { name: "pattern".into(), names: PAT_NAMES.to_vec(), x: vec![], y: vec![], day: vec![], grp: vec![], rule: None, pi: None, notes: vec![] };
    let (mut neg_ok, mut neg_pos) = (0usize, 0usize);
    for l in txt.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 21 || f[0] == "kind" {
            continue;
        }
        *st.entry(format!("{}:{}", f[0], f[20])).or_default() += 1;
        if f[20] != "ok" {
            continue;
        }
        let y = match (f[0], f[1]) {
            ("pos", _) if f[13] == "1" => true, // creator fresh at the funding = same population as the negatives
            ("neg", "0") => false,
            ("neg", "1") => true,
            _ => continue,
        };
        if f[0] == "neg" {
            neg_ok += 1;
            neg_pos += y as usize;
        }
        let g = |i: usize| f[i].parse::<f64>().unwrap_or(0.0);
        let lam: u64 = f[5].parse().unwrap_or(0);
        let fbt: i64 = f[7].parse().unwrap_or(0);
        let h = ((fbt % 86400) as f64 / 86400.0) * std::f64::consts::TAU;
        ds.x.push(vec![(lam as f64 / 1e9).ln(), lam.is_multiple_of(100_000_000) as u8 as f64, g(9).ln_1p(), g(10).ln_1p(), g(11).ln_1p(), g(12), g(14).ln_1p(), g(15).max(0.0).ln_1p(), g(16), g(17).min(B_CAP).ln_1p(), h.sin(), h.cos()]);
        ds.y.push(y);
        ds.day.push(fbt / 86400);
        ds.grp.push(f[3].to_string());
    }
    let mut sv: Vec<_> = st.into_iter().collect();
    sv.sort();
    // π = creators among RANDOM fresh fundings (the negatives' sampling frame); falls back to P0 when none seen
    let pi = if neg_pos > 0 { neg_pos as f64 / neg_ok as f64 } else { P0 };
    ds.pi = Some(pi);
    ds.notes.push(format!("input `{file}`: rows by kind:status {sv:?}"));
    ds.notes.push("positives = last SOL transfer into a creator that was FRESH at that funding (creator-first discovery, owner 29 Nov hybrid); negatives = random fundings to fresh wallets (sampled blocks); the same feature function for both".into());
    ds.notes.push(format!("CASE-CONTROL: test log-loss / AUC are in the sample mix, not live rates. Live probability = prior correction with π = {} ({})", f3(Some(pi)), if neg_pos > 0 { ci(neg_pos, neg_ok) } else { format!("no creator among {neg_ok} random fundings → P0 {P0}") }));
    run(ds);
}

// ---------------------------------------------------------------- fund: transfer pattern + FUNDER RECORD as-of t

const FUND_NAMES: [&str; 22] = ["ln_sol", "round_0.1", "ln1p_out_in_tx", "ln1p_fresh_in_tx", "ln1p_same_amt_in_tx", "has_create_account", "ln1p_A_prior_txs", "ln1p_A_age_h", "A_busy", "ln1p_B_prior_txs", "hour_sin", "hour_cos",
    "fr_ln1p_out", "fr_ln1p_out_fresh", "fr_ln1p_creators", "fr_conv_shrunk", "fr_creator_last_24h", "fr_exact_repeat", "fr_ln1p_coins_naik", "fr_ln1p_coins_bad", "fr_best_peak_ln", "fr_ln1p_in"];

/// owner 29 Nov: for a NEW recipient wallet the signal is the FUNDER — which wallets it sent SOL to before t, which of
/// them became creators (owner coin table, creator or payer, CREATE within 48 h after the transfer AND before t), and
/// how those coins went (outcome known only if the 30-min window closed before t). Busy funders (≥ 1000 prior txs)
/// have no record (A_busy = 1) for positives and negatives alike. Non-busy funders without a fetched record are dropped.
fn fund(hist: String, coins: String, only_fresh: bool) {
    // coin table: wallet → creates (t, mint); mint → (label_ok, outcome, peak)
    let mut by_w: HashMap<String, Vec<(i64, String)>> = HashMap::new();
    let mut oc: HashMap<String, (bool, String, f64)> = HashMap::new();
    for l in std::fs::read_to_string(&coins).expect("bersih coins.tsv").lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 19 || f[1] != "pump" {
            continue;
        }
        let t: i64 = f[2].parse().unwrap_or(0);
        if t == 0 {
            continue;
        }
        for w in [f[4], f[5]] {
            if w.len() >= 32 {
                by_w.entry(w.to_string()).or_default().push((t, f[0].to_string()));
            }
        }
        oc.insert(f[0].to_string(), (f[15] == "1", f[17].to_string(), f[18].parse().unwrap_or(f64::NAN)));
    }
    for v in by_w.values_mut() {
        v.sort();
        v.dedup();
    }
    // funder transfers from `cdata fund`
    let mut outs: HashMap<String, Vec<(i64, String, u64, bool)>> = HashMap::new();
    let mut ins: HashMap<String, Vec<i64>> = HashMap::new();
    let mut fst: HashMap<String, String> = HashMap::new();
    let fx = format!("{}/fund_xfers.tsv", std::path::Path::new(&hist).parent().unwrap().display());
    for l in std::fs::read_to_string(&fx).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        match f.first() {
            Some(&"done") if f.len() >= 3 => {
                fst.insert(f[1].into(), f[2].into());
            }
            Some(&"out") if f.len() >= 7 => outs.entry(f[1].into()).or_default().push((f[3].parse().unwrap_or(0), f[2].into(), f[4].parse().unwrap_or(0), f[5] == "1")),
            Some(&"in") if f.len() >= 7 => ins.entry(f[1].into()).or_default().push(f[3].parse().unwrap_or(0)),
            _ => {}
        }
    }
    let mut ds = Ds { name: if only_fresh { "fund_fresh".into() } else { "fund_all".into() }, names: FUND_NAMES.to_vec(), x: vec![], y: vec![], day: vec![], grp: vec![], rule: Some(vec![]), pi: None, notes: vec![] };
    let (mut neg_ok, mut neg_pos, mut dropped, mut busy) = (0usize, 0usize, 0usize, 0usize);
    let mut st: HashMap<String, usize> = HashMap::new();
    for l in std::fs::read_to_string(&hist).expect("hist file").lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 27 || f[0] == "kind" {
            continue;
        }
        *st.entry(format!("{}:{}", f[0], f[20])).or_default() += 1;
        if f[20] != "ok" || (only_fresh && f[13] != "1") {
            continue;
        }
        let y = f[0] == "pos" || f[1] == "1";
        if f[0] == "neg" {
            neg_ok += 1;
            neg_pos += y as usize;
        }
        let a = f[3];
        let is_busy = f[16] == "1";
        let rec = fst.get(a).map(String::as_str);
        if !is_busy && !matches!(rec, Some("complete") | Some("capped")) {
            dropped += 1;
            continue;
        }
        busy += is_busy as usize;
        let g = |i: usize| f[i].parse::<f64>().unwrap_or(0.0);
        let lam: u64 = f[5].parse().unwrap_or(0);
        let t: i64 = f[7].parse().unwrap_or(0);
        let h = ((t % 86400) as f64 / 86400.0) * std::f64::consts::TAU;
        let mut x = vec![(lam as f64 / 1e9).ln(), lam.is_multiple_of(100_000_000) as u8 as f64, g(9).ln_1p(), g(10).ln_1p(), g(11).ln_1p(), g(12), g(14).ln_1p(), g(15).max(0.0).ln_1p(), is_busy as u8 as f64, g(17).min(B_CAP).ln_1p(), h.sin(), h.cos()];
        // funder record strictly before t
        let prior: Vec<&(i64, String, u64, bool)> = if is_busy { vec![] } else { outs.get(a).map_or(vec![], |v| v.iter().filter(|o| o.0 < t).collect()) };
        let mut creators: Vec<(i64, i64, u64)> = Vec::new(); // (transfer t, create t, lamports)
        let mut coins_known: Vec<&str> = Vec::new();
        for o in &prior {
            if let Some(cs) = by_w.get(&o.1) {
                if let Some((ct, m)) = cs.iter().find(|(ct, _)| *ct >= o.0 && *ct <= o.0 + 48 * 3600 && *ct < t) {
                    creators.push((o.0, *ct, o.2));
                    if ct + 1800 < t {
                        coins_known.push(m);
                    }
                }
            }
        }
        creators.sort();
        creators.dedup();
        let (n, k) = (prior.len() as f64, creators.len() as f64);
        let naik = coins_known.iter().filter(|m| oc.get(**m).is_some_and(|o| o.0 && o.1 == "NAIK")).count();
        let bad = coins_known.iter().filter(|m| oc.get(**m).is_some_and(|o| o.0 && matches!(o.1.as_str(), "RUG" | "TURUN" | "SEPI"))).count();
        let best = coins_known.iter().filter_map(|m| oc.get(*m).filter(|o| o.0).map(|o| o.2)).fold(1.0, f64::max);
        let conv = (k + A0 * P0) / (n + A0);
        x.extend([n.ln_1p(), (prior.iter().filter(|o| o.3).count() as f64).ln_1p(), k.ln_1p(), conv, creators.iter().any(|c| t - c.1 <= 86400) as u8 as f64, creators.iter().any(|c| c.2.abs_diff(lam) <= 1_000_000) as u8 as f64, (naik as f64).ln_1p(), (bad as f64).ln_1p(), best.max(1.0).ln(), (ins.get(a).map_or(0, |v| v.iter().filter(|&&s| s < t).count()) as f64).ln_1p()]);
        ds.rule.as_mut().unwrap().push(conv);
        ds.x.push(x);
        ds.y.push(y);
        ds.day.push(t / 86400);
        ds.grp.push(a.to_string());
    }
    let pi = if neg_pos > 0 { neg_pos as f64 / neg_ok as f64 } else { P0 };
    ds.pi = Some(pi);
    let mut sv: Vec<_> = st.into_iter().collect();
    sv.sort();
    ds.notes.push(format!("input `{hist}` rows by kind:status {sv:?}; recipients {}", if only_fresh { "FRESH only (new wallets)" } else { "all" }));
    ds.notes.push(format!("funder record `{fx}`: funders with a record {}; rows dropped (non-busy funder without a fetched record) {dropped}; rows with a busy funder (no record, A_busy = 1) {busy}", fst.len()));
    ds.notes.push(format!("CASE-CONTROL (positives = sampled creates, negatives = sampled block transfers of the same days): live probability = prior correction with π = {} ({})", f3(Some(pi)), if neg_pos > 0 { ci(neg_pos, neg_ok) } else { format!("no creator among {neg_ok} random transfers → P0 {P0}") }));
    ds.notes.push("rule = shrunk conversion of the funder (creators among its earlier recipients) as-of t".into());
    run(ds);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("fund") => fund(a.get(2).cloned().unwrap_or_else(|| "data/intel/hist/hist.tsv".into()), a.get(3).cloned().expect("bersih coins.tsv"), a.get(4).is_none_or(|s| s != "all")),
        Some("rep") => rep(a.get(2).cloned().unwrap_or_else(|| format!("{ODIR}/expand2_partial.tsv"))),
        Some("pattern") => pattern(a.get(2).cloned().unwrap_or_else(|| "data/intel/pre/pre.tsv".into())),
        _ => eprintln!("usage: ptrain rep [expand_file] | ptrain pattern [pre_file]   (offline, 0 RPC calls)"),
    }
}
