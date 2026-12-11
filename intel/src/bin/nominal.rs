//! Owner's flow (11 Dec): transfer -> did this funder fund creators before, with the SAME amount? -> what happened to
//! those coins -> probability. As-of: only earlier fundings whose recipient created before the current transfer.
use std::collections::{BTreeMap, HashMap, HashSet};

use intel::gbdt::{Gbdt, Params};

const H_MS: u64 = 3_600_000;

fn q(sql: &str) -> Vec<Vec<String>> {
    let o = std::process::Command::new(intel::clean::DUCK).args(["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", intel::clean::DB, "-c", sql]).output().expect("duckdb");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).lines().map(|l| l.split('\t').map(|v| v.trim_matches('"').to_string()).collect()).collect()
}
struct Coin { t: u64, sell: Option<f64>, ath: f64, rug: bool, observed: bool }
fn med(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(|a, b| a.total_cmp(b));
    v.get(v.len() / 2).copied()
}

fn main() {
    let end: u64 = q("SELECT max(TRY_CAST(recv_ms AS BIGINT)) FROM launches")[0][0].parse().expect("end");
    let ds = intel::dataset::pcreate_from_duckdb(end + 1, H_MS, 100.0).expect("dataset");
    let rows = ds.rows;
    // amount of each candidate transfer
    let amount: HashMap<(String, String), f64> = q("SELECT sig, \"to\", TRY_CAST(lamports AS DOUBLE) / 1e9 FROM funding_pos_v2 UNION ALL SELECT sig, \"to\", TRY_CAST(lamports AS DOUBLE) / 1e9 FROM transfers_neg_v2")
        .into_iter().filter_map(|r| Some(((r[0].clone(), r[1].clone()), r[2].parse().ok()?))).collect();
    let mut funded: HashMap<String, Vec<(String, f64, u64)>> = HashMap::new();
    for r in q("SELECT DISTINCT \"from\", \"to\", TRY_CAST(lamports AS DOUBLE) / 1e9, TRY_CAST(recv_ms AS BIGINT) FROM funding_pos_v2") {
        if let (Ok(a), Ok(t)) = (r[2].parse(), r[3].parse()) {
            funded.entry(r[0].clone()).or_default().push((r[1].clone(), a, t));
        }
    }
    let beh: HashMap<String, (Option<f64>, f64, bool, bool)> = q("SELECT mint, TRY_CAST(dev_first_sell_s AS DOUBLE), TRY_CAST(liq_ath_x AS DOUBLE), class, CAST(drained AS VARCHAR), CAST(observed_window AS VARCHAR) FROM creator_coin_behavior")
        .into_iter().map(|r| (r[0].clone(), (r[1].parse().ok(), r[2].parse().unwrap_or(0.0), r[3] == "rug" || r[4] == "true", r[5] == "true"))).collect();
    let mut coins: HashMap<String, Vec<(Coin, String)>> = HashMap::new();
    for r in q("SELECT any_value(fee_payer), min(TRY_CAST(recv_ms AS BIGINT)) t, mint FROM launches WHERE mint IS NOT NULL GROUP BY mint ORDER BY t") {
        let Ok(t) = r[1].parse() else { continue };
        let b = beh.get(&r[2]).copied().unwrap_or((None, 0.0, false, false));
        coins.entry(r[0].clone()).or_default().push((Coin { t, sell: b.0, ath: b.1, rug: b.2, observed: b.3 }, r[2].clone()));
    }
    // history of the funder as of each row
    let mut feats = Vec::new();
    let mut hist = Vec::new(); // (prior creators, same amount, prior watched coins, share 2x, share rug)
    for e in &rows {
        let a = amount.get(&(e.sig.clone(), e.to.clone())).copied().unwrap_or(0.0);
        let tol = (a * 0.005).max(0.001);
        let mut prior: Vec<(&str, f64, u64)> = Vec::new();
        for (r, am, tf) in funded.get(&e.funder).map_or(&[][..], |v| v.as_slice()) {
            if *tf < e.t && r != &e.to && coins.get(r).is_some_and(|c| c.iter().any(|(c, _)| c.t > *tf && c.t < e.t)) {
                prior.push((r, *am, *tf));
            }
        }
        let creators: HashSet<&str> = prior.iter().map(|p| p.0).collect();
        let same = prior.iter().filter(|p| (p.1 - a).abs() <= tol).map(|p| p.0).collect::<HashSet<_>>().len();
        let (mut sells, mut n_obs, mut two, mut rug, mut aths, mut n_coins) = (Vec::new(), 0.0, 0.0, 0.0, Vec::new(), 0.0);
        for r in &creators {
            for (c, _) in coins.get(*r).map_or(&[][..], |v| v.as_slice()) {
                if c.t >= e.t { continue; }
                n_coins += 1.0;
                if let Some(s) = c.sell {
                    if c.t + (s * 1000.0) as u64 <= e.t { sells.push(s); }
                }
                if c.observed && c.t + 7_200_000 <= e.t {
                    n_obs += 1.0;
                    two += (c.ath >= 2.0) as u8 as f64;
                    rug += c.rug as u8 as f64;
                    aths.push(c.ath);
                }
            }
        }
        let n = creators.len() as f64;
        let ma = med(prior.iter().map(|p| p.1).collect());
        let fast = sells.iter().filter(|&&s| s <= 10.0).count() as f64;
        let nsell = sells.len() as f64;
        feats.push(vec![
            n.ln_1p(), (same as f64).ln_1p(), (same > 0) as u8 as f64, if n > 0.0 { same as f64 / n } else { 0.0 },
            ma.map_or(0.0, |m| ((a + 1e-3).ln() - (m + 1e-3).ln()).abs()), f64::ln_1p(n_coins),
            med(sells).map_or(-1.0, |s: f64| s.ln_1p()), (fast + 1.0) / (nsell + 2.0),
            (two + 1.0) / (n_obs + 5.0), (rug + 1.0) / (n_obs + 2.0), med(aths).unwrap_or(0.0).ln_1p(), f64::ln_1p(n_obs),
        ]);
        hist.push((creators.len(), same, n_obs, two, rug));
    }
    // 1. the plain rule, no model
    println!("## 1. Your rule alone (all data, {} candidate transfers)\n", rows.len());
    println!("| sender history at transfer time | cases | creates a coin within 60 minutes |\n|---|--:|--:|");
    let show = |name: &str, f: &dyn Fn(usize) -> bool| {
        let idx: Vec<usize> = (0..rows.len()).filter(|&i| f(i)).collect();
        let (p, w): (f64, f64) = idx.iter().fold((0.0, 0.0), |a, &i| (a.0 + rows[i].w * rows[i].y, a.1 + rows[i].w));
        let found = idx.iter().filter(|&&i| rows[i].y > 0.5).count();
        println!("| {name} | {found} creators of {} rows | {:.2} % |", idx.len(), 100.0 * p / w.max(1e-9));
    };
    show("never funded a creator", &|i| hist[i].0 == 0);
    show("pernah, tapi nominal BEDA", &|i| hist[i].0 > 0 && hist[i].1 == 0);
    show("pernah, nominal SAMA (1 creator)", &|i| hist[i].1 == 1);
    show("pernah, nominal SAMA (2-4 creator)", &|i| (2..5).contains(&hist[i].1));
    show("pernah, nominal SAMA (5+ creator)", &|i| hist[i].1 >= 5);
    // 2. does it add to the installed model?
    let n = rows.len();
    let run = |tr: &[usize], te: &[usize], extra: bool| -> Vec<f64> {
        let x = |i: usize| -> Vec<f64> { let mut v = rows[i].x.clone(); if extra { v.extend_from_slice(&feats[i]); } v };
        let m = Gbdt::fit(&tr.iter().map(|&i| x(i)).collect::<Vec<_>>(), &tr.iter().map(|&i| rows[i].y > 0.5).collect::<Vec<_>>(), &vec![1.0; tr.len()], &Params { rounds: 300, depth: 5, lr: 0.08, min_leaf_hess: 3.0, lambda: 5.0, n_thresholds: 24 });
        te.iter().map(|&i| { let p = m.predict(&x(i)).clamp(1e-12, 1.0 - 1e-12); 1.0 / (1.0 + (-((p / (1.0 - p)).ln() - 100f64.ln())).exp()) }).collect()
    };
    let loss = |i: usize, p: f64| -rows[i].w * (if rows[i].y > 0.5 { p } else { 1.0 - p }).clamp(1e-9, 1.0).ln();
    println!("\n## 2. Added to the ML model (train on old data, test on new data)\n\n| test slice | log-loss without | log-loss with history+amount |\n|---|--:|--:|");
    let mut main_diff: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for (name, a, b) in [("40-55 %", 0.40, 0.55), ("55-70 %", 0.55, 0.70), ("70-100 % (utama)", 0.70, 1.0)] {
        let (a, b) = ((n as f64 * a) as usize, (n as f64 * b) as usize);
        let (tr, te): (Vec<usize>, Vec<usize>) = ((0..a).collect(), (a..b).collect());
        let (p0, p1) = (run(&tr, &te, false), run(&tr, &te, true));
        let w: f64 = te.iter().map(|&i| rows[i].w).sum();
        let l = |p: &[f64]| te.iter().zip(p).map(|(&i, &p)| loss(i, p)).sum::<f64>() / w;
        println!("| {name} | {:.5} | {:.5} |", l(&p0), l(&p1));
        if b == n {
            for (k, &i) in te.iter().enumerate() {
                let e = main_diff.entry(rows[i].funder.as_str()).or_default();
                e.0 += loss(i, p1[k]) - loss(i, p0[k]);
                e.1 += rows[i].w;
            }
        }
    }
    let v: Vec<(f64, f64)> = main_diff.into_values().collect();
    let mut r = 0x9E37_79B9_7F4A_7C15u64;
    let mut d: Vec<f64> = (0..2000).map(|_| { let (mut x, mut y) = (0.0, 0.0); for _ in 0..v.len() { r ^= r << 13; r ^= r >> 7; r ^= r << 17; let e = v[(r % v.len() as u64) as usize]; x += e.0; y += e.1; } x / y.max(1e-12) }).collect();
    d.sort_by(|a, b| a.total_cmp(b));
    println!("\nChange on the main slice (95 %): [{:+.5}, {:+.5}] (below 0 = better)", d[49], d[1949]);
    // 3. does the funder's record say anything about the NEW coin?
    println!("\n## 3. Sender track record vs fate of NEW coins (fully watched coins)\n\n| sender's old-coin track record | new coins | rose 2x | rug |\n|---|--:|--:|--:|");
    let new: Vec<(usize, f64, bool)> = (0..n).filter(|&i| rows[i].y > 0.5).filter_map(|i| beh.get(&rows[i].mint).filter(|b| b.3).map(|b| (i, b.1, b.2))).collect();
    let group = |name: &str, f: &dyn Fn(usize) -> bool| {
        let g: Vec<&(usize, f64, bool)> = new.iter().filter(|x| f(x.0)).collect();
        let m = g.len().max(1) as f64;
        println!("| {name} | {} | {:.1} % | {:.1} % |", g.len(), 100.0 * g.iter().filter(|x| x.1 >= 2.0).count() as f64 / m, 100.0 * g.iter().filter(|x| x.2).count() as f64 / m);
    };
    group("no old coin fully watched yet", &|i| hist[i].2 == 0.0);
    group("an old coin rose 2x before", &|i| hist[i].3 > 0.0);
    group("old coins exist, never 2x", &|i| hist[i].2 > 0.0 && hist[i].3 == 0.0);
}
