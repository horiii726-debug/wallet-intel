//! Creator exit timing (step T5, 1 Dec 2026; spec §11, §13, §14). Pure functions shared by `exitmodel` (training,
//! evaluation, replay) and any later live use.
//!
//! Event: the dev's (create fee payer's) FIRST curve sell, seconds after the create (Pump.fun: tradable at create),
//! chain time (slot × types::SLOT_S). Right-censored at the end of what was observed: the last checkpoint / trade of the
//! followed coin, or the start of the first capture gap inside the window (a sell inside a gap is not seen).
//! Features are as-of the create: only launches before it, and only earlier coins whose observation had ENDED before it.

use crate::types::{SLOTS_PER_DAY, SLOT_S};

/// hazard bucket edges in seconds (the last bucket ends at the 2 h follow window)
pub const EDGES: [f64; 15] = [0.4, 1.0, 2.0, 3.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0, 3600.0, 7200.0];
pub const FEATS: [&str; 7] = ["log_launches_before", "log_launches_24h", "log_prior_closed", "prior_sell_share", "log_prior_med_sell_s", "log_prior_min_sell_s", "no_prior"];

#[derive(Clone, Debug)]
pub struct Coin {
    pub creator: u32,
    pub create_slot: u64,
    /// observed seconds after the create (censoring time when no sell was seen before it)
    pub obs_s: f64,
    /// first dev sell seconds, only when seen at or before `obs_s`
    pub sell_s: Option<f64>,
}

/// cut an observation at the first capture gap that starts inside the window; a sell after the gap start is not
/// trusted as the FIRST sell (an earlier one may be inside the gap) -> censored at the gap start
pub fn censor_at_gaps(create_slot: u64, obs_s: f64, sell_s: Option<f64>, gaps: &[(u64, u64)]) -> (f64, Option<f64>) {
    let end_slot = create_slot as f64 + obs_s / SLOT_S;
    let cut = gaps.iter().filter(|g| (g.0 as f64) >= create_slot as f64 && (g.0 as f64) < end_slot).map(|g| (g.0 - create_slot) as f64 * SLOT_S).fold(f64::INFINITY, f64::min);
    let obs = obs_s.min(cut);
    (obs, sell_s.filter(|&s| s <= obs))
}

/// what is known before coin `i` about its creator's earlier coins: (known coins, their first sells sorted)
pub fn prior_sells(coins: &[Coin], i: usize) -> (usize, Vec<f64>) {
    let c = &coins[i];
    let mut sells = Vec::new();
    let mut closed = 0usize;
    for p in coins[..i].iter().filter(|p| p.creator == c.creator) {
        // known before this create: a first sell that HAPPENED before it (known the moment it happens), or a coin whose
        // whole observation ended before it without a sell. A coin still watched without a sell yet is not counted.
        let sold_before = p.sell_s.filter(|&s| p.create_slot as f64 + s / SLOT_S < c.create_slot as f64);
        if let Some(s) = sold_before {
            closed += 1;
            sells.push(s);
        } else if p.sell_s.is_none() && p.create_slot as f64 + p.obs_s / SLOT_S < c.create_slot as f64 {
            closed += 1;
        }
    }
    sells.sort_by(|a, b| a.total_cmp(b));
    (closed, sells)
}

/// as-of features of coin `i`; `coins` sorted by create slot; `launch_slots[creator]` = sorted create slots of that
/// creator over ALL launches (not only followed coins)
pub fn features(coins: &[Coin], i: usize, launch_slots: &[Vec<u64>]) -> Vec<f64> {
    let c = &coins[i];
    let ls = &launch_slots[c.creator as usize];
    let before = ls.partition_point(|&s| s < c.create_slot);
    let day = c.create_slot.saturating_sub(SLOTS_PER_DAY); // 24 h of slots
    let l24 = before - ls.partition_point(|&s| s < day);
    let (closed, sells) = prior_sells(coins, i);
    let med = sells.get(sells.len() / 2).copied();
    let min = sells.first().copied();
    vec![
        (1.0 + before as f64).ln(),
        (1.0 + l24 as f64).ln(),
        (1.0 + closed as f64).ln(),
        (sells.len() as f64 + 1.0) / (closed as f64 + 2.0),
        med.map_or(0.0, |m| (1.0 + m).ln()),
        min.map_or(0.0, |m| (1.0 + m).ln()),
        (closed == 0) as u8 as f64,
    ]
}

/// spec §13.5 small-sample blending: the creator's own empirical curve (its known coins; a known coin without a sell
/// counts as "not by any edge") mixed with the population curve, weight n / (n + n0)
pub fn personal(base: &[f64], known: usize, sells: &[f64], n0: f64) -> Vec<f64> {
    if known == 0 {
        return base.to_vec();
    }
    let n = known as f64;
    let wgt = n / (n + n0);
    EDGES.iter().zip(base).map(|(&e, &b)| wgt * (sells.iter().filter(|&&s| s <= e).count() as f64 / n) + (1.0 - wgt) * b).collect()
}

/// cumulative P(first sell <= EDGES[k]) from bucket hazards
pub fn cumulative(h: &[f64]) -> Vec<f64> {
    let mut s = 1.0;
    h.iter().map(|x| {
        s *= 1.0 - x;
        1.0 - s
    }).collect()
}

/// time where the cumulative sell probability reaches `alpha`, linear inside a bucket; None when never reached
pub fn quantile(cum: &[f64], alpha: f64) -> Option<f64> {
    let (mut lo_t, mut lo_p) = (0.0, 0.0);
    for (k, &p) in cum.iter().enumerate() {
        if p >= alpha {
            let f = if p > lo_p { (alpha - lo_p) / (p - lo_p) } else { 0.0 };
            return Some(lo_t + f * (EDGES[k] - lo_t));
        }
        lo_t = EDGES[k];
        lo_p = p;
    }
    None
}

