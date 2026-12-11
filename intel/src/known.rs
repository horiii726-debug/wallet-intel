//! Known-creator watch — Algorithm 1 path B (step T2, 1 Dec 2026; spec §9.3 launch history, §12.3 censored labels).
//!
//! Why: 75 % of the creates in the 30 Nov window came from a fee payer that had created before (reports/intel/alg1/recall.md),
//! and the funding path (path A, noise filter + p_create) caught only 11.6 % of all creates. A wallet that just created a
//! coin is itself the strongest pre-create signal for its NEXT coin.
//!
//! Rule: at every CREATE by wallet `d`, k = number of creates by `d` up to and including this one (as-of, nothing later).
//! The watch opens for `horizon` seconds; P(d creates again within horizon | bucket(k)) comes from a table fitted on
//! EARLIER data only. Labels: y = 1 when the next create of `d` is within the horizon; when the horizon reaches past the
//! end of observation the example is censored (None) and never counted as a negative (spec §12.3).
//! The model learns a pattern (how many creates so far), never an address.

/// upper bounds (inclusive) of the k buckets: 1, 2, 3-4, 5-9, 10+
pub const K_BOUNDS: [u32; 5] = [1, 2, 4, 9, u32::MAX];
pub const K_NAMES: [&str; 5] = ["1", "2", "3-4", "5-9", "10+"];

pub fn bucket(k: u32) -> usize {
    K_BOUNDS.iter().position(|&b| k <= b).unwrap_or(K_BOUNDS.len() - 1)
}

/// capture gaps: (last slot seen, next slot seen) where consecutive creates are more than `min_gap_slots` apart
/// (creates arrive every few seconds; a long silence means the capture was down, not that nobody created)
pub fn gaps(sorted_slots: &[u64], min_gap_slots: u64) -> Vec<(u64, u64)> {
    sorted_slots.windows(2).filter(|w| w[1] - w[0] > min_gap_slots).map(|w| (w[0], w[1])).collect()
}

