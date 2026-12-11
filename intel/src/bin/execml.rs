//! execml — "is this coin worth executing?": P(OUR trade is profitable after costs) BEFORE the create, from the dev's
//! and its family's earlier trade outcomes (Markov state + Beta-Bayes), its launch pattern, its dev-sell plan and its
//! own buy in the create. Owner 1 Dec: the ML target is our profit, not "the coin rises" / "the wallet creates".
//! Read-only on DuckDB. Report reports/intel/ml/execml.md; data/intel/models/execml_CURRENT.tsv only when the gate passes.
//!
//! Label: `intel::trade_label::trade` (block-1 entry, per-wallet exit plan, 2 % cost, 5x cap) > 0.
//! As-of: an earlier trade counts only once our exit had filled before this create.
//! Models: RULE (Beta-Bayes win rate dev -> family -> population, no fitting), LOGIT (weighted L2 logistic), GBDT
//! (`intel::gbdt`, depth 2, 100 rounds). Rows weighted so every dev weighs the same (one serial bot cannot dominate).
//! Walk-forward: train [0, a) -> test [a, b) for (40-60 %), (60-80 %), (80-100 %) of the traded coins in time order.
//! The model is chosen on the first two folds; the last fold only reports. Gate: on the last fold the top 30 % by score
//! (threshold from its training part) has mean net > 0 and > the mean of all its trades, and the shuffled-label GBDT
//! is not better than chance.

use intel::gbdt::{Gbdt, Params};
use intel::trade_label::{self, TCoin, LATENCY};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::Command;
use intel::types::{SLOTS_PER_DAY, SLOT_S};

const FEATS: [&str; 14] = [
    "dev_trades_known_log", "dev_win_post", "dev_mean_net", "family_trades_known_log", "family_win_post", "last_dev_win", "last_dev_loss",
    "plan_s_log", "plan_from_wallet", "plan_from_family", "launches_before_log", "launches_24h_log", "min_since_prev_log", "dev_buy_sol_log",
];