/// spec §14.2: planned exit start = max(0, Q_alpha - execution latency - safety buffer); no quantile -> end of window
pub fn deadline(q_alpha: Option<f64>, latency_s: f64, buffer_s: f64) -> f64 {
    (q_alpha.unwrap_or(EDGES[EDGES.len() - 1]) - latency_s - buffer_s).max(0.0)
}

/// replay outcome of one coin for a planned exit start `d`: Some(true) = exit started before the dev's first sell,
/// Some(false) = the dev sold first (or in the same instant), None = not decidable (censored before `d`)
pub fn exit_before_sell(c: &Coin, d: f64) -> Option<bool> {
    match c.sell_s {
        Some(s) => Some(d < s),
        None if c.obs_s >= d => Some(true),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gap_censors_late_first_sell() {
        // create at slot 1000, watched 7200 s, gap starts 500 slots after create
        let cut = 500.0 * SLOT_S;
        assert_eq!(censor_at_gaps(1000, 7200.0, Some(300.0), &[(1500, 2000)]), (cut, None));
        assert_eq!(censor_at_gaps(1000, 7200.0, Some(30.0), &[(1500, 2000)]), (cut, Some(30.0)));
        // a gap before the create or after the window does not matter
        assert_eq!(censor_at_gaps(1000, 40.0, Some(30.0), &[(500, 900), (2000, 3000)]), (40.0, Some(30.0)));
    }

    #[test]
    fn features_are_as_of() {
        let ls = vec![vec![10, 12, 20, 60_000]];
        // coin 0 at slot 10 sold at 5 s (slot ~33); coin 1 at slot 12 never sold, watched 7200 s (ends slot ~33_657)
        let coins = vec![
            Coin { creator: 0, create_slot: 10, obs_s: 7200.0, sell_s: Some(5.0) },
            Coin { creator: 0, create_slot: 12, obs_s: 7200.0, sell_s: None },
            Coin { creator: 0, create_slot: 20, obs_s: 60.0, sell_s: None },
            Coin { creator: 0, create_slot: 60_000, obs_s: 60.0, sell_s: None },
        ];
        // at slot 20 the sell of coin 0 (slot ~33) has NOT happened yet; coin 1 is still watched -> nothing known
        let f = features(&coins, 2, &ls);
        assert_eq!(f[6], 1.0);
        assert!((f[0] - 3f64.ln()).abs() < 1e-12); // 2 launches before slot 20
        // at slot 60_000: coin 0 sold (known), coin 1 closed without a sell, coin 2 closed without a sell
        let g = features(&coins, 3, &ls);
        assert_eq!(g[6], 0.0);
        assert!((g[2] - 4f64.ln()).abs() < 1e-12); // 3 known coins
        assert!((g[3] - 2.0 / 5.0).abs() < 1e-12); // 1 sold of 3, smoothed
        assert!((g[5] - 6f64.ln()).abs() < 1e-12); // min prior sell 5 s
        // a sell is known as soon as it happened, long before the 2 h window ends
        let h = features(&[coins[0].clone(), Coin { creator: 0, create_slot: 100, obs_s: 60.0, sell_s: None }], 1, &ls);
        assert_eq!(h[6], 0.0);
        assert!((h[5] - 6f64.ln()).abs() < 1e-12);
    }

    #[test]
    fn quantile_and_deadline() {
        let cum = cumulative(&[0.0, 0.1, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!((cum[1] - 0.1).abs() < 1e-12 && (cum[2] - 0.19).abs() < 1e-12);
        // alpha 0.1 is reached exactly at the end of bucket 1 (1.0 s)
        assert!((quantile(&cum, 0.1).unwrap() - 1.0).abs() < 1e-9);
        // alpha 0.145 halfway through bucket 2 (1 .. 2 s)
        assert!((quantile(&cum, 0.145).unwrap() - 1.5).abs() < 1e-9);
        assert_eq!(quantile(&cum, 0.5), None);
        assert!((deadline(Some(15.0), 2.0, 3.0) - 10.0).abs() < 1e-12); // spec §14.2 example
        assert_eq!(deadline(Some(1.0), 0.4, 1.0), 0.0);
        assert!((deadline(None, 0.4, 0.0) - 7199.6).abs() < 1e-9);
    }

    #[test]
    fn personal_blend() {
        let base = vec![0.1; EDGES.len()];
        assert_eq!(personal(&base, 0, &[], 3.0), base); // nothing known -> population
        // 3 known coins, sells at 0.5 s and 20 s, one never sold; n0 = 3 -> weight 0.5
        let p = personal(&base, 3, &[0.5, 20.0], 3.0);
        assert!((p[0] - 0.05).abs() < 1e-12); // edge 0.4 s: no own sell by then (0.5 > 0.4)
        assert!((p[1] - (0.5 * (1.0 / 3.0) + 0.05)).abs() < 1e-12); // edge 1 s: 1 of 3
        assert!((p[7] - (0.5 * (2.0 / 3.0) + 0.05)).abs() < 1e-12); // edge 30 s: 2 of 3
    }

    #[test]
    fn replay_outcomes() {
        let sold = Coin { creator: 0, create_slot: 0, obs_s: 7200.0, sell_s: Some(5.0) };
        assert_eq!(exit_before_sell(&sold, 4.0), Some(true));
        assert_eq!(exit_before_sell(&sold, 5.0), Some(false)); // same instant = too late
        let open = Coin { creator: 0, create_slot: 0, obs_s: 60.0, sell_s: None };
        assert_eq!(exit_before_sell(&open, 30.0), Some(true));
        assert_eq!(exit_before_sell(&open, 90.0), None);
    }
}
