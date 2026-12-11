//! pcreval — "will this wallet CREATE a coin?" evaluated honestly on the data we have (owner 1 Dec: focus = detect the
//! creator BEFORE the create, from funding patterns + funding network + creators' past behaviour; never addresses).
//! Dataset = intel::dataset (one example per funding episode; censored at the END OF OBSERVATION, not "now").
//! Label: the recipient creates within H after the funding (H = 1 h and 6 h; the owner's 72 h cannot be observed on
//! 12 h of funding data - reported as such).
//! Features: A = the live transfer features (intel::pcreate, 30); B = A + network / creator character, each AS-OF the
//! funding time (only data from before it):
//!   funder_creators_before   distinct wallets this funder funded that had created a coin before t
//!   funder_coins_before      their coins created before t
//!   funder_closed_coins      of those, coins whose 2 h behaviour window closed before t
//!   funder_rug_share         rug share of the closed coins (smoothed), funder_med_first_sell_s, funder_serial_max
//!   recip_launches_before    launches of the recipient itself before t, recip_serial_24h
//!   recip_rug_share          rug share of the recipient's own closed coins (smoothed)
//! C = B + funder_own_launches, funder_creators_24h, funder_last_create_h, funder_none (T3, 1 Dec). All network
//! features come from intel::netfeat (one implementation with the live sink), inserted by intel::dataset.
//! Evaluation: grouped 5-fold by FUNDER x 20 shuffles (funders never seen), time split (old 70 % / new 30 %) with the
//! unseen-funder subset, label-shuffle control; AUC + prior-corrected top-k precision + lift. Report
//! reports/intel/ml/pcreval.md.

use std::collections::HashMap;
use std::fmt::Write as _;

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

/// weighted L2 logistic regression on standardized features
fn fit(x: &[Vec<f64>], y: &[f64], w: &[f64], l2: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let (n, d) = (x.len(), x[0].len());
    let mu: Vec<f64> = (0..d).map(|j| x.iter().map(|r| r[j]).sum::<f64>() / n as f64).collect();
    let sd: Vec<f64> = (0..d).map(|j| (x.iter().map(|r| (r[j] - mu[j]).powi(2)).sum::<f64>() / n as f64).sqrt().max(1e-9)).collect();
    let z: Vec<Vec<f64>> = x.iter().map(|r| (0..d).map(|j| (r[j] - mu[j]) / sd[j]).collect()).collect();
    // class balance: positives and negatives get equal total weight
    let (wp, wn) = (y.iter().zip(w).filter(|(y, _)| **y > 0.5).map(|(_, w)| w).sum::<f64>(), y.iter().zip(w).filter(|(y, _)| **y < 0.5).map(|(_, w)| w).sum::<f64>());
    let cw: Vec<f64> = y.iter().zip(w).map(|(y, w)| if *y > 0.5 { w / wp.max(1e-9) } else { w / wn.max(1e-9) }).collect();
    let mut b = vec![0.0; d + 1];
    for _ in 0..400 {
        let mut g = vec![0.0; d + 1];
        for i in 0..n {
            let p = sigmoid(b[d] + (0..d).map(|j| b[j] * z[i][j]).sum::<f64>());
            let e = (p - y[i]) * cw[i];
            for j in 0..d {
                g[j] += e * z[i][j];
            }
            g[d] += e;
        }
        for j in 0..d {
            b[j] -= 0.5 * (g[j] + l2 * b[j]);
        }
        b[d] -= 0.5 * g[d];
    }
    (b, mu, sd)
}

fn score(m: &(Vec<f64>, Vec<f64>, Vec<f64>), x: &[f64]) -> f64 {
    let d = x.len();
    sigmoid(m.0[d] + (0..d).map(|j| m.0[j] * (x[j] - m.1[j]) / m.2[j]).sum::<f64>())
}

/// weighted AUC (negatives carry their case-control weight)
fn auc(p: &[(f64, f64, f64)]) -> f64 {
    let mut v = p.to_vec();
    v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let (mut wn, mut num, mut wp) = (0.0, 0.0, 0.0);
    for (_, y, w) in &v {
        if *y > 0.5 {
            num += w * wn;
            wp += w;
        } else {
            wn += w;
        }
    }
    if wp * wn > 0.0 { num / (wp * wn) } else { f64::NAN }
}

