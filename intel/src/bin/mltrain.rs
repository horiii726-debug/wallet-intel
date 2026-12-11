//! mltrain — self-training P(recipient creates a coin) model from the live DuckDB data (owner 30 Nov: "ML must learn
//! by itself"). Rust std only; data exported by tools/duckdb/duckdb.exe.
//!   positives = funding_pos_v2 rows with filter_rule = 'keep' (clean fundings whose recipient created a coin)
//!   dataset   = intel::dataset (C5/K17: one example per funding episode); negatives = transfers_neg_v2 hash sample
//!               (live_neg_per_mille) minus rows whose recipient created
//!               within 60 min; case-control weight 1000 / neg_per_mille (prior correction)
//!   split     = time: oldest 70 % train, newest 30 % test; plus a funder-disjoint test (test funders not in train)
//!   pass      = >= 30 test positives, log-loss better than the constant prior, AUC <= 0.9 (else leakage check first)
//! Model file data/intel/models/p_create_<unix>.txt (+ CURRENT when it passes); report reports/intel/live/mltrain.md.
//! Usage (from wallet_intel/): mltrain once | mltrain loop <minutes>

use std::collections::HashSet;
use std::fmt::Write as _;
use std::time::Duration;

use intel::pcreate::FEATS;

struct Row {
    t: u64,
    funder: String,
    mint: String,
    y: f64,
    w: f64,
    x: Vec<f64>,
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

/// weighted log-loss of weights `w` on rows (the quantity gradient descent minimises, without the L2 term)
fn logloss(w: &[f64], rows: &[&Row], mu: &[f64], sd: &[f64]) -> f64 {
    let ws: f64 = rows.iter().map(|r| r.w).sum();
    rows.iter().map(|r| {
        let p = score(w, mu, sd, &r.x).clamp(1e-9, 1.0 - 1e-9);
        -r.w * (r.y * p.ln() + (1.0 - r.y) * (1.0 - p).ln())
    }).sum::<f64>() / ws.max(1e-12)
}

/// upper bound of gradient steps; the number actually used is chosen by early stopping on a validation slice of
/// the TRAIN part (newest 20 % of train, time order) - the test part never chooses anything
const MAX_ITERS: usize = 5000;

/// weighted L2 logistic regression on standardized features (gradient descent, deterministic), `iters` steps.
/// Also returns the learning curve: (iteration, train log-loss, held-out log-loss) every 50 steps (T2, 1 Dec: the owner
/// wants to SEE the model learn; the held-out column is only watched, never used to fit).
fn fit(rows: &[&Row], mu: &[f64], sd: &[f64], l2: f64, held: &[&Row], iters: usize) -> (Vec<f64>, Vec<(usize, f64, f64)>) {
    let d = FEATS.len();
    let mut w = vec![0.0; d + 1];
    let wsum: f64 = rows.iter().map(|r| r.w).sum();
    let mut curve = Vec::new();
    for it in 0..=iters {
        if it % 50 == 0 || it == iters {
            curve.push((it, logloss(&w, rows, mu, sd), if held.is_empty() { f64::NAN } else { logloss(&w, held, mu, sd) }));
        }
        if it == iters {
            break;
        }
        let mut g = vec![0.0; d + 1];
        for r in rows {
            let z = w[d] + (0..d).map(|j| w[j] * (r.x[j] - mu[j]) / sd[j]).sum::<f64>();
            let e = (sigmoid(z) - r.y) * r.w;
            for j in 0..d {
                g[j] += e * (r.x[j] - mu[j]) / sd[j];
            }
            g[d] += e;
        }
        for j in 0..=d {
            let reg = if j < d { l2 * w[j] } else { 0.0 };
            w[j] -= 0.5 * (g[j] / wsum + reg);
        }
    }
    (w, curve)
}

/// leakage control: the same fit on shuffled labels must rank the test set like a coin flip (mean AUC of 5 seeds)
fn shuffled_auc(train: &[&Row], test: &[&Row], mu: &[f64], sd: &[f64], prior: f64, iters: usize) -> f64 {
    let mut aucs = Vec::new();
    for seed in 1..=5u64 {
        let mut ys: Vec<f64> = train.iter().map(|r| r.y).collect();
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for i in (1..ys.len()).rev() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            ys.swap(i, (s % (i as u64 + 1)) as usize);
        }
        // weights follow the shuffled label (case-control weight belongs to the class)
        let (wp, wn) = (train.iter().find(|r| r.y > 0.5).map_or(1.0, |r| r.w), train.iter().find(|r| r.y < 0.5).map_or(1.0, |r| r.w));
        let sh: Vec<Row> = train.iter().zip(&ys).map(|(r, &y)| Row { t: r.t, funder: r.funder.clone(), mint: r.mint.clone(), y, w: if y > 0.5 { wp } else { wn }, x: r.x.clone() }).collect();
        let shr: Vec<&Row> = sh.iter().collect();
        let (w, _) = fit(&shr, mu, sd, 1e-3, &[], iters);
        let p: Vec<f64> = test.iter().map(|r| score(&w, mu, sd, &r.x)).collect();
        aucs.push(metrics(test, &p, prior).0);
    }
    aucs.iter().sum::<f64>() / aucs.len() as f64
}

