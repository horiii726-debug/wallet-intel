//! Our own trade on a followed coin, simulated on its real curve trades — ONE implementation for the exit backtest
//! (`exitbt`) and the execution ML label (`execml`). Owner 1 Dec: the ML target is "our trade makes money", not
//! "the coin rises".
//!
//! Buy at the first trade >= ENTRY_S after the create (block 0, right after the dev's buy). Our sell lands
//! LATENCY after the decision; fill = last curve price at or before then. Planned exit (owner rule, per wallet, never
//! one number for all): P10 of the first dev sells known BEFORE this create — the wallet's own (>= 3), else its
//! family's (same first funder, >= 3), else all coins — minus latency minus buffer; a plan < MIN_HOLD is not traded.
//! Take-profit only on a trade with >= 1 SOL liquidity (thin-curve prices are not sellable). Multiples capped at 5x.

/// owner 11 Dec: we buy within ~10 ms of seeing the create on ShredStream, i.e. in the create's own block (block 0):
/// the entry is the first trade of the coin (the dev's buy in the create block). Prices are known per block only.
pub const ENTRY_S: f64 = 0.0;
pub const LATENCY: f64 = crate::types::SLOT_S; // one slot
pub const COST: f64 = 0.02;
pub const MIN_HOLD: f64 = 1.0;

#[derive(Clone, Debug)]
pub struct TCoin {
    pub mint: String,
    pub dev: String,
    pub fam: Option<String>,
    pub cs: u64,
    pub dev_sell: Option<f64>,
    /// (age s, price, liquidity SOL) sorted by time
    pub path: Vec<(f64, f64, f64)>,
}

impl TCoin {
    pub fn entry(&self) -> Option<(f64, f64)> {
        self.entry_at(ENTRY_S)
    }
    /// the first trade at or after `s` seconds (block 0 = 0.0, block 1 = one slot)
    pub fn entry_at(&self, s: f64) -> Option<(f64, f64)> {
        self.path.iter().find(|p| p.0 >= s && p.1 > 0.0).map(|p| (p.0, p.1))
    }
    /// fill price of a sell decided at time t (lands at t + LATENCY)
    pub fn fill(&self, t: f64) -> Option<f64> {
        self.path.iter().take_while(|p| p.0 <= t + LATENCY).last().map(|p| p.1)
    }
}

fn p10(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() as f64 * 0.1).ceil() as usize).saturating_sub(1).min(v.len() - 1)]
}

/// (planned exit start s, source) of coin i, as-of its create; None = not traded
pub fn plan(coins: &[TCoin], i: usize, buffer: f64) -> Option<(f64, &'static str)> {
    let (q, src) = plan_q(coins, i)?;
    let d = (q - LATENCY - buffer).max(0.0);
    (d >= MIN_HOLD).then_some((d, src))
}

