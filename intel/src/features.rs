//! As-of pipeline: eligible funding events, family state swept in time order, features,
//! baselines (Kaplan–Meier, Markov), launch verdicts and exit budget.
//! One implementation; the truncation test runs this same code on a physically truncated world.

use std::collections::HashSet;

use crate::evidence::{self, EvidenceParams, FamilyBuild};
use crate::graph::{backtrace, Index};
use crate::markov::{self, Counts, CREATE, EXPIRED, FORWARDED, FUNDED, IDLE, PUMP};
use crate::outcome::{dev_sell, outcome, DevSell, Label, Outcome, OutcomeParams};
use crate::qualify::{qualified, FamilyFacts, Status};
use crate::reputation::{verdict, Verdict};
use crate::stats::{self, wilson, Z95};
use crate::survival;
use crate::types::*;
use crate::uf::UnionFind;

pub const N_FEAT: usize = 15;
pub const FEATURE_NAMES: [&str; N_FEAT] = [
    "rep_create_shrunk",
    "rep_create_wilson_lb",
    "ln1p_n_eff_fundings",
    "rep_good_wilson_lb",
    "rep_rug_wilson_lb",
    "ln1p_n_eff_launches",
    "ln_amount_vs_family_median",
    "relay_path_len",
    "recipient_prior_tx",
    "hour_sin",
    "hour_cos",
    "knn_cosine_past_burners",
    "markov_p_create",
    "ln1p_recipient_capital_sol",
    "ln1p_funder_prior_fresh_fundings",
];

#[derive(Clone, Debug)]
pub struct Params {
    pub warmup_end: Ms,
    pub min_fund_lamports: u64,
    pub fresh_max_age_ms: Ms,
    pub fresh_max_prior_acts: usize,
    pub ev: EvidenceParams,
    pub outcome: OutcomeParams,
    pub h_ms: Ms,
    pub half_life_ms: f64,
    pub shrink_a: f64,
    pub p0_create: f64,
    pub p0_good: f64,
    pub p0_rug: f64,
    pub base_good_ub: f64,
    pub base_rug_ub: f64,
    pub n_min: f64,
    pub markov_alpha: f64,
    pub idle_gap_ms: Ms,
    pub exit_margin_ms: f64,
    pub sell_land_ms: f64,
    pub coverage_ok: bool,
}

/// A material first funding of a fresh ORDINARY wallet. Labels live here, never in features.
#[derive(Clone, Debug)]
pub struct BaseEvent {
    pub ord: u64,
    pub t: Ms,
    pub funder: W,
    pub recipient: W,
    pub lamports: u64,
    pub funder_ordinary: bool,
    pub prior_acts: usize,
    /// label: first CREATE by the recipient after the funding
    pub t_create: Option<Ms>,
    /// label available: t + H ≤ end of observation
    pub closed: bool,
    /// observed state path within H (used only once closed as-of)
    pub path: Vec<u8>,
}

impl BaseEvent {
    pub fn y(&self, h: Ms) -> bool {
        self.t_create.is_some_and(|tc| tc.saturating_sub(self.t) <= h)
    }
}

#[derive(Clone, Debug)]
pub struct EventRow {
    pub base: usize,
    pub ord: u64,
    pub status: Status,
    pub reason: &'static str,
    pub match_wallet: Option<W>,
    pub path_len: u32,
    pub ups: Vec<(W, u32)>,
    pub feats: [f64; N_FEAT],
    pub km_p: f64,
    pub markov_p: f64,
}

impl EventRow {
    pub fn qualified(&self) -> bool {
        self.status == Status::Qualified
    }
}

#[derive(Clone, Debug)]
pub struct LaunchRow {
    pub verdict: Verdict,
    /// decayed shrunk family good-rate at CREATE (half-life measurement)
    pub good_shrunk: Option<f64>,
    pub qualified: bool,
    pub match_wallet: Option<W>,
    pub exit_budget_ms: Option<f64>,
    pub feasible: Option<bool>,
}

