//! Measurements that freeze parameters on TRAINING days only (SOP: "measured, then frozen").

use crate::features::BaseEvent;
use crate::survival;
use crate::types::*;

/// H and time buckets from Kaplan–Meier (SOP Step 8 item 1). Among fresh wallets that create
/// within `cap` of funding (observed, censored at the window end), H = the time by which
/// `q_h` of those creations have happened; buckets = KM quantiles at `qs`, rounded to seconds.
pub fn choose_h_buckets(base: &[BaseEvent], t0: Ms, t1: Ms, cap: Ms, q_h: f64, qs: &[f64]) -> Option<(Ms, Vec<Ms>)> {
    let d: Vec<(f64, bool)> = base
        .iter()
        .filter(|b| b.t >= t0 && b.t < t1)
        .filter_map(|b| {
            // creators' lead curve: wallets that create at some point; censored at the cap / window end
            let tc = b.t_create?;
            let obs = (t1.min(b.t + cap) - b.t) as f64;
            let te = (tc - b.t) as f64;
            Some(if te <= obs { (te, true) } else { (obs, false) })
        })
        .collect();
    if d.len() < 20 {
        return None;
    }
    let km = survival::kaplan_meier(&d);
    let h = survival::time_quantile(&km, q_h)?;
    let mut b: Vec<Ms> = qs.iter().filter(|&&q| q < q_h).filter_map(|&q| survival::time_quantile(&km, q)).map(|t| ((t / 1000.0).round().max(1.0) * 1000.0) as Ms).collect();
    let h = ((h / 1000.0).ceil() * 1000.0) as Ms;
    b.push(h);
    b.sort_unstable();
    b.dedup();
    Some((h, b))
}

/// N_min: smallest n in `cands` for which, on training launches, families with ≥ n closed launches
/// and a GOOD verdict beat the training base good rate (Wilson LB > base UB). `rate_at(n)` returns
/// (k_good, n_launches) for GOOD-verdict launches computed with n_min = n.
pub fn choose_n_min(cands: &[f64], base_ub: f64, rate_at: &mut dyn FnMut(f64) -> (usize, usize)) -> (f64, Vec<(f64, usize, usize, f64)>) {
    let mut table = Vec::new();
    let mut chosen = None;
    for &n in cands {
        let (k, m) = rate_at(n);
        let lb = crate::stats::wilson(k as f64, m as f64, crate::stats::Z95).0;
        table.push((n, k, m, lb));
        if chosen.is_none() && m >= 10 && lb > base_ub {
            chosen = Some(n);
        }
    }
    (chosen.unwrap_or(*cands.last().unwrap_or(&3.0)), table)
}

/// Half-life: candidate that minimises the training Brier of "decayed shrunk family good-rate at
/// CREATE" vs the coin's good outcome. `brier_at(hl)` evaluates one candidate.
pub fn choose_half_life(cands: &[f64], brier_at: &mut dyn FnMut(f64) -> f64) -> (f64, Vec<(f64, f64)>) {
    let table: Vec<(f64, f64)> = cands.iter().map(|&c| (c, brier_at(c))).collect();
    let best = table.iter().copied().filter(|x| x.1.is_finite()).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(cands[0], |x| x.0);
    (best, table)
}
