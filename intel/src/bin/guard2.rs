//! guard2 — position guard with a learned model and the dev's own history (owner 14 Dec 2026), std only.
//! Run from wallet_intel/ after tools/entity/guard_stream.sql and the pre-launch scores (reports/intel/train/guard).
//!
//! Every coin we hold gets a guard. At every trade of that coin the guard asks one question: "is there still at
//! least GOOD_UP (25 %) upside left from here, or not?" A GBDT answers it from the past only:
//! - this coin's path: price vs our entry and vs its peak, speed and acceleration of the price, SOL flowing in and
//!   out, a Hawkes-style trade intensity (fast vs slow decay: is buying still self-exciting?), dev / linked sells;
//! - the dev's own history (owner's idea): earlier coins of the same ontology person that ended at least 1 h before
//!   this one, in four groups: best (5x+ or migrated), risers (2x+), rugs, quiet/dead. At this second, is this coin
//!   still on the path of the dev's best coins, or drifting to the path of its rugs or quiet coins; how close we
//!   are to the second the dev usually sells and to the second its best coins peaked; the dev's group shares;
//! - the pre-launch ML-2 scores (rug, rise) the coin was bought with.
//!
//! It sells when P(no upside left) stays above a limit for K trades in a row; a moonshot mode can switch to a wide
//! trailing stop after the price first reaches G x our entry.
//!
//! Replay rules: buy after every block-0 trade (GUARD_ENTRY=dev: at the dev's own price); a sell fills at the first
//! trade in a later slot; fee 1 % per side; max hold 600 s. Coins split by create time: oldest 50 % learn, next 20 %
//! choose the limits, newest 30 % test once. Output: reports/intel/guard2_{late,dev}.md
use intel::gbdt::{Gbdt, Params};
use std::collections::HashMap;
use std::fmt::Write as _;

const FEE: f64 = 0.01;
const HOLD_MS: i64 = 600_000;
const GOOD_UP: f64 = 1.25;
const PURGE_MS: i64 = 3_600_000;
const HIST_DELAY_MS: i64 = 3_600_000;
const MAX_TEMPLATES: usize = 20;
const MAX_TRAIN_ROWS: usize = 400_000;

struct Ev { ds: i64, dt: i64, x: f64, x0: f64, sol: f64, buy: bool, role: u8, liq: f64 }
struct Coin { mint: String, person: String, create_ms: i64, class: String, liq_ath: f64, ev: Vec<Ev>, pre_rug: f64, pre_rise: f64, cb: Vec<f64> }

fn good(c: &Coin) -> bool { c.class == "migrated" || c.liq_ath >= 2.0 }
/// the dev's best coins: 5x and more, or migrated
fn top(c: &Coin) -> bool { c.class == "migrated" || c.liq_ath >= 5.0 }

/// dev-relative price of a coin at second dt (last trade at or before dt; 1.0 before the first trade)
fn x0_at(c: &Coin, dt: i64) -> f64 {
    let k = c.ev.partition_point(|p| p.dt <= dt);
    if k == 0 { 1.0 } else { c.ev[k - 1].x0 }
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() { return f64::NAN; }
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

/// The dev's history for one coin: earlier coins of the same person, ended >= 1 h before this coin's create.
struct Hist<'a> {
    all: Vec<&'a Coin>,
    n: usize, rug_share: f64, good_share: f64, top_share: f64,
    goods: Vec<&'a Coin>, rugs: Vec<&'a Coin>, tops: Vec<&'a Coin>, deads: Vec<&'a Coin>,
    dev_sell_med: f64, good_peak_med: f64, top_peak_med: f64,
}

fn dev_first_sell_s(c: &Coin) -> Option<f64> { c.ev.iter().find(|p| p.role == 1 && !p.buy && p.dt <= HOLD_MS).map(|p| p.dt as f64 / 1000.0) }
fn peak_s(c: &Coin) -> f64 {
    c.ev.iter().filter(|p| p.dt <= HOLD_MS).fold((0.0f64, 0i64), |a, p| if p.x0 > a.0 { (p.x0, p.dt) } else { a }).1 as f64 / 1000.0
}

const NAMES: [&str; 50] = [
    "dt_s", "ln_x", "ln_x_peak", "s_since_peak", "ln_x0", "trade_sol_signed", "is_buy", "role",
    "net_sol_2s", "net_sol_5s", "net_sol_15s", "buy_sol_5s", "sell_sol_5s", "trades_5s", "trades_15s",
    "v2", "v5", "accel", "hawkes_fast", "hawkes_slow", "hawkes_ratio", "buy_int_fast", "sell_int_fast",
    "dev_sold_sol", "linked_sold_sol", "liq",
    "h_n", "h_rug_share", "h_good_share", "vs_dev_rise_path", "vs_dev_rug_path", "s_to_dev_usual_sell", "pre_rug",
    "s_to_dev_rise_peak", "pre_rise", "h_top_share", "vs_dev_top_path", "vs_dev_dead_path", "s_to_dev_top_peak",
    "kal_gap", "kal_vel", "kal_vel_sd", "kal_z",
    "knn_p_rise", "knn_p_rug", "knn_weight",
    "imm_p_pump", "imm_p_flat", "imm_p_dump", "sr_dump_log",
];
const NFEAT: usize = NAMES.len();