/// top-k precision corrected for the negative sampling weight
fn topk(p: &[(f64, f64, f64)], k: usize) -> (f64, usize) {
    let mut v = p.to_vec();
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let top = &v[..k.min(v.len())];
    let tp = top.iter().filter(|x| x.1 > 0.5).count();
    let fpw: f64 = top.iter().filter(|x| x.1 < 0.5).map(|x| x.2).sum();
    (if tp as f64 + fpw > 0.0 { tp as f64 / (tp as f64 + fpw) } else { 0.0 }, tp)
}

fn rng(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

struct Row {
    t: u64,
    funder: String,
    y: f64,
    w: f64,
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
}

/// feature set 0 = A, 1 = B, 2 = C (B + T3 local network evidence)
fn evaluate(rows: &[Row], set: usize, rep: &mut String, name: &str) {
    let xs = |r: &Row| match set {
        0 => r.a.clone(),
        1 => r.b.clone(),
        _ => r.c.clone(),
    };
    let base_w: f64 = rows.iter().map(|r| r.w).sum();
    let prior = rows.iter().filter(|r| r.y > 0.5).count() as f64 / base_w;
    // (a) grouped 5-fold by funder x 20 shuffles
    let mut funders: Vec<&str> = rows.iter().map(|r| r.funder.as_str()).collect();
    funders.sort_unstable();
    funders.dedup();
    let (mut aucs, mut precs) = (Vec::new(), Vec::new());
    for s in 0..20u64 {
        let mut seed = 0x9E37_79B9_7F4A_7C15 ^ (s + 1);
        let fold: HashMap<&str, u64> = funders.iter().map(|f| (*f, rng(&mut seed) % 5)).collect();
        let mut out = Vec::new();
        for k in 0..5 {
            let tr: Vec<&Row> = rows.iter().filter(|r| fold[r.funder.as_str()] != k).collect();
            let te: Vec<&Row> = rows.iter().filter(|r| fold[r.funder.as_str()] == k).collect();
            if tr.iter().all(|r| r.y < 0.5) || te.is_empty() {
                continue;
            }
            let m = fit(&tr.iter().map(|r| xs(r)).collect::<Vec<_>>(), &tr.iter().map(|r| r.y).collect::<Vec<_>>(), &tr.iter().map(|r| r.w).collect::<Vec<_>>(), 0.1);
            out.extend(te.iter().map(|r| (score(&m, &xs(r)), r.y, r.w)));
        }
        aucs.push(auc(&out));
        let k = (out.iter().filter(|x| x.1 > 0.5).count()).max(10);
        precs.push(topk(&out, k).0);
    }
    aucs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    precs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    // (b) time split + unseen funders
    let mut ord: Vec<&Row> = rows.iter().collect();
    ord.sort_by_key(|r| r.t);
    let cut = ord.len() * 7 / 10;
    let (tr, te) = (&ord[..cut], &ord[cut..]);
    let m = fit(&tr.iter().map(|r| xs(r)).collect::<Vec<_>>(), &tr.iter().map(|r| r.y).collect::<Vec<_>>(), &tr.iter().map(|r| r.w).collect::<Vec<_>>(), 0.1);
    let pt: Vec<(f64, f64, f64)> = te.iter().map(|r| (score(&m, &xs(r)), r.y, r.w)).collect();
    let seen: std::collections::HashSet<&str> = tr.iter().map(|r| r.funder.as_str()).collect();
    let pu: Vec<(f64, f64, f64)> = te.iter().filter(|r| !seen.contains(r.funder.as_str())).map(|r| (score(&m, &xs(r)), r.y, r.w)).collect();
    let tpos = pt.iter().filter(|x| x.1 > 0.5).count();
    let upos = pu.iter().filter(|x| x.1 > 0.5).count();
    let (p50, tp50) = topk(&pt, 50);
    // (c) label shuffle
    let mut seed = 77u64;
    let mut ys: Vec<f64> = rows.iter().map(|r| r.y).collect();
    for i in (1..ys.len()).rev() {
        let j = (rng(&mut seed) % (i as u64 + 1)) as usize;
        ys.swap(i, j);
    }
    let m2 = fit(&tr.iter().map(|r| xs(r)).collect::<Vec<_>>(), &ord[..cut].iter().map(|r| ys[rows.iter().position(|x| std::ptr::eq(x, *r)).unwrap()]).collect::<Vec<_>>(), &tr.iter().map(|r| r.w).collect::<Vec<_>>(), 0.1);
    let ps: Vec<(f64, f64, f64)> = te.iter().map(|r| (score(&m2, &xs(r)), ys[rows.iter().position(|x| std::ptr::eq(x, *r)).unwrap()], r.w)).collect();
    let _ = writeln!(
        rep,
        "| {name} | {:.3} [{:.3}-{:.3}] | {:.1} % (prior {:.2} %, lift {:.0}x) | {:.3} ({tpos} pos) | {:.3} ({upos} pos, unseen funders) | top-50 newest: {tp50} creators, precision {:.1} % | {:.3} |",
        aucs[aucs.len() / 2],
        aucs[0],
        aucs[aucs.len() - 1],
        100.0 * precs[precs.len() / 2],
        100.0 * prior,
        precs[precs.len() / 2] / prior.max(1e-9),
        auc(&pt),
        auc(&pu),
        100.0 * p50,
        auc(&ps)
    );
}

fn main() {
    let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").unwrap()).unwrap();
    let wneg = 1000.0 / conf.get_f64("live_neg_per_mille").unwrap_or(10.0).max(1.0);
    let now = intel::grpc_live::now_ms();
    let obs = intel::clean::obs_end_ms().unwrap_or(now).min(now);
    let mut rep = format!("# p_create evaluation — will the wallet CREATE a coin (before the create)\n\nobservation end {obs} (newest CREATE seen; labels are censored there, not at 'now'). Feature set A = live transfer features ({}); B = A + network / creator character as-of the funding ({}).\n", intel::pcreate::N_BASE, intel::netfeat::NAMES[..10].join(", "));
    for (hn, h) in [("1 h", 3_600_000u64), ("6 h", 21_600_000)] {
        let ds = match intel::dataset::pcreate_from_duckdb(obs, h, wneg) {
            Ok(d) => d,
            Err(e) => {
                let _ = writeln!(rep, "\nH {hn}: not run: {e}");
                continue;
            }
        };
        // e.x = intel::pcreate::feats: 30 transfer features + the 14 netfeat features (computed by intel::dataset)
        let nb = intel::pcreate::N_BASE;
        let rows: Vec<Row> = ds.rows.iter().map(|e| Row { t: e.t, funder: e.funder.clone(), y: e.y, w: e.w, a: e.x[..nb].to_vec(), b: e.x[..nb + 10].to_vec(), c: e.x.clone() }).collect();
        let (np, nn) = (rows.iter().filter(|r| r.y > 0.5).count(), rows.iter().filter(|r| r.y < 0.5).count());
        let _ = writeln!(rep, "\n## Horizon H = {hn}: {np} positive episodes (created within H), {nn} negative episodes (hash sample, weight {wneg:.0}), dropped {:?}\n", ds.recon.dropped);
        if np < 30 || nn < 30 {
            let _ = writeln!(rep, "too few examples (< 30 per class): no claim");
            continue;
        }
        let _ = writeln!(rep, "| features | AUC unseen funders (5-fold x 20, median [min-max]) | top-k precision (k = #positives) | AUC time split (newest 30 %) | AUC time split, funders never seen | newest 30 % top 50 | label-shuffle AUC (~0.5) |\n|---|---|---|---|---|---|---|");
        evaluate(&rows, 0, &mut rep, "A transfer only");
        evaluate(&rows, 1, &mut rep, "B + network / creator character");
        evaluate(&rows, 2, &mut rep, &format!("C = B + local network evidence ({})", intel::netfeat::NAMES[10..].join(", ")));
    }
    let _ = std::fs::create_dir_all("reports/intel/ml");
    std::fs::write("reports/intel/ml/pcreval.md", &rep).unwrap();
    println!("{rep}");
}