fn score(w: &[f64], mu: &[f64], sd: &[f64], x: &[f64]) -> f64 {
    let d = FEATS.len();
    sigmoid(w[d] + (0..d).map(|j| w[j] * (x[j] - mu[j]) / sd[j]).sum::<f64>())
}

/// weighted AUC (pairs weighted by case-control weights), weighted log-loss, and prior-corrected precision at top-k
fn metrics(rows: &[&Row], p: &[f64], prior: f64) -> (f64, f64, f64, String) {
    let mut idx: Vec<usize> = (0..rows.len()).collect();
    idx.sort_by(|&a, &b| p[b].partial_cmp(&p[a]).unwrap());
    let (mut auc_num, mut neg_above, wpos, wneg) = (0.0, 0.0, rows.iter().filter(|r| r.y > 0.5).map(|r| r.w).sum::<f64>(), rows.iter().filter(|r| r.y < 0.5).map(|r| r.w).sum::<f64>());
    // iterate from the lowest score: each positive counts the negatives below it
    for &i in idx.iter().rev() {
        if rows[i].y > 0.5 {
            auc_num += rows[i].w * neg_above;
        } else {
            neg_above += rows[i].w;
        }
    }
    let auc = if wpos * wneg > 0.0 { auc_num / (wpos * wneg) } else { f64::NAN };
    let ll = |q: &dyn Fn(usize) -> f64| -> f64 { rows.iter().enumerate().map(|(i, r)| -r.w * (r.y * q(i).max(1e-9).ln() + (1.0 - r.y) * (1.0 - q(i)).max(1e-9).ln())).sum::<f64>() / (wpos + wneg) };
    let ll_model = ll(&|i| p[i]);
    let ll_base = ll(&|_| prior);
    let mut prec = String::new();
    for k in [10usize, 100] {
        let top: Vec<usize> = idx.iter().take(k).copied().collect();
        let tp: f64 = top.iter().filter(|&&i| rows[i].y > 0.5).count() as f64;
        let fp_w: f64 = top.iter().filter(|&&i| rows[i].y < 0.5).map(|&i| rows[i].w).sum();
        let _ = write!(prec, "top-{k}: {tp:.0} positives, prior-corrected precision {:.3}; ", if tp + fp_w > 0.0 { tp / (tp + fp_w) } else { 0.0 });
    }
    (auc, ll_model, ll_base, prec)
}

