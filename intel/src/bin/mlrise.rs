//! mlrise — P(coin RISES >= 2x with real liquidity) from data known BEFORE the coin is born (owner 30 Nov).
//! Data = the system's own followed coins (coin_outcome + stored trades -> label L3 file), NOT the 9k athscan file.
//! Features = the creator's last clean funding before the create (intel::pcreate::feats, 27 features).
//! Honest evaluation, the model never sees its test coins:
//!   (a) grouped 5-fold CV by CREATOR, 20 random shuffles (a creator is never in train and test at once)
//!   (b) time split: train oldest 70 %, test newest 30 %
//!   (c) label-shuffle control: same pipeline on shuffled labels must give AUC ~ 0.5 (else leakage)
//! L2 strength chosen by inner CV on the training part only. Report reports/intel/ml/mlrise.md.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::Command;

use intel::pcreate::{feats, sigmoid, FEATS};
use intel::stats::{wilson, Z95};

fn export(sql: &str, path: &str) -> Vec<Vec<String>> {
    let q = format!("COPY ({sql}) TO '{path}' (DELIMITER '\\t', HEADER false);");
    let o = Command::new("tools/duckdb/duckdb.exe").args(["-no-agent", "-readonly", "data/intel/live/intel.duckdb", "-c", &q]).output().expect("duckdb");
    assert!(o.status.success(), "export: {}", String::from_utf8_lossy(&o.stderr));
    let r = std::fs::read_to_string(path).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect()).collect();
    let _ = std::fs::remove_file(path);
    r
}

#[derive(Clone)]
struct Ex {
    x: Vec<f64>,
    y: f64,
    /// liquid peak multiple (1.0 when it never had a sellable rise)
    peak: f64,
    creator: String,
    t: i64,
}

fn standardize(train: &[&Ex]) -> (Vec<f64>, Vec<f64>) {
    let d = FEATS.len();
    let n = train.len().max(1) as f64;
    let mu: Vec<f64> = (0..d).map(|j| train.iter().map(|e| e.x[j]).sum::<f64>() / n).collect();
    let sd: Vec<f64> = (0..d).map(|j| (train.iter().map(|e| (e.x[j] - mu[j]).powi(2)).sum::<f64>() / n).sqrt().max(1e-9)).collect();
    (mu, sd)
}

/// L2 logistic regression, class-balanced weights, deterministic gradient descent
fn fit(train: &[&Ex], l2: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let (mu, sd) = standardize(train);
    let d = FEATS.len();
    let npos = train.iter().filter(|e| e.y > 0.5).count().max(1) as f64;
    let nneg = (train.len() as f64 - npos).max(1.0);
    let (wp, wn) = (0.5 / npos, 0.5 / nneg);
    let mut w = vec![0.0; d + 1];
    for _ in 0..800 {
        let mut g = vec![0.0; d + 1];
        for e in train {
            let z = w[d] + (0..d).map(|j| w[j] * (e.x[j] - mu[j]) / sd[j]).sum::<f64>();
            let err = (sigmoid(z) - e.y) * if e.y > 0.5 { wp } else { wn };
            for j in 0..d {
                g[j] += err * (e.x[j] - mu[j]) / sd[j];
            }
            g[d] += err;
        }
        for j in 0..=d {
            w[j] -= 0.5 * (g[j] + if j < d { l2 * w[j] } else { 0.0 });
        }
    }
    (w, mu, sd)
}

fn score(m: &(Vec<f64>, Vec<f64>, Vec<f64>), x: &[f64]) -> f64 {
    let d = FEATS.len();
    sigmoid(m.0[d] + (0..d).map(|j| m.0[j] * (x[j] - m.1[j]) / m.2[j]).sum::<f64>())
}

fn auc(p: &[(f64, f64)]) -> f64 {
    let mut v = p.to_vec();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut neg_below, mut s) = (0.0, 0.0);
    for (_, y) in &v {
        if *y > 0.5 {
            s += neg_below;
        } else {
            neg_below += 1.0;
        }
    }
    let np = v.iter().filter(|x| x.1 > 0.5).count() as f64;
    let nn = v.len() as f64 - np;
    if np * nn > 0.0 { s / (np * nn) } else { f64::NAN }
}

/// precision in the top `frac` of scores
fn prec_top(p: &[(f64, f64)], frac: f64) -> (f64, f64) {
    let mut v = p.to_vec();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let k = ((v.len() as f64 * frac).ceil() as usize).max(1);
    (v.iter().take(k).filter(|x| x.1 > 0.5).count() as f64, k as f64)
}

