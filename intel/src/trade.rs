//! Q3 trading backtest (04 §8). SIMULATION ONLY: no keys, no signing, no sends.
//! Event-driven over one coin's trades in order; the family membership used for the event exit
//! comes from the snapshot valid before the CREATE (hourly snapshots).

use std::collections::{HashMap, HashSet};

use crate::features::{families_at, Params, Pipeline};
use crate::qualify::Status;
use crate::reputation::Verdict;
use crate::stats;
use crate::types::*;

/// Cost model (04 §8.3). Values not measured from data must be labelled by the caller.
#[derive(Clone, Copy, Debug)]
pub struct Costs {
    /// per signature (buy and sell = 2)
    pub base_fee_lamports: f64,
    pub priority_fee_lamports: f64,
    /// protocol + creator trade fee, both sides
    pub trade_fee_bps: f64,
    pub fail_rate: f64,
    pub rent_lamports: f64,
    pub sandwich_bps: f64,
    /// 1.0 or 2.0 (attack A9)
    pub mult: f64,
}

impl Costs {
    fn tx_fee_sol(&self) -> f64 {
        (self.base_fee_lamports + self.priority_fee_lamports) * self.mult / LAMPORTS_PER_SOL as f64
    }
    fn side_haircut(&self) -> f64 {
        ((self.trade_fee_bps + self.sandwich_bps) * self.mult / 1e4).min(0.99)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub entry_delay_ms: Ms,
    /// attack A8: +5 / +13 slots
    pub extra_slots: u64,
    pub reaction_ms: Ms,
    pub max_hold_ms: Ms,
    pub size_sol: f64,
    pub liq_floor_sol: f64,
    pub material_frac: f64,
    /// max share of pool SOL liquidity per trade (LP_CAP)
    pub lp_cap: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExitKind {
    Time,
    Event,
    MaxHold,
    Drained,
    DataEnd,
    Failed,
}

#[derive(Clone, Debug)]
pub struct SimTrade {
    pub launch: usize,
    pub day: u64,
    pub hour_utc: u64,
    pub t_entry: Ms,
    pub t_exit: Ms,
    pub size_sol: f64,
    pub pnl_sol: f64,
    pub exit: ExitKind,
    pub dev_sold_before_exit: bool,
    pub liq_at_entry: f64,
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

/// One simulated trade on launch `li`. `budget_ms` = family exit budget (spec §6.5).
pub fn simulate_one(w: &World, pl: &Pipeline, li: usize, members: &HashSet<W>, budget_ms: f64, r: &Rules, c: &Costs, size_sol: f64) -> Option<SimTrade> {
    let l = &w.launches[li];
    let trs: Vec<&Trade> = pl.ix.trades_by_launch[li].iter().map(|&i| &w.trades[i as usize]).collect();
    let d = r.entry_delay_ms + r.extra_slots * 400;
    let ei = trs.iter().position(|t| t.t >= l.t + d && t.liq_sol >= r.liq_floor_sol)?;
    let e = trs[ei];
    let size = size_sol.min(r.lp_cap * e.liq_sol).max(0.0);
    if size <= 0.0 {
        return None;
    }
    let day = e.t / DAY;
    let hour_utc = (e.t % DAY) / HOUR;
    let base = SimTrade { launch: li, day, hour_utc, t_entry: e.t, t_exit: e.t, size_sol: size, pnl_sol: 0.0, exit: ExitKind::Failed, dev_sold_before_exit: false, liq_at_entry: e.liq_sol };
    // deterministic pessimistic failure draw (pre-registered rate)
    let u = (mix(l.mint as u64 ^ (r.extra_slots << 40)) >> 11) as f64 / (1u64 << 53) as f64;
    if u < (c.fail_rate * c.mult).min(1.0) {
        return Some(SimTrade { pnl_sol: -c.tx_fee_sol(), ..base });
    }
    let hc = c.side_haircut();
    let x_net = size * (1.0 - hc);
    let avg_buy = e.price * (1.0 + x_net / e.v_quote_sol.max(1e-9));
    let tokens = x_net / avg_buy;
    // event exit: a family wallet (or the creator) sells ≥ material share of its holdings
    let mut hold: HashMap<W, f64> = HashMap::new();
    let mut t_event = None;
    for t in &trs {
        if !(t.trader == l.creator || members.contains(&t.trader)) {
            continue;
        }
        let h = hold.entry(t.trader).or_default();
        if t.is_buy {
            *h += t.tokens;
            continue;
        }
        let frac = if *h > 0.0 { t.tokens / *h } else { 1.0 };
        *h = (*h - t.tokens).max(0.0);
        if t.t > e.t && frac >= r.material_frac && t_event.is_none() {
            t_event = Some(t.t + r.reaction_ms);
        }
    }
    let t_time = e.t + budget_ms.max(0.0) as Ms;
    let t_max = e.t + r.max_hold_ms;
    let (mut target, mut kind) = (t_time, ExitKind::Time);
    if let Some(te) = t_event {
        if te < target {
            target = te;
            kind = ExitKind::Event;
        }
    }
    if t_max < target {
        target = t_max;
        kind = ExitKind::MaxHold;
    }
    let x = match trs[ei..].iter().find(|t| t.t >= target) {
        Some(x) => *x,
        None => {
            kind = ExitKind::DataEnd;
            *trs.last()?
        }
    };
    let sol_out = if x.liq_sol < r.liq_floor_sol {
        kind = ExitKind::Drained;
        0.0
    } else {
        let v = tokens * x.price;
        v / (1.0 + v / x.v_quote_sol.max(1e-9)) * (1.0 - hc)
    };
    let pnl = sol_out - size - 2.0 * c.tx_fee_sol() - c.rent_lamports * c.mult / LAMPORTS_PER_SOL as f64;
    let dev_t = pl.devs[li].t_first_material.map(|m| l.t + m);
    Some(SimTrade { t_exit: x.t, pnl_sol: pnl, exit: kind, dev_sold_before_exit: dev_t.is_some_and(|dt| dt < x.t), ..base })
}

/// Signals = CREATEs whose as-of verdict is GOOD (QUALIFIED) with a feasible exit budget.
/// Members for the event exit come from the hourly snapshot built before the CREATE.
/// Family snapshot rebuilt at every hour boundary from data ≤ that boundary (valid for the hour).
pub struct SnapCache<'a> {
    w: &'a World,
    pl: &'a Pipeline,
    p: &'a Params,
    cache: HashMap<Ms, (Vec<crate::features::FamilyAt>, HashMap<W, usize>)>,
}

impl<'a> SnapCache<'a> {
    pub fn new(w: &'a World, pl: &'a Pipeline, p: &'a Params) -> Self {
        SnapCache { w, pl, p, cache: HashMap::new() }
    }
    /// family (any status) containing `wallet` in the snapshot valid at `t`
    pub fn family_of(&mut self, wallet: W, t: Ms) -> Option<crate::features::FamilyAt> {
        let hour = t / HOUR * HOUR;
        let (w, pl, p) = (self.w, self.pl, self.p);
        let (fams, idx) = self.cache.entry(hour).or_insert_with(|| {
            let fams = families_at(w, pl, p, hour);
            let mut idx = HashMap::new();
            for (i, f) in fams.iter().enumerate() {
                for &x in &f.members {
                    idx.insert(x, i);
                }
            }
            (fams, idx)
        });
        idx.get(&wallet).map(|&i| fams[i].clone())
    }
    pub fn members_of(&mut self, wallet: W, t: Ms) -> HashSet<W> {
        self.family_of(wallet, t).filter(|f| f.status == Status::Qualified).map(|f| f.members.into_iter().collect()).unwrap_or_default()
    }
}

pub fn signals(w: &World, pl: &Pipeline, t0: Ms, t1: Ms) -> Vec<usize> {
    (0..w.launches.len())
        .filter(|&i| w.launches[i].t >= t0 && w.launches[i].t < t1)
        .filter(|&i| pl.lrows[i].qualified && pl.lrows[i].verdict == Verdict::Good && pl.lrows[i].feasible == Some(true))
        .collect()
}

pub fn run(w: &World, pl: &Pipeline, cache: &mut SnapCache, sig: &[usize], r: &Rules, c: &Costs, size: f64) -> Vec<SimTrade> {
    let mut out = Vec::new();
    for &li in sig {
        let lr = &pl.lrows[li];
        let Some(mw) = lr.match_wallet else { continue };
        let members = cache.members_of(mw, w.launches[li].t);
        if let Some(t) = simulate_one(w, pl, li, &members, lr.exit_budget_ms.unwrap_or(0.0), r, c, size) {
            out.push(t);
        }
    }
    out.sort_by_key(|t| (t.t_entry, t.launch));
    out
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub n: usize,
    pub wins: usize,
    pub win_pct: f64,
    pub avg_win: f64,
    pub avg_loss: f64,
    pub rr: f64,
    pub breakeven_pct: f64,
    pub profit_factor: f64,
    pub pnl: f64,
    pub pnl_wo_top5: f64,
    pub max_dd: f64,
    pub exits: Vec<(String, usize)>,
    pub too_slow: usize,
}

pub fn summarize(ts: &[SimTrade]) -> Summary {
    let n = ts.len();
    let wins: Vec<f64> = ts.iter().filter(|t| t.pnl_sol > 0.0).map(|t| t.pnl_sol).collect();
    let losses: Vec<f64> = ts.iter().filter(|t| t.pnl_sol <= 0.0).map(|t| -t.pnl_sol).collect();
    let avg = |v: &[f64]| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
    let (aw, al) = (avg(&wins), avg(&losses));
    let pnl: f64 = ts.iter().map(|t| t.pnl_sol).sum();
    let mut sorted: Vec<f64> = ts.iter().map(|t| t.pnl_sol).collect();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let top5: f64 = sorted.iter().take(5).sum();
    let (mut eq, mut peak, mut dd) = (0.0f64, 0.0f64, 0.0f64);
    for t in ts {
        eq += t.pnl_sol;
        peak = peak.max(eq);
        dd = dd.max(peak - eq);
    }
    let mut ex: HashMap<String, usize> = HashMap::new();
    for t in ts {
        *ex.entry(format!("{:?}", t.exit)).or_default() += 1;
    }
    let mut exits: Vec<(String, usize)> = ex.into_iter().collect();
    exits.sort();
    Summary {
        n,
        wins: wins.len(),
        win_pct: if n == 0 { 0.0 } else { wins.len() as f64 / n as f64 },
        avg_win: aw,
        avg_loss: al,
        rr: if al > 0.0 { aw / al } else { f64::INFINITY },
        breakeven_pct: if aw + al > 0.0 { al / (aw + al) } else { 0.0 },
        profit_factor: if losses.is_empty() { f64::INFINITY } else { wins.iter().sum::<f64>() / losses.iter().sum::<f64>() },
        pnl,
        pnl_wo_top5: pnl - top5,
        max_dd: dd,
        exits,
        too_slow: ts.iter().filter(|t| t.dev_sold_before_exit).count(),
    }
}

/// Quarter-Kelly + compounding on the same trades (04 §8.4). Kelly inputs come from earlier
/// (train/valid) trades; the cap per trade is lp_cap × pool SOL at entry.
pub fn kelly_compound(w: &World, pl: &Pipeline, cache: &mut SnapCache, trades: &[SimTrade], p_win: f64, rr: f64, bank0: f64, r: &Rules, c: &Costs) -> (f64, f64, f64) {
    let f = if rr > 0.0 { p_win - (1.0 - p_win) / rr } else { 0.0 };
    let q = (f / 4.0).max(0.0);
    let (mut bank, mut peak, mut dd) = (bank0, bank0, 0.0f64);
    for t in trades {
        let lr = &pl.lrows[t.launch];
        let size = (bank * q).min(r.lp_cap * t.liq_at_entry);
        if size <= 0.0 {
            continue;
        }
        let members = lr.match_wallet.map(|mw| cache.members_of(mw, w.launches[t.launch].t)).unwrap_or_default();
        if let Some(s) = simulate_one(w, pl, t.launch, &members, lr.exit_budget_ms.unwrap_or(0.0), r, c, size) {
            bank += s.pnl_sol;
            peak = peak.max(bank);
            dd = dd.max(if peak > 0.0 { (peak - bank) / peak } else { 0.0 });
        }
    }
    (q, bank, dd)
}

pub fn per_day(ts: &[SimTrade]) -> Vec<(u64, Summary)> {
    let mut days: Vec<u64> = ts.iter().map(|t| t.day).collect();
    days.sort_unstable();
    days.dedup();
    days.into_iter().map(|d| (d, summarize(&ts.iter().filter(|t| t.day == d).cloned().collect::<Vec<_>>()))).collect()
}

pub fn median_hold_s(ts: &[SimTrade]) -> Option<f64> {
    stats::median(&ts.iter().map(|t| (t.t_exit - t.t_entry) as f64 / 1000.0).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summary_math() {
        let mk = |p: f64, d: u64| SimTrade { launch: 0, day: d, hour_utc: 0, t_entry: d, t_exit: d, size_sol: 1.0, pnl_sol: p, exit: ExitKind::Time, dev_sold_before_exit: false, liq_at_entry: 10.0 };
        let s = summarize(&[mk(2.0, 0), mk(-1.0, 1), mk(-1.0, 2)]);
        assert_eq!(s.n, 3);
        assert!((s.win_pct - 1.0 / 3.0).abs() < 1e-12);
        assert!((s.breakeven_pct - 1.0 / 3.0).abs() < 1e-12); // al/(aw+al) = 1/3
        assert!((s.profit_factor - 1.0).abs() < 1e-12);
        assert!((s.max_dd - 2.0).abs() < 1e-12);
        assert!((s.pnl).abs() < 1e-12);
    }
}
