//! Local funding-network features (Algorithm 2 without waiting for an external trace; step T3, 1 Dec 2026;
//! spec §8.2 DIRECT_FUNDING, §8.4 shared funders, §9.3 launch history, §10 creator outcomes).
//!
//! Why: the external history trace (ftrace / ztrace) finished BEFORE the funding for 0.3 % of creator fundings
//! (reports/intel/PROGRESS_01DEC_T3.md), so it never helps the create that is about to happen. These features use only
//! what our own stream already holds at time t: launches seen, creator fundings seen, closed coin outcomes.
//! ONE implementation: offline (`dataset`, `pcreval`, `autotune`, `execcards`) builds the index from DuckDB with
//! `from_duckdb`, the live sink loads the same index at start and adds events as they happen -> no train / serve skew.
//!
//! As-of rule: a launch counts only when created before t; a funding only when sent before t and its recipient
//! created before t; a coin outcome only when its 2 h window closed before t. The recipient's own incoming creator
//! fundings are never read (they exist only because the recipient created = the label).
//!
//! 11 Dec (owner): the funder REPORT (`report`, names `REP_NAMES`) = Algorithm 2's answer for one transfer A -> B:
//! did A fund wallets that then created a coin, with the SAME amount or a DIFFERENT one (both count), and what
//! became of those coins (rose >= 2x, rug, quiet / down, dev first-sell seconds).

use std::collections::HashMap;

pub const NAMES: [&str; 14] = [
    "net_funder_creators_before", "net_funder_coins_before", "net_funder_closed_coins", "net_funder_rug_share", "net_funder_med_first_sell_s", "net_funder_serial_max",
    "net_recip_launches_before", "net_recip_serial_24h", "net_recip_rug_share", "net_recip_closed_coins",
    "net_funder_own_launches", "net_funder_creators_24h", "net_funder_last_create_h", "net_funder_none",
];

/// the funder report, in the order `report` returns it
pub const REP_NAMES: [&str; 16] = [
    "rep_log_sol", "rep_creators", "rep_same_sol", "rep_same_share", "rep_sol_dist", "rep_coins", "rep_closed",
    "rep_good_share", "rep_bad_share", "rep_rug_share", "rep_med_sell_s", "rep_fast_sell_share", "rep_med_ath",
    "rep_log_trades", "rep_trade_mean", "rep_trade_win_share",
];

/// a coin "rose" when its liquid peak reached this multiple of the entry price (config live_moon_x = 2)
pub const MOON_X: f64 = 2.0;
/// same amount: within 0.5 % or 0.001 SOL
pub fn same_sol(a: f64, b: f64) -> bool {
    (a - b).abs() <= (a.abs() * 0.005).max(0.001)
}

/// a sender's plain record (Algorithm 2): its funded creators' closed coins, how many rose >= MOON_X, how many
/// rugged / went quiet or down WITHOUT ever rising
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct History {
    pub closed: usize,
    pub rose: usize,
    pub rug_no_rise: usize,
    pub bad_no_rise: usize,
    /// those closed coins on which OUR simulated fast trade is known: count, mean net return, profitable ones
    pub trades: usize,
    pub trade_mean: f64,
    pub trade_wins: usize,
}

/// parent hops followed for a sender's record
pub const PARENT_HOPS: usize = 4;
/// a parent funding more creator wallets than this is a hub / exchange, not a dev's main wallet
pub const PARENT_HUB: usize = 50;

/// ftrace funder_history.tsv -> sender -> parent (column 18, latest row per sender); a parent whose own trace says
/// BUSY (an exchange / hot wallet) is left out
pub fn ftrace_parents(text: &str) -> HashMap<String, String> {
    let mut status: HashMap<&str, &str> = HashMap::new();
    let mut par: HashMap<&str, &str> = HashMap::new();
    for l in text.lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        let Some(&a) = f.first() else { continue };
        if let Some(&s) = f.get(1) {
            status.insert(a, s);
        }
        if let Some(&p) = f.get(17).filter(|p| p.len() >= 32 && **p != a) {
            par.insert(a, p);
        }
    }
    par.into_iter().filter(|(_, p)| !status.get(p).is_some_and(|s| s.starts_with("BUSY"))).map(|(a, p)| (a.to_string(), p.to_string())).collect()
}