/// Kalman filter on the log price (constant-velocity model, as in missile and satellite tracking). State: level l
/// and velocity v (log price per second). A trade is a noisy measurement of the level; its noise shrinks with its
/// size (a 0.001 SOL trade moves the estimate less than a 2 SOL trade). Fixed noise settings, not tuned on data.
struct Kalman { l: f64, v: f64, p00: f64, p01: f64, p11: f64 }

impl Kalman {
    const Q: f64 = 0.05; // process noise: how fast the true velocity may change
    const R0: f64 = 0.002; // measurement noise of a 1 SOL trade (variance of log price)
    fn new(l0: f64) -> Self { Kalman { l: l0, v: 0.0, p00: 0.1, p01: 0.0, p11: 1.0 } }
    fn step(&mut self, dt: f64, z: f64, sol: f64) {
        // predict
        self.l += self.v * dt;
        let (p00, p01, p11) = (self.p00 + 2.0 * dt * self.p01 + dt * dt * self.p11, self.p01 + dt * self.p11, self.p11);
        let (q00, q01, q11) = (Self::Q * dt.powi(3) / 3.0, Self::Q * dt * dt / 2.0, Self::Q * dt);
        let (p00, p01, p11) = (p00 + q00, p01 + q01, p11 + q11);
        // update with the trade price
        let r = Self::R0 / (0.05 + sol);
        let s = p00 + r;
        let (k0, k1) = (p00 / s, p01 / s);
        let innov = z - self.l;
        self.l += k0 * innov;
        self.v += k1 * innov;
        self.p00 = (1.0 - k0) * p00;
        self.p01 = (1.0 - k0) * p01;
        self.p11 = p11 - k1 * p01;
    }
}

/// IMM-style regime filter (Blom & Bar-Shalom 1988, radar tracking of manoeuvring targets), reduced to its regime
/// part: three motion models of the log price per second (pump: drift +0.05/s, flat: 0, dump: -0.10/s, each with
/// its own noise), a Markov switch between them (stay 0.95 per trade), and Bayes' rule on each trade's move;
/// p = P(regime | trades so far). Plus the Shiryaev-Roberts statistic for "the coin switched to dump":
/// R = (1 + R) x f_dump / f_flat, the fastest change detector for a given false-alarm rate (Pollak 1985).
/// Fixed settings, not tuned on data.
struct Imm { p: [f64; 3], sr: f64, last: Option<f64> }

impl Imm {
    const MU: [f64; 3] = [0.05, 0.0, -0.10];
    const SD: [f64; 3] = [0.08, 0.03, 0.15];
    const STAY: f64 = 0.95;
    fn new() -> Self { Imm { p: [0.3, 0.5, 0.2], sr: 0.0, last: None } }
    fn dens(m: usize, r: f64, dt: f64, sol: f64) -> f64 {
        let var = Self::SD[m].powi(2) * dt + 0.0004 / (0.05 + sol);
        (-(r - Self::MU[m] * dt).powi(2) / (2.0 * var)).exp() / var.sqrt()
    }
    fn step(&mut self, gap: f64, z: f64, sol: f64) {
        let Some(prev) = self.last.replace(z) else { return };
        let dt = gap.max(0.05);
        let r = z - prev;
        let mv = (1.0 - Self::STAY) / 2.0;
        let pr: Vec<f64> = (0..3).map(|j| (0..3).map(|i| self.p[i] * if i == j { Self::STAY } else { mv }).sum()).collect();
        let l: Vec<f64> = (0..3).map(|m| Self::dens(m, r, dt, sol)).collect();
        let s: f64 = pr.iter().zip(&l).map(|(a, b)| a * b).sum::<f64>().max(1e-300);
        for ((pm, &a), &b) in self.p.iter_mut().zip(&pr).zip(&l) { *pm = a * b / s; }
        let lr = (l[2] / l[1].max(1e-300)).min(1e6);
        self.sr = ((1.0 + self.sr) * lr).min(1e12);
    }
}

/// Owner's correction idea: at this trade, does the coin look like THIS dev's risers or THIS dev's rugs?
/// The path so far (dev-relative log price and log SOL bought, at fixed checkpoints up to now) is compared with
/// each earlier coin of the same dev (up to KNN_MAX, all ended >= 1 h before). Each earlier coin votes with weight
/// exp(-d^2 / 2 sigma^2). The vote starts from the dev's own shares (a dev with 200 coins and 20 risers starts at
/// 10 % rise), worth PRIOR_N coins, so a few close matches move it and many move it a lot.
/// Returns (P(riser-like), P(rug-like), total weight of the matches).
const KNN_MAX: usize = 60;
const CHECKS: [i64; 14] = [1000, 2000, 3000, 5000, 8000, 12_000, 20_000, 30_000, 45_000, 60_000, 90_000, 120_000, 180_000, 300_000];
const KNN_SIGMA: f64 = 0.35;
const PRIOR_N: f64 = 3.0;

fn path_at(c: &Coin, upto: usize, dt: i64) -> (f64, f64) {
    let k = c.ev[..=upto].partition_point(|p| p.dt <= dt);
    if k == 0 { (0.0, 0.0) } else { (c.ev[k - 1].x0.ln(), c.cb[k - 1].ln_1p()) }
}