/// grouped K-fold by creator: out-of-fold predictions; l2 chosen by inner grouped CV on each training part
fn grouped_cv(ex: &[Ex], k: usize, seed: u64, l2s: &[f64]) -> Vec<(f64, f64)> {
    let mut creators: Vec<&String> = ex.iter().map(|e| &e.creator).collect();
    creators.sort();
    creators.dedup();
    let mut rng = intel::rng::Rng::new(seed);
    rng.shuffle(&mut creators);
    let fold: HashMap<&String, usize> = creators.iter().enumerate().map(|(i, c)| (*c, i % k)).collect();
    let mut out = Vec::new();
    for f in 0..k {
        let train: Vec<&Ex> = ex.iter().filter(|e| fold[&e.creator] != f).collect();
        let test: Vec<&Ex> = ex.iter().filter(|e| fold[&e.creator] == f).collect();
        // inner choice of l2 (3-fold by creator inside the training part only)
        let best = l2s.iter().copied().max_by(|a, b| inner(&train, *a, seed).total_cmp(&inner(&train, *b, seed))).unwrap_or(0.1);
        let m = fit(&train, best);
        out.extend(test.iter().map(|e| (score(&m, &e.x), e.y)));
    }
    out
}

fn inner(train: &[&Ex], l2: f64, seed: u64) -> f64 {
    let mut cr: Vec<&String> = train.iter().map(|e| &e.creator).collect();
    cr.sort();
    cr.dedup();
    let mut rng = intel::rng::Rng::new(seed ^ 0x9e37);
    rng.shuffle(&mut cr);
    let fold: HashMap<&String, usize> = cr.iter().enumerate().map(|(i, c)| (*c, i % 3)).collect();
    let mut p = Vec::new();
    for f in 0..3 {
        let tr: Vec<&Ex> = train.iter().copied().filter(|e| fold[&e.creator] != f).collect();
        let m = fit(&tr, l2);
        p.extend(train.iter().filter(|e| fold[&e.creator] == f).map(|e| (score(&m, &e.x), e.y)));
    }
    let a = auc(&p);
    if a.is_finite() { a } else { 0.5 }
}