/// the RAM guard (owner 11 Dec): a wallet in RAM is bought at once when it creates, so a sender whose earlier coins
/// lose money for OUR fast trade (a rug that never rose is such a loss) is kept out. Measured in the label's own
/// currency: >= `min_trades` earlier trades known and their mean net return <= `max_mean`. It BLOCKS only when
/// `active` (autotune found it right on newer data with >= 30 rejected coins); otherwise it is only counted (shadow).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RamGuard {
    pub min_trades: usize,
    pub max_mean: f64,
    pub active: bool,
}
pub const RAM_GUARD_PATH: &str = "data/intel/models/ram_filter.tsv";
impl Default for RamGuard {
    fn default() -> Self {
        RamGuard { min_trades: 2, max_mean: 0.0, active: false }
    }
}
impl RamGuard {
    pub fn load() -> RamGuard {
        let t = std::fs::read_to_string(RAM_GUARD_PATH).unwrap_or_default();
        let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k).and_then(|v| v.strip_prefix('\t')).map(str::trim));
        match (get("min_trades").and_then(|v| v.parse().ok()), get("max_trade_mean").and_then(|v| v.parse().ok())) {
            (Some(min_trades), Some(max_mean)) => RamGuard { min_trades, max_mean, active: get("active") == Some("true") },
            _ => RamGuard::default(),
        }
    }
    /// the record is bad by this rule
    pub fn rejects(&self, h: &History) -> bool {
        h.trades >= self.min_trades && h.trade_mean <= self.max_mean
    }
    /// keep out of RAM (only an active guard blocks)
    pub fn blocks(&self, h: &History) -> bool {
        self.active && self.rejects(h)
    }
}

/// Algorithm 2 over RPC (`ftrace`, Helius): its result files
pub const FTRACE_DIR: &str = "data/intel/ftrace";

/// one coin found by Algorithm 2's RPC trace (ftrace funder_coins.tsv): funder -> recipient -> created mint
#[derive(Clone, Debug, PartialEq)]
pub struct FtCoin {
    pub funder: String,
    pub recipient: String,
    pub mint: String,
    pub create_ms: u64,
    pub fund_ms: u64,
    pub sol: f64,
    /// open / unknown (not decided yet), moon, rug, quiet, down
    pub class: String,
    pub peak_x: Option<f64>,
    pub last_x: Option<f64>,
    pub sell_s: Option<f64>,
}
impl FtCoin {
    /// the coin's 48 h window is over and it has an outcome
    pub fn is_final(&self) -> bool {
        matches!(self.class.as_str(), "moon" | "rug" | "quiet" | "down")
    }
    pub fn is_bad(&self) -> bool {
        matches!(self.class.as_str(), "rug" | "quiet" | "down")
    }
}

/// the coins of funder_coins.tsv: latest row per (funder, mint) (a re-check replaces the first check), time order
pub fn ftrace_coins(text: &str) -> Vec<FtCoin> {
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap_or("").split('\t').collect();
    let col = |n: &str| head.iter().position(|h| *h == n);
    let (Some(cf), Some(cr), Some(cm), Some(cb), Some(cl), Some(cd), Some(cc), Some(cp), Some(cx), Some(cs)) =
        (col("funder"), col("recipient"), col("mint"), col("create_bt"), col("fund_lamports"), col("fund_to_create_s"), col("class"), col("peak_x"), col("last_x"), col("dev_first_sell_s"))
    else {
        return Vec::new();
    };
    let num = |v: &str| v.parse::<f64>().ok().filter(|x| x.is_finite());
    let mut latest: HashMap<(String, String), FtCoin> = HashMap::new();
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        // rows written before 12 Dec have no peak_s / rug_s columns (the two last ones)
        if f.len() + 2 < head.len() || f.len() > head.len() || f[cf].is_empty() || f[cm].is_empty() {
            continue;
        }
        let (Ok(bt), Some(gap)) = (f[cb].parse::<u64>(), num(f[cd])) else { continue };
        let create_ms = bt * 1000;
        let c = FtCoin {
            funder: f[cf].to_string(),
            recipient: f[cr].to_string(),
            mint: f[cm].to_string(),
            create_ms,
            fund_ms: create_ms.saturating_sub((gap.max(0.0) * 1000.0) as u64),
            sol: num(f[cl]).map_or(0.0, |l| l / 1e9),
            class: f[cc].to_string(),
            peak_x: num(f[cp]),
            last_x: num(f[cx]),
            sell_s: num(f[cs]),
        };
        latest.insert((c.funder.clone(), c.mint.clone()), c);
    }
    let mut v: Vec<FtCoin> = latest.into_values().collect();
    v.sort_by(|a, b| (a.fund_ms, &a.funder, &a.mint).cmp(&(b.fund_ms, &b.funder, &b.mint)));
    v
}

/// latest trace state per funder from funder_history.tsv: (status, number of traces, RECHECK rows not counted)
pub fn trace_state_from(text: &str) -> HashMap<String, (String, u32)> {
    let mut m: HashMap<String, (String, u32)> = HashMap::new();
    for l in text.lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 2 || f[0].is_empty() {
            continue;
        }
        let e = m.entry(f[0].to_string()).or_insert((String::new(), 0));
        e.1 += (f[1] != "RECHECK") as u32;
        e.0 = f[1].to_string();
    }
    m
}
pub fn trace_state() -> HashMap<String, (String, u32)> {
    trace_state_from(&std::fs::read_to_string(format!("{FTRACE_DIR}/funder_history.tsv")).unwrap_or_default())
}
/// Algorithm 2 is finished for a funder: a final trace status, or its 3 retries are used up (ftrace's K3 rule)
pub fn alg2_done(status: &str, traces: u32) -> bool {
    matches!(status, "COMPLETE" | "NO_RELEVANT_HISTORY_FOUND" | "BUSY" | "BUSY_LIMITED" | "OK" | "RECHECK") || traces >= 3
}