fn knn_vote(c: &Coin, i: usize, h: &Hist) -> (f64, f64, f64) {
    let p0_rise = if h.good_share.is_finite() { h.good_share } else { 0.17 };
    let p0_rug = if h.rug_share.is_finite() { h.rug_share } else { 0.30 };
    if h.all.is_empty() { return (p0_rise, p0_rug, 0.0); }
    let now = c.ev[i].dt;
    let pts: Vec<i64> = CHECKS.iter().copied().filter(|&t| t < now).chain(std::iter::once(now)).collect();
    let cur: Vec<(f64, f64)> = pts.iter().map(|&t| path_at(c, i, t)).collect();
    let (mut sw, mut sr, mut sg) = (0.0, 0.0, 0.0);
    for t in &h.all {
        if t.ev.is_empty() { continue; }
        let last = t.ev.len() - 1;
        let d2 = pts.iter().zip(&cur).map(|(&tt, &(lx, lb))| { let (ox, ob) = path_at(t, last, tt); (lx - ox).powi(2) + 0.5 * (lb - ob).powi(2) }).sum::<f64>() / pts.len() as f64;
        let w = (-d2 / (2.0 * KNN_SIGMA * KNN_SIGMA)).exp();
        sw += w;
        if good(t) { sr += w }
        if t.class == "rug" { sg += w }
    }
    ((PRIOR_N * p0_rise + sr) / (PRIOR_N + sw), (PRIOR_N * p0_rug + sg) / (PRIOR_N + sw), sw)
}

/// Features of every trade of a coin (past only), up to the 600 s hold limit.
fn features(c: &Coin, h: &Hist) -> Vec<Vec<f64>> {
    let ev = &c.ev;
    let mut out = Vec::new();
    let (mut peak, mut peak_dt) = (1.0f64, 0i64);
    let (mut hf, mut hs, mut bf, mut sf, mut last_t) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0i64);
    let (mut dev_sold, mut linked_sold) = (0.0f64, 0.0f64);
    let mut kal = Kalman::new(ev.first().map_or(0.0, |e| e.x.ln()));
    let mut imm = Imm::new();
    let x_at = |dt: i64, upto: usize| -> f64 { let k = ev[..=upto].partition_point(|p| p.dt <= dt); if k == 0 { 1.0 } else { ev[k - 1].x } };
    for (i, e) in ev.iter().enumerate() {
        if e.dt > HOLD_MS { break; }
        if e.x > peak { peak = e.x; peak_dt = e.dt; }
        let gap = (e.dt - last_t).max(0) as f64 / 1000.0;
        let (df, ds) = ((-gap / 2.0).exp(), (-gap / 20.0).exp());
        hf = hf * df + 1.0; hs = hs * ds + 1.0;
        bf *= df; sf *= df;
        if e.buy { bf += e.sol } else { sf += e.sol }
        kal.step(gap, e.x.ln(), e.sol);
        imm.step(gap, e.x.ln(), e.sol);
        last_t = e.dt;
        if !e.buy && e.role == 1 { dev_sold += e.sol }
        if !e.buy && e.role == 2 { linked_sold += e.sol }
        let win = |ms: i64| -> (f64, f64, f64, f64) {
            let (mut net, mut b, mut s, mut n) = (0.0, 0.0, 0.0, 0.0);
            for p in ev[..=i].iter().rev() {
                if e.dt - p.dt > ms { break; }
                if p.buy { net += p.sol; b += p.sol } else { net -= p.sol; s += p.sol }
                n += 1.0;
            }
            (net, b, s, n)
        };
        let (n2, _, _, _) = win(2000);
        let (n5, b5, s5, t5) = win(5000);
        let (n15, _, _, t15) = win(15_000);
        let (x2, x4, x5) = (x_at(e.dt - 2000, i), x_at(e.dt - 4000, i), x_at(e.dt - 5000, i));
        let v2 = (e.x / x2).ln();
        let mut gb: Vec<f64> = h.goods.iter().map(|t| x0_at(t, e.dt)).collect();
        let mut rb: Vec<f64> = h.rugs.iter().map(|t| x0_at(t, e.dt)).collect();
        let mut tb: Vec<f64> = h.tops.iter().map(|t| x0_at(t, e.dt)).collect();
        let mut db: Vec<f64> = h.deads.iter().map(|t| x0_at(t, e.dt)).collect();
        let knn = knn_vote(c, i, h);
        let dt_s = e.dt as f64 / 1000.0;
        out.push(vec![
            dt_s, e.x.ln(), (e.x / peak).ln(), (e.dt - peak_dt) as f64 / 1000.0, e.x0.ln(),
            if e.buy { e.sol } else { -e.sol }, e.buy as u8 as f64, e.role as f64,
            n2, n5, n15, b5, s5, t5, t15,
            v2, (e.x / x5).ln(), v2 - (x2 / x4).ln(), hf, hs, hf / hs, bf, sf,
            dev_sold, linked_sold, e.liq,
            h.n as f64, h.rug_share, h.good_share,
            (e.x0 / median(&mut gb)).ln(), (e.x0 / median(&mut rb)).ln(), h.dev_sell_med - dt_s, c.pre_rug,
            h.good_peak_med - dt_s, c.pre_rise, h.top_share, (e.x0 / median(&mut tb)).ln(), (e.x0 / median(&mut db)).ln(), h.top_peak_med - dt_s,
            e.x.ln() - kal.l, kal.v, kal.p11.sqrt(), kal.v / kal.p11.sqrt().max(1e-9),
            knn.0, knn.1, knn.2,
            imm.p[0], imm.p[1], imm.p[2], imm.sr.ln_1p(),
        ]);
    }
    out
}