/// Gradient-boosted trees on the same rows (11 Dec): fitted without case-control weights, then the odds are divided by
/// the negative weight. Depth and number of trees are chosen on the newest 20 % of TRAIN (same slice as the logistic
/// early stopping). Returns (model file text, parsed model, validation log-loss).
fn gbdt_candidate(train: &[&Row], vcut: usize, wneg: f64, prior: f64, now: u64) -> Option<(String, intel::pcreate::Model, f64)> {
    let fit_text = |rows: &[&Row], depth: usize, rounds: usize| -> String {
        let x: Vec<Vec<f64>> = rows.iter().map(|r| r.x.clone()).collect();
        let y: Vec<bool> = rows.iter().map(|r| r.y > 0.5).collect();
        let p = intel::gbdt::Params { rounds, depth, lr: 0.08, min_leaf_hess: 3.0, lambda: 1.0, n_thresholds: 24 };
        let g = intel::gbdt::Gbdt::fit(&x, &y, &vec![1.0; x.len()], &p);
        format!("model p_create gbdt {now}\nprior {prior}\nshift {}\nfeatures {}\ntrees\n{}", wneg.ln(), FEATS.join(","), g.to_text())
    };
    let mut best: Option<(f64, usize, usize)> = None;
    for depth in [1, 2, 3] {
        for rounds in [40, 100, 200] {
            let m = intel::pcreate::Model::parse("v", &fit_text(&train[..vcut], depth, rounds))?;
            let held = &train[vcut..];
            let p: Vec<f64> = held.iter().map(|r| m.score(&r.x)).collect();
            let ll = metrics(held, &p, prior).1;
            if best.is_none_or(|b| ll < b.0) {
                best = Some((ll, depth, rounds));
            }
        }
    }
    let (ll, depth, rounds) = best?;
    let text = fit_text(train, depth, rounds);
    let m = intel::pcreate::Model::parse("c", &text)?;
    Some((text, m, ll))
}