const DAY_MS: u64 = 86_400_000;
const WINDOW_MS: u64 = 7_200_000;

/// outcome of one followed coin
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beh {
    /// behaviour window closes at (ms)
    pub close_ms: u64,
    pub rug: bool,
    pub sell_s: Option<f64>,
    /// liquid peak as a multiple of the entry price (0 = unknown)
    pub ath_x: f64,
    /// rug, quiet, down or drained
    pub bad: bool,
}

#[derive(Default, Clone, Debug)]
pub struct NetIndex {
    /// wallet (fee payer / creator / user of a create) -> sorted (create ms, mint)
    pub launches: HashMap<String, Vec<(u64, String)>>,
    /// funder -> (recipient, funding ms, SOL) of every funding into a create wallet
    pub funded: HashMap<String, Vec<(String, u64, f64)>>,
    /// mint -> outcome
    pub beh: HashMap<String, Beh>,
    /// sender -> the wallet that funded it (Algorithm 2 trace-up; exchanges / hubs left out). A one-time relay's
    /// record is its parent's (owner 11 Dec)
    pub parent: HashMap<String, String>,
    /// mint -> net return of OUR simulated fast trade on it (trade_label, the active exit)
    pub trade_net: HashMap<String, f64>,
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(|a, b| a.total_cmp(b));
    v.get(v.len() / 2).copied()
}

impl NetIndex {
    pub fn add_launch(&mut self, wallet: &str, t: u64, mint: &str) {
        let v = self.launches.entry(wallet.to_string()).or_default();
        let e = (t, mint.to_string());
        if let Err(i) = v.binary_search(&e) {
            v.insert(i, e);
        }
    }
    pub fn add_funding(&mut self, funder: &str, recipient: &str, t: u64, sol: f64) {
        let v = self.funded.entry(funder.to_string()).or_default();
        if !v.iter().any(|x| x.0 == recipient && x.1 == t) {
            v.push((recipient.to_string(), t, sol));
        }
    }
    pub fn add_behaviour(&mut self, mint: &str, create_ms: u64, rug: bool, dev_first_sell_s: Option<f64>, ath_x: f64, bad: bool) {
        self.beh.insert(mint.to_string(), Beh { close_ms: create_ms + WINDOW_MS, rug, sell_s: dev_first_sell_s, ath_x, bad });
    }

    fn launches_before(&self, w: &str, t: u64) -> &[(u64, String)] {
        self.launches.get(w).map_or(&[][..], |v| &v[..v.partition_point(|x| x.0 < t)])
    }
    fn closed(&self, v: &[(u64, String)], t: u64) -> Vec<Beh> {
        v.iter().filter_map(|x| self.beh.get(&x.1).filter(|b| b.close_ms < t).copied()).collect()
    }

    /// the 14 features (order = NAMES) of a funding funder `f` -> recipient `b` at time `t` (ms)
    pub fn feats(&self, f: &str, b: &str, t: u64) -> Vec<f64> {
        let serial = |v: &[(u64, String)]| v.iter().map(|x| v.iter().filter(|y| y.0 <= x.0 && y.0 + DAY_MS > x.0).count()).max().unwrap_or(0) as f64;
        let mut recips: Vec<&str> = self.funded.get(f).map(|v| v.iter().filter(|x| x.1 < t && x.0 != b).map(|x| x.0.as_str()).collect()).unwrap_or_default();
        recips.sort_unstable();
        recips.dedup();
        let (mut nc, mut coins, mut cl, mut ser) = (0.0f64, 0.0f64, Vec::new(), 0.0f64);
        let (mut last, mut c24): (Option<u64>, usize) = (None, 0);
        for r in &recips {
            let v = self.launches_before(r, t);
            if !v.is_empty() {
                nc += 1.0;
                coins += v.len() as f64;
                ser = ser.max(serial(v));
                cl.extend(self.closed(v, t));
                let newest = v.last().unwrap().0;
                last = Some(last.map_or(newest, |l| l.max(newest)));
                c24 += (newest + DAY_MS > t) as usize;
            }
        }
        let rug = |c: &[Beh]| (c.iter().filter(|x| x.rug).count() as f64 + 1.0) / (c.len() as f64 + 2.0);
        let med = median(cl.iter().filter_map(|x| x.sell_s).collect()).unwrap_or(-1.0);
        let own = self.launches_before(b, t);
        let ocl = self.closed(own, t);
        vec![
            (1.0 + nc).ln(),
            (1.0 + coins).ln(),
            (1.0 + cl.len() as f64).ln(),
            rug(&cl),
            med,
            ser,
            (1.0 + own.len() as f64).ln(),
            serial(own),
            rug(&ocl),
            (1.0 + ocl.len() as f64).ln(),
            (1.0 + self.launches_before(f, t).len() as f64).ln(),
            (1.0 + c24 as f64).ln(),
            last.map_or(48.0, |l| ((t - l) as f64 / 3_600_000.0).min(48.0)),
            last.is_none() as u8 as f64,
        ]
    }