/// label per trade: best price after the next slot (within 600 s) is below GOOD_UP x now = no upside left
fn labels(c: &Coin, m: usize) -> Vec<bool> {
    let ev = &c.ev;
    let mut fut = vec![0.0f64; m];
    let (mut best, mut j) = (0.0f64, m);
    for i in (0..m).rev() {
        while j > 0 && ev[j - 1].ds > ev[i].ds { j -= 1; best = best.max(ev[j].x); }
        fut[i] = best;
    }
    // GUARD2_UP: the upside asked about (default GOOD_UP = 1.25; owner: also ask for 1.5x / 2x room left)
    let up = std::env::var("GUARD2_UP").ok().and_then(|s| s.parse::<f64>().ok()).unwrap_or(GOOD_UP);
    (0..m).map(|i| fut[i] < up * ev[i].x).collect()
}

/// sell price when the guard decides at trade i: first trade in a later slot, else the trigger price
fn fill(c: &Coin, i: usize) -> f64 { c.ev[i + 1..].iter().find(|p| p.ds > c.ev[i].ds).map_or(c.ev[i].x, |p| p.x) }
fn last_x(c: &Coin) -> f64 { c.ev.iter().take_while(|p| p.dt <= HOLD_MS).last().map_or(1.0, |p| p.x) }
fn ret(x: f64) -> f64 { x * (1.0 - FEE) * (1.0 - FEE) - 1.0 }

/// th, k: sell when P > th for k trades in a row. g, w: moonshot mode from g x entry, then trailing stop w.
/// frac: share sold at the first signal (MPC-style partial exit); the rest is then held under a trailing stop w.
/// t_early, d_early: two phases. Before t_early ms a tight trailing stop d_early sells everything (rugs fall in
/// the first seconds); from t_early on, the learned guard and the moonshot mode decide.
#[derive(Clone, Copy)]
struct Pol { th: f64, k: usize, g: f64, w: f64, frac: f64, t_early: i64, d_early: f64 }

/// an exit rule for the report: name, and coin index -> exit price
type Rule<'a> = (&'static str, Box<dyn Fn(usize) -> f64 + 'a>);

/// exit price of one coin under a policy, given P(no upside) per trade
fn play(c: &Coin, p: &[f64], pol: Pol) -> f64 {
    let (mut run, mut pk, mut moon) = (0usize, 1.0f64, false);
    // (sold share, value received so far in units of entry)
    let (mut sold, mut got) = (0.0f64, 0.0f64);
    for (i, &q) in p.iter().enumerate() {
        let x = c.ev[i].x;
        pk = pk.max(x);
        if c.ev[i].dt < pol.t_early && sold == 0.0 {
            if x < pk * (1.0 - pol.d_early) { return fill(c, i); }
            continue;
        }
        if sold > 0.0 {
            // remainder after a partial exit: trailing stop only
            if x < pk * (1.0 - pol.w) { return got + (1.0 - sold) * fill(c, i); }
            continue;
        }
        moon = moon || x >= pol.g;
        let sell = if moon { x < pk * (1.0 - pol.w) } else { run = if q > pol.th { run + 1 } else { 0 }; run >= pol.k };
        if sell {
            let f = if moon { 1.0 } else { pol.frac };
            if f >= 1.0 { return fill(c, i); }
            sold = f;
            got = f * fill(c, i);
            pk = x;
        }
    }
    got + (1.0 - sold) * last_x(c)
}

fn auc(p: &[f64], y: &[bool]) -> f64 {
    let mut v: Vec<(f64, bool)> = p.iter().copied().zip(y.iter().copied()).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut rs, mut np, mut i) = (0.0, 0.0, 0);
    while i < v.len() {
        let mut j = i;
        while j < v.len() && v[j].0 == v[i].0 { j += 1; }
        for it in &v[i..j] { if it.1 { rs += (i + j + 1) as f64 / 2.0; np += 1.0; } }
        i = j;
    }
    let nn = v.len() as f64 - np;
    if np == 0.0 || nn == 0.0 { 0.5 } else { (rs - np * (np + 1.0) / 2.0) / (np * nn) }
}

/// f(0..n) on every core, results in order
fn par_map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let nt = intel::gbdt::threads().clamp(1, n.max(1));
    let chunk = n.div_ceil(nt);
    let f = &f;
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..nt).map(|t| s.spawn(move || ((t * chunk).min(n)..((t + 1) * chunk).min(n)).map(f).collect::<Vec<T>>())).collect();
        hs.into_iter().flat_map(|h| h.join().expect("worker thread")).collect()
    })
}

fn read_scores(path: &str) -> HashMap<String, f64> {
    std::fs::read_to_string(path).unwrap_or_default().lines().skip(1)
        .filter_map(|l| { let mut f = l.split('\t'); Some((f.next()?.to_string(), f.next()?.parse().ok()?)) }).collect()
}