pub struct Pipeline {
    pub ix: Index,
    pub fb: FamilyBuild,
    pub outcomes: Vec<Outcome>,
    pub devs: Vec<DevSell>,
    pub base: Vec<BaseEvent>,
    pub rows: Vec<EventRow>,
    pub lrows: Vec<LaunchRow>,
}

fn state_path(w: &World, ix: &Index, r: W, ord0: u64, t0: Ms, p: &Params) -> Vec<u8> {
    let t_hi = t0 + p.h_ms;
    let mut acts: Vec<(u64, Ms, u8)> = Vec::new();
    for &e in &ix.out[r as usize] {
        let tf = &w.transfers[e as usize];
        if tf.ord > ord0 && tf.t <= t_hi && tf.lamports >= p.min_fund_lamports {
            acts.push((tf.ord, tf.t, FORWARDED));
        }
    }
    for &i in &ix.trades_by_trader[r as usize] {
        let x = &w.trades[i as usize];
        if x.ord > ord0 && x.t <= t_hi {
            acts.push((x.ord, x.t, PUMP));
        }
    }
    for &l in &ix.launches_by_creator[r as usize] {
        let x = &w.launches[l as usize];
        if x.ord > ord0 && x.t <= t_hi {
            acts.push((x.ord, x.t, CREATE));
        }
    }
    acts.sort_unstable();
    let mut path = vec![FUNDED];
    let mut last_t = t0;
    for (_, t, s) in acts {
        if t - last_t > p.idle_gap_ms && *path.last().unwrap() != IDLE {
            path.push(IDLE);
        }
        if s == CREATE {
            path.push(CREATE);
            return path;
        }
        if *path.last().unwrap() != s {
            path.push(s);
        }
        last_t = t;
    }
    path.push(EXPIRED);
    path
}

pub fn eligible_events(w: &World, ix: &Index, p: &Params) -> Vec<BaseEvent> {
    let mut out = Vec::new();
    for r in 0..w.n_wallets {
        if w.class[r] != Class::Ordinary {
            continue;
        }
        let Some(e) = ix.inc[r].iter().copied().find(|&e| w.transfers[e as usize].lamports >= p.min_fund_lamports) else {
            continue;
        };
        let tf = &w.transfers[e as usize];
        let fs = ix.first_seen_t[r];
        if tf.t < p.warmup_end || fs < p.warmup_end || tf.t - fs > p.fresh_max_age_ms {
            continue; // warm-up wallets are never fresh (spec §1A)
        }
        let prior = ix.prior_acts(r as W, tf.ord);
        if prior > p.fresh_max_prior_acts {
            continue;
        }
        let t_create = ix.launches_by_creator[r]
            .iter()
            .map(|&l| &w.launches[l as usize])
            .find(|l| l.ord > tf.ord)
            .map(|l| l.t);
        out.push(BaseEvent {
            ord: tf.ord,
            t: tf.t,
            funder: tf.from,
            recipient: r as W,
            lamports: tf.lamports,
            funder_ordinary: w.class[tf.from as usize] == Class::Ordinary,
            prior_acts: prior,
            t_create,
            closed: tf.t + p.h_ms <= w.t_end,
            path: state_path(w, ix, r as W, tf.ord, tf.t, p),
        });
    }
    out.sort_by_key(|b| b.ord);
    out
}

pub fn launch_outcomes(w: &World, ix: &Index, p: &OutcomeParams) -> (Vec<Outcome>, Vec<DevSell>) {
    let mut os = Vec::with_capacity(w.launches.len());
    let mut ds = Vec::with_capacity(w.launches.len());
    for (li, l) in w.launches.iter().enumerate() {
        let trs: Vec<&Trade> = ix.trades_by_launch[li].iter().map(|&i| &w.trades[i as usize]).collect();
        os.push(outcome(l.t, &trs, w.t_end, p));
        ds.push(dev_sell(l.t, &trs, l.creator, p.horizon_ms, p.material_sell_frac));
    }
    (os, ds)
}

