//! ONE outcome label for every coin (K7, 30 Nov 2026). Live s3 (`live_sink`), `ftrace` and `cdata coins2` all push
//! their observed curve trades into [`Acc`] and call [`Acc::finish`], so a coin gets the same label everywhere.
//!
//! Why (checked on real data 30 Nov, peek_mltest.tsv GWor1bme…pump): "peak 12.16×, final 11.39×" was a NOMINAL price
//! on a curve whose real SOL never passed 0.9 SOL and ended at 0.0 after the dev sold his whole buy at +13 s. Nothing
//! could be sold at that price, so RUG_LIKE was right and the ATH was wrong. Label L3: a multiple counts only at
//! points with real liquidity >= `liq_floor_sol` (L4, K22: unknown liquidity is NOT liquid; a coin without any known
//! liquidity is labelled UNKNOWN); drained = last liquidity
//! < `drained_frac` × max liquidity.
//!
//! Order: OPEN (not mature) → GRADUATED → NO_TRADES → UNKNOWN_LIQ → DEV_SELF_DUMP → RUG_LIKE (drained / fast crash / last ≤ rug_last_x)
//! → HEALTHY (liquid peak ≥ moon_x) → QUIET (few trades) → DECLINE (last < down_last_x) → FLAT.

use std::collections::VecDeque;

pub const LABEL_VERSION: &str = "L4-20261130";
pub const ENTRY_DEFINITION: &str = "first curve trade at or after create + entry_delay_s";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    Open,
    NoTrades,
    Graduated,
    DevSelfDump,
    RugLike,
    Healthy,
    Quiet,
    Decline,
    Flat,
    /// K22: mature coin with trades but no known liquidity at any point: cannot be judged
    Unknown,
}

