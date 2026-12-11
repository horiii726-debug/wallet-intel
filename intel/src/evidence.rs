//! Evidence edges and families (spec §4, §6.2; V3 §8.2–8.3 as understood here).
//!
//! Join rule (as-of, incremental in time): a wallet pair joins when it has at least one STRONG
//! evidence and at least two independent evidence groups (E1/E7 count as one group).
//! E10 (co-buying) and weak types never join anything.
//! Collector rule: a wallet that receives return flows (E5) from ≥ 2 burners already in the same
//! family joins that family.
//! NOTE: parity with the exact V3 §8.3 text must be checked when V3 is available (SOP_ISSUES).

use std::collections::HashMap;

use crate::graph::{backtrace, forward_reach, Index, Reach, Trace, TraceParams, Up};
use crate::types::*;
use crate::uf::UnionFind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ev {
    E1,
    E3,
    E4,
    E5,
    E6,
    E7,
    E8,
    E9,
    E10,
    E11,
    E12,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Strong,
    Medium,
    Weak,
}

impl Ev {
    pub fn grade(self) -> Grade {
        use Ev::*;
        match self {
            E1 | E3 | E4 | E5 | E6 | E7 => Grade::Strong,
            E8 | E9 | E10 => Grade::Medium,
            E11 | E12 => Grade::Weak,
        }
    }
    /// independence group; None = never an ownership link
    pub fn group(self) -> Option<u8> {
        use Ev::*;
        match self {
            E1 | E7 => Some(1),
            E3 => Some(3),
            E4 => Some(4),
            E5 => Some(5),
            E6 => Some(6),
            E8 => Some(8),
            E9 => Some(9),
            E10 | E11 | E12 => None,
        }
    }
}

pub fn pair_joinable(ev: &[(Ev, u64)]) -> bool {
    let mut groups: Vec<u8> = ev.iter().filter_map(|(e, _)| e.group()).collect();
    groups.sort_unstable();
    groups.dedup();
    let strong = ev.iter().any(|(e, _)| e.group().is_some() && e.grade() == Grade::Strong);
    strong && groups.len() >= 2
}

#[derive(Clone, Debug)]
pub struct EvEdge {
    pub t: Ms,
    pub ord: u64,
    pub a: W,
    pub b: W,
    pub ev: Ev,
    pub sig: u64,
}

#[derive(Clone, Debug)]
pub struct Join {
    pub t: Ms,
    pub ord: u64,
    pub a: W,
    pub b: W,
    pub evidence: Vec<(Ev, u64)>,
}

#[derive(Clone, Copy, Debug)]
pub struct EvidenceParams {
    pub trace: TraceParams,
    pub ret_window_ms: Ms,
    pub ret_max_hops: u32,
    pub ret_min_lamports: u64,
}

pub struct FamilyBuild {
    pub edges: Vec<EvEdge>,
    pub joins: Vec<Join>,
    /// per launch: ordinary upstream wallets at CREATE, sorted by (hops, wallet)
    pub upstream: Vec<Vec<(W, u32)>>,
    /// (t, collector, burner)
    pub collector_hits: Vec<(Ms, W, W)>,
}

struct Builder {
    uf: UnionFind,
    pair: HashMap<(W, W), Vec<(Ev, u64)>>,
    edges: Vec<EvEdge>,
    joins: Vec<Join>,
}

impl Builder {
    fn add(&mut self, t: Ms, ord: u64, a: W, bw: W, ev: Ev, sig: u64) {
        if a == bw {
            return;
        }
        let key = if a < bw { (a, bw) } else { (bw, a) };
        self.edges.push(EvEdge { t, ord, a, b: bw, ev, sig });
        let v = self.pair.entry(key).or_default();
        if v.iter().filter(|(e, _)| *e == ev).count() < 3 && !v.iter().any(|&(e, s)| e == ev && s == sig) {
            v.push((ev, sig));
        }
        if pair_joinable(v) {
            let (ra, rb) = (self.uf.find(a), self.uf.find(bw));
            if ra != rb {
                let evidence = v.clone();
                self.uf.union(a, bw);
                self.joins.push(Join { t, ord, a, b: bw, evidence });
            }
        }
    }
}

/// `up.wallet` plus the intermediate wallets on its path down to `target`
fn path_wallets(w: &World, up: &Up, target: W) -> Vec<W> {
    let mut v = vec![up.wallet];
    for &e in &up.path {
        let x = w.transfers[e as usize].to;
        if x != target {
            v.push(x);
        }
    }
    v
}

fn best_common<'a>(a: &'a Trace, b: &'a Trace) -> Option<(&'a Up, &'a Up)> {
    let mut best: Option<(u32, W, &Up, &Up)> = None;
    for ua in &a.ups {
        for ub in &b.ups {
            if ua.wallet == ub.wallet {
                let key = (ua.hops + ub.hops, ua.wallet);
                if best.is_none_or(|(h, x, _, _)| key < (h, x)) {
                    best = Some((key.0, key.1, ua, ub));
                }
            }
        }
    }
    best.map(|(_, _, a, b)| (a, b))
}