#[derive(Clone, Copy, Debug)]
pub struct BaseRates {
    pub p_create: f64,
    pub n_events: usize,
    pub p_good: f64,
    pub good_ub: f64,
    pub p_rug: f64,
    pub rug_ub: f64,
    pub n_launches: usize,
}

/// Base rates on a training window only (labels must close inside the window).
pub fn base_rates(w: &World, p: &Params, t0: Ms, t1: Ms) -> BaseRates {
    let ix = Index::build(w);
    let (os, _) = launch_outcomes(w, &ix, &p.outcome);
    let (mut n, mut g, mut r) = (0usize, 0usize, 0usize);
    for (l, o) in w.launches.iter().zip(&os) {
        if l.t >= t0 && o.close_t <= t1 && !o.censored && o.label != Label::Unknown {
            n += 1;
            g += o.good as usize;
            r += o.rug as usize;
        }
    }
    let ev = eligible_events(w, &ix, p);
    let (mut ne, mut ke) = (0usize, 0usize);
    for b in ev.iter().filter(|b| b.t >= t0 && b.t + p.h_ms <= t1) {
        ne += 1;
        ke += b.y(p.h_ms) as usize;
    }
    let f = |k: usize, n: usize| if n == 0 { 0.0 } else { k as f64 / n as f64 };
    BaseRates {
        p_create: f(ke, ne),
        n_events: ne,
        p_good: f(g, n),
        good_ub: wilson(g as f64, n as f64, Z95).1,
        p_rug: f(r, n),
        rug_ub: wilson(r as f64, n as f64, Z95).1,
        n_launches: n,
    }
}

struct FamState {
    uf: UnionFind,
    launches: Vec<Vec<u32>>,
    events: Vec<Vec<u32>>,
}

impl FamState {
    fn union(&mut self, a: W, b: W) {
        if let Some((root, child)) = self.uf.union(a, b) {
            let l = std::mem::take(&mut self.launches[child as usize]);
            self.launches[root as usize].extend(l);
            let e = std::mem::take(&mut self.events[child as usize]);
            self.events[root as usize].extend(e);
        }
    }
}

#[derive(Default)]
struct FamStats {
    n_l: f64,
    k_good: f64,
    k_rug: f64,
    n_c: f64,
    k_c: f64,
    burner_vecs: Vec<[f64; 4]>,
    burner_amts: Vec<f64>,
    counts: Counts,
    km: Vec<(f64, bool)>,
    first_mat_ms: Vec<f64>,
    n_closed: usize,
}

struct Ctx<'a> {
    p: &'a Params,
    outcomes: &'a [Outcome],
    devs: &'a [DevSell],
    base: &'a [BaseEvent],
}

fn event_vec(b: &BaseEvent) -> [f64; 4] {
    let amount = b.lamports as f64 / LAMPORTS_PER_SOL as f64;
    let ang = 2.0 * std::f64::consts::PI * ((b.t % DAY) as f64 / DAY as f64);
    [amount.ln(), (b.prior_acts as f64).ln_1p(), ang.sin(), ang.cos()]
}

fn facts_for(fs: &mut FamState, ctx: &Ctx, root: W, t: Ms) -> FamilyFacts {
    let members = fs.uf.size_of(root);
    let n_closed = fs.launches[root as usize]
        .iter()
        .filter(|&&l| {
            let o = &ctx.outcomes[l as usize];
            o.close_t <= t && !o.censored && o.label != Label::Unknown
        })
        .count();
    FamilyFacts {
        members,
        strong_join: members >= 2,
        n_closed_labeled: n_closed,
        evidence_complete: true,
        coverage_ok: ctx.p.coverage_ok,
        creator_verified: true,
    }
}