fn main() {
    let late = std::env::var("GUARD_ENTRY").map_or(true, |v| v != "dev");
    let pre_rug = read_scores("reports/intel/train/guard/pre_rug.apply.tsv");
    let pre_rise = read_scores("reports/intel/train/guard/pre_rise.apply.tsv");
    let txt = std::fs::read_to_string("data/intel/entity/guard_stream.tsv").expect("read guard_stream.tsv");
    let mut lines = txt.lines();
    let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
    let col = |n: &str| head.iter().position(|h| *h == n).unwrap_or_else(|| panic!("column {n}"));
    let (im, ic, ids, idt, ix, isol, ib, ir, il, icl, ia, ip) = (col("mint"), col("create_ms"), col("ds"), col("dt_ms"), col("x"),
        col("sol"), col("buy"), col("role"), col("liq"), col("class"), col("liq_ath"), col("person"));
    let mut coins: Vec<Coin> = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        if coins.last().is_none_or(|c| c.mint != f[im]) {
            coins.push(Coin { mint: f[im].to_string(), person: f[ip].to_string(), create_ms: f[ic].parse().unwrap(), class: f[icl].to_string(),
                liq_ath: f[ia].parse().unwrap_or(1.0), ev: Vec::new(),
                pre_rug: *pre_rug.get(f[im]).unwrap_or(&f64::NAN), pre_rise: *pre_rise.get(f[im]).unwrap_or(&f64::NAN), cb: Vec::new() });
        }
        let x: f64 = f[ix].parse().unwrap_or(1.0);
        coins.last_mut().unwrap().ev.push(Ev { ds: f[ids].parse().unwrap_or(0), dt: f[idt].parse().unwrap_or(0), x, x0: x,
            sol: f[isol].parse().unwrap_or(0.0), buy: f[ib] == "1", role: f[ir].parse().unwrap_or(0), liq: f[il].parse().unwrap_or(0.0) });
    }
    // x0 stays relative to the dev's price (dev templates compare like with like); x becomes relative to OUR entry.
    // The late-entry cut drops block-0 trades; template lookups happen after block 0, so they are unaffected.
    if late {
        for c in coins.iter_mut() {
            let k = c.ev.iter().rposition(|p| p.ds == 0).unwrap_or(0);
            let e0 = c.ev[k].x;
            c.ev.drain(..=k);
            for p in c.ev.iter_mut() { p.x /= e0; }
        }
    }
    // cumulative SOL bought up to each trade (for path matching)
    for c in coins.iter_mut() {
        let mut s = 0.0;
        c.cb = c.ev.iter().map(|p| { if p.buy { s += p.sol } s }).collect();
    }
    coins.sort_by_key(|c| c.create_ms);
    let n = coins.len();
    let (ta, tb) = (coins[n * 50 / 100].create_ms, coins[n * 70 / 100].create_ms);

    // dev history per coin (as-of)
    let mut by_person: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, c) in coins.iter().enumerate() { by_person.entry(c.person.as_str()).or_default().push(i); }
    let hist_of = |i: usize| -> Hist {
        let c = &coins[i];
        let prev: Vec<&Coin> = by_person[c.person.as_str()].iter().map(|&j| &coins[j]).filter(|p| p.create_ms + HIST_DELAY_MS <= c.create_ms).collect();
        let goods: Vec<&Coin> = prev.iter().rev().filter(|p| good(p)).take(MAX_TEMPLATES).copied().collect();
        let rugs: Vec<&Coin> = prev.iter().rev().filter(|p| p.class == "rug").take(MAX_TEMPLATES).copied().collect();
        let tops: Vec<&Coin> = prev.iter().rev().filter(|p| top(p)).take(MAX_TEMPLATES).copied().collect();
        let deads: Vec<&Coin> = prev.iter().rev().filter(|p| !good(p) && p.class != "rug").take(MAX_TEMPLATES).copied().collect();
        let mut tpeaks: Vec<f64> = tops.iter().map(|p| peak_s(p)).collect();
        let nn = prev.len();
        let mut sells: Vec<f64> = prev.iter().rev().take(MAX_TEMPLATES).filter_map(|p| dev_first_sell_s(p)).collect();
        let mut peaks: Vec<f64> = goods.iter().map(|p| peak_s(p)).collect();
        let all: Vec<&Coin> = prev.iter().rev().take(KNN_MAX).copied().collect();
        Hist {
            all,
            n: nn,
            rug_share: if nn > 0 { prev.iter().filter(|p| p.class == "rug").count() as f64 / nn as f64 } else { f64::NAN },
            good_share: if nn > 0 { prev.iter().filter(|p| good(p)).count() as f64 / nn as f64 } else { f64::NAN },
            top_share: if nn > 0 { prev.iter().filter(|p| top(p)).count() as f64 / nn as f64 } else { f64::NAN },
            goods, rugs, tops, deads, dev_sell_med: median(&mut sells), good_peak_med: median(&mut peaks), top_peak_med: median(&mut tpeaks),
        }
    };
    let part = |lo: i64, hi: i64| -> Vec<usize> { (0..n).filter(|&i| coins[i].create_ms >= lo && coins[i].create_ms < hi).collect() };
    let (tr_i, va_i, te_i) = (part(i64::MIN, ta - PURGE_MS), part(ta, tb - PURGE_MS), part(tb, i64::MAX));
    let feats: Vec<Vec<Vec<f64>>> = par_map(n, |i| features(&coins[i], &hist_of(i)));
    let labs: Vec<Vec<bool>> = (0..n).map(|i| labels(&coins[i], feats[i].len())).collect();

    // training rows: every trade of the learning coins, thinned evenly if there are too many; missing = -1e9
    // A/B switch: GUARD2_DROP=prefix,prefix (e.g. kal_,vs_dev_,h_,hawkes) blanks those inputs everywhere
    let drop: Vec<bool> = {
        let pre: Vec<String> = std::env::var("GUARD2_DROP").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect();
        NAMES.iter().map(|n| pre.iter().any(|p| n.starts_with(p.as_str()))).collect()
    };
    let clean = |v: &[f64]| -> Vec<f64> { v.iter().zip(&drop).map(|(&a, &d)| if a.is_finite() && !d { a } else { -1e9 }).collect() };
    let total: usize = tr_i.iter().map(|&i| feats[i].len()).sum();
    let stride = total.div_ceil(MAX_TRAIN_ROWS).max(1);
    let (mut xtr, mut ytr) = (Vec::new(), Vec::new());
    let mut cnt = 0usize;
    for &i in &tr_i { for (r, &y) in feats[i].iter().zip(&labs[i]) { if cnt.is_multiple_of(stride) { xtr.push(clean(r)); ytr.push(y); } cnt += 1; } }
    let params = Params { rounds: 150, depth: 4, lr: 0.1, min_leaf_hess: 10.0, lambda: 1.0, n_thresholds: 32 };
    eprintln!("guard2: {} learning trades (of {total}), fitting...", xtr.len());
    let model = Gbdt::fit(&xtr, &ytr, &vec![1.0; ytr.len()], &params);
    let probs: Vec<Vec<f64>> = par_map(n, |i| feats[i].iter().map(|r| model.predict(&clean(r))).collect());

    let ev_auc = |idx: &[usize]| -> f64 {
        let (mut p, mut y) = (Vec::new(), Vec::new());
        for &i in idx { p.extend_from_slice(&probs[i]); y.extend_from_slice(&labs[i]); }
        auc(&p, &y)
    };
    let mean_ret = |idx: &[usize], pol: Option<Pol>| -> f64 {
        idx.iter().map(|&i| ret(pol.map_or_else(|| last_x(&coins[i]), |q| play(&coins[i], &probs[i], q)))).sum::<f64>() / idx.len().max(1) as f64
    };
    // limits chosen on the middle coins: every candidate policy scored in parallel, first best mean return wins.
    // th = 1.01 means the learned guard never fires (only the early stop and the moonshot trailing stop act).
    let mut cands = Vec::new();
    for t_early in [0i64, 3000, 5000, 10_000, 20_000] {
        for d_early in [0.1, 0.2, 0.3] {
            if t_early == 0 && d_early != 0.2 { continue; }
            for th in [0.5, 0.6, 0.7, 0.8, 0.85, 0.9, 0.95, 1.01] {
                for k in [1usize, 2, 3, 5] {
                    if th > 1.0 && k != 1 { continue; }
                    for g in [f64::INFINITY, 1.5, 2.0, 3.0] {
                        for w in [0.3, 0.45, 0.6] { for frac in [1.0, 0.7, 0.5] {
                            if g.is_infinite() && frac >= 1.0 && w != 0.3 { continue; }
                            cands.push(Pol { th, k, g, w, frac, t_early, d_early });
                        } }
                    }
                }
            }
        }
    }
    let scores = par_map(cands.len(), |j| mean_ret(&va_i, Some(cands[j])));
    let bj = (0..cands.len()).fold(0, |b, j| if scores[j] > scores[b] { j } else { b });
    eprintln!("guard2: {} candidate policies scored", cands.len());
    let pol = cands[bj];
    // Owner's rule alone: the dev-pattern vote P(rug-like) decides when to sell (same early-stop / moonshot options).
    let kr = NAMES.iter().position(|nm| *nm == "knn_p_rug").expect("knn_p_rug");
    let pk: Vec<Vec<f64>> = (0..n).map(|i| feats[i].iter().map(|row| row[kr]).collect()).collect();
    let mean_ret_k = |idx: &[usize], q: Pol| -> f64 { idx.iter().map(|&i| ret(play(&coins[i], &pk[i], q))).sum::<f64>() / idx.len().max(1) as f64 };
    let ks = par_map(cands.len(), |j| mean_ret_k(&va_i, cands[j]));
    let kj = (0..cands.len()).fold(0, |b, j| if ks[j] > ks[b] { j } else { b });
    let pol_k = cands[kj];
    let no_moon = Pol { g: f64::INFINITY, frac: 1.0, t_early: 0, ..pol };

    let mut r = String::new();
    writeln!(r, "# guard2: learned position guard + the dev's own history (entry: {})\n", if late { "after every block-0 trade" } else { "dev's block-0 price" }).unwrap();
    writeln!(r, "Inputs switched off for this run (A/B): {}\n", std::env::var("GUARD2_DROP").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "none".into())).unwrap();
    writeln!(r, "Coins: {} learn ({} trades used of {total}), {} limits, {} test (newest, used once). Sell fills 1 slot later, fee 1 % per side, max hold 600 s.\n",
        tr_i.len(), xtr.len(), va_i.len(), te_i.len()).unwrap();
    writeln!(r, "Per-trade model \"no {:.0} % upside left\": ", 100.0 * (std::env::var("GUARD2_UP").ok().and_then(|s| s.parse::<f64>().ok()).unwrap_or(GOOD_UP) - 1.0)).unwrap();
    writeln!(r, "AUC learn {:.3}, limits {:.3}, test {:.3} (gap learn − test = memorising check).\n", ev_auc(&tr_i), ev_auc(&va_i), ev_auc(&te_i)).unwrap();
    let ev_ll = |idx: &[usize]| -> (f64, f64) {
        let base = ytr.iter().filter(|&&b| b).count() as f64 / ytr.len().max(1) as f64;
        let (mut ll, mut l0, mut n) = (0.0, 0.0, 0.0);
        for &i in idx { for (&p, &y) in probs[i].iter().zip(&labs[i]) {
            let (q, b) = (p.clamp(1e-6, 1.0 - 1e-6), base.clamp(1e-6, 1.0 - 1e-6));
            ll -= if y { q.ln() } else { (1.0 - q).ln() }; l0 -= if y { b.ln() } else { (1.0 - b).ln() }; n += 1.0;
        } }
        (ll / n, l0 / n)
    };
    let (lt, l0t) = ev_ll(&te_i);
    let (ll_, l0l) = ev_ll(&tr_i);
    writeln!(r, "Loss (log-loss per trade, lower is better): learn {ll_:.4} vs no-model {l0l:.4}; test {lt:.4} vs no-model {l0t:.4} ({:.1} % better than guessing the base rate on test).\n", 100.0 * (1.0 - lt / l0t)).unwrap();
    writeln!(r, "Limits from the middle coins: sell when P > {} for {} trades in a row{}.\n", pol.th, pol.k,
        if pol.g.is_finite() { format!("; moonshot mode from {}x, then sell only {:.0} % below the peak", pol.g, 100.0 * pol.w) } else { String::new() }).unwrap();
    writeln!(r, "Share sold at the first signal: {:.0} % (the rest is held under a {:.0} % trailing stop).\n", 100.0 * pol.frac, 100.0 * pol.w).unwrap();
    writeln!(r, "Early phase: for the first {} s a {:.0} % trailing stop sells everything (0 s = off).\n", pol.t_early / 1000, 100.0 * pol.d_early).unwrap();
    writeln!(r, "Dev-pattern rule (owner): sell when P(looks like this dev's rugs) > {} for {} trades; early phase {} s at {:.0} %; moonshot mode from {}x.\n", pol_k.th, pol_k.k, pol_k.t_early / 1000, 100.0 * pol_k.d_early, pol_k.g).unwrap();
    let band = |c: &Coin| -> &'static str {
        if c.class == "migrated" { "migrated" } else if c.liq_ath >= 10.0 { "10x+" } else if c.liq_ath >= 5.0 { "5-10x" }
        else if c.liq_ath >= 2.0 { "2-5x" } else if c.class == "rug" { "rug" } else { "flat/dead" }
    };
    // subsets of the test coins: everything, and what ML-2 would buy before launch
    let subsets: Vec<(&str, Vec<usize>)> = vec![
        ("all test coins", te_i.clone()),
        ("ML-2 buys: pre-launch P(rug) < 0.3", te_i.iter().copied().filter(|&i| coins[i].pre_rug < 0.3).collect()),
        ("RAM gate: pre-launch score in top 50 %", {
            let mut s: Vec<f64> = te_i.iter().map(|&i| coins[i].pre_rise).filter(|v| v.is_finite()).collect();
            s.sort_by(|a, b| b.total_cmp(a));
            let cut = s.get(s.len() / 2).copied().unwrap_or(0.0);
            te_i.iter().copied().filter(|&i| coins[i].pre_rise >= cut).collect()
        }),
        ("ML-2 buys: P(rug) < 0.3 and P(rise) in top 30 %", {
            let mut s: Vec<f64> = te_i.iter().map(|&i| coins[i].pre_rise).filter(|v| v.is_finite()).collect();
            s.sort_by(|a, b| b.total_cmp(a));
            let cut = s.get(s.len() * 30 / 100).copied().unwrap_or(0.0);
            te_i.iter().copied().filter(|&i| coins[i].pre_rug < 0.3 && coins[i].pre_rise >= cut).collect()
        }),
    ];
    let trail = |c: &Coin, d: f64| -> f64 { let mut pk = 1.0f64; for i in 0..c.ev.len() { if c.ev[i].dt > HOLD_MS { break; } pk = pk.max(c.ev[i].x); if c.ev[i].x < pk * (1.0 - d) { return fill(c, i); } } last_x(c) };
    let mut best_t = (f64::MIN, 0.1);
    for d in [0.1, 0.2, 0.3, 0.4, 0.5, 0.6] { let m = va_i.iter().map(|&i| ret(trail(&coins[i], d))).sum::<f64>() / va_i.len() as f64; if m > best_t.0 { best_t = (m, d); } }
    // GUARD2_DUMP=1: per-coin realised returns of rule-only exits (no learned model, so usable as an ML-2 label):
    // hold 600 s, the trailing stop chosen on the limits coins, and a fixed 20 % trailing stop.
    if std::env::var("GUARD2_DUMP").is_ok_and(|v| v == "1") {
        let mut o = String::from("mint\tcreate_ms\tr_hold\tr_trail\tr_trail20\n");
        for c in &coins { writeln!(o, "{}\t{}\t{:.5}\t{:.5}\t{:.5}", c.mint, c.create_ms, ret(last_x(c)), ret(trail(c, best_t.1)), ret(trail(c, 0.2))).unwrap(); }
        std::fs::write("data/intel/entity/coin_returns.tsv", o).expect("write coin_returns");
    }
    for (name, idx) in &subsets {
        let rules: [Rule; 5] = [
            ("hold 600 s", Box::new(|i| last_x(&coins[i]))),
            ("trailing stop", Box::new(|i| trail(&coins[i], best_t.1))),
            ("guard2", Box::new(|i| play(&coins[i], &probs[i], no_moon))),
            ("guard2 best (moonshot mode, partial sell)", Box::new(|i| play(&coins[i], &probs[i], pol))),
            ("dev-pattern rule (owner)", Box::new(|i| play(&coins[i], &pk[i], pol_k))),
        ];
        writeln!(r, "\n## {name}: {} coins\n\n| Exit rule | mean ± 95 % | median | win | rug | 2-5x | 5-10x | 10x+ | migrated |\n|---|--:|--:|--:|--:|--:|--:|--:|--:|", idx.len()).unwrap();
        for (rn, f) in &rules {
            let rs: Vec<f64> = idx.iter().map(|&i| ret(f(i))).collect();
            let m = rs.iter().sum::<f64>() / rs.len().max(1) as f64;
            let sd = (rs.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (rs.len().max(2) - 1) as f64).sqrt();
            let mut s = rs.clone();
            s.sort_by(|a, b| a.total_cmp(b));
            let by = |b: &str| -> String {
                let v: Vec<f64> = idx.iter().zip(&rs).filter(|(&i, _)| band(&coins[i]) == b).map(|(_, &x)| x).collect();
                if v.is_empty() { "–".into() } else { format!("{:+.0} % ({})", 100.0 * v.iter().sum::<f64>() / v.len() as f64, v.len()) }
            };
            writeln!(r, "| {rn} | {:+.1} % ± {:.1} | {:+.1} % | {:.0} % | {} | {} | {} | {} | {} |", 100.0 * m, 196.0 * sd / (rs.len() as f64).sqrt(),
                100.0 * s.get(s.len() / 2).copied().unwrap_or(0.0), 100.0 * rs.iter().filter(|&&v| v > 0.0).count() as f64 / rs.len().max(1) as f64,
                by("rug"), by("2-5x"), by("5-10x"), by("10x+"), by("migrated")).unwrap();
        }
    }
    // Stage 7, Kelly: share of the bankroll per buy that makes the money grow fastest, from the LIMITS coins
    // (f* = argmax mean ln(1 + f r)), then a paper bankroll on the TEST coins in time order at half Kelly.
    writeln!(r, "\n## Bet size (Kelly), rule \"guard2 best\", half Kelly, bankroll starts at 1\n\n| Coins bought | Kelly share (from limits coins) | test: final bankroll | test: worst drop from a high |\n|---|--:|--:|--:|").unwrap();
    for (name, pick) in [("every coin", None), ("ML-2 buys: P(rug) < 0.3", Some(0.3))] {
        let sel = |idx: &[usize]| -> Vec<f64> {
            idx.iter().copied().filter(|&i| pick.is_none_or(|t| coins[i].pre_rug < t)).map(|i| ret(play(&coins[i], &probs[i], pol))).collect()
        };
        let (rv, rt) = (sel(&va_i), sel(&te_i));
        let growth = |f: f64, rs: &[f64]| rs.iter().map(|&x| (1.0 + f * x).max(1e-12).ln()).sum::<f64>() / rs.len().max(1) as f64;
        let fstar = (0..=100).map(|k| k as f64 / 100.0).fold((0.0, f64::MIN), |b, f| { let g = growth(f, &rv); if g > b.1 { (f, g) } else { b } }).0;
        let (mut bank, mut high, mut worst) = (1.0f64, 1.0f64, 0.0f64);
        for &x in &rt { bank *= 1.0 + 0.5 * fstar * x; high = high.max(bank); worst = worst.max(1.0 - bank / high); }
        writeln!(r, "| {name} ({} test coins) | {:.0} % | {:.3}x | {:.1} % |", rt.len(), 100.0 * fstar, bank, 100.0 * worst).unwrap();
    }
    // which inputs the model leans on: test AUC drop when one input is shuffled across trades (permutation importance)
    writeln!(r, "\nInputs ranked by how much the test AUC drops when that input is scrambled:\n").unwrap();
    let (mut xt, mut yt) = (Vec::new(), Vec::new());
    for &i in &te_i { for (k, (row, &y)) in feats[i].iter().zip(&labs[i]).enumerate() { if k % 7 == 0 { xt.push(clean(row)); yt.push(y); } } }
    let base_auc = auc(&xt.iter().map(|x| model.predict(x)).collect::<Vec<_>>(), &yt);
    let mut imp: Vec<(f64, usize)> = (0..NFEAT).map(|f| {
        let mut col: Vec<f64> = xt.iter().map(|x| x[f]).collect();
        let shift = col.len() / 3;
        col.rotate_left(shift);
        let p: Vec<f64> = xt.iter().zip(&col).map(|(x, &v)| { let mut z = x.clone(); z[f] = v; model.predict(&z) }).collect();
        (base_auc - auc(&p, &yt), f)
    }).collect();
    imp.sort_by(|a, b| b.0.total_cmp(&a.0));
    let name = |f: usize| -> &str { NAMES[f] };
    for (d, f) in imp.iter().take(15) { writeln!(r, "- {}: −{:.3}", name(*f), d).unwrap(); }
    let tag = std::env::var("GUARD2_TAG").unwrap_or_default();
    let out = format!("reports/intel/guard2_{}{}.md", if late { "late" } else { "dev" }, if tag.is_empty() { String::new() } else { format!("_{tag}") });
    std::fs::write(&out, &r).expect("write report");
    print!("{r}");
}