fn q(sql: &str) -> Vec<Vec<String>> {
    let o = Command::new(intel::clean::DUCK).args(["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", intel::clean::DB, "-c", sql]).output().expect("duckdb");
    assert!(o.status.success(), "duckdb: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).lines().map(|l| l.split('\t').map(String::from).collect()).collect()
}

fn auc(p: &[f64], y: &[bool]) -> f64 {
    intel::stats::auc(p, y).unwrap_or(f64::NAN)
}

/// weighted L2 logistic regression (standardized), returns a scoring closure's parameters
fn logit_fit(x: &[Vec<f64>], y: &[bool], w: &[f64]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let d = x[0].len();
    let n = x.len() as f64;
    let mu: Vec<f64> = (0..d).map(|j| x.iter().map(|r| r[j]).sum::<f64>() / n).collect();
    let sd: Vec<f64> = (0..d).map(|j| (x.iter().map(|r| (r[j] - mu[j]).powi(2)).sum::<f64>() / n).sqrt().max(1e-9)).collect();
    let ws: f64 = w.iter().sum::<f64>().max(1e-12);
    let mut b = vec![0.0; d + 1];
    for _ in 0..800 {
        let mut g = vec![0.0; d + 1];
        for (i, r) in x.iter().enumerate() {
            let z = b[0] + (0..d).map(|j| b[1 + j] * (r[j] - mu[j]) / sd[j]).sum::<f64>();
            let e = (1.0 / (1.0 + (-z).exp()) - y[i] as u8 as f64) * w[i];
            g[0] += e;
            for j in 0..d {
                g[1 + j] += e * (r[j] - mu[j]) / sd[j];
            }
        }
        b[0] -= 0.5 * g[0] / ws;
        for j in 0..d {
            b[1 + j] -= 0.5 * (g[1 + j] / ws + 1e-2 * b[1 + j]);
        }
    }
    (b, mu, sd)
}

fn logit_score(m: &(Vec<f64>, Vec<f64>, Vec<f64>), r: &[f64]) -> f64 {
    let z = m.0[0] + r.iter().enumerate().map(|(j, v)| m.0[1 + j] * (v - m.1[j]) / m.2[j]).sum::<f64>();
    1.0 / (1.0 + (-z).exp())
}

fn dev_weights(devs: &[&str]) -> Vec<f64> {
    let mut c: HashMap<&str, f64> = HashMap::new();
    for d in devs {
        *c.entry(d).or_default() += 1.0;
    }
    devs.iter().map(|d| 1.0 / c[d]).collect()
}

struct Fold {
    auc: f64,
    n: usize,
    mean_all: f64,
    top_n: usize,
    top_mean: f64,
    top_win: f64,
    missed: f64,
}

fn main() {
    let coins = trade_label::load().expect("load");
    // dev buy in the create (same as devqual) and every launch of each dev
    let buys: HashMap<String, f64> = q("WITH l AS (SELECT mint, any_value(fee_payer) dev, min(TRY_CAST(slot AS BIGINT)) cs FROM launches GROUP BY mint)
        SELECT x.mint, sum(TRY_CAST(x.quote_amount AS DOUBLE)) / 1e9 FROM trades x JOIN l USING (mint)
        WHERE x.\"user\" = l.dev AND x.is_buy IN ('true', '1') AND TRY_CAST(x.slot AS BIGINT) - l.cs <= 2 GROUP BY 1")
        .into_iter().filter_map(|r| Some((r.first()?.clone(), r.get(1)?.parse().ok()?))).collect();
    let mut dev_launch: HashMap<String, Vec<u64>> = HashMap::new();
    for r in q("SELECT any_value(fee_payer), min(TRY_CAST(slot AS BIGINT)) s FROM launches WHERE fee_payer IS NOT NULL GROUP BY mint HAVING s IS NOT NULL ORDER BY s") {
        if let (Some(d), Some(s)) = (r.first(), r.get(1).and_then(|x| x.parse::<u64>().ok())) {
            dev_launch.entry(d.clone()).or_default().push(s);
        }
    }
    // our trade on every coin + the slot when its outcome became known
    let trades: Vec<Option<(f64, f64)>> = (0..coins.len()).map(|i| {
        let t = trade_label::trade(&coins, i, 0.0, false, 0.0)?;
        let (d, _) = trade_label::plan(&coins, i, 0.0)?;
        Some((t.net, coins[i].cs as f64 + (d + LATENCY) / SLOT_S))
    }).collect();
    let feats = |i: usize| -> Vec<f64> {
        let c: &TCoin = &coins[i];
        let t = c.cs as f64;
        let known = |j: usize| trades[j].filter(|x| x.1 < t);
        let (mut dn, mut dw, mut dsum, mut fnn, mut fw, mut pn, mut pw) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let mut last: Option<(f64, f64)> = None;
        for (j, cj) in coins[..i].iter().enumerate() {
            let Some((net, at)) = known(j) else { continue };
            pn += 1.0;
            pw += (net > 0.0) as u8 as f64;
            if cj.dev == c.dev {
                dn += 1.0;
                dw += (net > 0.0) as u8 as f64;
                dsum += net;
                if last.is_none_or(|l| at > l.1) {
                    last = Some((net, at));
                }
            } else if c.fam.is_some() && cj.fam == c.fam {
                fnn += 1.0;
                fw += (net > 0.0) as u8 as f64;
            }
        }
        let p0 = (pw + 1.0) / (pn + 2.0);
        let plan = trade_label::plan(&coins, i, 0.0);
        let ls = dev_launch.get(&c.dev).map(|v| v.as_slice()).unwrap_or(&[]);
        let before = ls.partition_point(|&s| s < c.cs);
        let l24 = before - ls.partition_point(|&s| s < c.cs.saturating_sub(SLOTS_PER_DAY));
        let prev = (before > 0).then(|| (c.cs - ls[before - 1]) as f64 * SLOT_S / 60.0);
        vec![
            (1.0 + dn).ln(),
            (dw + 2.0 * p0) / (dn + 2.0),
            if dn > 0.0 { dsum / dn } else { 0.0 },
            (1.0 + fnn).ln(),
            (fw + 2.0 * p0) / (fnn + 2.0),
            last.is_some_and(|l| l.0 > 0.0) as u8 as f64,
            last.is_some_and(|l| l.0 <= 0.0) as u8 as f64,
            (1.0 + plan.map_or(0.0, |p| p.0)).ln(),
            plan.is_some_and(|p| p.1 == "wallet") as u8 as f64,
            plan.is_some_and(|p| p.1 == "family") as u8 as f64,
            (1.0 + before as f64).ln(),
            (1.0 + l24 as f64).ln(),
            (1.0 + prev.unwrap_or(1440.0).min(1440.0)).ln(),
            (1.0 + buys.get(&c.mint).copied().unwrap_or(0.0).max(0.0)).ln(),
        ]
    };
    let ix: Vec<usize> = (0..coins.len()).filter(|&i| trades[i].is_some()).collect();
    let x: Vec<Vec<f64>> = ix.iter().map(|&i| feats(i)).collect();
    let y: Vec<bool> = ix.iter().map(|&i| trades[i].unwrap().0 > 0.0).collect();
    let net: Vec<f64> = ix.iter().map(|&i| trades[i].unwrap().0).collect();
    let devs: Vec<&str> = ix.iter().map(|&i| coins[i].dev.as_str()).collect();
    let n = ix.len();
    let folds = [(n * 4 / 10, n * 6 / 10), (n * 6 / 10, n * 8 / 10), (n * 8 / 10, n)];
    let gp = Params::default();

    // score of test rows [a, b) by model trained on [0, a)
    let run = |model: &str, a: usize, b: usize, ys: &[bool]| -> (Vec<f64>, Vec<f64>) {
        let w = dev_weights(&devs[..a]);
        match model {
            "RULE" => ((0..a).map(|i| x[i][1]).collect(), (a..b).map(|i| x[i][1]).collect()),
            "LOGIT" => {
                let m = logit_fit(&x[..a], &ys[..a], &w);
                ((0..a).map(|i| logit_score(&m, &x[i])).collect(), (a..b).map(|i| logit_score(&m, &x[i])).collect())
            }
            _ => {
                let m = Gbdt::fit(&x[..a], &ys[..a], &w, &gp);
                ((0..a).map(|i| m.predict(&x[i])).collect(), (a..b).map(|i| m.predict(&x[i])).collect())
            }
        }
    };
    let eval = |model: &str, a: usize, b: usize| -> Fold {
        let (str_, ste) = run(model, a, b, &y);
        let mut s = str_.clone();
        s.sort_by(|p, q| q.total_cmp(p));
        let thr = s[(s.len() * 3 / 10).min(s.len() - 1)];
        let top: Vec<usize> = (a..b).filter(|&i| ste[i - a] >= thr).collect();
        let winners: Vec<usize> = (a..b).filter(|&i| y[i]).collect();
        let k = top.len().max(1) as f64;
        Fold {
            auc: auc(&ste, &y[a..b]),
            n: b - a,
            mean_all: net[a..b].iter().sum::<f64>() / (b - a) as f64,
            top_n: top.len(),
            top_mean: top.iter().map(|&i| net[i]).sum::<f64>() / k,
            top_win: top.iter().filter(|&&i| y[i]).count() as f64 / k,
            missed: winners.iter().filter(|&&i| ste[i - a] < thr).count() as f64 / winners.len().max(1) as f64,
        }
    };

    let mut r = String::from("# Execution ML — is OUR trade profitable? (execml)\n\n");
    let _ = writeln!(r, "Followed coins {}, traded (have a plan + entry) {n}, profitable {} ({:.1} %), mean net {:+.3}. Rows weighted per dev. Features: {}.\n",
        coins.len(), y.iter().filter(|&&v| v).count(), 100.0 * y.iter().filter(|&&v| v).count() as f64 / n as f64, net.iter().sum::<f64>() / n as f64, FEATS.join(", "));
    r.push_str("| model | fold (train → test) | AUC | test trades | mean net ALL | top-30 % trades | top-30 % mean net | top-30 % profitable | profitable trades MISSED (below threshold) |\n|---|---|--:|--:|--:|--:|--:|--:|--:|\n");
    let mut chooser: Vec<(f64, &str)> = Vec::new();
    for model in ["RULE", "LOGIT", "GBDT"] {
        let mut early = 0.0;
        for (k, &(a, b)) in folds.iter().enumerate() {
            let f = eval(model, a, b);
            let _ = writeln!(r, "| {model} | {}: 0–{a} → {a}–{b} | {:.3} | {} | {:+.3} | {} | {:+.3} | {:.1} % | {:.1} % |", k + 1, f.auc, f.n, f.mean_all, f.top_n, f.top_mean, f.top_win * 100.0, f.missed * 100.0);
            if k < 2 {
                early += f.top_mean - f.mean_all;
            }
        }
        chooser.push((early, model));
    }
    chooser.sort_by(|a, b| b.0.total_cmp(&a.0));
    let best = chooser[0].1;
    let (a, b) = folds[2];
    let last = eval(best, a, b);
    // shuffled-label control on the last fold (GBDT, the most flexible model)
    let mut ys = y.clone();
    let mut s = 99u64;
    for i in (1..n).rev() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        ys.swap(i, (s % (i as u64 + 1)) as usize);
    }
    let (_, ste) = run("GBDT", a, b, &ys);
    let sh = auc(&ste, &ys[a..b]);
    let pass = last.top_mean > 0.0 && last.top_mean > last.mean_all && (sh - 0.5).abs() <= 0.1 && last.top_n >= 20;
    let _ = writeln!(r, "\nChosen on folds 1–2 (top-30 % mean net minus all): **{best}**. Last fold: top-30 % mean net {:+.3} vs all {:+.3}, {} trades. Shuffled-label GBDT AUC {sh:.3}. Gate → **{}**",
        last.top_mean, last.mean_all, last.top_n, if pass { "PASS: installed" } else { "FAIL: not installed (the system does not execute)" });
    if pass {
        let _ = std::fs::create_dir_all("data/intel/models");
        std::fs::write("data/intel/models/execml_CURRENT.tsv", format!("execml v1\nmodel\t{best}\nfeatures\t{}\n", FEATS.join(","))).expect("write");
    } else {
        let _ = std::fs::remove_file("data/intel/models/execml_CURRENT.tsv");
    }
    let _ = writeln!(r, "\nLimits: ~1 day of followed coins (walk-forward folds are hours, not days); block-1 entry (block 0 needs the slot-0 capture); dev = create fee payer.");
    let _ = std::fs::create_dir_all("reports/intel/ml");
    std::fs::write("reports/intel/ml/execml.md", &r).expect("write report");
    print!("{r}");
}
