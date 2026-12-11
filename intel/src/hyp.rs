//! Hypotheses H1–H7 (spec §8). Every test ends SUPPORTED / REJECTED / INCONCLUSIVE with n and CI.

use std::collections::{HashMap, HashSet};

use crate::features::Pipeline;
use crate::stats::{self, wilson, Z95};
use crate::survival;
use crate::types::*;
use crate::uf::UnionFind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Supported,
    Rejected,
    Inconclusive,
}

#[derive(Clone, Debug)]
pub struct HResult {
    pub id: &'static str,
    pub verdict: Verdict,
    pub detail: String,
}

fn ci(k: usize, n: usize) -> String {
    let (lo, hi) = wilson(k as f64, n as f64, Z95);
    format!("{k}/{n} [{lo:.3}, {hi:.3}]")
}

/// two rates differ if their Wilson intervals do not overlap
fn compare(k1: usize, n1: usize, k2: usize, n2: usize, min_n: usize) -> Verdict {
    if n1 < min_n || n2 < min_n {
        return Verdict::Inconclusive;
    }
    let (a_lo, a_hi) = wilson(k1 as f64, n1 as f64, Z95);
    let (b_lo, b_hi) = wilson(k2 as f64, n2 as f64, Z95);
    if a_lo > b_hi {
        Verdict::Supported
    } else if a_hi < b_lo {
        Verdict::Rejected
    } else {
        Verdict::Inconclusive
    }
}

fn final_families(pl: &Pipeline, n: usize, until: Ms) -> UnionFind {
    let mut uf = UnionFind::new(n);
    for j in pl.fb.joins.iter().filter(|j| j.t <= until) {
        uf.union(j.a, j.b);
    }
    uf
}

/// H1: dev capital ≥ cut gives a higher good-outcome rate. dev_capital_sol = SOL balance of the
/// creator at CREATE (net transfers) + dev buy SOL in the create window + SOL the creator sent to
/// wallets that buy this coin within `buyer_window` before CREATE. Training window only.
pub fn h1(w: &World, pl: &Pipeline, t0: Ms, t1: Ms, cuts: &[f64], buyer_window: Ms) -> (HResult, Vec<(f64, String, String)>) {
    let mut caps: Vec<(f64, bool)> = Vec::new();
    for (li, l) in w.launches.iter().enumerate() {
        let o = &pl.outcomes[li];
        if l.t < t0 || o.close_t > t1 || o.censored {
            continue;
        }
        let c = l.creator as usize;
        let mut bal: i128 = 0;
        for &e in &pl.ix.inc[c] {
            let x = &w.transfers[e as usize];
            if x.ord < l.ord {
                bal += x.lamports as i128;
            }
        }
        let buyers: HashSet<W> = pl.ix.trades_by_launch[li].iter().map(|&i| w.trades[i as usize].trader).filter(|&t| t != l.creator).collect();
        let mut sent_to_buyers: i128 = 0;
        for &e in &pl.ix.out[c] {
            let x = &w.transfers[e as usize];
            if x.ord < l.ord {
                bal -= x.lamports as i128;
                if l.t - x.t <= buyer_window && buyers.contains(&x.to) {
                    sent_to_buyers += x.lamports as i128;
                }
            }
        }
        // balance just BEFORE the create transaction already contains the SOL spent on the dev
        // buy, so (balance after create + dev buy) = balance before create: no double counting.
        let cap = (bal.max(0) + sent_to_buyers) as f64 / LAMPORTS_PER_SOL as f64;
        caps.push((cap, o.good));
    }
    let mut rows = Vec::new();
    let mut verdict = Verdict::Inconclusive;
    for &cut in cuts {
        let (a, b): (Vec<&(f64, bool)>, Vec<&(f64, bool)>) = caps.iter().partition(|x| x.0 >= cut);
        let (ka, kb) = (a.iter().filter(|x| x.1).count(), b.iter().filter(|x| x.1).count());
        if (cut - 5.0).abs() < 1e-9 {
            verdict = compare(ka, a.len(), kb, b.len(), 20);
        }
        rows.push((cut, ci(ka, a.len()), ci(kb, b.len())));
    }
    (HResult { id: "H1", verdict, detail: format!("good rate ≥5 SOL vs <5 SOL; n coins {}", caps.len()) }, rows)
}

