//! Temporal funding graph: index, time-respecting backtrace (spec §6.1), earliest-arrival
//! forward reach for return flows (spec §6.2). Only `Ordinary` wallets are traversed; any other
//! class is a CHAIN_BREAK.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use crate::types::*;

pub struct Index {
    pub inc: Vec<Vec<u32>>,
    pub out: Vec<Vec<u32>>,
    /// ords of every record that touches the wallet (sorted)
    pub act: Vec<Vec<u64>>,
    pub first_seen_t: Vec<Ms>,
    pub launches_by_creator: Vec<Vec<u32>>,
    pub trades_by_trader: Vec<Vec<u32>>,
    pub trades_by_launch: Vec<Vec<u32>>,
    pub launch_of_mint: HashMap<u32, u32>,
}

fn touch(act: &mut [Vec<u64>], fs: &mut [Ms], x: W, ord: u64, t: Ms) {
    act[x as usize].push(ord);
    if t < fs[x as usize] {
        fs[x as usize] = t;
    }
}

impl Index {
    pub fn build(w: &World) -> Index {
        let n = w.n_wallets;
        let mut inc = vec![Vec::new(); n];
        let mut out = vec![Vec::new(); n];
        let mut act = vec![Vec::new(); n];
        let mut fs = vec![Ms::MAX; n];
        for (i, x) in w.transfers.iter().enumerate() {
            inc[x.to as usize].push(i as u32);
            out[x.from as usize].push(i as u32);
            touch(&mut act, &mut fs, x.from, x.ord, x.t);
            touch(&mut act, &mut fs, x.to, x.ord, x.t);
        }
        let mut launches_by_creator = vec![Vec::new(); n];
        let mut launch_of_mint = HashMap::new();
        for (i, l) in w.launches.iter().enumerate() {
            launches_by_creator[l.creator as usize].push(i as u32);
            launch_of_mint.insert(l.mint, i as u32);
            touch(&mut act, &mut fs, l.creator, l.ord, l.t);
        }
        let mut trades_by_trader = vec![Vec::new(); n];
        let mut trades_by_launch = vec![Vec::new(); w.launches.len()];
        for (i, x) in w.trades.iter().enumerate() {
            trades_by_trader[x.trader as usize].push(i as u32);
            if let Some(&l) = launch_of_mint.get(&x.mint) {
                trades_by_launch[l as usize].push(i as u32);
            }
            touch(&mut act, &mut fs, x.trader, x.ord, x.t);
        }
        for a in &mut act {
            a.sort_unstable();
        }
        Index { inc, out, act, first_seen_t: fs, launches_by_creator, trades_by_trader, trades_by_launch, launch_of_mint }
    }

