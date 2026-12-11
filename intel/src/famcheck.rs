//! Family quality checks (V3 §9 as described in spec/SOP): giant-component alarm, bridge nodes,
//! negative control, dust invariance, link confidence, false-link review sample.

use std::collections::{HashMap, HashSet};

use crate::evidence::{Ev, Join};
use crate::rng::Rng;
use crate::types::*;
use crate::uf::UnionFind;

pub fn families(n: usize, joins: &[Join], until: Ms) -> (UnionFind, HashMap<W, Vec<W>>) {
    let mut uf = UnionFind::new(n);
    for j in joins.iter().filter(|j| j.t <= until) {
        uf.union(j.a, j.b);
    }
    let mut m: HashMap<W, Vec<W>> = HashMap::new();
    for x in 0..n as W {
        if uf.size_of(x) >= 2 {
            let r = uf.find(x);
            m.entry(r).or_default().push(x);
        }
    }
    (uf, m)
}

#[derive(Clone, Debug)]
pub struct GiantAlarm {
    pub largest: usize,
    pub members_total: usize,
    pub share: f64,
    pub alarm: bool,
}

pub fn giant_alarm(fams: &HashMap<W, Vec<W>>, max_share: f64, max_size: usize) -> GiantAlarm {
    let largest = fams.values().map(|v| v.len()).max().unwrap_or(0);
    let total: usize = fams.values().map(|v| v.len()).sum();
    let share = if total == 0 { 0.0 } else { largest as f64 / total as f64 };
    GiantAlarm { largest, members_total: total, share, alarm: share > max_share || largest > max_size }
}

/// Articulation points of the join graph (wallets whose removal splits a family). Iterative Tarjan.
pub fn bridge_nodes(joins: &[Join], until: Ms) -> Vec<W> {
    let mut adj: HashMap<W, Vec<W>> = HashMap::new();
    for j in joins.iter().filter(|j| j.t <= until) {
        adj.entry(j.a).or_default().push(j.b);
        adj.entry(j.b).or_default().push(j.a);
    }
    let mut nodes: Vec<W> = adj.keys().copied().collect();
    nodes.sort_unstable();
    let mut disc: HashMap<W, u32> = HashMap::new();
    let mut low: HashMap<W, u32> = HashMap::new();
    let mut ap: HashSet<W> = HashSet::new();
    let mut time = 0u32;
    for &root in &nodes {
        if disc.contains_key(&root) {
            continue;
        }
        // stack of (node, parent, next neighbour index)
        let mut st: Vec<(W, Option<W>, usize)> = vec![(root, None, 0)];
        disc.insert(root, time);
        low.insert(root, time);
        time += 1;
        let mut root_children = 0;
        while let Some(top) = st.last_mut() {
            let (u, parent) = (top.0, top.1);
            let nb = &adj[&u];
            if top.2 < nb.len() {
                let v = nb[top.2];
                top.2 += 1;
                if Some(v) == parent {
                    continue;
                }
                if let Some(&dv) = disc.get(&v) {
                    let lu = low[&u].min(dv);
                    low.insert(u, lu);
                } else {
                    disc.insert(v, time);
                    low.insert(v, time);
                    time += 1;
                    if u == root {
                        root_children += 1;
                    }
                    st.push((v, Some(u), 0));
                }
            } else {
                st.pop();
                if let Some(&(p, _, _)) = st.last() {
                    let lp = low[&p].min(low[&u]);
                    low.insert(p, lp);
                    if p != root && low[&u] >= disc[&p] {
                        ap.insert(p);
                    }
                }
            }
        }
        if root_children >= 2 {
            ap.insert(root);
        }
    }
    let mut v: Vec<W> = ap.into_iter().collect();
    v.sort_unstable();
    v
}

