//! Wallet classes beyond the curated list (V3 §7), with cut-offs that are MEASURED on training
//! days (quantiles reported) and applied only after they are frozen in config/intel.toml.

use std::collections::{HashMap, HashSet};

use crate::stats;
use crate::types::*;

#[derive(Clone, Debug)]
pub struct FanoutStats {
    pub wallets: usize,
    pub q50: f64,
    pub q90: f64,
    pub q99: f64,
    pub q999: f64,
    pub max: f64,
}

/// distinct recipients per (wallet, day) on [t0, t1), ordinary senders only
pub fn fanout_per_day(w: &World, t0: Ms, t1: Ms, max_lamports: Option<u64>) -> HashMap<(W, u64), usize> {
    let mut m: HashMap<(W, u64), HashSet<W>> = HashMap::new();
    for x in w.transfers.iter().filter(|x| x.t >= t0 && x.t < t1) {
        if max_lamports.is_some_and(|c| x.lamports >= c) || w.class[x.from as usize] != Class::Ordinary {
            continue;
        }
        m.entry((x.from, x.t / DAY)).or_default().insert(x.to);
    }
    m.into_iter().map(|(k, v)| (k, v.len())).collect()
}

pub fn fanout_stats(f: &HashMap<(W, u64), usize>) -> FanoutStats {
    let v: Vec<f64> = f.values().map(|&x| x as f64).collect();
    let q = |p| stats::quantile(&v, p).unwrap_or(0.0);
    FanoutStats { wallets: v.len(), q50: q(0.5), q90: q(0.9), q99: q(0.99), q999: q(0.999), max: v.iter().cloned().fold(0.0, f64::max) }
}

/// transfer-amount quantiles (lamports) — input for the dust floor
pub fn amount_quantiles(w: &World, t0: Ms, t1: Ms) -> Vec<(f64, f64)> {
    let v: Vec<f64> = w.transfers.iter().filter(|x| x.t >= t0 && x.t < t1).map(|x| x.lamports as f64).collect();
    [0.01, 0.05, 0.1, 0.25, 0.5, 0.75, 0.9].iter().map(|&p| (p, stats::quantile(&v, p).unwrap_or(0.0))).collect()
}

/// Apply frozen cut-offs: SPAM_DUSTER = sends < dust_floor to ≥ dust_fanout distinct wallets in a day;
/// BOT_SERVICE = ≥ hub_fanout distinct recipients in a day (any amount). Returns wallets changed.
pub fn apply_heuristics(w: &mut World, t0: Ms, t1: Ms, dust_floor: u64, dust_fanout: usize, hub_fanout: usize) -> Vec<(W, Class)> {
    let dust = fanout_per_day(w, t0, t1, Some(dust_floor));
    let all = fanout_per_day(w, t0, t1, None);
    let mut changed = Vec::new();
    let mut set = |x: W, c: Class, w: &mut World| {
        if w.class[x as usize] == Class::Ordinary {
            w.class[x as usize] = c;
            changed.push((x, c));
        }
    };
    let mut dk: Vec<_> = dust.iter().filter(|(_, &n)| n >= dust_fanout).map(|(k, _)| k.0).collect();
    dk.sort_unstable();
    dk.dedup();
    for x in dk {
        set(x, Class::SpamDuster, w);
    }
    let mut hk: Vec<_> = all.iter().filter(|(_, &n)| n >= hub_fanout).map(|(k, _)| k.0).collect();
    hk.sort_unstable();
    hk.dedup();
    for x in hk {
        set(x, Class::BotService, w);
    }
    changed
}

/// PLATFORM_CREATOR candidates: a `user` (signer) that creates for ≥ k distinct creators.
pub fn platform_users(launch_users: &[(W, W)], k: usize) -> Vec<(W, usize)> {
    let mut m: HashMap<W, HashSet<W>> = HashMap::new();
    for &(user, creator) in launch_users {
        if user != creator {
            m.entry(user).or_default().insert(creator);
        }
    }
    let mut v: Vec<(W, usize)> = m.into_iter().map(|(u, s)| (u, s.len())).filter(|x| x.1 >= k).collect();
    v.sort_unstable();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::mk_world;
    #[test]
    fn duster_and_hub() {
        let mut trs = vec![];
        for i in 0..10u32 {
            trs.push((i as u64, 0, 1 + i, 5)); // wallet 0 dusts 10 wallets with 5 lamports
        }
        for i in 0..3u32 {
            trs.push((20 + i as u64, 11, 12 + i, 1_000_000)); // wallet 11 pays 3 wallets
        }
        let mut w = mk_world(20, &trs);
        let ch = apply_heuristics(&mut w, 0, DAY, 100, 5, 100);
        assert_eq!(ch, vec![(0, Class::SpamDuster)]);
        assert_eq!(w.class[11], Class::Ordinary);
        assert_eq!(platform_users(&[(1, 2), (1, 3), (4, 4)], 2), vec![(1, 2)]);
    }
}