    /// records touching `x` strictly before `ord`
    pub fn prior_acts(&self, x: W, ord: u64) -> usize {
        self.act[x as usize].partition_point(|&o| o < ord)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TraceParams {
    pub window_ms: Ms,
    pub max_hops: u32,
    pub max_hop_gap_ms: Ms,
    pub min_lamports: u64,
}

#[derive(Clone, Debug)]
pub struct Up {
    pub wallet: W,
    pub hops: u32,
    /// transfer ids from `wallet` down to the target, in time order
    pub path: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Trace {
    pub ups: Vec<Up>,
    pub breaks: Vec<(W, u32)>,
}

/// Reverse BFS from `target`: edges u→x with ord < limit, time ≥ t_ref − window, each earlier hop
/// before the later one (money moves forward in time), hop gap ≤ max_hop_gap (not for hop 1).
pub fn backtrace(w: &World, ix: &Index, target: W, before_ord: u64, t_ref: Ms, p: &TraceParams) -> Trace {
    let mut tr = Trace::default();
    let t_min = t_ref.saturating_sub(p.window_ms);
    let mut visited: HashSet<W> = HashSet::new();
    visited.insert(target);
    let mut frontier: Vec<(W, u64, Ms, u32, Vec<u32>)> = vec![(target, before_ord, t_ref, 0, Vec::new())];
    while !frontier.is_empty() {
        let mut next = Vec::new();
        for (x, lim_ord, lim_t, hops, path) in frontier {
            let inc = &ix.inc[x as usize];
            let end = inc.partition_point(|&e| w.transfers[e as usize].ord < lim_ord);
            for &e in &inc[..end] {
                let tf = &w.transfers[e as usize];
                if tf.t < t_min || tf.lamports < p.min_lamports || tf.from == x {
                    continue;
                }
                if hops > 0 && lim_t.saturating_sub(tf.t) > p.max_hop_gap_ms {
                    continue;
                }
                let u = tf.from;
                if w.class[u as usize] != Class::Ordinary {
                    tr.breaks.push((u, e));
                    continue;
                }
                if !visited.insert(u) {
                    continue;
                }
                let mut np = Vec::with_capacity(path.len() + 1);
                np.push(e);
                np.extend_from_slice(&path);
                if hops + 1 < p.max_hops {
                    next.push((u, tf.ord, tf.t, hops + 1, np.clone()));
                }
                tr.ups.push(Up { wallet: u, hops: hops + 1, path: np });
            }
        }
        frontier = next;
    }
    tr
}

#[derive(Clone, Debug)]
pub struct Reach {
    pub wallet: W,
    pub hops: u32,
    pub t: Ms,
    pub ord: u64,
    pub path: Vec<u32>,
}

/// Earliest-arrival forward search from `src` after `after_ord` (time-respecting Dijkstra).
/// Results with arrival ≤ c do not depend on data after c (truncation-safe).
pub fn forward_reach(
    w: &World,
    ix: &Index,
    src: W,
    after_ord: u64,
    t0: Ms,
    window_ms: Ms,
    max_hops: u32,
    min_lamports: u64,
) -> Vec<Reach> {
    let t_max = t0 + window_ms;
    let mut paths: Vec<Vec<u32>> = vec![Vec::new()];
    let mut heap = BinaryHeap::new();
    heap.push(Reverse((after_ord, src, 0u32, 0usize, t0)));
    let mut settled: HashSet<W> = HashSet::new();
    let mut out = Vec::new();
    while let Some(Reverse((ord, x, hops, pid, t))) = heap.pop() {
        if !settled.insert(x) {
            continue;
        }
        if x != src {
            out.push(Reach { wallet: x, hops, t, ord, path: paths[pid].clone() });
        }
        if hops >= max_hops {
            continue;
        }
        let o = &ix.out[x as usize];
        let start = o.partition_point(|&e| w.transfers[e as usize].ord <= ord);
        for &e in &o[start..] {
            let tf = &w.transfers[e as usize];
            if tf.t > t_max {
                break;
            }
            if tf.lamports < min_lamports {
                continue;
            }
            let to = tf.to;
            if settled.contains(&to) || w.class[to as usize] != Class::Ordinary {
                continue;
            }
            let mut np = paths[pid].clone();
            np.push(e);
            paths.push(np);
            heap.push(Reverse((tf.ord, to, hops + 1, paths.len() - 1, tf.t)));
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn mk_world(n: usize, trs: &[(Ms, W, W, u64)]) -> World {
        let transfers = trs
            .iter()
            .enumerate()
            .map(|(i, &(t, f, to, l))| Transfer { ord: i as u64, t, slot: t / 400, sig: i as u64, from: f, to, lamports: l })
            .collect();
        World { n_wallets: n, class: vec![Class::Ordinary; n], transfers, launches: vec![], trades: vec![], t_end: 1_000_000 }
    }

    #[test]
    fn backtrace_respects_time() {
        // 0 -> 1 at t=10, 1 -> 2 at t=20 (valid chain). 3 -> 1 at t=30 (after 1->2: not upstream of 2)
        let w = mk_world(4, &[(10, 0, 1, 5), (20, 1, 2, 5), (30, 3, 1, 5)]);
        let ix = Index::build(&w);
        let p = TraceParams { window_ms: 1000, max_hops: 5, max_hop_gap_ms: 1000, min_lamports: 1 };
        let tr = backtrace(&w, &ix, 2, 100, 100, &p);
        let ups: Vec<(W, u32)> = tr.ups.iter().map(|u| (u.wallet, u.hops)).collect();
        assert_eq!(ups, vec![(1, 1), (0, 2)]);
        assert_eq!(tr.ups[1].path, vec![0, 1]);
    }

    #[test]
    fn chain_break_at_non_ordinary() {
        let mut w = mk_world(3, &[(10, 0, 1, 5), (20, 1, 2, 5)]);
        w.class[1] = Class::CexHot;
        let ix = Index::build(&w);
        let p = TraceParams { window_ms: 1000, max_hops: 5, max_hop_gap_ms: 1000, min_lamports: 1 };
        let tr = backtrace(&w, &ix, 2, 100, 100, &p);
        assert!(tr.ups.is_empty());
        assert_eq!(tr.breaks.len(), 1);
    }

    #[test]
    fn forward_reach_earliest_and_time_order() {
        // 0->1 t10, 1->2 t5 (before arrival at 1: unusable), 1->3 t20
        let w = mk_world(4, &[(5, 1, 2, 5), (10, 0, 1, 5), (20, 1, 3, 5)]);
        let ix = Index::build(&w);
        let r = forward_reach(&w, &ix, 0, 0, 0, 1000, 3, 1);
        let got: Vec<(W, u32)> = r.iter().map(|x| (x.wallet, x.hops)).collect();
        assert_eq!(got, vec![(1, 1), (3, 2)]);
    }
}