    /// earlier recipients of `f` (never `b`) that created a coin after being funded, before `t` -> the SOL they got
    /// Also through `f`'s parent chain (up to PARENT_HOPS, no cycles): a one-time relay's record is its parent's.
    fn funded_creators(&self, f: &str, b: &str, t: u64) -> HashMap<&str, Vec<f64>> {
        let mut by_recip: HashMap<&str, Vec<f64>> = HashMap::new();
        let mut w = f;
        let mut seen = vec![f];
        for _ in 0..=PARENT_HOPS {
            for (r, tf, s) in self.funded.get(w).map_or(&[][..], |v| v.as_slice()) {
                if *tf < t && r != b && !seen.contains(&r.as_str()) && self.launches_before(r, t).iter().any(|x| x.0 > *tf) {
                    by_recip.entry(r.as_str()).or_default().push(*s);
                }
            }
            match self.parent.get(w) {
                Some(p) if !seen.contains(&p.as_str()) && p != b => {
                    seen.push(p.as_str());
                    w = p.as_str();
                }
                _ => break,
            }
        }
        by_recip
    }

    /// Algorithm 2's plain record of the sender `f` at `t`: the closed coins of the wallets it funded before (not `b`),
    /// plus the coins `b` itself made before
    pub fn history(&self, f: &str, b: &str, t: u64) -> History {
        let mut mints: Vec<&str> = Vec::new();
        for r in self.funded_creators(f, b, t).keys().copied().chain(std::iter::once(b)) {
            for (_, m) in self.launches_before(r, t) {
                if self.beh.get(m).is_some_and(|x| x.close_ms < t) && !mints.contains(&m.as_str()) {
                    mints.push(m.as_str());
                }
            }
        }
        let cl: Vec<Beh> = mints.iter().map(|m| self.beh[*m]).collect();
        let nets: Vec<f64> = mints.iter().filter_map(|m| self.trade_net.get(*m).copied()).collect();
        History {
            closed: cl.len(),
            rose: cl.iter().filter(|x| x.ath_x >= MOON_X).count(),
            rug_no_rise: cl.iter().filter(|x| x.rug && x.ath_x < MOON_X).count(),
            bad_no_rise: cl.iter().filter(|x| x.bad && x.ath_x < MOON_X).count(),
            trades: nets.len(),
            trade_mean: if nets.is_empty() { 0.0 } else { nets.iter().sum::<f64>() / nets.len() as f64 },
            trade_wins: nets.iter().filter(|&&x| x > 0.0).count(),
        }
    }

    /// Algorithm 2's funder report (order = REP_NAMES) for the transfer `f` -> `b` of `sol` SOL at `t` (ms).
    /// Counts every earlier recipient of `f` (never `b`) that created a coin before `t`, whatever amount it got.
    pub fn report(&self, f: &str, b: &str, t: u64, sol: f64) -> Vec<f64> {
        let by_recip = self.funded_creators(f, b, t);
        let h = self.history(f, b, t);
        let n = by_recip.len() as f64;
        let same = by_recip.values().filter(|v| v.iter().any(|&s| same_sol(s, sol))).count() as f64;
        let amounts: Vec<f64> = by_recip.values().flatten().copied().collect();
        let (mut coins, mut cl) = (0usize, Vec::new());
        for r in by_recip.keys() {
            let v = self.launches_before(r, t);
            coins += v.len();
            cl.extend(self.closed(v, t));
        }
        let k = cl.len() as f64;
        let cnt = |p: &dyn Fn(&Beh) -> bool| cl.iter().filter(|x| p(x)).count() as f64;
        let sells: Vec<f64> = cl.iter().filter_map(|x| x.sell_s).collect();
        let nsell = sells.len() as f64;
        let fast = sells.iter().filter(|&&s| s <= 10.0).count() as f64;
        let ln = |x: f64| (x.max(0.0) + 1e-3).ln();
        vec![
            ln(sol),
            (1.0 + n).ln(),
            (1.0 + same).ln(),
            if n > 0.0 { same / n } else { 0.0 },
            median(amounts).map_or(0.0, |m| (ln(sol) - ln(m)).abs()),
            (1.0 + coins as f64).ln(),
            (1.0 + k).ln(),
            (cnt(&|x| x.ath_x >= MOON_X) + 0.75) / (k + 5.0),
            (cnt(&|x| x.bad) + 1.0) / (k + 2.0),
            (cnt(&|x| x.rug) + 1.0) / (k + 2.0),
            median(sells).map_or(-1.0, f64::ln_1p),
            (fast + 1.0) / (nsell + 2.0),
            median(cl.iter().filter(|x| x.ath_x > 0.0).map(|x| x.ath_x).collect()).map_or(0.0, f64::ln_1p),
            (1.0 + h.trades as f64).ln(),
            h.trade_mean,
            (h.trade_wins as f64 + 1.0) / (h.trades as f64 + 2.0),
        ]
    }

