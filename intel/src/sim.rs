//! Paper-trading position rules (owner 30 Nov; NO real buy). ONE implementation used by the live sink (live
//! simulation) and by `simbt` (backtest on stored data), so both give the same result for the same price path.
//! Entry: first curve trade at or after create + entry_delay_s. Exit (first that happens):
//!   DEV_SOLD       the creator sells while we hold (he sold earlier than his history) -> out at that price
//!   CREATOR_EARLY  planned exit before the creator's OWN fastest historical first sell (15 s -> 10 s)
//!   TP             price >= tp_x at a point with real liquidity (label L3)
//!   SL             price <= sl_x
//!   TIME / DRAINED end of the watch window at the last price; liquidity below the floor = 0 (cannot sell)
//! Selling at a point without real liquidity (< liq_floor) is worth 0. Net = exit x * (1 - cost).

#[derive(Clone, Debug, Default)]
pub struct Pos {
    pub entry: Option<f64>,
    pub exit: Option<(f64, &'static str)>,
    pub last_x: f64,
    pub last_liq: f64,
    pub exit_t: Option<f64>,
    /// K26: seconds after create when the position was closed (None = still open / closed at the horizon)
    pub exit_at_s: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub entry_delay_s: f64,
    pub liq_floor_sol: f64,
    pub tp_x: f64,
    pub sl_x: f64,
    pub cost: f64,
}

/// exit before the creator's own fastest first sell: 15 s -> 10 s (a third earlier, at least 3 s)
pub fn early_exit_s(creator_min_sell_s: f64) -> f64 {
    creator_min_sell_s - (creator_min_sell_s / 3.0).max(3.0)
}

impl Pos {
    pub fn new(exit_t: Option<f64>) -> Pos {
        Pos { last_liq: f64::NAN, exit_t, ..Default::default() }
    }
    /// one curve trade: `ts` seconds after create, price, real SOL after the trade, sold by the creator?
    pub fn step(&mut self, ts: f64, px: f64, liq: f64, creator_sold: bool, r: &Rules) {
        if !(px.is_finite() && px > 0.0) || self.exit.is_some() {
            return;
        }
        let Some(e) = self.entry else {
            if ts >= r.entry_delay_s {
                self.entry = Some(px);
            }
            return;
        };
        let x = px / e;
        let sell_x = if liq >= r.liq_floor_sol { x } else { 0.0 };
        let before = self.exit.is_some();
        if creator_sold {
            self.exit = Some((sell_x, "DEV_SOLD"));
        } else if self.exit_t.is_some_and(|et| ts >= et) {
            self.exit = Some((sell_x, "CREATOR_EARLY"));
        } else if x >= r.tp_x && liq >= r.liq_floor_sol {
            self.exit = Some((r.tp_x, "TP"));
        } else if x <= r.sl_x {
            self.exit = Some((x.max(0.0), "SL"));
        }
        if !before && self.exit.is_some() {
            self.exit_at_s = Some(ts);
        }
        self.last_x = x;
        self.last_liq = liq;
    }
    /// (exit x, reason, net pnl multiple); NO_ENTRY = never filled (pnl 1.0, not a trade)
    pub fn close(&self, r: &Rules) -> (f64, &'static str, f64) {
        let (x, why) = match (self.entry, self.exit) {
            (None, _) => return (1.0, "NO_ENTRY", 1.0),
            (Some(_), Some(ex)) => ex,
            (Some(_), None) if self.last_liq.is_finite() && self.last_liq < r.liq_floor_sol => (0.0, "DRAINED"),
            (Some(_), None) => (self.last_x, "TIME"),
        };
        (x, why, x * (1.0 - r.cost))
    }
}


/// decision thresholds (config sim_p_min, sim_bad_rug, live_entry_delay_s)
#[derive(Clone, Copy, Debug)]
pub struct DecideCfg {
    pub p_min: f64,
    pub bad_rug: f64,
    pub entry_delay_s: f64,
}

/// what is known about a coin at its birth (only data from BEFORE the create)
#[derive(Clone, Debug, Default)]
pub struct DecideIn {
    /// best p_create of the creator's wallets (NaN = not scored)
    pub p: f64,
    /// the creator's (fee payer's) earlier coins whose outcome is KNOWN at this time, and how many were rugs
    pub creator_finished: u32,
    pub creator_rugs: u32,
    /// the creator's fastest first sell seen so far (seconds after create)
    pub creator_min_sell_s: Option<f64>,
    /// the funding family's verdict at this time (SKIP / WATCH / NEW / WEAK), None = no family
    pub family_verdict: Option<&'static str>,
}

/// K25 (file 11): ONE decision function for the live simulation and the backtest.
/// Returns (decision, planned exit seconds, why).
pub fn decide(i: &DecideIn, c: &DecideCfg) -> (&'static str, Option<f64>, String) {
    let rug_rate = (i.creator_rugs as f64 + 1.0) / (i.creator_finished as f64 + 2.0);
    let bad = (i.creator_finished >= 2 && rug_rate >= c.bad_rug) || i.family_verdict == Some("SKIP");
    let exit_t = i.creator_min_sell_s.map(early_exit_s);
    // too fast to trade: our planned exit would be before (or right at) our own entry
    let too_fast = exit_t.is_some_and(|e| e < c.entry_delay_s + 2.0);
    let d = if i.p.is_nan() || i.p < c.p_min {
        "LOW_P"
    } else if bad {
        "SKIP_BAD"
    } else if too_fast {
        "SKIP_FAST"
    } else {
        "BUY"
    };
    (d, exit_t, format!("creator finished {} rug {} (smoothed {rug_rate:.2}); family {}", i.creator_finished, i.creator_rugs, i.family_verdict.unwrap_or("-")))
}

/// one stored curve trade of a backtest coin
#[derive(Clone, Debug)]
pub struct BtTrade {
    pub slot: i64,
    pub is_dev: bool,
    pub is_buy: bool,
    pub price: f64,
    /// real SOL after the trade (NaN = unknown)
    pub liq: f64,
}

#[derive(Clone, Debug)]
pub struct BtCoin {
    pub mint: String,
    /// fee payer of the create (the live sim keys creators by it)
    pub creator: String,
    pub create_slot: i64,
    pub p: f64,
    pub family_verdict: Option<&'static str>,
    pub trades: Vec<BtTrade>,
}

#[derive(Clone, Debug)]
pub struct BtResult {
    pub mint: String,
    pub creator: String,
    pub create_slot: i64,
    pub p: f64,
    pub decision: &'static str,
    pub why: String,
    pub entry: Option<f64>,
    pub exit_x: f64,
    pub exit_reason: &'static str,
    pub pnl_x: f64,
    pub label: &'static str,
    pub class: &'static str,
    pub creator_min_sell_s: Option<f64>,
    pub planned_exit_s: Option<f64>,
    pub dev_first_sell_s: Option<f64>,
    /// K26: slot at which the trade's result is known (exit, or the horizon end)
    pub exit_slot: i64,
}

pub const SLOT_S: f64 = 0.4;

/// K24 (file 11): event-time backtest. Coins are decided in create order; a coin's outcome (rug / dev first sell)
/// enters its creator's history only at its OUTCOME time (create + horizon, as the live sim closes a coin), never
/// right after the coin, so a creator's next coin within the horizon cannot see the future.
pub fn backtest(coins: &[BtCoin], dc: &DecideCfg, r: &Rules, lp: &crate::label::LabelParams, horizon_s: f64) -> Vec<BtResult> {
    let mut ord: Vec<usize> = (0..coins.len()).collect();
    ord.sort_by_key(|&i| (coins[i].create_slot, i));
    // pending outcomes: (release slot, creator, is rug, dev first sell)
    let mut pending: Vec<(i64, String, bool, Option<f64>)> = Vec::new();
    let mut out_of: std::collections::HashMap<String, (u32, u32)> = std::collections::HashMap::new();
    let mut sell_of: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    let horizon_slots = (horizon_s / SLOT_S).ceil() as i64;
    let mut res = Vec::new();
    for i in ord {
        let c = &coins[i];
        pending.sort_by_key(|p| p.0);
        while pending.first().is_some_and(|p| p.0 <= c.create_slot) {
            let (_, cr, rug, sell) = pending.remove(0);
            let e = out_of.entry(cr.clone()).or_insert((0, 0));
            e.0 += 1;
            e.1 += rug as u32;
            if let Some(s) = sell {
                let m = sell_of.entry(cr).or_insert(s);
                *m = m.min(s);
            }
        }
        let (fin, rugs) = out_of.get(&c.creator).copied().unwrap_or((0, 0));
        let cmin = sell_of.get(&c.creator).copied();
        let din = DecideIn { p: c.p, creator_finished: fin, creator_rugs: rugs, creator_min_sell_s: cmin, family_verdict: c.family_verdict };
        let (decision, exit_t, why) = decide(&din, dc);
        let mut pos = Pos::new(exit_t);
        let mut acc = crate::label::Acc::default();
        for t in &c.trades {
            let age = (t.slot - c.create_slot) as f64 * SLOT_S;
            if age < 0.0 || age > horizon_s {
                continue;
            }
            acc.push(age, t.price, t.liq, t.is_dev, t.is_buy, lp);
            pos.step(age, t.price, t.liq, t.is_dev && !t.is_buy, r);
        }
        let o = acc.finish(false, horizon_s, horizon_s, lp);
        let (x, why_x, pnl) = pos.close(r);
        let label = o.label.unwrap_or(crate::label::Label::Open);
        pending.push((c.create_slot + horizon_slots, c.creator.clone(), label.class() == "rug", o.dev_first_sell_s));
        res.push(BtResult {
            mint: c.mint.clone(),
            creator: c.creator.clone(),
            create_slot: c.create_slot,
            p: c.p,
            decision,
            why,
            entry: pos.entry,
            exit_x: x,
            exit_reason: why_x,
            pnl_x: pnl,
            label: label.name(),
            class: label.class(),
            creator_min_sell_s: cmin,
            planned_exit_s: exit_t,
            dev_first_sell_s: o.dev_first_sell_s,
            exit_slot: c.create_slot + pos.exit_at_s.map_or(horizon_slots, |s| (s / SLOT_S).ceil() as i64),
        });
    }
    res
}

/// K26 (file 11): $100 account, 1/4 Kelly + compounding (owner rule), where a trade's stake uses ONLY the results of
/// trades CLOSED before it was opened. Input: (open slot, close slot, net pnl multiple) of filled BUY trades.
/// Returns ((equity after the trade, stake fraction) per input trade, max drawdown); trades are booked in open order.
pub fn kelly_equity(trades: &[(i64, i64, f64)], start: f64) -> (Vec<(f64, f64)>, f64) {
    let mut ord: Vec<usize> = (0..trades.len()).collect();
    ord.sort_by_key(|&i| (trades[i].0, i));
    let mut eq = start;
    let (mut peak, mut mdd) = (start, 0.0f64);
    let mut out = vec![(0.0, 0.0); trades.len()];
    for &i in &ord {
        let (open, _, pnl) = trades[i];
        let hist: Vec<f64> = trades.iter().filter(|t| t.1 <= open && t.0 < open).map(|t| t.2).collect();
        let frac = if hist.is_empty() {
            0.0
        } else {
            let wins: Vec<f64> = hist.iter().filter(|p| **p > 1.0).map(|p| p - 1.0).collect();
            let losses: Vec<f64> = hist.iter().filter(|p| **p <= 1.0).map(|p| 1.0 - p).collect();
            let w = wins.len() as f64 / hist.len() as f64;
            let b = if losses.is_empty() || wins.is_empty() { 0.0 } else { (wins.iter().sum::<f64>() / wins.len() as f64) / (losses.iter().sum::<f64>() / losses.len() as f64) };
            let k = if b > 0.0 { w - (1.0 - w) / b } else { 0.0 };
            (0.25 * k).clamp(0.0, 0.25)
        };
        eq += eq * frac * (pnl - 1.0);
        peak = peak.max(eq);
        mdd = mdd.max(1.0 - eq / peak);
        out[i] = (eq, frac);
    }
    (out, mdd)
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: Rules = Rules { entry_delay_s: 3.0, liq_floor_sol: 1.0, tp_x: 2.0, sl_x: 0.5, cost: 0.05 };
    #[test]
    fn exits() {
        assert!((early_exit_s(15.0) - 10.0).abs() < 1e-9);
        let mut p = Pos::new(None);
        p.step(1.0, 1.0, 5.0, false, &R); // before entry delay: no fill
        p.step(4.0, 1.0, 5.0, false, &R); // entry
        p.step(9.0, 2.5, 5.0, false, &R); // TP at 2x
        assert_eq!(p.close(&R), (2.0, "TP", 1.9));
        let mut q = Pos::new(Some(10.0));
        q.step(4.0, 1.0, 5.0, false, &R);
        q.step(8.0, 1.4, 5.0, false, &R);
        q.step(11.0, 1.5, 5.0, false, &R); // planned exit before the creator
        assert_eq!(q.close(&R).1, "CREATOR_EARLY");
        let mut d = Pos::new(Some(30.0));
        d.step(4.0, 1.0, 5.0, false, &R);
        d.step(6.0, 0.7, 0.4, true, &R); // creator dumps, liquidity gone: worth 0
        assert_eq!(d.close(&R), (0.0, "DEV_SOLD", 0.0));
        let mut z = Pos::new(None);
        z.step(4.0, 1.0, 5.0, false, &R);
        z.step(600.0, 1.2, 0.2, false, &R);
        assert_eq!(z.close(&R).1, "DRAINED");
        assert_eq!(Pos::new(None).close(&R).1, "NO_ENTRY");
    }
}

#[cfg(test)]
mod r2 {
    use super::*;
    const R: Rules = Rules { entry_delay_s: 3.0, liq_floor_sol: 1.0, tp_x: 2.0, sl_x: 0.5, cost: 0.05 };
    const DC: DecideCfg = DecideCfg { p_min: 0.3, bad_rug: 0.6, entry_delay_s: 3.0 };
    fn lp() -> crate::label::LabelParams {
        crate::label::LabelParams { entry_delay_s: 3.0, moon_x: 2.0, rug_last_x: 0.1, down_last_x: 0.5, quiet_max_trades: 30, liq_floor_sol: 1.0, drained_frac: 0.1, crash_drop: 0.9, crash_window_s: 300.0 }
    }
    fn rug(mint: &str, cs: i64) -> BtCoin {
        let tr = |s: i64, px: f64, liq: f64, dev: bool, buy: bool| BtTrade { slot: cs + s, is_dev: dev, is_buy: buy, price: px, liq };
        BtCoin { mint: mint.into(), creator: "X".into(), create_slot: cs, p: 0.9, family_verdict: None, trades: vec![tr(10, 1.0, 5.0, false, true), tr(20, 1.1, 5.0, false, true), tr(40, 0.01, 0.0, true, false)] }
    }