fn stats_for(fs: &FamState, ctx: &Ctx, root: W, t: Ms) -> FamStats {
    let p = ctx.p;
    let mut s = FamStats::default();
    for &l in &fs.launches[root as usize] {
        let o = &ctx.outcomes[l as usize];
        if o.close_t > t || o.censored || o.label == Label::Unknown {
            continue;
        }
        let wgt = stats::decay_weight((t - o.close_t) as f64, p.half_life_ms);
        s.n_closed += 1;
        s.n_l += wgt;
        if o.good {
            s.k_good += wgt;
        }
        if o.rug {
            s.k_rug += wgt;
        }
        if let Some(m) = ctx.devs[l as usize].t_first_material {
            s.first_mat_ms.push(m as f64);
        }
    }
    let h = p.h_ms;
    for &e in &fs.events[root as usize] {
        let b = &ctx.base[e as usize];
        let el = t.saturating_sub(b.t);
        match b.t_create.filter(|&tc| tc <= t).map(|tc| tc - b.t) {
            Some(te) if te <= h => s.km.push((te as f64, true)),
            _ => s.km.push((el.min(h) as f64, false)),
        }
        if b.t + h <= t {
            let wgt = stats::decay_weight((t - (b.t + h)) as f64, p.half_life_ms);
            s.n_c += wgt;
            s.counts.add_path(&b.path);
            if b.y(h) {
                s.k_c += wgt;
                s.burner_vecs.push(event_vec(b));
                s.burner_amts.push(b.lamports as f64 / LAMPORTS_PER_SOL as f64);
            }
        }
    }
    s
}