    /// Algorithm 2's RPC results (ftrace funder_coins.tsv): funder -> recipient that created a coin, with the coin's
    /// outcome. Latest row per (funder, mint). What our own stream already holds wins: a mint already known is not
    /// added twice, a funding within 2 minutes of a stored one is the same funding. Returns the rows used.
    pub fn add_ftrace_coins(&mut self, text: &str) -> usize {
        let rows = ftrace_coins(text);
        for c in &rows {
            if !self.launches.get(&c.recipient).is_some_and(|v| v.iter().any(|x| x.1 == c.mint)) {
                self.add_launch(&c.recipient, c.create_ms, &c.mint);
            }
            if !self.funded.get(&c.funder).is_some_and(|v| v.iter().any(|x| x.0 == c.recipient && x.1.abs_diff(c.fund_ms) <= 120_000)) {
                self.add_funding(&c.funder, &c.recipient, c.fund_ms, c.sol);
            }
            if c.is_final() && !self.beh.contains_key(&c.mint) {
                self.add_behaviour(&c.mint, c.create_ms, c.class == "rug", c.sell_s, c.peak_x.unwrap_or(0.0), c.is_bad());
            }
        }
        rows.len()
    }

    /// the index AFTER Algorithm 2: our own stream + the RPC history traces. Used where the decision waits for
    /// Algorithm 2 (execcards, ML-2 / ML-3). ML-1 scores at transfer time, before any trace, so it uses `from_duckdb`.
    pub fn with_ftrace() -> Result<NetIndex, String> {
        let mut n = NetIndex::from_duckdb()?;
        n.add_ftrace_coins(&std::fs::read_to_string(format!("{FTRACE_DIR}/funder_coins.tsv")).unwrap_or_default());
        n.add_parents(ftrace_parents(&std::fs::read_to_string(format!("{FTRACE_DIR}/funder_history.tsv")).unwrap_or_default()));
        Ok(n)
    }

    /// sender -> parent links; a parent that funded more than PARENT_HUB creator wallets in our data is a hub or an
    /// exchange (its children are strangers to each other), so it is left out
    pub fn add_parents(&mut self, p: HashMap<String, String>) {
        for (a, par) in p {
            if self.funded.get(&par).is_none_or(|v| v.len() <= PARENT_HUB) {
                self.parent.insert(a, par);
            }
        }
    }

    /// our simulated trade result per mint (see `trade_net`)
    pub fn add_trade_results(&mut self, m: HashMap<String, f64>) {
        self.trade_net.extend(m);
    }