enum Item {
    Fund(usize),
    Ret(usize, Reach),
}

pub fn build(w: &World, ix: &Index, p: &EvidenceParams) -> FamilyBuild {
    let traces: Vec<Trace> = w.launches.iter().map(|l| backtrace(w, ix, l.creator, l.ord, l.t, &p.trace)).collect();
    let mut items: Vec<(Ms, u64, Item)> = Vec::new();
    for (li, l) in w.launches.iter().enumerate() {
        items.push((l.t, l.ord, Item::Fund(li)));
        let sell = ix.trades_by_launch[li]
            .iter()
            .map(|&i| &w.trades[i as usize])
            .find(|t| t.trader == l.creator && !t.is_buy);
        if let Some(s) = sell {
            for r in forward_reach(w, ix, l.creator, s.ord, s.t, p.ret_window_ms, p.ret_max_hops, p.ret_min_lamports) {
                items.push((r.t, r.ord, Item::Ret(li, r)));
            }
        }
    }
    items.sort_by_key(|x| (x.0, x.1));

    let mut b = Builder { uf: UnionFind::new(w.n_wallets), pair: HashMap::new(), edges: Vec::new(), joins: Vec::new() };
    let mut coll: HashMap<W, Vec<(usize, u64)>> = HashMap::new();
    let mut hits = Vec::new();
    for (t, ord, it) in items {
        match it {
            Item::Fund(li) => {
                let c = w.launches[li].creator;
                for up in &traces[li].ups {
                    let ev = if up.hops == 1 { Ev::E1 } else { Ev::E7 };
                    let sig = w.transfers[*up.path.last().unwrap() as usize].sig;
                    b.add(t, ord, up.wallet, c, ev, sig);
                }
            }
            Item::Ret(li, r) => {
                let c = w.launches[li].creator;
                let sig = w.transfers[*r.path.last().unwrap() as usize].sig;
                if let Some(up) = traces[li].ups.iter().find(|u| u.wallet == r.wallet) {
                    // cycle: funder ... -> burner -> ... -> funder
                    let mut members = path_wallets(w, up, c);
                    for &e in &r.path {
                        let x = w.transfers[e as usize].to;
                        if x != r.wallet {
                            members.push(x);
                        }
                    }
                    for m in members {
                        b.add(t, ord, m, c, Ev::E5, sig);
                    }
                } else {
                    let x = r.wallet;
                    let prev: Vec<(usize, u64)> = coll.get(&x).cloned().unwrap_or_default();
                    for &(lj, _) in &prev {
                        let c2 = w.launches[lj].creator;
                        if lj == li || c2 == c {
                            continue;
                        }
                        if let Some((ua, ub)) = best_common(&traces[li], &traces[lj]) {
                            for m in path_wallets(w, ua, c) {
                                b.add(t, ord, m, c, Ev::E5, sig);
                            }
                            for m in path_wallets(w, ub, c2) {
                                b.add(t, ord, m, c2, Ev::E5, sig);
                            }
                        }
                    }
                    coll.entry(x).or_default().push((li, sig));
                    hits.push((t, x, c));
                    let rc = b.uf.find(c);
                    if b.uf.find(x) != rc {
                        let entries = coll[&x].clone();
                        let mut same: Vec<W> = Vec::new();
                        let mut sigs: Vec<(Ev, u64)> = Vec::new();
                        for (lj, s) in entries {
                            let cr = w.launches[lj].creator;
                            if b.uf.find(cr) == rc {
                                same.push(cr);
                                sigs.push((Ev::E5, s));
                            }
                        }
                        same.sort_unstable();
                        same.dedup();
                        if same.len() >= 2 {
                            b.uf.union(x, c);
                            b.joins.push(Join { t, ord, a: x, b: c, evidence: sigs });
                        }
                    }
                }
            }
        }
    }
    let upstream = traces
        .iter()
        .map(|tr| {
            let mut v: Vec<(W, u32)> = tr.ups.iter().map(|u| (u.wallet, u.hops)).collect();
            v.sort_by_key(|&(x, h)| (h, x));
            v
        })
        .collect();
    FamilyBuild { edges: b.edges, joins: b.joins, upstream, collector_hits: hits }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_rule() {
        assert!(!pair_joinable(&[(Ev::E7, 1)]));
        assert!(!pair_joinable(&[(Ev::E1, 1), (Ev::E7, 2)])); // same group
        assert!(pair_joinable(&[(Ev::E7, 1), (Ev::E5, 2)]));
        assert!(!pair_joinable(&[(Ev::E10, 1), (Ev::E11, 2), (Ev::E12, 3)]));
        assert!(!pair_joinable(&[(Ev::E8, 1), (Ev::E9, 2)])); // no strong
        assert!(pair_joinable(&[(Ev::E1, 1), (Ev::E9, 2)]));
    }
}