    #[test]
    fn k24_outcome_enters_history_only_at_its_outcome_time() {
        let h = 7200.0;
        let hs = (h / SLOT_S) as i64;
        // creator X: two rugs, then a coin 1 h later (inside the horizon) and one after the horizon
        let coins = vec![rug("a", 0), rug("b", 10), rug("c", 9000), rug("d", hs + 100)];
        let res = backtest(&coins, &DC, &R, &lp(), h);
        let by = |m: &str| res.iter().find(|r| r.mint == m).unwrap().clone();
        assert!(by("c").why.starts_with("creator finished 0 rug 0"), "{}", by("c").why);
        assert_eq!(by("c").decision, "BUY");
        assert!(by("d").why.starts_with("creator finished 2 rug 2"), "{}", by("d").why);
        assert_eq!(by("d").decision, "SKIP_BAD");
        // truncation: delete everything after c's decision time -> identical decision for c
        let cut: Vec<BtCoin> = coins
            .iter()
            .filter(|c| c.create_slot <= 9000)
            .map(|c| BtCoin { trades: c.trades.iter().filter(|t| t.slot <= 9000).cloned().collect(), ..c.clone() })
            .collect();
        let r2 = backtest(&cut, &DC, &R, &lp(), h);
        let c2 = r2.iter().find(|r| r.mint == "c").unwrap();
        assert_eq!((c2.decision, &c2.why), (by("c").decision, &by("c").why));
    }