    /// the index from the stored data (launches, funding_pos_v2, creator_coin_behavior); same rows the live sink adds
    pub fn from_duckdb() -> Result<NetIndex, String> {
        let la = crate::clean::src("launches").ok_or("launches not available")?;
        let fp = crate::clean::src("funding_pos_v2").ok_or("funding_pos_v2 not available")?;
        let q = |sql: &str| -> Result<Vec<Vec<String>>, String> {
            let o = crate::clean::duck_output(&["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", crate::clean::DB, "-c", sql]).map_err(|e| e.to_string())?;
            if !o.status.success() {
                return Err(String::from_utf8_lossy(&o.stderr).chars().take(300).collect());
            }
            Ok(String::from_utf8_lossy(&o.stdout).lines().map(|l| l.split('\t').map(String::from).collect()).collect())
        };
        let mut n = NetIndex::default();
        for r in q(&format!("SELECT DISTINCT TRY_CAST(recv_ms AS BIGINT) t, mint, w FROM (SELECT recv_ms, mint, unnest([fee_payer, creator, \"user\"]) w FROM {la}) WHERE w IS NOT NULL AND t IS NOT NULL"))? {
            if let (Some(t), Some(m), Some(w)) = (r.first().and_then(|x| x.parse::<u64>().ok()), r.get(1), r.get(2)) {
                n.add_launch(w, t, m);
            }
        }
        for r in q(&format!("SELECT \"from\", \"to\", TRY_CAST(recv_ms AS BIGINT) t, max(coalesce(TRY_CAST(lamports AS DOUBLE), 0)) / 1e9 FROM {fp} WHERE t IS NOT NULL GROUP BY ALL"))? {
            if let (Some(f), Some(b), Some(t)) = (r.first(), r.get(1), r.get(2).and_then(|x| x.parse::<u64>().ok())) {
                n.add_funding(f, b, t, r.get(3).and_then(|x| x.parse().ok()).unwrap_or(0.0));
            }
        }
        let has_beh = q("SELECT count(*) FROM duckdb_tables() WHERE table_name = 'creator_coin_behavior'")?.first().and_then(|r| r.first()).is_some_and(|c| c == "1");
        if has_beh {
            for r in q("SELECT mint, create_ms, class, coalesce(CAST(dev_first_sell_s AS VARCHAR), ''), coalesce(CAST(liq_ath_x AS VARCHAR), ''), coalesce(CAST(drained AS VARCHAR), '') FROM creator_coin_behavior WHERE observed_window")? {
                if let (Some(m), Some(c)) = (r.first(), r.get(1).and_then(|x| x.parse::<u64>().ok())) {
                    let class = r.get(2).map_or("", String::as_str);
                    let bad = matches!(class, "rug" | "quiet" | "down") || r.get(5).is_some_and(|x| x == "true");
                    n.add_behaviour(m, c, class == "rug", r.get(3).and_then(|x| x.parse().ok()), r.get(4).and_then(|x| x.parse().ok()).unwrap_or(0.0), bad);
                }
            }
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idx() -> NetIndex {
        let mut n = NetIndex::default();
        // funder F funded R1 (created at 1_000 and 5_000) and R2 (created at 50_000); F itself created at 500
        n.add_funding("F", "R1", 900, 1.5);
        n.add_funding("F", "R2", 40_000, 2.0);
        n.add_funding("F", "B", 60_000, 1.5); // the recipient being scored: never counted
        n.add_launch("R1", 1_000, "m1");
        n.add_launch("R1", 5_000, "m2");
        n.add_launch("R2", 50_000, "m3");
        n.add_launch("F", 500, "m0");
        n.add_behaviour("m1", 1_000, true, Some(4.0), 1.2, true);
        n
    }

    #[test]
    fn as_of_counts() {
        let n = idx();
        let f = n.feats("F", "B", 10_000);
        assert!((f[0] - 2f64.ln()).abs() < 1e-12); // only R1 had created before t (R2 funded later)
        assert!((f[1] - 3f64.ln()).abs() < 1e-12); // R1's 2 coins
        assert_eq!(f[2], 0.0); // m1 window closes at 7_201_000 > t
        assert!((f[10] - 2f64.ln()).abs() < 1e-12); // F's own launch at 500
        assert_eq!(f[13], 0.0);
        assert!((f[12] - (10_000.0 - 5_000.0) / 3_600_000.0).abs() < 1e-12);
        // later: R2 counts, m1 closed (rug, sell 4 s)
        let g = n.feats("F", "B", 8_000_000);
        assert!((g[0] - 3f64.ln()).abs() < 1e-12);
        assert!((g[3] - 2.0 / 3.0).abs() < 1e-12);
        assert_eq!(g[4], 4.0);
    }

    #[test]
    fn recipient_label_never_leaks() {
        let mut n = idx();
        n.add_launch("B", 70_000, "mb"); // B creates AFTER t: its own launch must not count
        let f = n.feats("F", "B", 65_000);
        assert_eq!(f[6], 0.0);
        // the funding F -> B itself is excluded even after B created
        let g = n.feats("F", "B", 80_000);
        assert!((g[0] - 3f64.ln()).abs() < 1e-12); // R1, R2 only
        assert!((g[6] - 2f64.ln()).abs() < 1e-12); // B's own launch before 80_000
        let r = n.report("F", "B", 80_000, 1.5);
        assert!((r[1] - 3f64.ln()).abs() < 1e-12); // R1, R2; never B
    }

    #[test]
    fn report_counts_same_and_different_amounts() {
        let mut n = idx();
        // before R2 created: only R1 (1.5 SOL) counts
        let r = n.report("F", "B", 10_000, 1.5);
        assert!((r[1] - 2f64.ln()).abs() < 1e-12);
        assert!((r[2] - 2f64.ln()).abs() < 1e-12); // same amount as R1
        assert_eq!(r[3], 1.0);
        // after R2 (2.0 SOL, a different amount) created: 2 creators, 1 with the same amount
        let r = n.report("F", "B", 60_000, 1.5);
        assert!((r[1] - 3f64.ln()).abs() < 1e-12);
        assert!((r[2] - 2f64.ln()).abs() < 1e-12);
        assert_eq!(r[3], 0.5);
        // a transfer of 3 SOL: nobody got that amount, both creators still count
        let r = n.report("F", "B", 60_000, 3.0);
        assert!((r[1] - 3f64.ln()).abs() < 1e-12);
        assert_eq!(r[2], 0.0);
        // a recipient that created only AFTER t does not count; a funding after its create does not count either
        n.add_funding("F", "R3", 100, 1.5);
        n.add_launch("R3", 70_000, "m4");
        assert!((n.report("F", "B", 60_000, 1.5)[1] - 3f64.ln()).abs() < 1e-12);
        n.add_funding("F", "R4", 20_000, 1.5);
        n.add_launch("R4", 10_000, "m5"); // created BEFORE it was funded: not a funded creator
        assert!((n.report("F", "B", 60_000, 1.5)[1] - 3f64.ln()).abs() < 1e-12);
    }

    #[test]
    fn report_outcomes_only_after_close() {
        let mut n = idx();
        n.add_behaviour("m2", 5_000, false, Some(30.0), 3.0, false); // rose 3x
        let open = n.report("F", "B", 60_000, 1.5);
        assert_eq!(open[6], 0.0); // windows still open
        assert!((open[7] - 0.75 / 5.0).abs() < 1e-12);
        let r = n.report("F", "B", 8_000_000, 1.5);
        assert!((r[6] - 3f64.ln()).abs() < 1e-12); // m1 and m2 closed
        assert!((r[7] - 1.75 / 7.0).abs() < 1e-12); // one rose >= 2x
        assert!((r[8] - 2.0 / 4.0).abs() < 1e-12); // one bad
        assert!((r[11] - 2.0 / 4.0).abs() < 1e-12); // one of two first sells <= 10 s
        assert_eq!(r.len(), REP_NAMES.len());
    }

    #[test]
    fn sender_record_and_ram_guard() {
        let mut n = NetIndex::default();
        // sender F funded r1, r2, r3; each made one coin: a rug that never rose, a quiet coin, a 3x coin
        for (r, mint, fund, create, rug, ath, bad) in [("r1", "m1", 1_000u64, 2_000u64, true, 1.2, true), ("r2", "m2", 1_500, 2_500, false, 1.1, true), ("r3", "m3", 1_700, 2_700, false, 3.0, false)] {
            n.add_funding("F", r, fund, 1.0);
            n.add_launch(r, create, mint);
            n.add_behaviour(mint, create, rug, Some(5.0), ath, bad);
        }
        // our simulated trade: lost on m1 and m2, won on m3
        n.add_trade_results([("m1".to_string(), -0.4), ("m2".to_string(), -0.1), ("m3".to_string(), 0.8)].into());
        let late = 20_000_000;
        let h = n.history("F", "B", late);
        assert_eq!((h.closed, h.rose, h.rug_no_rise, h.bad_no_rise, h.trades, h.trade_wins), (3, 1, 1, 2, 3, 1));
        assert!((h.trade_mean - 0.1).abs() < 1e-12);
        // the report carries the trade record (last three numbers)
        let rep = n.report("F", "B", late, 1.0);
        assert_eq!(rep.len(), REP_NAMES.len());
        assert!((rep[REP_NAMES.len() - 2] - 0.1).abs() < 1e-12);
        // guard on the trade record; a shadow guard rejects but never blocks
        let g = RamGuard { min_trades: 2, max_mean: 0.0, active: true };
        assert!(!g.rejects(&h)); // mean +10 %: kept
        assert!(RamGuard { max_mean: 0.2, ..g }.rejects(&h));
        assert!(!RamGuard { max_mean: 0.2, active: false, ..g }.blocks(&h));
        assert!(RamGuard { max_mean: 0.2, ..g }.blocks(&h));
        // as-of: before the coins' windows close nothing is known
        assert_eq!(n.history("F", "B", 3_000).trades, 0);
        // a one-time relay A (funded by F) has no record of its own; through its parent F it gets F's record,
        // never counting B itself, and a parent loop does not hang
        n.add_funding("A", "B", 5_000, 1.0);
        assert_eq!(n.history("A", "B", late).closed, 0);
        n.add_parents([("A".to_string(), "F".to_string()), ("F".to_string(), "A".to_string())].into());
        assert_eq!(n.history("A", "B", late).closed, 3);
        assert_eq!(n.history("A", "r3", late).closed, 3); // r3's own coin is counted once (as B's own), not twice
        // a parent that funded more than PARENT_HUB creator wallets is a hub: not linked
        let mut hub = NetIndex::default();
        for k in 0..=PARENT_HUB {
            hub.add_funding("H", &format!("w{k}"), 1, 1.0);
        }
        hub.add_parents([("A".to_string(), "H".to_string())].into());
        assert!(hub.parent.is_empty());
    }

    #[test]
    fn ftrace_parent_links() {
        let mut t = String::from("funder\tstatus");
        let row = |a: &str, s: &str, p: &str| format!("\n{a}\t{s}{}\t{p}\t0", "\tx".repeat(15));
        let (a, b, p, ex) = ("A".repeat(44), "B".repeat(44), "P".repeat(44), "E".repeat(44));
        t.push_str(&row(&a, "COMPLETE", &p));
        t.push_str(&row(&b, "COMPLETE", &ex));
        t.push_str(&row(&ex, "BUSY", "-"));
        t.push_str(&row(&p, "COMPLETE", "-"));
        let m = ftrace_parents(&t);
        assert_eq!(m.get(&a), Some(&p));
        assert!(!m.contains_key(&b)); // its parent is an exchange (BUSY)
        assert!(!m.contains_key(&p)); // "-" is no parent
    }

    #[test]
    fn ftrace_rows_merge_without_double_counting() {
        let head = "funder\trecipient\tmint\tcreate_bt\tfund_lamports\tfund_to_create_s\tclass\tpeak_x\tlast_x\tcurve_sigs\tdev_first_sell_s\tgraduated\tcreate_sig\tchecked_at\tlabel\tlabel_version";
        let row = |f: &str, r: &str, m: &str, bt: u64, gap: u64, class: &str, peak: f64, checked: u64| format!("{f}\t{r}\t{m}\t{bt}\t1500000000\t{gap}\t{class}\t{peak}\t1\t9\t5.0\tfalse\tsig\t{checked}\tL\t1");
        let mut n = idx();
        let text = [
            head.to_string(),
            row("F", "R9", "m9", 100, 60, "open", 0.0, 1), // first check: still open
            row("F", "R9", "m9", 100, 60, "moon", 4.0, 2), // recheck: moon -> this row wins
            row("F", "R1", "m1", 1, 0, "quiet", 1.0, 1),   // R1/m1 already known from our stream: not added again
            row("G", "R8", "m8", 200, 30, "open", 0.0, 1), // open coin: launch + funding, no outcome yet
            "short\trow".to_string(),
        ]
        .join("\n");
        assert_eq!(n.add_ftrace_coins(&text), 3);
        assert_eq!(n.launches["R9"], vec![(100_000, "m9".to_string())]);
        assert_eq!(n.launches["R1"].len(), 2); // m1, m2: no duplicate m1
        assert_eq!(n.beh["m9"].ath_x, 4.0);
        assert!(n.beh["m1"].rug); // our own observation kept
        assert!(!n.beh.contains_key("m8"));
        assert_eq!(n.funded["F"].iter().filter(|x| x.0 == "R9").map(|x| x.1).collect::<Vec<_>>(), vec![40_000]);
        assert_eq!(n.funded["F"].iter().filter(|x| x.0 == "R1").count(), 1); // within 2 min of the stored funding
        // the merged history reaches the report: F now funded R1, R2 and R9 before t
        let r = n.report("F", "B", 8_000_000, 1.5);
        assert!((r[1] - 4f64.ln()).abs() < 1e-12);
        // merging twice changes nothing
        let before = (n.launches.clone(), n.funded["F"].len(), n.beh.len());
        n.add_ftrace_coins(&text);
        assert_eq!((n.launches.clone(), n.funded["F"].len(), n.beh.len()), before);
    }

    #[test]
    fn ftrace_coin_rows() {
        let head = "funder\trecipient\tmint\tcreate_bt\tfund_lamports\tfund_to_create_s\tclass\tpeak_x\tlast_x\tcurve_sigs\tdev_first_sell_s\tgraduated\tcreate_sig\tchecked_at\tlabel\tlabel_version";
        let text = format!("{head}\nF\tR\tm\t1000\t1280000000\t60\topen\t-\t-\t3\t-\tfalse\ts\t1\tOPEN\t1\nF\tR\tm\t1000\t1280000000\t60\tquiet\t1.3\t0.4\t90\t12\tfalse\ts\t2\tL\t1\nF\tR\tu\t2000\t1280000000\t5\tunknown\t-\t-\t0\t-\tfalse\ts\t1\tL\t1\n");
        let v = ftrace_coins(&text);
        assert_eq!(v.len(), 2);
        let m = v.iter().find(|c| c.mint == "m").unwrap();
        assert_eq!((m.fund_ms, m.class.as_str(), m.peak_x, m.last_x, m.sell_s), (940_000, "quiet", Some(1.3), Some(0.4), Some(12.0)));
        assert!((m.sol - 1.28).abs() < 1e-12 && m.is_final() && m.is_bad());
        let u = v.iter().find(|c| c.mint == "u").unwrap();
        assert!(!u.is_final()); // unknown is not an outcome
    }

    #[test]
    fn alg2_state() {
        let h = "funder\tstatus\nA\tPARTIAL\nB\tCOMPLETE\nC\tPARTIAL\nC\tPARTIAL\nC\tPROVIDER_ERROR\nD\tCOMPLETE\nD\tRECHECK\n";
        let s = trace_state_from(h);
        let done = |w: &str| s.get(w).is_some_and(|x| alg2_done(&x.0, x.1));
        assert!(!done("A") && done("B") && done("C") && done("D") && !done("Z"));
        assert_eq!(s["D"], ("RECHECK".to_string(), 1));
    }

    #[test]
    fn unknown_funder_is_flagged() {
        let f = NetIndex::default().feats("X", "Y", 1);
        assert_eq!(f.len(), NAMES.len());
        assert_eq!(f[13], 1.0);
        assert_eq!(f[12], 48.0);
        let r = NetIndex::default().report("X", "Y", 1, 1.0);
        assert_eq!(r.len(), REP_NAMES.len());
        assert_eq!(r[1], 0.0);
    }

    #[test]
    fn incremental_equals_batch() {
        let mut a = NetIndex::default();
        a.add_launch("R", 10, "m");
        a.add_launch("R", 5, "n"); // out of order insert keeps sorted
        a.add_funding("F", "R", 1, 1.0);
        a.add_funding("F", "R", 1, 1.0); // duplicate ignored
        assert_eq!(a.launches["R"], vec![(5, "n".to_string()), (10, "m".to_string())]);
        assert_eq!(a.funded["F"].len(), 1);
        assert!(same_sol(1.0, 1.004) && !same_sol(1.0, 1.01) && same_sol(0.1, 0.1009));
    }
}