/// first upstream wallet whose family is QUALIFIED as-of t; else first multi-member family
fn lookup(fs: &mut FamState, ctx: &Ctx, ups: &[(W, u32)], t: Ms) -> (Option<(W, W, u32)>, Status, &'static str) {
    let mut fallback: Option<((W, W, u32), Status, &'static str)> = None;
    for &(u, h) in ups {
        let root = fs.uf.find(u);
        let facts = facts_for(fs, ctx, root, t);
        let (st, why) = qualified(&facts, ctx.p.n_min);
        if st == Status::Qualified {
            return (Some((root, u, h)), st, why);
        }
        if fallback.is_none() && facts.members >= 2 {
            fallback = Some(((root, u, h), st, why));
        }
    }
    match fallback {
        Some((f, st, why)) => (Some(f), st, why),
        None => (None, Status::Watch, "no_upstream_family"),
    }
}

fn build_feats(b: &BaseEvent, s: &FamStats, hops: u32, funder_prior: u32, cap_sol: f64, p: &Params) -> ([f64; N_FEAT], f64, f64) {
    let amount = b.lamports as f64 / LAMPORTS_PER_SOL as f64;
    let me = event_vec(b);
    let rc_sh = stats::shrunk_rate(s.k_c, s.n_c, p.shrink_a, p.p0_create);
    let rc_lb = wilson(s.k_c, s.n_c, Z95).0;
    let g_lb = wilson(s.k_good, s.n_l, Z95).0;
    let r_lb = wilson(s.k_rug, s.n_l, Z95).0;
    let amt = stats::median(&s.burner_amts).map_or(0.0, |m| (amount / m).ln());
    let knn = s.burner_vecs.iter().map(|v| stats::cosine(&me, v)).fold(f64::NEG_INFINITY, f64::max);
    let knn = if knn.is_finite() { knn } else { 0.0 };
    let mk = markov::p_create(&s.counts, p.markov_alpha);
    let km_p = if s.km.len() >= 3 {
        1.0 - survival::surv_at(&survival::kaplan_meier(&s.km), p.h_ms as f64)
    } else {
        p.p0_create
    };
    let f = [
        rc_sh,
        rc_lb,
        s.n_c.ln_1p(),
        g_lb,
        r_lb,
        s.n_l.ln_1p(),
        amt,
        hops as f64,
        b.prior_acts as f64,
        me[2],
        me[3],
        knn,
        mk,
        cap_sol.ln_1p(),
        (funder_prior as f64).ln_1p(),
    ];
    (f, km_p, mk)
}

/// `only`: compute rows only for these funding ords (others still enter the as-of state).
pub fn run(w: &World, p: &Params, only: Option<&HashSet<u64>>) -> Pipeline {
    let ix = Index::build(w);
    let fb = evidence::build(w, &ix, &p.ev);
    let (outcomes, devs) = launch_outcomes(w, &ix, &p.outcome);
    let base = eligible_events(w, &ix, p);

    // timeline: (t, kind, ord, idx); kinds: 0 join, 1 launch query, 2 launch attach, 3 event query, 4 event attach
    let mut tl: Vec<(Ms, u8, u64, usize)> = Vec::new();
    for (j, jn) in fb.joins.iter().enumerate() {
        tl.push((jn.t, 0, jn.ord, j));
    }
    for (l, la) in w.launches.iter().enumerate() {
        tl.push((la.t, 1, la.ord, l));
        tl.push((la.t, 2, la.ord, l));
    }
    for (e, b) in base.iter().enumerate() {
        tl.push((b.t, 3, b.ord, e));
        tl.push((b.t, 4, b.ord, e));
    }
    tl.sort_unstable();

    let n = w.n_wallets;
    let mut fs = FamState { uf: UnionFind::new(n), launches: vec![Vec::new(); n], events: vec![Vec::new(); n] };
    let mut funder_cnt = vec![0u32; n];
    let mut rows = Vec::new();
    let mut lrows = vec![LaunchRow { verdict: Verdict::Unknown, good_shrunk: None, qualified: false, match_wallet: None, exit_budget_ms: None, feasible: None }; w.launches.len()];
    let ctx = Ctx { p, outcomes: &outcomes, devs: &devs, base: &base };

    for &(t, kind, _, i) in &tl {
        match kind {
            0 => fs.union(fb.joins[i].a, fb.joins[i].b),
            1 => {
                let (fam, st, _) = lookup(&mut fs, &ctx, &fb.upstream[i], t);
                let Some((root, u, _)) = fam else { continue };
                let s = stats_for(&fs, &ctx, root, t);
                let q = st == Status::Qualified;
                let v = if q {
                    verdict(s.n_closed, s.n_l, s.k_good, s.k_rug, p.n_min, p.base_good_ub, p.base_rug_ub)
                } else if s.n_closed == 0 {
                    Verdict::Unknown
                } else {
                    Verdict::TooFew
                };
                let budget = stats::quantile(&s.first_mat_ms, 0.10).map(|q10| q10 - p.exit_margin_ms);
                lrows[i] = LaunchRow {
                    verdict: v,
                    good_shrunk: Some(stats::shrunk_rate(s.k_good, s.n_l, p.shrink_a, p.p0_good)),
                    qualified: q,
                    match_wallet: Some(u),
                    exit_budget_ms: budget,
                    feasible: budget.map(|b| b > p.outcome.entry_delay_ms as f64 + p.sell_land_ms),
                };
            }
            2 => {
                let c = w.launches[i].creator;
                let r = fs.uf.find(c);
                fs.launches[r as usize].push(i as u32);
            }
            3 => {
                let b = &base[i];
                if let Some(set) = only {
                    if !set.contains(&b.ord) {
                        continue;
                    }
                }
                let tr = backtrace(w, &ix, b.recipient, b.ord + 1, b.t, &p.ev.trace);
                let mut ups: Vec<(W, u32)> = tr.ups.iter().map(|u| (u.wallet, u.hops)).collect();
                ups.sort_by_key(|&(x, h)| (h, x));
                let (fam, st, why) = lookup(&mut fs, &ctx, &ups, b.t);
                let empty = FamStats::default();
                let s = fam.map(|(root, _, _)| stats_for(&fs, &ctx, root, b.t));
                let hops = fam.map_or(0, |f| f.2);
                let cap: u64 = ix.inc[b.recipient as usize]
                    .iter()
                    .map(|&e| &w.transfers[e as usize])
                    .take_while(|tf| tf.ord <= b.ord)
                    .map(|tf| tf.lamports)
                    .sum();
                let (feats, km_p, markov_p) = build_feats(
                    b,
                    s.as_ref().unwrap_or(&empty),
                    hops,
                    funder_cnt[b.funder as usize],
                    cap as f64 / LAMPORTS_PER_SOL as f64,
                    p,
                );
                rows.push(EventRow { base: i, ord: b.ord, status: st, reason: why, match_wallet: fam.map(|f| f.1), path_len: hops, ups, feats, km_p, markov_p });
            }
            _ => {
                let b = &base[i];
                funder_cnt[b.funder as usize] += 1;
                if b.funder_ordinary {
                    let r = fs.uf.find(b.funder);
                    fs.events[r as usize].push(i as u32);
                }
            }
        }
    }
    Pipeline { ix, fb, outcomes, devs, base, rows, lrows }
}

/// Family table as-of `t` (Step 9 intel rows, Step 10 snapshots). Uses the same facts, qualification,
/// stats and verdict functions as `run` (one implementation). Union of attached items does not
/// depend on attach order, so attaching after the unions gives the same lists as the sweep.
#[derive(Clone, Debug)]
pub struct FamilyAt {
    pub root: W,
    pub members: Vec<W>,
    pub status: Status,
    pub reason: &'static str,
    pub verdict: Verdict,
    pub n_closed: usize,
    pub good_lb: f64,
    pub rug_lb: f64,
    pub exit_budget_ms: Option<f64>,
    pub launches: Vec<u32>,
    pub evidence: Vec<(evidence::Ev, u64)>,
}

pub fn families_at(w: &World, pl: &Pipeline, p: &Params, t: Ms) -> Vec<FamilyAt> {
    let n = w.n_wallets;
    let mut fs = FamState { uf: UnionFind::new(n), launches: vec![Vec::new(); n], events: vec![Vec::new(); n] };
    for j in pl.fb.joins.iter().filter(|j| j.t <= t) {
        fs.union(j.a, j.b);
    }
    for (i, l) in w.launches.iter().enumerate().filter(|(_, l)| l.t <= t) {
        let r = fs.uf.find(l.creator);
        fs.launches[r as usize].push(i as u32);
    }
    for (i, b) in pl.base.iter().enumerate().filter(|(_, b)| b.t <= t && b.funder_ordinary) {
        let r = fs.uf.find(b.funder);
        fs.events[r as usize].push(i as u32);
    }
    let mut members: std::collections::BTreeMap<W, Vec<W>> = std::collections::BTreeMap::new();
    for x in 0..n as W {
        if fs.uf.size_of(x) >= 2 {
            let r = fs.uf.find(x);
            members.entry(r).or_default().push(x);
        }
    }
    let mut ev: std::collections::HashMap<W, Vec<(evidence::Ev, u64)>> = std::collections::HashMap::new();
    for j in pl.fb.joins.iter().filter(|j| j.t <= t) {
        let r = fs.uf.find(j.a);
        ev.entry(r).or_default().extend(j.evidence.iter().copied());
    }
    let ctx = Ctx { p, outcomes: &pl.outcomes, devs: &pl.devs, base: &pl.base };
    let mut out = Vec::new();
    for (root, mem) in members {
        let facts = facts_for(&mut fs, &ctx, root, t);
        let (status, reason) = qualified(&facts, p.n_min);
        let s = stats_for(&fs, &ctx, root, t);
        let v = if status == Status::Qualified { verdict(s.n_closed, s.n_l, s.k_good, s.k_rug, p.n_min, p.base_good_ub, p.base_rug_ub) } else { Verdict::TooFew };
        out.push(FamilyAt {
            root,
            members: mem,
            status,
            reason,
            verdict: v,
            n_closed: s.n_closed,
            good_lb: wilson(s.k_good, s.n_l, Z95).0,
            rug_lb: wilson(s.k_rug, s.n_l, Z95).0,
            exit_budget_ms: stats::quantile(&s.first_mat_ms, 0.10).map(|q| q - p.exit_margin_ms),
            launches: fs.launches[root as usize].clone(),
            evidence: ev.remove(&root).unwrap_or_default(),
        });
    }
    out
}

/// Truncation test (SOP A6): recompute rows for `ords` on the world cut at each event time.
/// Returns (checked, mismatches).
pub fn truncation_check(w: &World, p: &Params, full: &Pipeline, ords: &[u64]) -> (usize, usize) {
    let (mut checked, mut bad) = (0, 0);
    for &o in ords {
        let Some(r) = full.rows.iter().find(|r| r.ord == o) else { continue };
        let t = full.base[r.base].t;
        let wt = w.truncate(t);
        let set: HashSet<u64> = [o].into_iter().collect();
        let pt = run(&wt, p, Some(&set));
        checked += 1;
        let same = pt.rows.first().is_some_and(|x| {
            x.ord == o
                && x.status == r.status
                && x.km_p.to_bits() == r.km_p.to_bits()
                && x.markov_p.to_bits() == r.markov_p.to_bits()
                && x.feats.iter().zip(&r.feats).all(|(a, b)| a.to_bits() == b.to_bits())
        });
        if !same {
            bad += 1;
        }
    }
    (checked, bad)
}

/// Negative control: a deliberately leaky feature (all activity of the recipient, any time).
/// The truncation test must catch it: returns how many of `ords` change under truncation.
pub fn leaky_control(w: &World, full: &Pipeline, ords: &[u64]) -> (usize, usize) {
    let (mut checked, mut changed) = (0, 0);
    for &o in ords {
        let Some(r) = full.rows.iter().find(|r| r.ord == o) else { continue };
        let b = &full.base[r.base];
        let leaky_full = full.ix.act[b.recipient as usize].len();
        let wt = w.truncate(b.t);
        let ixt = Index::build(&wt);
        let leaky_trunc = ixt.act[b.recipient as usize].len();
        checked += 1;
        if leaky_full != leaky_trunc {
            changed += 1;
        }
    }
    (checked, changed)
}

/// A3 future shift: a variant that sees 1 slot (400 ms) into the future must be caught by the
/// truncation comparison. Returns (checked, changed); changed must be > 0.
pub fn future_shift_control(w: &World, full: &Pipeline, ords: &[u64], shift_ms: Ms) -> (usize, usize) {
    let (mut checked, mut changed) = (0, 0);
    for &o in ords {
        let Some(r) = full.rows.iter().find(|r| r.ord == o) else { continue };
        let b = &full.base[r.base];
        // future-shifted feature: activity of the recipient up to t + 1 slot
        let shifted = |w: &World| {
            w.transfers.iter().filter(|x| (x.from == b.recipient || x.to == b.recipient) && x.t <= b.t + shift_ms).count()
                + w.launches.iter().filter(|l| l.creator == b.recipient && l.t <= b.t + shift_ms).count()
                + w.trades.iter().filter(|t| t.trader == b.recipient && t.t <= b.t + shift_ms).count()
        };
        let wt = w.truncate(b.t);
        checked += 1;
        if shifted(w) != shifted(&wt) {
            changed += 1;
        }
    }
    (checked, changed)
}

pub fn rows_hash(rows: &[EventRow]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |x: u64| {
        for byte in x.to_le_bytes() {
            h ^= byte as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for r in rows {
        eat(r.ord);
        eat(r.status as u64);
        eat(r.km_p.to_bits());
        eat(r.markov_p.to_bits());
        for f in &r.feats {
            eat(f.to_bits());
        }
    }
    h
}
