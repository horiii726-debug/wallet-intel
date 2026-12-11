//! SOP Step 3 kill test: do repeat funders convert fresh wallets into creators above base rate?

use std::collections::{HashMap, HashSet};

use crate::features::{BaseEvent, EventRow};
use crate::stats::{self, wilson, Z95};
use crate::types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// wallet-level direct funder (SOP default)
    Direct,
    /// any ordinary upstream wallet within the trace (pre-registered alternative: E7 multi-hop)
    Upstream,
}

#[derive(Clone, Debug)]
pub struct Kill {
    pub mode: Mode,
    pub h_ms: Ms,
    pub n_repeat: usize,
    pub base_n: usize,
    pub base_k: usize,
    pub rep_n: usize,
    pub rep_k: usize,
    pub base_ub: f64,
    pub rep_lb: f64,
    pub per_day: Vec<usize>,
    pub median_per_day: f64,
    pub lead_median_s: Option<f64>,
    pub pass_a: bool,
    pub pass_b: bool,
    pub pass_c: bool,
}

fn funders(b: &BaseEvent, r: &EventRow, mode: Mode) -> Vec<W> {
    match mode {
        Mode::Direct => {
            if b.funder_ordinary {
                vec![b.funder]
            } else {
                vec![]
            }
        }
        Mode::Upstream => r.ups.iter().map(|u| u.0).collect(),
    }
}

/// earlier half [t0, t_split) finds repeat funders; later half [t_split, t1) tests them.
pub fn run(base: &[BaseEvent], rows: &[EventRow], t0: Ms, t_split: Ms, t1: Ms, h: Ms, mode: Mode, min_per_day: f64, min_lead_s: f64) -> Kill {
    let mut credit: HashMap<W, HashSet<W>> = HashMap::new();
    for r in rows {
        let b = &base[r.base];
        if b.t < t0 || b.t >= t_split || !b.y(h) || b.t_create.is_none_or(|tc| tc >= t_split) {
            continue;
        }
        for f in funders(b, r, mode) {
            credit.entry(f).or_default().insert(b.recipient);
        }
    }
    let repeat: HashSet<W> = credit.iter().filter(|(_, v)| v.len() >= 2).map(|(k, _)| *k).collect();
    let days = ((t1 - t_split) / DAY).max(1) as usize;
    let mut per_day = vec![0usize; days];
    let (mut base_n, mut base_k, mut rep_n, mut rep_k) = (0, 0, 0, 0);
    let mut leads = Vec::new();
    for r in rows {
        let b = &base[r.base];
        if b.t < t_split || b.t >= t1 || b.t + h > t1 {
            continue;
        }
        let y = b.y(h);
        base_n += 1;
        base_k += y as usize;
        if funders(b, r, mode).iter().any(|f| repeat.contains(f)) {
            rep_n += 1;
            if y {
                rep_k += 1;
                let tc = b.t_create.unwrap();
                let d = ((tc - t_split) / DAY) as usize;
                if d < days {
                    per_day[d] += 1;
                }
                leads.push((tc - b.t) as f64 / 1000.0);
            }
        }
    }
    let base_ub = wilson(base_k as f64, base_n as f64, Z95).1;
    let rep_lb = wilson(rep_k as f64, rep_n as f64, Z95).0;
    let pdf: Vec<f64> = per_day.iter().map(|&x| x as f64).collect();
    let median_per_day = stats::median(&pdf).unwrap_or(0.0);
    let lead_median_s = stats::median(&leads);
    Kill {
        mode,
        h_ms: h,
        n_repeat: repeat.len(),
        base_n,
        base_k,
        rep_n,
        rep_k,
        base_ub,
        rep_lb,
        per_day,
        median_per_day,
        lead_median_s,
        pass_a: median_per_day >= min_per_day,
        pass_b: rep_n > 0 && rep_lb > base_ub,
        pass_c: lead_median_s.is_some_and(|l| l >= min_lead_s),
    }
}

/// choose H on the earlier half only (split it in two); max (rep_lb − base_ub), ties → smaller H
pub fn choose_h(base: &[BaseEvent], rows: &[EventRow], t0: Ms, t_split: Ms, cands: &[Ms], mode: Mode) -> Ms {
    let mid = t0 + (t_split - t0) / 2;
    let mut best = (f64::NEG_INFINITY, cands[0]);
    for &h in cands {
        let k = run(base, rows, t0, mid, t_split, h, mode, 0.0, 0.0);
        let m = k.rep_lb - k.base_ub;
        if m > best.0 + 1e-12 {
            best = (m, h);
        }
    }
    best.1
}