fn main() {
    let head: Vec<&str> = intel::live_sink::FEAT_HEADER.split('\t').collect();
    let cols = head.iter().map(|c| format!("f.\"{c}\"")).collect::<Vec<_>>().join(",");
    // last clean funding before each followed coin's create
    let rows = export(
        &format!("SELECT c.mint, c.dev, c.cs, {cols} FROM (SELECT mint, min(create_sig) sig, min(dev) dev, min(TRY_CAST(create_slot AS BIGINT)) cs FROM coin_outcome GROUP BY mint) c JOIN funding_pos_v2 f ON f.create_sig = c.sig WHERE f.filter_rule = 'keep' QUALIFY row_number() OVER (PARTITION BY c.mint ORDER BY TRY_CAST(f.recv_ms AS BIGINT) DESC) = 1"),
        "data/intel/ml_rise_tmp.tsv",
    );
    // owner 1 Dec: label = the coin's ATH while it was followed, counted only at points with real liquidity
    // (>= 1 SOL), from our entry price (first trade >= 3 s after create); `mlrise ath` (default) or `mlrise l3`.
    // Complete (mature) = the whole watch window (create + 2 h) is before the newest stored trade.
    let use_l3 = std::env::args().nth(1).as_deref() == Some("l3");
    let lab: HashMap<String, (Option<f64>, bool)> = if use_l3 {
        std::fs::read_to_string("data/intel/labels/coin_labels_L3.tsv").unwrap_or_default().lines().skip(1).filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some((f.first()?.to_string(), (f.get(6).and_then(|x| x.parse().ok()), f.get(4) == Some(&"1"))))
        }).collect()
    } else {
        let (tr, co) = (intel::clean::src("trades").expect("trades"), intel::clean::src("coin_outcome").expect("coin_outcome"));
        export(
            &format!(
                "WITH c AS (SELECT mint, min(TRY_CAST(create_slot AS BIGINT)) cs FROM {co} GROUP BY mint),
                 t AS (SELECT mint, TRY_CAST(slot AS BIGINT) s, TRY_CAST(price_num AS DOUBLE) / NULLIF(TRY_CAST(price_den AS DOUBLE), 0) px, TRY_CAST(liq_lamports AS DOUBLE) / 1e9 liq FROM {tr}),
                 j AS (SELECT t.*, c.cs FROM t JOIN c USING (mint) WHERE px > 0 AND (t.s - c.cs) * 0.214 >= 3 AND (t.s - c.cs) * 0.214 <= 7200),
                 e AS (SELECT mint, arg_min(px, s) entry, any_value(cs) cs FROM j GROUP BY mint),
                 m AS (SELECT max(TRY_CAST(slot AS BIGINT)) ms FROM {tr})
                 SELECT e.mint, coalesce(CAST(max(j.px) FILTER (WHERE j.liq >= 1) / any_value(e.entry) AS VARCHAR), '1'), (any_value(e.cs) + 18000 <= any_value(m.ms))::INT FROM e JOIN j USING (mint), m GROUP BY e.mint"
            ),
            "data/intel/ml_rise_ath.tsv",
        )
        .into_iter()
        .filter(|r| r.len() >= 3)
        .map(|r| (r[0].clone(), (r[1].parse().ok(), r[2] == "1")))
        .collect()
    };
    println!("mlrise label: {}", if use_l3 { "L3 liquid peak (coin_labels_L3.tsv)" } else { "liquid ATH while followed (>= 1 SOL), from stored trades" });
    // C5 / K17 (file 11): the shared intel::dataset rule. A funding stored for several coins is assigned to its FIRST
    // create (later coins are creator history); fundings into one creator <= 600 s apart are ONE episode = ONE example.
    let col = |r: &Vec<String>, k: &str| head.iter().position(|h| *h == k).and_then(|i| r.get(i + 3)).cloned().unwrap_or_default();
    let mut first: HashMap<String, usize> = HashMap::new();
    let (mut n_coins, mut n_censored) = (0usize, 0usize);
    for (i, r) in rows.iter().enumerate() {
        let Some((lp, mature)) = lab.get(&r[0]) else { continue };
        if !usable(*mature, *lp) {
            // K20: an unfinished coin can still rise (an open coin at 2.5x may end at 3x): censored, never a 0
            n_censored += 1;
            continue;
        }
        n_coins += 1;
        let cs = |j: usize| rows[j][2].parse::<i64>().unwrap_or(i64::MAX);
        let k = format!("{}|{}|{}|{}", col(r, "sig"), col(r, "from"), col(r, "to"), col(r, "lamports"));
        let e = first.entry(k).or_insert(i);
        if (cs(i), i) < (cs(*e), *e) {
            *e = i;
        }
    }
    let mut kept: Vec<usize> = first.into_values().collect();
    kept.sort_unstable();
    let items: Vec<intel::dataset::Item> = kept.iter().map(|&i| intel::dataset::Item { to: col(&rows[i], "to"), t: col(&rows[i], "recv_ms").parse().unwrap_or(0), pos: true }).collect();
    let ids = intel::dataset::episode_ids(&items);
    let mut reps = intel::dataset::representatives(&items, &ids);
    reps.sort_unstable();
    let all: Vec<Ex> = reps
        .iter()
        .map(|&k| {
            let r = &rows[kept[k]];
            let x = feats(&|c: &str| head.iter().position(|h| *h == c).and_then(|i| r.get(i + 3)).map(|s| s.to_string()));
            Ex { x, y: 0.0, peak: lab[&r[0]].0.unwrap_or(1.0), creator: r[1].clone(), t: r[2].parse().unwrap_or(0) }
        })
        .collect();
    let head_note = format!("mature labelled coins {n_coins} (open / not mature: {n_censored} censored, left out at every threshold, K20) -> {} fundings (first create) -> {} funding episodes ({})", kept.len(), all.len(), intel::dataset::EPISODE_RULE);
    println!("mlrise: {head_note}");
    // owner 30 Nov: not only 2x -> one model per rise level; the score must also rank bigger risers higher
    let mut full = format!("{head_note}\n\n");
    for thr in [2.0, 3.0, 5.0, 10.0] {
        let mut ex = all.clone();
        for e in ex.iter_mut() {
            e.y = (e.peak >= thr) as u8 as f64;
        }
        full.push_str(&evaluate(&ex, thr));
    }
    let _ = std::fs::create_dir_all("reports/intel/ml");
    std::fs::write("reports/intel/ml/mlrise.md", &full).unwrap();
    println!("{full}");
}