fn once() -> String {
    let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").unwrap()).unwrap();
    let neg_pm: f64 = conf.get_f64("live_neg_per_mille").unwrap_or(10.0);
    // owner 30 Nov: label horizon 72 h (burner wallets live ~48 h); a negative is final only once its horizon closed
    let h_ms = (conf.get_f64("ml_label_horizon_h").unwrap_or(72.0) * 3_600_000.0) as u64;
    let now = intel::grpc_live::now_ms();
    let wneg = 1000.0 / neg_pm.max(1.0);
    // C5 / K17 (file 11): one shared dataset rule (intel::dataset): one example per funding episode, a funding
    // assigned to its first create, negatives without creators / censored / positive overlaps; reconciled report
    // reports/intel/clean/c5_dataset_latest.md; fail closed when it does not reconcile
    let ds = match intel::dataset::pcreate_from_duckdb(now, h_ms, wneg) {
        Ok(d) => d,
        Err(e) => return format!("not run: {e}"),
    };
    if !ds.recon.pass() {
        return format!("not run: dataset cleaner C5 FAILED (fail closed): {:?}", ds.recon.fails);
    }
    let dataset_hash = ds.hash;
    let rows: Vec<Row> = ds.rows.into_iter().map(|e| Row { t: e.t, funder: e.funder, mint: e.mint, y: e.y, w: e.w, x: e.x }).collect();
    let n = rows.len();
    let npos = rows.iter().filter(|r| r.y > 0.5).count();
    if npos < 50 || n - npos < 150 {
        return format!("TOO FEW data to train: {npos} positives, {} FINAL negatives (need >= 50 / 150; a negative is final only after its {} h label horizon) - CURRENT model kept", n - npos, h_ms / 3_600_000);
    }
    let cut = n * 7 / 10;
    let (train, test): (Vec<&Row>, Vec<&Row>) = (rows[..cut].iter().collect(), rows[cut..].iter().collect());
    let d = FEATS.len();
    let mu: Vec<f64> = (0..d).map(|j| train.iter().map(|r| r.x[j]).sum::<f64>() / train.len() as f64).collect();
    let sd: Vec<f64> = (0..d).map(|j| (train.iter().map(|r| (r.x[j] - mu[j]).powi(2)).sum::<f64>() / train.len() as f64).sqrt().max(1e-6)).collect();
    // early stopping (T3, 1 Dec): the step count with the lowest log-loss on the newest 20 % of TRAIN, fitted on the
    // older 80 %; then the final fit on all of train with that many steps. The test part is not used for any choice.
    let vcut = train.len() * 8 / 10;
    let (_, vcurve) = fit(&train[..vcut], &mu, &sd, 1e-3, &train[vcut..], MAX_ITERS);
    let iters = vcurve.iter().filter(|c| c.0 > 0).min_by(|a, b| a.2.total_cmp(&b.2)).map_or(600, |c| c.0);
    let (w, curve) = fit(&train, &mu, &sd, 1e-3, &test, iters);
    let tw_pos: f64 = train.iter().filter(|r| r.y > 0.5).map(|r| r.w).sum();
    let prior = tw_pos / train.iter().map(|r| r.w).sum::<f64>();
    let learned = curve.last().is_some_and(|l| l.1 < curve[0].1);
    let sh_auc = shuffled_auc(&train, &test, &mu, &sd, prior, iters);
    let no_leak = (sh_auc - 0.5).abs() <= 0.1;
    let p: Vec<f64> = test.iter().map(|r| score(&w, &mu, &sd, &r.x)).collect();
    let tpos = test.iter().filter(|r| r.y > 0.5).count();
    let (auc, ll_m, ll_b, prec) = metrics(&test, &p, prior);
    // owner 30 Nov: dump the test-set ranking (score, label, mint) so the coins of correct guesses can be joined to coin_outcome
    {
        let mut ord: Vec<usize> = (0..test.len()).collect();
        ord.sort_by(|&a, &b| p[b].partial_cmp(&p[a]).unwrap());
        let mut s = String::from("rank\tp\ty\tmint\tfunder\trecv_ms\n");
        for (k, &i) in ord.iter().enumerate() {
            let _ = writeln!(s, "{}\t{:.6}\t{}\t{}\t{}\t{}", k + 1, p[i], test[i].y as u8, test[i].mint, test[i].funder, test[i].t);
        }
        let _ = std::fs::write("data/intel/models/test_ranking.tsv", s);
    }
    // funder-disjoint test: rows whose funder never appears in train
    let tf: HashSet<&str> = train.iter().map(|r| r.funder.as_str()).collect();
    let dis: Vec<&Row> = test.iter().filter(|r| !tf.contains(r.funder.as_str())).copied().collect();
    let pd: Vec<f64> = dis.iter().map(|r| score(&w, &mu, &sd, &r.x)).collect();
    let dpos = dis.iter().filter(|r| r.y > 0.5).count();
    let (dauc, dll_m, dll_b, dprec) = metrics(&dis, &pd, prior);
    // T2 (1 Dec): champion / challenger on the SAME test rows; the new model replaces CURRENT only when it is at least as
    // good (log-loss not worse). The old model may have trained on part of these rows, which favours the old one.
    let old = intel::pcreate::Model::load_current();
    let (old_auc, old_ll) = old.as_ref().map_or((f64::NAN, f64::INFINITY), |m| {
        let po: Vec<f64> = test.iter().map(|r| m.score(&r.x)).collect();
        let (a, l, _, _) = metrics(&test, &po, prior);
        (a, l)
    });
    let beats_old = ll_m <= old_ll;
    let pass = tpos >= 30 && ll_m < ll_b && auc <= 0.9 && learned && no_leak && beats_old;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let mut m = format!("model p_create v1 {now}\nprior {prior}\nfeatures {}\ndataset {dataset_hash:016x} {}\n", FEATS.join(","), intel::dataset::EPISODE_RULE);
    for j in 0..d {
        let _ = writeln!(m, "{}\t{}\t{}\t{}", FEATS[j], w[j], mu[j], sd[j]);
    }
    let _ = writeln!(m, "intercept\t{}", w[d]);
    let mpath = format!("data/intel/models/p_create_{now}.txt");
    std::fs::write(&mpath, &m).unwrap();
    if pass {
        std::fs::write("data/intel/models/CURRENT", &mpath).unwrap();
    }
    // tree candidate: considered only when it beats the logistic fit on the validation slice; the same gates apply,
    // including "AUC > 0.9: check leakage first" (a person decides that, not this program)
    let mut tree_note = String::from("- tree model (GBDT): not built");
    if let Some((text, gm, gll)) = gbdt_candidate(&train, vcut, wneg, prior, now) {
        let vll = vcurve.iter().find(|c| c.0 == iters).map_or(f64::INFINITY, |c| c.2);
        let pg: Vec<f64> = test.iter().map(|r| gm.score(&r.x)).collect();
        let (gauc, gtll, _, gprec) = metrics(&test, &pg, prior);
        let better = gll < vll && gtll <= ll_m && gtll <= old_ll;
        let ok = better && tpos >= 30 && gtll < ll_b && gauc <= 0.9 && no_leak;
        let gpath = format!("data/intel/models/p_create_gbdt_{now}.txt");
        std::fs::write(&gpath, &text).unwrap();
        if ok {
            std::fs::write("data/intel/models/CURRENT", &gpath).unwrap();
        }
        tree_note = format!("- tree model (GBDT): validation log-loss {gll:.5} (logistic {vll:.5}); TEST AUC {gauc:.3}, log-loss {gtll:.5}; {gprec}-> {} (file {gpath})",
            if ok { "INSTALLED as CURRENT" } else if !better { "not better than logistic / CURRENT" } else if gauc > 0.9 { "NOT USED: AUC > 0.9, a person must confirm there is no leakage" } else { "NOT USED: gate" });
    }
    let mut top: Vec<(usize, f64)> = (0..d).map(|j| (j, w[j])).collect();
    top.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
    let mut lc = String::from("\n## How the model learns (weighted log-loss; lower is better)\n\n| step | train loss | held-out test loss |\n|--:|--:|--:|\n");
    // every 500 steps + the last one keeps the table short
    for (it, a, b) in curve.iter().filter(|c| c.0 % 500 == 0 || c.0 == iters || c.0 <= 100) {
        let _ = writeln!(lc, "| {it} | {a:.5} | {b:.5} |");
    }
    let vbest = vcurve.iter().find(|c| c.0 == iters).map_or(f64::NAN, |c| c.2);
    let _ = writeln!(lc, "\n- steps {iters} chosen by early stopping on the newest 20 % of TRAIN (validation loss {vbest:.5}; max {MAX_ITERS}); test not used for it");
    let _ = writeln!(lc, "\n- train loss went down: {learned}; constant-prior test loss {ll_b:.5}");
    let _ = writeln!(lc, "- leakage control: same fit on shuffled labels, mean test AUC of 5 seeds = {sh_auc:.3} (must be 0.5 ± 0.1): {}", if no_leak { "PASS" } else { "FAIL" });
    let _ = writeln!(lc, "- champion / challenger on the same test rows: old CURRENT {} AUC {old_auc:.3} log-loss {old_ll:.5} vs new AUC {auc:.3} log-loss {ll_m:.5} -> {}",
        old.as_ref().map_or("none", |m| m.file.as_str()), if beats_old { "new is not worse" } else { "OLD IS BETTER, kept" });
    let _ = writeln!(lc, "{tree_note}");
    let _ = writeln!(lc, "- label horizon {} h; dataset report reports/intel/clean/c5_dataset_latest.md", h_ms / 3_600_000);
    format!(
        "# mltrain p_create ({now})\n\n- data: {npos} positives / {} negatives (neg weight {wneg}); time split train {} / test {} rows\n- TEST (newest 30 %): {tpos} positives; AUC {auc:.3}; log-loss {ll_m:.4} vs constant prior {ll_b:.4} ({:+.1} %); {prec}\n- FUNDER-DISJOINT test: {dpos} positives; AUC {dauc:.3}; log-loss {dll_m:.4} vs {dll_b:.4}; {dprec}\n- verdict: {}\n- strongest features: {}\n- model file {mpath}\n",
        n - npos,
        train.len(),
        test.len(),
        100.0 * (ll_b - ll_m) / ll_b,
        if pass { "PASS (CURRENT updated)" } else if tpos < 30 { "NOT USED: fewer than 30 test positives" } else if auc > 0.9 { "NOT USED: AUC > 0.9, check leakage first" } else if !learned { "NOT USED: train loss did not go down" } else if !no_leak { "NOT USED: shuffled-label control failed (leakage)" } else if !beats_old { "NOT USED: the current model is better on the same test rows" } else { "NOT USED: not better than the prior" },
        top.iter().take(8).map(|(j, v)| format!("{} {v:+.2}", FEATS[*j])).collect::<Vec<_>>().join(", ")
    ) + &lc
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let every = match a.get(1).map(String::as_str) {
        Some("loop") => a.get(2).and_then(|s| s.parse().ok()).unwrap_or(60u64),
        _ => 0,
    };
    loop {
        let r = once();
        let _ = std::fs::write("reports/intel/live/mltrain.md", &r);
        println!("{r}");
        if every == 0 {
            break;
        }
        std::thread::sleep(Duration::from_secs(every * 60));
    }
}
