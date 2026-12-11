//! Buyer-side outcomes from a reachable entry (spec §6.4) and dev sell timing (spec §6.5).
//!
//! Rug label v2 (28 Nov 2026): v1 ("final ≤ 0.1× after 1 h") called every slow decay a rug
//! (synthetic base rug rate 0.916). v2 is event-based:
//!   RUG_LIKE = the pool is drained (liquidity < floor) after entry, OR the price falls by
//!              ≥ crash_drop within ≤ crash_window from a recent high (a fast crash).
//! A slow decline is DECLINE, not RUG_LIKE. crash_drop and crash_window are measured on
//! training days (`crash_profile`) before they are frozen.

use std::collections::VecDeque;

use crate::types::*;

#[derive(Clone, Copy, Debug)]
pub struct OutcomeParams {
    /// measured detection p95 + land time; never 0 (L1)
    pub entry_delay_ms: Ms,
    pub horizon_ms: Ms,
    pub liq_floor_sol: f64,
    pub good_peak_mult: f64,
    /// e.g. 0.9 = a 90% fall
    pub crash_drop: f64,
    pub crash_window_ms: Ms,
    pub material_sell_frac: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    RugLike,
    Decline,
    Quiet,
    Healthy,
    Graduated,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub close_t: Ms,
    pub censored: bool,
    pub entry_t: Option<Ms>,
    pub entry_price: f64,
    pub peak_mult: f64,
    pub t_peak_ms: Ms,
    pub max_dd: f64,
    pub final_mult: f64,
    pub drained: bool,
    /// time of the first fast crash, relative to CREATE
    pub crash_t_ms: Option<Ms>,
    pub label: Label,
    pub good: bool,
    pub rug: bool,
}

/// largest fall (1 − v_j / max v_i) with t_j − t_i ≤ window; O(n) with a monotone deque
pub fn max_fast_drop(pts: &[(Ms, f64)], window: Ms) -> (f64, Option<Ms>) {
    let mut dq: VecDeque<(Ms, f64)> = VecDeque::new();
    let (mut best, mut at) = (0.0f64, None);
    for &(t, v) in pts {
        while dq.front().is_some_and(|f| t - f.0 > window) {
            dq.pop_front();
        }
        if let Some(&(_, hi)) = dq.front() {
            if hi > 0.0 {
                let d = 1.0 - v / hi;
                if d > best {
                    best = d;
                    at = Some(t);
                }
            }
        }
        while dq.back().is_some_and(|b| b.1 <= v) {
            dq.pop_back();
        }
        dq.push_back((t, v));
    }
    (best, at)
}

/// `trades`: trades of this coin in time order.
pub fn outcome(t_c: Ms, trades: &[&Trade], t_end: Ms, p: &OutcomeParams) -> Outcome {
    let close_t = t_c + p.horizon_ms;
    let mut o = Outcome {
        close_t,
        censored: t_end < close_t,
        entry_t: None,
        entry_price: 0.0,
        peak_mult: 0.0,
        t_peak_ms: 0,
        max_dd: 0.0,
        final_mult: 0.0,
        drained: false,
        crash_t_ms: None,
        label: Label::Unknown,
        good: false,
        rug: false,
    };
    if o.censored {
        return o; // missing data = censored, never filled (L3)
    }
    let t_entry_min = t_c + p.entry_delay_ms.max(1);
    let win: Vec<&Trade> = trades.iter().copied().filter(|x| x.t >= t_entry_min && x.t <= close_t).collect();
    if win.is_empty() {
        o.label = Label::Quiet;
        return o;
    }
    let Some(pos) = win.iter().position(|x| x.liq_sol >= p.liq_floor_sol) else {
        o.label = Label::RugLike; // drained before a reachable entry
        o.drained = true;
        o.rug = true;
        return o;
    };
    let e = win[pos];
    o.entry_t = Some(e.t);
    o.entry_price = e.price;
    let (mut peak, mut tpk, mut dd, mut last) = (1.0f64, e.t, 0.0f64, 1.0f64);
    let mut pts = Vec::with_capacity(win.len() - pos);
    for x in &win[pos..] {
        let liquid = x.liq_sol >= p.liq_floor_sol;
        let v = if liquid { x.price / e.price } else { 0.0 }; // drained ≈ 0
        if !liquid {
            o.drained = true;
        }
        if v > peak {
            peak = v;
            tpk = x.t;
        }
        dd = dd.max(1.0 - v / peak);
        last = v;
        pts.push((x.t, v));
    }
    let (drop, at) = max_fast_drop(&pts, p.crash_window_ms);
    if drop >= p.crash_drop {
        o.crash_t_ms = at.map(|t| t - t_c);
    }
    o.peak_mult = peak;
    o.t_peak_ms = tpk - t_c;
    o.max_dd = dd;
    o.final_mult = last;
    o.rug = o.drained || o.crash_t_ms.is_some();
    o.label = if o.rug {
        Label::RugLike
    } else if last < 1.0 {
        Label::Decline
    } else {
        Label::Healthy
    };
    o.good = peak >= p.good_peak_mult;
    o
}