fn evaluate(ex: &[Ex], thr: f64) -> String {
    let npos = ex.iter().filter(|e| e.y > 0.5).count();
    let base = npos as f64 / ex.len().max(1) as f64;
    let l2s = [0.01, 0.1, 1.0];
    let ex = ex.to_vec();
    let mut rep = format!("# mlrise — P(coin rises >= {thr}x with real liquidity), known before birth\n\ndata: {} funding episodes, one example each ({npos} rose = base rate {:.1} %), {} creators; features = creator's last clean funding (27)\n\n", ex.len(), 100.0 * base, { let mut c: Vec<&String> = ex.iter().map(|e| &e.creator).collect(); c.sort(); c.dedup(); c.len() });
    // (a) grouped CV, 20 shuffles
    let (mut aucs, mut tp, mut kk) = (Vec::new(), 0.0, 0.0);
    for s in 0..20u64 {
        let p = grouped_cv(&ex, 5, 1000 + s, &l2s);
        aucs.push(auc(&p));
        let (a, b) = prec_top(&p, 0.2);
        tp += a;
        kk += b;
    }
    aucs.sort_by(|a, b| a.total_cmp(b));
    let (lo, hi) = wilson(tp / 20.0, kk / 20.0, Z95);
    let _ = writeln!(rep, "(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median {:.3} (min {:.3}, max {:.3}); top-20 % precision {:.1} % (CI {:.1}-{:.1} %, per shuffle n {:.0}) vs base {:.1} %", aucs[10], aucs[0], aucs[19], 100.0 * tp / kk, 100.0 * lo, 100.0 * hi, kk / 20.0, 100.0 * base);
    // (b) time split
    let mut st = ex.clone();
    st.sort_by_key(|e| e.t);
    let cut = st.len() * 7 / 10;
    let tr: Vec<&Ex> = st[..cut].iter().collect();
    let best = l2s.iter().copied().max_by(|a, b| inner(&tr, *a, 7).total_cmp(&inner(&tr, *b, 7))).unwrap();
    let m = fit(&tr, best);
    let p: Vec<(f64, f64)> = st[cut..].iter().map(|e| (score(&m, &e.x), e.y)).collect();
    let (a, b) = prec_top(&p, 0.2);
    let tpos = p.iter().filter(|x| x.1 > 0.5).count();
    let _ = writeln!(rep, "(b) time split (train oldest 70 %, test newest {} coins, {tpos} rose): AUC {:.3}; top-20 % precision {a:.0}/{b:.0}; l2 {best}", p.len(), auc(&p));
    // (c) label shuffle control
    let mut sh = ex.clone();
    let mut ys: Vec<f64> = sh.iter().map(|e| e.y).collect();
    intel::rng::Rng::new(42).shuffle(&mut ys);
    for (e, y) in sh.iter_mut().zip(ys) {
        e.y = y;
    }
    let ps = grouped_cv(&sh, 5, 77, &l2s);
    let _ = writeln!(rep, "(c) label-shuffle control: AUC {:.3} (must be ~0.5)", auc(&ps));
    let verdict = if npos < 30 { "TOO FEW positives (< 30): no accuracy claim" } else if aucs[10] >= 0.6 && auc(&ps) < 0.6 { "signal on never-seen creators (still small data: re-check on new days)" } else { "NO reliable signal yet" };
    // does the out-of-fold score rank bigger risers higher? (mean peak of the top 20 % vs the rest)
    let p = grouped_cv(&ex, 5, 4242, &l2s);
    let mut idx: Vec<usize> = (0..p.len()).collect();
    let pk: Vec<f64> = { let mut v = Vec::new(); let mut cr: Vec<&String> = ex.iter().map(|e| &e.creator).collect(); cr.sort(); cr.dedup(); let mut rng = intel::rng::Rng::new(4242); rng.shuffle(&mut cr); let fold: HashMap<&String, usize> = cr.iter().enumerate().map(|(i, c)| (*c, i % 5)).collect(); for f in 0..5 { v.extend(ex.iter().filter(|e| fold[&e.creator] == f).map(|e| e.peak)); } v };
    idx.sort_by(|a, b| p[*b].0.total_cmp(&p[*a].0));
    let k = (p.len() / 5).max(1);
    let top: Vec<f64> = idx[..k].iter().map(|&i| pk[i]).collect();
    let rest: Vec<f64> = idx[k..].iter().map(|&i| pk[i]).collect();
    let med = |v: &[f64]| { let mut s = v.to_vec(); s.sort_by(|a, b| a.total_cmp(b)); s.get(s.len() / 2).copied().unwrap_or(f64::NAN) };
    let _ = writeln!(rep, "(d) never-seen creators: top 20 % by score -> median liquid peak {:.2}x, max {:.1}x, >= {thr}x {}/{}; rest -> median {:.2}x, >= {thr}x {}/{}", med(&top), top.iter().copied().fold(0.0, f64::max), top.iter().filter(|x| **x >= thr).count(), top.len(), med(&rest), rest.iter().filter(|x| **x >= thr).count(), rest.len());
    let _ = writeln!(rep, "\nverdict: {verdict}\n\n---\n");
    rep
}

/// K20: a coin is a training / evaluation example only when it is mature (its label window closed); an open coin is
/// censored at EVERY threshold, whatever its peak so far
fn usable(mature: bool, _peak_so_far: Option<f64>) -> bool {
    mature
}

#[cfg(test)]
mod k20 {
    #[test]
    fn open_coin_at_2_5x_is_not_in_the_3x_set() {
        assert!(!super::usable(false, Some(2.5)));
        assert!(!super::usable(false, Some(12.0)));
        assert!(super::usable(true, Some(1.0)));
    }
}