/// events sorted by slot: (dev id, slot). Returns per event (k as-of, label). The label is None (censored, spec §12.3)
/// when no next create was seen within the horizon AND the horizon is not fully observed: it passes `end_slot` or
/// overlaps a capture gap. An observed next create is a positive even across a gap.
pub fn label(events: &[(u32, u64)], horizon_slots: u64, end_slot: u64, gaps: &[(u64, u64)]) -> Vec<(u32, Option<bool>)> {
    let n_dev = events.iter().map(|e| e.0 as usize + 1).max().unwrap_or(0);
    let mut seen = vec![0u32; n_dev];
    let mut next = vec![None; events.len()];
    let mut last: Vec<Option<usize>> = vec![None; n_dev];
    for (i, &(d, _)) in events.iter().enumerate() {
        if let Some(j) = last[d as usize] {
            next[j] = Some(i);
        }
        last[d as usize] = Some(i);
    }
    events
        .iter()
        .enumerate()
        .map(|(i, &(d, s))| {
            seen[d as usize] += 1;
            let y = match next[i].map(|j| events[j].1) {
                Some(ns) if ns <= end_slot && ns - s <= horizon_slots => Some(true),
                _ if s + horizon_slots > end_slot => None,
                _ if gaps.iter().any(|&(a, b)| a < s + horizon_slots && b > s) => None,
                _ => Some(false),
            };
            (seen[d as usize], y)
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub horizon_s: u64,
    /// smoothed rate per k bucket: (pos + 1) / (n + 2)
    pub p: [f64; 5],
    pub n: [u64; 5],
}

impl Table {
    pub fn fit(lab: &[(u32, Option<bool>)], horizon_s: u64) -> Table {
        let (mut pos, mut n) = ([0u64; 5], [0u64; 5]);
        for &(k, y) in lab {
            if let Some(y) = y {
                let b = bucket(k);
                n[b] += 1;
                pos[b] += y as u64;
            }
        }
        let mut p = [0.0; 5];
        for b in 0..5 {
            p[b] = (pos[b] as f64 + 1.0) / (n[b] as f64 + 2.0);
        }
        Table { horizon_s, p, n }
    }

    pub fn p(&self, k: u32) -> f64 {
        self.p[bucket(k)]
    }

    pub fn to_tsv(&self) -> String {
        let mut s = format!("horizon_s\t{}\nk_bucket\tp\tn\n", self.horizon_s);
        for b in 0..5 {
            s.push_str(&format!("{}\t{:.6}\t{}\n", K_NAMES[b], self.p[b], self.n[b]));
        }
        s
    }

    pub fn parse(txt: &str) -> Option<Table> {
        let mut l = txt.lines();
        let horizon_s = l.next()?.strip_prefix("horizon_s\t")?.trim().parse().ok()?;
        l.next()?;
        let (mut p, mut n) = ([0.0; 5], [0u64; 5]);
        for b in 0..5 {
            let f: Vec<&str> = l.next()?.split('\t').collect();
            if f.first() != Some(&K_NAMES[b]) {
                return None;
            }
            p[b] = f.get(1)?.parse().ok()?;
            n[b] = f.get(2)?.parse().ok()?;
        }
        Some(Table { horizon_s, p, n })
    }

    /// data/intel/models/known_CURRENT.tsv (written by `knowneval` only when the held-out test passed)
    pub fn load_current() -> Option<Table> {
        Table::parse(&std::fs::read_to_string("data/intel/models/known_CURRENT.tsv").ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets() {
        assert_eq!([1, 2, 3, 4, 5, 9, 10, 500].map(bucket), [0, 1, 2, 2, 3, 3, 4, 4]);
    }

    #[test]
    fn labels_are_as_of_and_censored() {
        // dev 0 creates at 0, 5, 100; dev 1 at 10; horizon 10, end 104
        let ev = [(0, 0), (0, 5), (1, 10), (0, 100)];
        let l = label(&ev, 10, 104, &[]);
        assert_eq!(l[0], (1, Some(true))); // next at 5, within 10
        assert_eq!(l[1], (2, Some(false))); // next at 100, too late, horizon fully observed
        assert_eq!(l[2], (1, Some(false))); // never again, 10 + 10 <= 104
        assert_eq!(l[3], (3, None)); // 100 + 10 > 104: censored, not a negative
    }

    #[test]
    fn next_create_after_the_end_is_not_seen() {
        // the next create exists in the data but after end_slot (training cut): must not leak as a positive
        let l = label(&[(0, 0), (0, 8)], 10, 5, &[]);
        assert_eq!(l[0], (1, None));
    }

    #[test]
    fn capture_gap_censors_negatives_only() {
        // capture down between slot 12 and 30
        let g = gaps(&[0, 5, 10, 12, 30, 31], 10);
        assert_eq!(g, vec![(12, 30)]);
        // dev 0: 0 -> 5 positive (seen across nothing); its 2nd create at 5: horizon 5..15 overlaps the gap -> censored
        // dev 1 at 10: horizon 10..20 overlaps the gap -> censored; dev 2 at 31: 31..41 fully observed -> negative
        let l = label(&[(0, 0), (0, 5), (1, 10), (2, 31)], 10, 100, &g);
        assert_eq!(l, vec![(1, Some(true)), (2, None), (1, None), (1, Some(false))]);
    }

    #[test]
    fn fit_and_roundtrip() {
        let lab = [(1, Some(true)), (1, Some(false)), (1, None), (7, Some(true))];
        let t = Table::fit(&lab, 3600);
        assert_eq!(t.n, [2, 0, 0, 1, 0]);
        assert!((t.p[0] - 0.5).abs() < 1e-12);
        assert!((t.p[3] - 2.0 / 3.0).abs() < 1e-12);
        assert!((t.p[1] - 0.5).abs() < 1e-12); // empty bucket -> 1/2
        let back = Table::parse(&t.to_tsv()).unwrap();
        assert_eq!(back.n, t.n);
        assert!(back.p.iter().zip(&t.p).all(|(a, b)| (a - b).abs() < 1e-6));
        assert!(Table::parse("junk").is_none());
    }
}