/// Negative control: random pairs from a set of wallets that are independent by construction
/// (e.g. CEX-funded fresh wallets on different days). Returns (pairs, pairs in the same family).
pub fn negative_control(uf: &mut UnionFind, pool: &[W], pairs: usize, seed: u64) -> (usize, usize) {
    if pool.len() < 2 {
        return (0, 0);
    }
    let mut rng = Rng::new(seed);
    let mut same = 0;
    for _ in 0..pairs {
        let a = rng.pick(pool);
        let b = rng.pick(pool);
        if a != b && uf.find(a) == uf.find(b) {
            same += 1;
        }
    }
    (pairs, same)
}

/// Canonical hash of a join set (dust-invariance: must be byte-identical with and without dust)
pub fn joins_hash(joins: &[Join]) -> u64 {
    let mut v: Vec<(W, W)> = joins.iter().map(|j| if j.a < j.b { (j.a, j.b) } else { (j.b, j.a) }).collect();
    v.sort_unstable();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (a, b) in v {
        for byte in a.to_le_bytes().into_iter().chain(b.to_le_bytes()) {
            h ^= byte as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// c = 1 − Π(1 − c_e) over the evidence of a join; c_e per type comes from the false-link review.
pub fn link_confidence(evidence: &[(Ev, u64)], c_e: &HashMap<Ev, f64>) -> Option<f64> {
    let mut types: Vec<Ev> = evidence.iter().map(|e| e.0).collect();
    types.sort_unstable();
    types.dedup();
    let mut prod = 1.0;
    for t in types {
        prod *= 1.0 - c_e.get(&t)?;
    }
    Some(1.0 - prod)
}

/// Seeded false-link review sample: ≥ n_edges joins and ≥ n_fams families with their evidence
/// signatures (TSV lines) for the CRITIC to check against raw transactions.
pub fn review_sample(joins: &[Join], fams: &HashMap<W, Vec<W>>, uf: &mut UnionFind, sigs: &dyn Fn(u64) -> String, n_edges: usize, n_fams: usize, seed: u64) -> Vec<String> {
    let mut rng = Rng::new(seed);
    let mut idx: Vec<usize> = (0..joins.len()).collect();
    rng.shuffle(&mut idx);
    let mut out = vec!["kind\tid\ta\tb\tevidence".to_string()];
    for &i in idx.iter().take(n_edges) {
        let j = &joins[i];
        let ev: Vec<String> = j.evidence.iter().map(|(e, s)| format!("{e:?}:{}", sigs(*s))).collect();
        out.push(format!("edge\t{i}\t{}\t{}\t{}", j.a, j.b, ev.join(",")));
    }
    let mut roots: Vec<W> = fams.keys().copied().collect();
    roots.sort_unstable();
    rng.shuffle(&mut roots);
    for r in roots.into_iter().take(n_fams) {
        let mem = &fams[&r];
        let ev: Vec<String> = joins.iter().filter(|j| uf.find(j.a) == r).take(5).flat_map(|j| j.evidence.iter().map(|(e, s)| format!("{e:?}:{}", sigs(*s)))).collect();
        out.push(format!("family\t{r}\t{}\t-\t{}", mem.len(), ev.join(",")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn j(a: W, b: W) -> Join {
        Join { t: 0, ord: 0, a, b, evidence: vec![(Ev::E7, 1), (Ev::E5, 2)] }
    }
    #[test]
    fn articulation_points() {
        // 1-2-3 chain plus triangle 3-4-5: articulation points 2 and 3
        let js = vec![j(1, 2), j(2, 3), j(3, 4), j(4, 5), j(5, 3)];
        assert_eq!(bridge_nodes(&js, 10), vec![2, 3]);
    }
    #[test]
    fn confidence() {
        let mut c = HashMap::new();
        c.insert(Ev::E7, 0.5);
        c.insert(Ev::E5, 0.5);
        assert_eq!(link_confidence(&[(Ev::E7, 1), (Ev::E5, 2)], &c), Some(0.75));
        assert_eq!(link_confidence(&[(Ev::E6, 1)], &c), None);
    }
}