/// (P10 of the known first dev sells, source) of coin i, before latency and buffer
fn plan_q(coins: &[TCoin], i: usize) -> Option<(f64, &'static str)> {
    let c = &coins[i];
    let known = |p: &&TCoin| p.dev_sell.is_some_and(|s| p.cs as f64 + s / crate::types::SLOT_S < c.cs as f64);
    let mut own: Vec<f64> = coins[..i].iter().filter(|p| p.dev == c.dev).filter(known).filter_map(|p| p.dev_sell).collect();
    let mut fam: Vec<f64> = match &c.fam {
        Some(f) => coins[..i].iter().filter(|p| p.fam.as_ref() == Some(f)).filter(known).filter_map(|p| p.dev_sell).collect(),
        None => Vec::new(),
    };
    let mut pop: Vec<f64> = coins[..i].iter().filter(known).filter_map(|p| p.dev_sell).collect();
    let (q, src) = if own.len() >= 3 {
        (p10(&mut own), "wallet")
    } else if fam.len() >= 3 {
        (p10(&mut fam), "family")
    } else if !pop.is_empty() {
        (p10(&mut pop), "population")
    } else {
        return None;
    };
    Some((q, src))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trade {
    /// net return after costs, multiple capped at 5x
    pub net: f64,
    pub tp_hit: bool,
    pub before_dev: bool,
}

/// how we leave a trade. Owner 11 Dec: not one fixed take-profit for everything; sell a share at the take-profit and
/// let the rest (the runner) chase a moonshot (14x coins exist), out when the price falls `trail` below its peak or
/// the dev sells. A coin that never reaches the take-profit is still sold at the wallet's planned exit (the rug guard).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exit {
    /// take-profit multiple (0 = none)
    pub tp: f64,
    /// share sold at the take-profit (1 = all, no runner)
    pub frac: f64,
    /// the runner is sold when the price is this share below its liquid peak since the take-profit
    pub trail: f64,
    /// before the take-profit: sell when the dev's first sell is seen
    pub dev_trigger: bool,
    /// seconds before the planned exit
    pub buffer: f64,
    /// a wallet with no own / family sell record: hold at most this many seconds instead of the population's P10
    /// (about 1 s, which sells every moonshot before it rises); 0 = use the population P10
    pub hold: f64,
    /// before the take-profit: sell everything when the price is this share below our entry (0 = no stop-loss)
    pub stop: f64,
}

/// the runner's multiple is capped here (thin-curve spikes); the first sale keeps the 5x cap
pub const RUNNER_CAP: f64 = 30.0;
/// the runner's own sell fee
pub const RUNNER_COST: f64 = 0.01;

/// simulate our trade on coin i, selling everything at the take-profit; None = not traded
pub fn trade(coins: &[TCoin], i: usize, tp: f64, dev_trigger: bool, buffer: f64) -> Option<Trade> {
    trade_exit(coins, i, Exit { tp, frac: 1.0, trail: 0.0, dev_trigger, buffer, hold: 0.0, stop: 0.0 })
}

/// simulate our trade on coin i with exit `x`; None = not traded (no plan / no entry / plan before entry / no fill)
pub fn trade_exit(coins: &[TCoin], i: usize, x: Exit) -> Option<Trade> {
    trade_exit_from(coins, i, x, ENTRY_S)
}

/// [`trade_exit`] with our buy at the first trade >= `entry_s` (to compare block 0 with block 1)
pub fn trade_exit_from(coins: &[TCoin], i: usize, x: Exit, entry_s: f64) -> Option<Trade> {
    let (tp, dev_trigger) = (x.tp, x.dev_trigger);
    let c = &coins[i];
    let d = match plan_q(coins, i) {
        Some((q, s)) if !(x.hold > 0.0 && s == "population") => (q - LATENCY - x.buffer).max(0.0),
        _ if x.hold > 0.0 => x.hold,
        _ => return None,
    };
    if d < MIN_HOLD {
        return None;
    }
    let (t0, e) = c.entry_at(entry_s)?;
    if d <= t0 {
        return None;
    }
    let mut t = d;
    let mut hit = false;
    // the first of: take-profit (on real liquidity) or stop-loss, before the planned exit
    if let Some(p) = c.path.iter().find(|p| p.0 > t0 && p.0 <= d && ((tp > 0.0 && p.1 >= tp * e && p.2 >= 1.0) || (x.stop > 0.0 && p.1 <= (1.0 - x.stop) * e))) {
        t = p.0;
        hit = tp > 0.0 && p.1 >= tp * e;
    }
    if dev_trigger {
        if let Some(s) = c.dev_sell.filter(|&s| s > t0 && s < t) {
            t = s;
            hit = false;
        }
    }
    let f = c.fill(t)?;
    let first = (f / e).min(5.0);
    if !hit || x.frac >= 1.0 {
        return Some(Trade { net: first - 1.0 - COST, tp_hit: hit, before_dev: c.dev_sell.is_none_or(|s| t + LATENCY < s) });
    }
    // the runner: from the take-profit on, track the liquid peak; out on the trailing drop, the dev's sell, or the
    // end of the observed path
    let dev = c.dev_sell.filter(|&s| s > t);
    let mut peak = f;
    let mut out = None;
    for p in c.path.iter().filter(|p| p.0 > t && dev.is_none_or(|s| p.0 < s)) {
        if p.2 >= 1.0 {
            peak = peak.max(p.1);
        }
        if p.1 <= peak * (1.0 - x.trail) {
            out = Some(p.0);
            break;
        }
    }
    let tr = out.or(dev).or(c.path.last().map(|p| p.0)).unwrap_or(t);
    let f2 = c.fill(tr)?;
    let net = x.frac * first + (1.0 - x.frac) * (f2 / e).min(RUNNER_CAP) - 1.0 - COST - (1.0 - x.frac) * RUNNER_COST;
    Some(Trade { net, tp_hit: true, before_dev: c.dev_sell.is_none_or(|s| tr + LATENCY < s) })
}

