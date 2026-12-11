//! Rules v1 for wallet roles (spec §5), as-of time `t`, ORDINARY wallets in a family only.

use std::collections::{HashMap, HashSet};

use crate::evidence::{Ev, FamilyBuild};
use crate::graph::Index;
use crate::types::*;
use crate::uf::UnionFind;

#[derive(Clone, Copy, Debug)]
pub struct RoleParams {
    pub main_min_creators: usize,
    pub relay_max_in: usize,
    pub relay_max_out: usize,
    pub relay_max_gap_ms: Ms,
    pub relay_min_ratio: f64,
    pub burner_max_age_ms: Ms,
    pub burner_max_prior_acts: usize,
    pub collector_min_burners: usize,
}

#[derive(Clone, Debug)]
pub struct Roles {
    pub main: Vec<bool>,
    pub relay: Vec<bool>,
    pub burner: Vec<bool>,
    pub collector: Vec<bool>,
    pub in_family: Vec<bool>,
}

pub fn assign(w: &World, ix: &Index, fb: &FamilyBuild, t: Ms, rp: &RoleParams) -> Roles {
    let n = w.n_wallets;
    let mut uf = UnionFind::new(n);
    for j in fb.joins.iter().filter(|j| j.t <= t) {
        uf.union(j.a, j.b);
    }
    let in_family: Vec<bool> = (0..n as W).map(|x| uf.size_of(x) >= 2).collect();

    let mut down: HashMap<W, HashSet<W>> = HashMap::new();
    for e in fb.edges.iter().filter(|e| e.t <= t && matches!(e.ev, Ev::E1 | Ev::E7)) {
        down.entry(e.a).or_default().insert(e.b);
    }
    let mut main = vec![false; n];
    for (u, s) in &down {
        if s.len() >= rp.main_min_creators && in_family[*u as usize] {
            main[*u as usize] = true;
        }
    }

    let mut relay = vec![false; n];
    for x in 0..n {
        if !in_family[x] || main[x] {
            continue;
        }
        let ins: Vec<&Transfer> = ix.inc[x].iter().map(|&e| &w.transfers[e as usize]).filter(|tf| tf.t <= t).collect();
        let outs: Vec<&Transfer> = ix.out[x].iter().map(|&e| &w.transfers[e as usize]).filter(|tf| tf.t <= t).collect();
        if ins.is_empty() || outs.is_empty() || ins.len() > rp.relay_max_in || outs.len() > rp.relay_max_out {
            continue;
        }
        relay[x] = ins.iter().any(|a| {
            outs.iter().any(|b| b.ord > a.ord && b.t - a.t <= rp.relay_max_gap_ms && b.lamports as f64 >= rp.relay_min_ratio * a.lamports as f64)
        });
    }

    let mut burner = vec![false; n];
    for l in w.launches.iter().filter(|l| l.t <= t) {
        let c = l.creator as usize;
        if !in_family[c] {
            continue;
        }
        let fresh = l.t - ix.first_seen_t[c] <= rp.burner_max_age_ms && ix.prior_acts(l.creator, l.ord) <= rp.burner_max_prior_acts;
        let funded = ix.inc[c].iter().any(|&e| w.transfers[e as usize].ord < l.ord);
        if fresh && funded {
            burner[c] = true;
        }
    }

    let mut coll: HashMap<W, HashSet<W>> = HashMap::new();
    for &(ht, x, b) in fb.collector_hits.iter().filter(|h| h.0 <= t) {
        let _ = ht;
        coll.entry(x).or_default().insert(b);
    }
    let mut collector = vec![false; n];
    for (x, s) in &coll {
        if s.len() >= rp.collector_min_burners && in_family[*x as usize] {
            collector[*x as usize] = true;
        }
    }
    Roles { main, relay, burner, collector, in_family }
}