/// H2: main wallets fund ≥ 2–3 wallets that really CREATE, vs a random-funder baseline.
pub fn h2(pl: &Pipeline, h: Ms) -> HResult {
    let mut per: HashMap<W, (usize, usize)> = HashMap::new(); // funder -> (fresh funded, created)
    for b in pl.base.iter().filter(|b| b.closed && b.funder_ordinary) {
        let e = per.entry(b.funder).or_default();
        e.0 += 1;
        e.1 += b.y(h) as usize;
    }
    // upstream mains: wallets that are upstream (any hop) of ≥ 2 creators in E1/E7 evidence
    let mut down: HashMap<W, HashSet<W>> = HashMap::new();
    for e in pl.fb.edges.iter().filter(|e| matches!(e.ev, crate::evidence::Ev::E1 | crate::evidence::Ev::E7)) {
        down.entry(e.a).or_default().insert(e.b);
    }
    let mains: Vec<usize> = down.values().map(|s| s.len()).filter(|&n| n >= 2).collect();
    let random: Vec<usize> = per.values().filter(|v| v.0 >= 2).map(|v| v.1).collect();
    let k_main = mains.iter().filter(|&&n| n >= 3).count();
    let k_rand = random.iter().filter(|&&n| n >= 3).count();
    HResult {
        id: "H2",
        verdict: compare(k_main, mains.len(), k_rand, random.len(), 10),
        detail: format!("share with ≥3 created downstream: upstream-of-≥2-creators {} vs random funders with ≥2 fresh fundings {}", ci(k_main, mains.len()), ci(k_rand, random.len())),
    }
}

/// H3: burners return SOL to the funder or a collector (share of launches with a return-flow edge)
pub fn h3(w: &World, pl: &Pipeline) -> HResult {
    let ret: HashSet<W> = pl.fb.edges.iter().filter(|e| e.ev == crate::evidence::Ev::E5).map(|e| e.b).chain(pl.fb.collector_hits.iter().map(|h| h.2)).collect();
    let closed: Vec<&Launch> = w.launches.iter().enumerate().filter(|(i, _)| !pl.outcomes[*i].censored).map(|(_, l)| l).collect();
    let k = closed.iter().filter(|l| ret.contains(&l.creator)).count();
    let (lo, _) = wilson(k as f64, closed.len() as f64, Z95);
    HResult { id: "H3", verdict: if closed.len() < 20 { Verdict::Inconclusive } else if lo > 0.10 { Verdict::Supported } else { Verdict::Rejected }, detail: format!("launches with a return flow: {} (supported if LB > 0.10)", ci(k, closed.len())) }
}

/// H4: as-of reputation at t predicts the next outcome (out-of-time): Spearman between the
/// family good-rate Wilson LB at CREATE and the coin's good outcome, holdout window.
pub fn h4(w: &World, pl: &Pipeline, t0: Ms, t1: Ms) -> HResult {
    let mut x = Vec::new();
    let mut y = Vec::new();
    for (li, l) in w.launches.iter().enumerate() {
        let o = &pl.outcomes[li];
        if l.t < t0 || l.t >= t1 || o.censored || !pl.lrows[li].qualified {
            continue;
        }
        let v = match pl.lrows[li].verdict {
            crate::reputation::Verdict::Good => 2.0,
            crate::reputation::Verdict::Neutral | crate::reputation::Verdict::TooFew | crate::reputation::Verdict::Unknown => 1.0,
            crate::reputation::Verdict::Bad => 0.0,
        };
        x.push(v);
        y.push(if o.good { 1.0 } else { 0.0 });
    }
    let r = stats::spearman(&x, &y);
    HResult {
        id: "H4",
        verdict: match r {
            Some(r) if x.len() >= 30 && r > 0.1 => Verdict::Supported,
            Some(_) if x.len() >= 30 => Verdict::Rejected,
            _ => Verdict::Inconclusive,
        },
        detail: format!("Spearman(verdict at CREATE, good outcome) = {} on n = {} qualified holdout launches", r.map_or("n/a".into(), |r| format!("{r:.3}")), x.len()),
    }
}