/// the exit exitbt chose on TRAIN (data/intel/models/trade_setting.tsv), else TP 2x / sell all / out on the dev's sell
pub const SETTING_PATH: &str = "data/intel/models/trade_setting.tsv";
pub fn active_exit() -> (Exit, &'static str) {
    let t = std::fs::read_to_string(SETTING_PATH).unwrap_or_default();
    let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k).and_then(|v| v.strip_prefix('\t')).map(str::trim));
    let f = |k: &str, d: f64| get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
    match (get("take_profit_x").and_then(|v| v.parse().ok()), get("exit_on_dev_sell").and_then(|v| v.parse().ok()), get("buffer_s").and_then(|v| v.parse().ok())) {
        (Some(tp), Some(dev_trigger), Some(buffer)) => (Exit { tp, frac: f("sell_share", 1.0), trail: f("trail", 0.0), dev_trigger, buffer, hold: f("hold_s", 0.0), stop: f("stop_loss", 0.0) }, "exitbt simulation result"),
        _ => (Exit { tp: 2.0, frac: 1.0, trail: 0.0, dev_trigger: true, buffer: 0.0, hold: 0.0, stop: 0.0 }, "default (exitbt has not run yet)"),
    }
}

/// mint -> net return of our trade with exit `x` (coins we would not trade are absent)
pub fn results(coins: &[TCoin], x: Exit) -> std::collections::HashMap<String, f64> {
    coins.iter().enumerate().filter_map(|(i, c)| trade_exit(coins, i, x).map(|t| (c.mint.clone(), t.net))).collect()
}

