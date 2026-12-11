//! Step 10: historical replay in strict time order. Each event may use only the snapshot that was
//! valid before it (snapshots rebuilt at every `period` boundary from data ≤ that boundary).

use std::collections::HashMap;

use crate::features::{families_at, Params, Pipeline};
use crate::qualify::Status;
use crate::reputation::Verdict;
use crate::stats::{self, wilson, Z95};
use crate::types::*;

#[derive(Clone, Debug)]
pub struct Candidate {
    pub ord: u64,
    pub t: Ms,
    pub recipient: W,
    pub snapshot_t: Ms,
    pub family_root: W,
    pub verdict: Verdict,
    pub p: f64,
    pub created: bool,
    pub lead_s: Option<f64>,
    pub coin_good: Option<bool>,
    pub coin_rug: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct ReplayReport {
    pub candidates: Vec<Candidate>,
    pub per_day: Vec<(u64, usize, usize)>,
    pub precision: (usize, usize),
    pub coverage: (usize, usize),
    pub lead_median_s: Option<f64>,
    pub coin_good: (usize, usize),
    pub coin_rug: (usize, usize),
    pub budget_vs_real: Vec<(f64, f64)>,
    pub drift: Vec<(u64, f64)>,
    pub hash: u64,
}

/// `score(row_index)` = calibrated model probability for a pipeline row (fixed before the replay).
pub fn replay(w: &World, pl: &Pipeline, p: &Params, t0: Ms, t1: Ms, period: Ms, tau: f64, score: &dyn Fn(usize) -> f64) -> ReplayReport {
    let mut cands = Vec::new();
    let mut pos_total = 0usize;
    let mut drift = Vec::new();
    let mut budget_vs_real = Vec::new();
    let launch_by_creator: HashMap<W, usize> = w.launches.iter().enumerate().map(|(i, l)| (l.creator, i)).collect();
    let mut s = t0;
    while s < t1 {
        let e = (s + period).min(t1);
        let snap = families_at(w, pl, p, s);
        // wallet -> (root, budget, verdict) for QUALIFIED families in the snapshot (BAD = the SKIP list)
        let mut member: HashMap<W, (W, Option<f64>, Verdict)> = HashMap::new();
        let mut lbs = Vec::new();
        for f in snap.iter().filter(|f| f.status == Status::Qualified) {
            if f.verdict == Verdict::Good {
                lbs.push(f.good_lb);
            }
            for &m in &f.members {
                member.insert(m, (f.root, f.exit_budget_ms, f.verdict));
            }
        }
        drift.push((s / DAY, stats::median(&lbs).unwrap_or(0.0)));
        for (ri, r) in pl.rows.iter().enumerate() {
            let b = &pl.base[r.base];
            if b.t < s || b.t >= e || b.t + p.h_ms > w.t_end {
                continue;
            }
            let hit = r.ups.iter().find_map(|(u, _)| member.get(u).copied());
            let Some((root, budget, verdict)) = hit else { continue };
            let y = b.y(p.h_ms);
            pos_total += y as usize;
            let sc = score(ri);
            if sc < tau {
                continue;
            }
            let li = launch_by_creator.get(&b.recipient).copied().filter(|_| y);
            let (cg, cr) = li.map_or((None, None), |li| {
                let o = &pl.outcomes[li];
                if o.censored {
                    (None, None)
                } else {
                    (Some(o.good), Some(o.rug))
                }
            });
            if let (Some(li), Some(bud)) = (li, budget) {
                if let Some(real) = pl.devs[li].t_first_material {
                    budget_vs_real.push((bud, real as f64));
                }
            }
            cands.push(Candidate {
                ord: b.ord,
                t: b.t,
                recipient: b.recipient,
                snapshot_t: s,
                family_root: root,
                verdict,
                p: sc,
                created: y,
                lead_s: if y { b.t_create.map(|tc| (tc - b.t) as f64 / 1000.0) } else { None },
                coin_good: cg,
                coin_rug: cr,
            });
        }
        s = e;
    }
    let tp = cands.iter().filter(|c| c.created).count();
    let mut per: HashMap<u64, (usize, usize)> = HashMap::new();
    for c in &cands {
        let e = per.entry(c.t / DAY).or_default();
        e.0 += 1;
        e.1 += c.created as usize;
    }
    let mut per_day: Vec<(u64, usize, usize)> = per.into_iter().map(|(d, (n, k))| (d, n, k)).collect();
    per_day.sort_unstable();
    let leads: Vec<f64> = cands.iter().filter_map(|c| c.lead_s).collect();
    let g: Vec<bool> = cands.iter().filter_map(|c| c.coin_good).collect();
    let rr: Vec<bool> = cands.iter().filter_map(|c| c.coin_rug).collect();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for c in &cands {
        for x in [c.ord, c.snapshot_t, c.family_root as u64, c.p.to_bits(), c.created as u64] {
            for byte in x.to_le_bytes() {
                h ^= byte as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    ReplayReport {
        precision: (tp, cands.len()),
        coverage: (tp, pos_total),
        lead_median_s: stats::median(&leads),
        coin_good: (g.iter().filter(|&&x| x).count(), g.len()),
        coin_rug: (rr.iter().filter(|&&x| x).count(), rr.len()),
        candidates: cands,
        per_day,
        budget_vs_real,
        drift,
        hash: h,
    }
}

pub fn fmt_ci(k: usize, n: usize) -> String {
    let (lo, hi) = wilson(k as f64, n as f64, Z95);
    let p = if n == 0 { 0.0 } else { k as f64 / n as f64 };
    format!("{k}/{n} = {p:.3} [{lo:.3}, {hi:.3}]")
}