/// Training-day measurement for the rug label: for each window, the share of coins whose fastest
/// fall reaches each drop level. Used to freeze crash_drop / crash_window (and for 0.5×/2× sensitivity).
pub fn crash_profile(coins: &[Vec<(Ms, f64)>], windows: &[Ms], drops: &[f64]) -> Vec<(Ms, Vec<(f64, f64)>)> {
    windows
        .iter()
        .map(|&wnd| {
            let d: Vec<f64> = coins.iter().map(|c| max_fast_drop(c, wnd).0).collect();
            let n = d.len().max(1) as f64;
            (wnd, drops.iter().map(|&q| (q, d.iter().filter(|&&x| x >= q).count() as f64 / n)).collect())
        })
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct DevSell {
    pub t_first_sell: Option<Ms>,
    pub t_first_material: Option<Ms>,
    pub t_50pct: Option<Ms>,
    pub t_exit: Option<Ms>,
    pub largest_frac: f64,
}

/// times are relative to CREATE
pub fn dev_sell(t_c: Ms, trades: &[&Trade], dev: W, horizon: Ms, material_frac: f64) -> DevSell {
    let mut d = DevSell::default();
    let (mut hold, mut bought, mut sold) = (0.0f64, 0.0f64, 0.0f64);
    for x in trades.iter().filter(|x| x.trader == dev && x.t <= t_c + horizon) {
        let rel = x.t - t_c;
        if x.is_buy {
            hold += x.tokens;
            bought += x.tokens;
            continue;
        }
        let frac = if hold > 0.0 { (x.tokens / hold).min(1.0) } else { 1.0 };
        d.largest_frac = d.largest_frac.max(frac);
        d.t_first_sell.get_or_insert(rel);
        if frac >= material_frac && d.t_first_material.is_none() {
            d.t_first_material = Some(rel);
        }
        sold += x.tokens;
        hold = (hold - x.tokens).max(0.0);
        if bought > 0.0 && sold >= 0.5 * bought && d.t_50pct.is_none() {
            d.t_50pct = Some(rel);
        }
        if bought > 0.0 && sold >= 0.95 * bought && d.t_exit.is_none() {
            d.t_exit = Some(rel);
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(t: Ms, trader: W, buy: bool, tokens: f64, price: f64, liq: f64) -> Trade {
        Trade { ord: t, t, slot: 0, sig: 0, mint: 0, trader, is_buy: buy, tokens, price, liq_sol: liq, v_quote_sol: 30.0 + liq, quote_sol: tokens * price / 1e6 }
    }

    fn p() -> OutcomeParams {
        OutcomeParams { entry_delay_ms: 3000, horizon_ms: 1_000_000, liq_floor_sol: 1.0, good_peak_mult: 2.0, crash_drop: 0.9, crash_window_ms: 60_000, material_sell_frac: 0.25 }
    }

    #[test]
    fn never_enters_at_creation_price_and_drained_is_zero() {
        let v = [
            tr(1, 9, true, 1.0, 1.0, 30.0),      // create-slot buy: unreachable
            tr(4000, 8, true, 1.0, 2.0, 30.0),   // first reachable entry
            tr(9000, 8, true, 1.0, 6.0, 30.0),   // peak 3x
            tr(20000, 9, false, 1.0, 0.05, 0.3), // drained pool
        ];
        let refs: Vec<&Trade> = v.iter().collect();
        let o = outcome(0, &refs, 10_000_000, &p());
        assert_eq!(o.entry_t, Some(4000));
        assert_eq!(o.entry_price, 2.0);
        assert!((o.peak_mult - 3.0).abs() < 1e-12);
        assert_eq!(o.final_mult, 0.0);
        assert!(o.drained);
        assert_eq!(o.label, Label::RugLike);
        assert!(o.good && o.rug);
    }

    #[test]
    fn slow_decay_is_decline_fast_crash_is_rug() {
        // slow: 1.0 -> 0.05 over 50 minutes, liquidity stays: DECLINE (v1 called this a rug)
        let slow: Vec<Trade> = (0..50).map(|i| tr(4000 + i * 60_000, 8, false, 1.0, 1.0 * 0.94f64.powi(i as i32), 30.0)).collect();
        let r: Vec<&Trade> = slow.iter().collect();
        let o = outcome(0, &r, 10_000_000, &p());
        assert_eq!(o.label, Label::Decline);
        // fast: −95% within 10 s, liquidity stays above the floor: RUG_LIKE
        let fast = [tr(4000, 8, true, 1.0, 1.0, 30.0), tr(5000, 8, true, 1.0, 1.2, 30.0), tr(15000, 9, false, 1.0, 0.05, 5.0)];
        let r2: Vec<&Trade> = fast.iter().collect();
        let o2 = outcome(0, &r2, 10_000_000, &p());
        assert_eq!(o2.label, Label::RugLike);
        assert_eq!(o2.crash_t_ms, Some(15000));
        assert!(!o2.drained);
    }

    #[test]
    fn fast_drop_window() {
        let pts = [(0, 1.0), (10, 2.0), (100, 0.1)];
        assert!((max_fast_drop(&pts, 1000).0 - 0.95).abs() < 1e-12);
        assert_eq!(max_fast_drop(&pts, 50).0, 0.0);
    }

    #[test]
    fn censored_when_observation_ends_early() {
        let v = [tr(4000, 8, true, 1.0, 2.0, 30.0)];
        let refs: Vec<&Trade> = v.iter().collect();
        let o = outcome(0, &refs, 50_000, &p());
        assert!(o.censored);
        assert_eq!(o.label, Label::Unknown);
    }

    #[test]
    fn dev_sell_timing() {
        let v = [
            tr(1, 7, true, 100.0, 1.0, 30.0),
            tr(5000, 7, false, 10.0, 1.0, 30.0),  // 10%: first sell, not material
            tr(8000, 7, false, 45.0, 1.0, 30.0),  // 50% of holdings: material, cum 55%
            tr(12000, 7, false, 45.0, 1.0, 30.0), // exit
        ];
        let refs: Vec<&Trade> = v.iter().collect();
        let d = dev_sell(0, &refs, 7, 100_000, 0.25);
        assert_eq!(d.t_first_sell, Some(5000));
        assert_eq!(d.t_first_material, Some(8000));
        assert_eq!(d.t_50pct, Some(8000));
        assert_eq!(d.t_exit, Some(12000));
        assert!((d.largest_frac - 1.0).abs() < 1e-12);
    }
}