impl Label {
    pub fn name(self) -> &'static str {
        match self {
            Label::Open => "OPEN",
            Label::NoTrades => "NO_TRADES",
            Label::Graduated => "GRADUATED",
            Label::DevSelfDump => "DEV_SELF_DUMP",
            Label::RugLike => "RUG_LIKE",
            Label::Healthy => "HEALTHY",
            Label::Quiet => "QUIET",
            Label::Decline => "DECLINE",
            Label::Flat => "FLAT",
            Label::Unknown => "UNKNOWN_LIQ",
        }
    }
    /// family-record class used by the reputation counters (moon / rug / quiet / down / flat / open)
    pub fn class(self) -> &'static str {
        match self {
            Label::Healthy | Label::Graduated => "moon",
            Label::RugLike | Label::DevSelfDump => "rug",
            Label::Quiet | Label::NoTrades => "quiet",
            Label::Decline => "down",
            Label::Flat => "flat",
            Label::Open => "open",
            Label::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LabelParams {
    pub entry_delay_s: f64,
    pub moon_x: f64,
    pub rug_last_x: f64,
    pub down_last_x: f64,
    pub quiet_max_trades: u32,
    pub liq_floor_sol: f64,
    pub drained_frac: f64,
    pub crash_drop: f64,
    pub crash_window_s: f64,
}

impl LabelParams {
    /// thresholds from config (live_moon_x, live_rug_last_x, live_down_last_x, live_quiet_max_trades,
    /// live_entry_delay_s); liquidity / crash values = rug label v2 (outcome.rs, 28 Nov)
    pub fn from_config(c: &crate::config::Config) -> Option<LabelParams> {
        Some(LabelParams {
            entry_delay_s: c.get_f64("live_entry_delay_s")?,
            moon_x: c.get_f64("live_moon_x")?,
            rug_last_x: c.get_f64("live_rug_last_x")?,
            down_last_x: c.get_f64("live_down_last_x")?,
            quiet_max_trades: c.get_f64("live_quiet_max_trades")? as u32,
            liq_floor_sol: 1.0,
            drained_frac: 0.1,
            crash_drop: 0.9,
            crash_window_s: 300.0,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Obs {
    pub label: Option<Label>,
    pub is_mature: bool,
    /// multiples from the entry price; peak only at liquid points
    pub peak_x: Option<f64>,
    pub raw_peak_x: Option<f64>,
    pub last_x: Option<f64>,
    pub max_liq: f64,
    pub last_liq: f64,
    pub drained: bool,
    pub crash: f64,
    pub dev_first_sell_s: Option<f64>,
    pub n_trades: u32,
    pub others_traded: bool,
}

/// streaming accumulator of one coin's curve trades (time in seconds after create, any order is NOT allowed:
/// push in time order; ftrace / cdata sort first)
#[derive(Clone, Debug, Default)]
pub struct Acc {
    entry: Option<f64>,
    peak: f64,
    raw_peak: f64,
    last: f64,
    max_liq: f64,
    last_liq: f64,
    liq_known: bool,
    crash: f64,
    win: VecDeque<(f64, f64)>,
    pub dev_first_sell_s: Option<f64>,
    pub n_trades: u32,
    pub others: bool,
}

impl Acc {
    /// `liq_sol` = real SOL in the curve after the trade (NaN = unknown)
    pub fn push(&mut self, t_s: f64, price: f64, liq_sol: f64, is_dev: bool, is_buy: bool, p: &LabelParams) {
        if !(price.is_finite() && price > 0.0) {
            return;
        }
        self.n_trades += 1;
        if is_dev && !is_buy && self.dev_first_sell_s.is_none() {
            self.dev_first_sell_s = Some(t_s);
        }
        if !is_dev {
            self.others = true;
        }
        if liq_sol.is_finite() {
            self.liq_known = true;
            self.max_liq = self.max_liq.max(liq_sol);
            self.last_liq = liq_sol;
        }
        if self.entry.is_none() && t_s >= p.entry_delay_s {
            self.entry = Some(price);
        }
        if self.entry.is_none() {
            return;
        }
        let liquid = liq_sol.is_finite() && liq_sol >= p.liq_floor_sol; // K22: unknown is not liquid
        if liquid {
            self.peak = self.peak.max(price);
        }
        self.raw_peak = self.raw_peak.max(price);
        self.last = price;
        while self.win.front().is_some_and(|w| w.0 < t_s - p.crash_window_s) {
            self.win.pop_front();
        }
        let hi = self.win.iter().map(|w| w.1).fold(price, f64::max);
        self.crash = self.crash.max(1.0 - price / hi);
        self.win.push_back((t_s, price));
    }

    pub fn entry(&self) -> Option<f64> {
        self.entry
    }

    /// liquid peak multiple so far (live MOON events use it)
    pub fn peak_x(&self) -> Option<f64> {
        self.entry.filter(|e| *e > 0.0 && self.peak > 0.0).map(|e| self.peak / e)
    }

    /// label at observation age `age_s` (seconds since create) for horizon `horizon_s`
    pub fn finish(&self, graduated: bool, age_s: f64, horizon_s: f64, p: &LabelParams) -> Obs {
        let e = self.entry.filter(|e| *e > 0.0);
        let mut o = Obs {
            is_mature: graduated || age_s >= horizon_s,
            peak_x: e.filter(|_| self.peak > 0.0).map(|e| self.peak / e),
            raw_peak_x: e.map(|e| self.raw_peak / e),
            last_x: e.map(|e| self.last / e),
            max_liq: self.max_liq,
            last_liq: self.last_liq,
            drained: self.liq_known && self.max_liq > 0.0 && self.last_liq < p.drained_frac * self.max_liq,
            crash: self.crash,
            dev_first_sell_s: self.dev_first_sell_s,
            n_trades: self.n_trades,
            others_traded: self.others,
            label: None,
        };
        let l = if !o.is_mature {
            Label::Open
        } else if graduated {
            Label::Graduated
        } else if e.is_none() {
            Label::NoTrades
        } else if !self.liq_known {
            Label::Unknown
        } else if self.dev_first_sell_s.is_some() && !self.others {
            Label::DevSelfDump
        } else if o.drained || o.crash >= p.crash_drop || o.last_x.is_some_and(|l| l <= p.rug_last_x) {
            Label::RugLike
        } else if o.peak_x.is_some_and(|x| x >= p.moon_x) {
            Label::Healthy
        } else if self.n_trades <= p.quiet_max_trades {
            Label::Quiet
        } else if o.last_x.is_some_and(|l| l < p.down_last_x) {
            Label::Decline
        } else {
            Label::Flat
        };
        o.label = Some(l);
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p() -> LabelParams {
        LabelParams { entry_delay_s: 3.0, moon_x: 2.0, rug_last_x: 0.1, down_last_x: 0.5, quiet_max_trades: 30, liq_floor_sol: 1.0, drained_frac: 0.1, crash_drop: 0.9, crash_window_s: 300.0 }
    }
    #[test]
    fn nominal_peak_without_liquidity_is_not_healthy() {
        // the 30 Nov GWor1bme case: max liquidity 0.9 SOL, price x12 nominal, ends drained at 0 SOL
        let mut a = Acc::default();
        a.push(1.0, 1.0, 0.3, true, true, &p());
        a.push(4.0, 1.0, 0.4, false, true, &p());
        a.push(20.0, 12.16, 0.9, false, true, &p());
        a.push(30.0, 11.39, 0.0, true, false, &p());
        let o = a.finish(false, 7200.0, 7200.0, &p());
        assert_eq!(o.label, Some(Label::RugLike));
        assert!(o.drained);
        assert!(o.peak_x.is_none_or(|x| x < 2.0), "{:?}", o.peak_x);
        assert!((o.raw_peak_x.unwrap() - 12.16).abs() < 1e-9);
    }
    #[test]
    fn liquid_riser_is_healthy_and_young_coin_is_open() {
        let mut a = Acc::default();
        for i in 0..40 {
            a.push(3.0 + i as f64, 1.0 + i as f64 * 0.1, 5.0 + i as f64, i % 5 == 0, true, &p());
        }
        assert_eq!(a.finish(false, 100.0, 7200.0, &p()).label, Some(Label::Open));
        let o = a.finish(false, 7200.0, 7200.0, &p());
        assert_eq!(o.label, Some(Label::Healthy));
        assert_eq!(o.label.unwrap().class(), "moon");
    }
    #[test]
    fn dev_only_and_fast_crash() {
        let mut a = Acc::default();
        a.push(0.0, 1.0, 2.0, true, true, &p());
        a.push(5.0, 0.5, 1.0, true, false, &p());
        assert_eq!(a.finish(false, 7200.0, 7200.0, &p()).label, Some(Label::DevSelfDump));
        let mut b = Acc::default();
        for (t, px) in [(3.0, 1.0), (10.0, 1.5), (40.0, 0.12)] {
            b.push(t, px, 5.0, false, true, &p());
        }
        let o = b.finish(false, 7200.0, 7200.0, &p());
        assert_eq!(o.label, Some(Label::RugLike));
        assert!(o.crash >= 0.9);
    }
    #[test]
    fn k22_unknown_liquidity_is_not_liquid() {
        // a x5 price with unknown liquidity must not make a liquid peak
        let mut a = Acc::default();
        a.push(4.0, 1.0, 2.0, false, true, &p());
        a.push(10.0, 5.0, f64::NAN, false, true, &p());
        a.push(20.0, 1.2, 2.0, false, true, &p());
        assert!((a.peak_x().unwrap() - 1.2).abs() < 1e-9, "{:?}", a.peak_x());
        // no known liquidity at all -> UNKNOWN, never HEALTHY / QUIET
        let mut u = Acc::default();
        for i in 0..40 {
            u.push(3.0 + i as f64, 1.0 + i as f64, f64::NAN, false, true, &p());
        }
        let o = u.finish(false, 9e9, 7200.0, &p());
        assert_eq!(o.label, Some(Label::Unknown));
        assert_eq!(o.label.unwrap().class(), "unknown");
        assert!(o.peak_x.is_none());
    }
    #[test]
    fn quiet_decline_flat_graduated() {
        let mut q = Acc::default();
        q.push(4.0, 1.0, 2.0, false, true, &p());
        q.push(9.0, 0.9, 2.0, false, true, &p());
        assert_eq!(q.finish(false, 9e9, 7200.0, &p()).label, Some(Label::Quiet));
        let mut d = Acc::default();
        for i in 0..40 {
            d.push(3.0 + i as f64 * 400.0, 1.0 - i as f64 * 0.015, 3.0, false, true, &p());
        }
        assert_eq!(d.finish(false, 9e9, 7200.0, &p()).label, Some(Label::Decline));
        let mut f = Acc::default();
        for i in 0..40 {
            f.push(3.0 + i as f64 * 10.0, 1.0, 3.0, false, true, &p());
        }
        assert_eq!(f.finish(false, 9e9, 7200.0, &p()).label, Some(Label::Flat));
        assert_eq!(Acc::default().finish(true, 10.0, 7200.0, &p()).label, Some(Label::Graduated));
        assert_eq!(Acc::default().finish(false, 9e9, 7200.0, &p()).label, Some(Label::NoTrades));
    }
}