/// H5: dev sell timing is stable within a family: share of variance of ln(t_first_material)
/// explained by family (η²); supported if η² > 0.5 with ≥ 5 families of ≥ 3 coins.
pub fn h5(w: &World, pl: &Pipeline, until: Ms) -> HResult {
    let mut uf = final_families(pl, w.n_wallets, until);
    let mut g: HashMap<W, Vec<f64>> = HashMap::new();
    for (li, l) in w.launches.iter().enumerate() {
        if uf.size_of(l.creator) < 2 {
            continue;
        }
        if let Some(t) = pl.devs[li].t_first_material {
            g.entry(uf.find(l.creator)).or_default().push(((t.max(1)) as f64).ln());
        }
    }
    g.retain(|_, v| v.len() >= 3);
    let all: Vec<f64> = g.values().flatten().copied().collect();
    if g.len() < 5 {
        return HResult { id: "H5", verdict: Verdict::Inconclusive, detail: format!("{} families with ≥3 timed coins", g.len()) };
    }
    let m = all.iter().sum::<f64>() / all.len() as f64;
    let sst: f64 = all.iter().map(|x| (x - m).powi(2)).sum();
    let ssb: f64 = g.values().map(|v| {
        let mv = v.iter().sum::<f64>() / v.len() as f64;
        v.len() as f64 * (mv - m).powi(2)
    }).sum();
    let eta2 = if sst > 0.0 { ssb / sst } else { 0.0 };
    HResult { id: "H5", verdict: if eta2 > 0.5 { Verdict::Supported } else { Verdict::Rejected }, detail: format!("η² (between-family share of variance of ln first material sell) = {eta2:.3}, {} families, {} coins", g.len(), all.len()) }
}

/// H6: lead time funding → CREATE long enough: KM median and p10 (seconds) on eligible events
pub fn h6(pl: &Pipeline, h: Ms, t0: Ms, t1: Ms, min_median_s: f64) -> HResult {
    let d: Vec<(f64, bool)> = pl
        .base
        .iter()
        .filter(|b| b.t >= t0 && b.t < t1 && b.closed && b.t_create.is_some())
        .map(|b| {
            let te = (b.t_create.unwrap() - b.t) as f64 / 1000.0;
            if te <= h as f64 / 1000.0 {
                (te, true)
            } else {
                (h as f64 / 1000.0, false)
            }
        })
        .collect();
    let km = survival::kaplan_meier(&d);
    let med = survival::time_quantile(&km, 0.5);
    let p10 = survival::time_quantile(&km, 0.1);
    HResult {
        id: "H6",
        verdict: match med {
            Some(m) if d.len() >= 30 => {
                if m >= min_median_s {
                    Verdict::Supported
                } else {
                    Verdict::Rejected
                }
            }
            _ => Verdict::Inconclusive,
        },
        detail: format!("among fresh wallets that later create: KM p10 = {} s, median = {} s (n = {})", p10.map_or("n/a".into(), |x| format!("{x:.0}")), med.map_or("n/a".into(), |x| format!("{x:.0}")), d.len()),
    }
}

/// H7: main wallets persist: share of upstream wallets (≥ 3 creators) still funding in the last
/// `tail` of the window, vs the same share for burners (which should not persist).
pub fn h7(w: &World, pl: &Pipeline, t_end: Ms, tail: Ms) -> HResult {
    let mut down: HashMap<W, HashSet<W>> = HashMap::new();
    for e in pl.fb.edges.iter().filter(|e| matches!(e.ev, crate::evidence::Ev::E1 | crate::evidence::Ev::E7)) {
        down.entry(e.a).or_default().insert(e.b);
    }
    let active = |x: W| pl.ix.out[x as usize].iter().any(|&e| w.transfers[e as usize].t + tail >= t_end);
    let mains: Vec<W> = down.iter().filter(|(_, s)| s.len() >= 3).map(|(k, _)| *k).collect();
    let km = mains.iter().filter(|&&m| active(m)).count();
    let burners: Vec<W> = w.launches.iter().filter(|l| l.t + 2 * tail < t_end).map(|l| l.creator).collect();
    let kb = burners.iter().filter(|&&b| active(b)).count();
    HResult { id: "H7", verdict: compare(km, mains.len(), kb, burners.len(), 10), detail: format!("still sending in the last {} h: mains {} vs creators {}", tail / HOUR, ci(km, mains.len()), ci(kb, burners.len())) }
}