/// all followed coins with their curve paths, sorted by create slot (read-only DuckDB)
pub fn load() -> Result<Vec<TCoin>, String> {
    let q = |sql: &str| -> Result<Vec<Vec<String>>, String> {
        let o = crate::clean::duck_output(&["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", crate::clean::DB, "-c", sql]).map_err(|e| e.to_string())?;
        if !o.status.success() {
            return Err(String::from_utf8_lossy(&o.stderr).chars().take(300).collect());
        }
        Ok(String::from_utf8_lossy(&o.stdout).lines().map(|l| l.split('\t').map(String::from).collect()).collect())
    };
    let rows = q("WITH l AS (SELECT mint, any_value(fee_payer) dev, min(TRY_CAST(slot AS BIGINT)) cs FROM launches GROUP BY mint),
        fu AS (SELECT mint, arg_min(\"from\", TRY_CAST(recv_ms AS BIGINT)) f FROM funding_pos_v2 GROUP BY mint)
        SELECT c.mint, l.dev, coalesce(fu.f, '-'), l.cs, coalesce(CAST(c.dev_first_sell_s AS VARCHAR), '-')
        FROM creator_coin_behavior c JOIN l USING (mint) LEFT JOIN fu USING (mint) WHERE c.observed_window ORDER BY l.cs")?;
    let tr = q("WITH l AS (SELECT mint, min(TRY_CAST(slot AS BIGINT)) cs FROM launches GROUP BY mint)
        SELECT x.mint, (TRY_CAST(x.slot AS BIGINT) - l.cs) * 0.214 age, TRY_CAST(x.price_num AS DOUBLE) / NULLIF(TRY_CAST(x.price_den AS DOUBLE), 0) px,
          TRY_CAST(x.liq_lamports AS DOUBLE) / 1e9 liq
        FROM trades x JOIN l USING (mint) WHERE x.mint IN (SELECT mint FROM creator_coin_behavior WHERE observed_window)
        ORDER BY x.mint, TRY_CAST(x.slot AS BIGINT), TRY_CAST(x.tx_index AS BIGINT)")?;
    let mut paths: std::collections::HashMap<String, Vec<(f64, f64, f64)>> = std::collections::HashMap::new();
    for r in &tr {
        if let (Some(m), Some(a), Some(p), Some(l)) = (r.first(), r.get(1).and_then(|x| x.parse().ok()), r.get(2).and_then(|x| x.parse().ok()), r.get(3).and_then(|x| x.parse().ok())) {
            paths.entry(m.clone()).or_default().push((a, p, l));
        }
    }
    Ok(rows.iter().filter_map(|r| {
        let m = r.first()?;
        Some(TCoin { mint: m.clone(), dev: r.get(1)?.clone(), fam: r.get(2).filter(|f| *f != "-").cloned(), cs: r.get(3)?.parse().ok()?, dev_sell: r.get(4).and_then(|x| x.parse().ok()), path: paths.remove(m).unwrap_or_default() })
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coin(dev: &str, cs: u64, sell: Option<f64>, path: Vec<(f64, f64, f64)>) -> TCoin {
        TCoin { mint: format!("m{cs}"), dev: dev.into(), fam: None, cs, dev_sell: sell, path }
    }

    #[test]
    fn plan_is_per_wallet_and_as_of() {
        // dev A sold at 20 s three times (known), dev B at 3 s three times
        let mut v = Vec::new();
        for k in 0..3u64 {
            v.push(coin("A", k * 1000, Some(20.0), vec![]));
            v.push(coin("B", k * 1000 + 1, Some(3.0), vec![]));
        }
        v.push(coin("A", 100_000, None, vec![]));
        v.push(coin("B", 100_001, None, vec![]));
        let a = plan(&v, 6, 0.0).unwrap();
        assert_eq!(a.1, "wallet");
        assert!((a.0 - (20.0 - LATENCY)).abs() < 1e-9);
        let b = plan(&v, 7, 0.0).unwrap();
        assert!((b.0 - (3.0 - LATENCY)).abs() < 1e-9); // a different wallet gets a different exit
        // a sell that happens AFTER the create is not known yet
        let w = vec![coin("A", 0, Some(500.0), vec![]), coin("A", 10, None, vec![])];
        assert!(plan(&w, 1, 0.0).is_none());
    }

    #[test]
    fn trade_take_profit_needs_liquidity_and_costs_apply() {
        let mut v: Vec<TCoin> = (0..3u64).map(|k| coin("A", k * 1000, Some(30.0), vec![])).collect();
        // entry 1.0 at 0.4 s; 1.6x at 2 s with 0.5 SOL (not sellable), 1.6x at 4 s with 2 SOL, 1.0 at 30 s
        v.push(coin("A", 100_000, None, vec![(0.4, 1.0, 1.0), (2.0, 1.6, 0.5), (4.0, 1.6, 2.0), (30.0, 1.0, 2.0)]));
        let t = trade(&v, 3, 1.5, false, 0.0).unwrap();
        assert!(t.tp_hit);
        assert!((t.net - (1.6 - 1.0 - COST)).abs() < 1e-9);
        // plan 30 - 0.4 = 29.6 s; our sell lands at 30.0 s -> the 1.0 price at 30.0 s
        let no_tp = trade(&v, 3, 0.0, false, 0.0).unwrap();
        assert!((no_tp.net + COST).abs() < 1e-9);
        assert!(no_tp.before_dev);
    }

    #[test]
    fn runner_rides_a_moonshot_and_trails_out() {
        // dev sold at 30 s before (plan 29.8 s); this coin: 2x at 2 s, 14x at 60 s, falls to 9x at 70 s, dev never sells
        let mut v: Vec<TCoin> = (0..3u64).map(|k| coin("A", k * 1000, Some(30.0), vec![])).collect();
        v.push(coin("A", 100_000, None, vec![(0.4, 1.0, 1.0), (2.0, 2.0, 2.0), (60.0, 14.0, 20.0), (70.0, 9.0, 15.0), (80.0, 1.0, 2.0)]));
        let half = Exit { tp: 2.0, frac: 0.5, trail: 0.3, dev_trigger: true, buffer: 0.0, hold: 0.0, stop: 0.0 };
        let t = trade_exit(&v, 3, half).unwrap();
        // half sold at 2x, the runner trails 30 % below 14x -> sold at 9x (70 s)
        assert!((t.net - (0.5 * 2.0 + 0.5 * 9.0 - 1.0 - COST - 0.5 * RUNNER_COST)).abs() < 1e-9);
        // selling all at 2x misses the moonshot
        let all = trade_exit(&v, 3, Exit { frac: 1.0, ..half }).unwrap();
        assert!((all.net - (2.0 - 1.0 - COST)).abs() < 1e-9);
        assert!(t.net > all.net);
        // a coin that never reaches the take-profit is still sold at the planned exit (rug guard), no runner
        v.push(coin("A", 200_000, None, vec![(0.4, 1.0, 1.0), (10.0, 1.5, 2.0), (29.9, 0.2, 0.3)]));
        let rug = trade_exit(&v, 4, half).unwrap();
        assert!(!rug.tp_hit && (rug.net - (0.2 - 1.0 - COST)).abs() < 1e-9);
        // the dev's sell ends the runner
        v.push(coin("A", 300_000, Some(50.0), vec![(0.4, 1.0, 1.0), (2.0, 2.0, 2.0), (40.0, 6.0, 9.0), (50.0, 5.5, 9.0), (51.0, 0.1, 0.1)]));
        let d = trade_exit(&v, 5, half).unwrap();
        // a dev with no record: the population P10 (1.2 s) sells before the 2x at 5 s; holding up to 60 s catches it
        let mut p: Vec<TCoin> = (0..3u64).map(|k| coin(&format!("D{k}"), k * 1000, Some(1.5), vec![])).collect();
        p.push(coin("NEW", 100_000, None, vec![(0.4, 1.0, 1.0), (5.0, 2.0, 2.0), (40.0, 14.0, 20.0), (45.0, 7.0, 10.0)]));
        p.push(coin("NEW2", 100_100, None, vec![(0.4, 1.0, 1.0), (3.0, 0.6, 1.0), (10.0, 0.05, 0.1)]));
        let pop = trade_exit(&p, 3, half).unwrap(); // population plan 1.5 - 0.214 = 1.29 s: sold at the entry price
        assert!(!pop.tp_hit && (pop.net + COST).abs() < 1e-9);
        let held = trade_exit(&p, 3, Exit { hold: 60.0, ..half }).unwrap();
        assert!(held.tp_hit && (held.net - (0.5 * 2.0 + 0.5 * 7.0 - 1.0 - COST - 0.5 * RUNNER_COST)).abs() < 1e-9);
        let stop = trade_exit(&p, 4, Exit { hold: 60.0, stop: 0.3, ..half }).unwrap();
        assert!(!stop.tp_hit && (stop.net - (0.6 - 1.0 - COST)).abs() < 1e-9); // out at 0.6x, not 0.05x
        assert!((d.net - (0.5 * 2.0 + 0.5 * 5.5 - 1.0 - COST - 0.5 * RUNNER_COST)).abs() < 1e-9);
    }
}