    #[test]
    fn k25_decide_matches_the_old_live_rule() {
        let i = DecideIn { p: 0.5, creator_finished: 3, creator_rugs: 2, creator_min_sell_s: None, family_verdict: None };
        assert_eq!(decide(&i, &DC).0, "SKIP_BAD"); // (2+1)/(3+2) = 0.6
        assert_eq!(decide(&DecideIn { family_verdict: Some("SKIP"), creator_finished: 0, creator_rugs: 0, ..i.clone() }, &DC).0, "SKIP_BAD");
        assert_eq!(decide(&DecideIn { p: 0.1, ..i.clone() }, &DC).0, "LOW_P");
        assert_eq!(decide(&DecideIn { p: f64::NAN, ..i.clone() }, &DC).0, "LOW_P");
        assert_eq!(decide(&DecideIn { creator_finished: 0, creator_rugs: 0, creator_min_sell_s: Some(6.0), ..i.clone() }, &DC).0, "SKIP_FAST");
        let (d, ex, _) = decide(&DecideIn { creator_finished: 0, creator_rugs: 0, creator_min_sell_s: Some(15.0), ..i }, &DC);
        assert_eq!((d, ex), ("BUY", Some(10.0)));
    }

    #[test]
    fn k26_overlapping_trade_does_not_use_an_open_result() {
        // trade 1 opens at 0, closes at 100 (big win); trade 2 opens at 50 (trade 1 still open) -> stake 0
        let (eq, _) = kelly_equity(&[(0, 100, 3.0), (50, 120, 0.5), (200, 300, 1.0)], 100.0);
        assert_eq!(eq[0].1, 0.0); // no closed trade before the first
        assert_eq!(eq[1].1, 0.0, "the second stake must not use the open first trade");
        assert!(eq[2].1 >= 0.0);
        // when trade 2 opens after trade 1 closed, it may use it
        let (eq2, _) = kelly_equity(&[(0, 100, 3.0), (150, 200, 0.5)], 100.0);
        assert_eq!(eq2[1].1, 0.0); // only wins, no loss yet: b undefined -> stake 0 (Kelly unknown)
    }

    #[test]
    fn exit_time_is_recorded() {
        let mut p = Pos::new(None);
        p.step(4.0, 1.0, 5.0, false, &R);
        p.step(9.0, 2.5, 5.0, false, &R);
        assert_eq!(p.exit_at_s, Some(9.0));
    }
}
