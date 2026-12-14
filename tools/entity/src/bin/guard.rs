//! guard — position guard replay (owner 14 Dec 2026), std only. Run from wallet_intel/.
//!
//! Every coin we hold gets its own guard. After our block-0 buy, the guard reads each new trade of that coin, turns
//! the state into evidence "this looks like a rug" vs "this still looks like a riser", adds the evidence up with
//! forgetting (sequential test, like Wald's SPRT), and sells when the evidence passes a limit for K events in a row.
//!
//! Honest replay:
//! - buy = block-0 entry price (x = 1); a sell decided at trade i fills at the first trade in a LATER slot
//!   (one-slot delay), or at the trigger price if nothing traded later; fee FEE on the buy and on the sell;
//! - max hold 600 s, then sell at the last price;
//! - coins split by create time: oldest 50 % learn the evidence table, next 20 % choose the settings, newest 30 %
//!   test (purge 1 h between parts); the test part is used once, for the final numbers.
//!
//! Evidence (naive Bayes log-likelihood ratio per trade): the trade is "bad to hold" when the best price in the
//! rest of the 600 s, after the next slot, is below GOOD_UP x the current price. Features use only the past.
//! Baselines on the same coins: hold 600 s; trailing stop (sell when price < peak x (1 - d)); 10-second check
//! (at the first trade at or after 10 s, sell when x < th).
//!
//! Input: data/intel/entity/guard_stream.tsv (tools/entity/guard_stream.sql). Output: reports/intel/guard.md
use std::collections::HashMap;
use std::fmt::Write as _;

const FEE: f64 = 0.01;
const HOLD_MS: i64 = 600_000;
const GOOD_UP: f64 = 1.25;
const PURGE_MS: i64 = 3_600_000;

struct Ev { ds: i64, dt: i64, x: f64, sol: f64, buy: bool, role: u8 }
struct Coin { create_ms: i64, class: String, liq_ath: f64, ev: Vec<Ev> }

const NF: usize = 8;
const NB: usize = 8;

/// Feature bins of the state after trade i (past only).
fn bins(ev: &[Ev], i: usize, peak: f64, peak_dt: i64, dev_sold: bool, linked_sold: bool) -> [usize; NF] {
    let e = &ev[i];
    let cut = |v: f64, c: &[f64]| c.iter().take_while(|&&k| v >= k).count();
    let (mut net5, mut n5) = (0.0, 0usize);
    for p in ev[..=i].iter().rev() {
        if e.dt - p.dt > 5000 { break; }
        net5 += if p.buy { p.sol } else { -p.sol };
        n5 += 1;
    }
    let ev_kind = match (e.role, e.buy) {
        (1, true) => 0, (1, false) => 1, (2, true) => 2, (2, false) => 3,
        (_, true) => if e.sol >= 1.0 { 4 } else { 5 },
        (_, false) => if e.sol >= 0.5 { 6 } else { 7 },
    };
    [
        cut(e.dt as f64 / 1000.0, &[2.0, 5.0, 15.0, 60.0, 180.0]),
        cut(e.x / peak, &[0.5, 0.7, 0.85, 0.95]),
        cut(e.x, &[0.7, 1.0, 1.5, 3.0, 10.0]),
        ev_kind,
        cut(net5, &[-1.0, -0.1, 0.1, 1.0]),
        cut(n5 as f64, &[2.0, 5.0, 16.0]),
        (dev_sold as usize) * 2 + linked_sold as usize,
        cut((e.dt - peak_dt) as f64 / 1000.0, &[2.0, 10.0, 30.0]),
    ]
}

/// Walk a coin trade by trade; `f` gets (i, bins) and returns true to sell. Returns the exit price index.
fn walk(c: &Coin, mut f: impl FnMut(usize, &[usize; NF]) -> bool) -> f64 {
    let (mut peak, mut peak_dt, mut dev_sold, mut linked_sold) = (1.0f64, 0i64, false, false);
    let n = c.ev.len();
    for i in 0..n {
        let e = &c.ev[i];
        if e.dt > HOLD_MS { break; }
        if e.role == 1 && !e.buy { dev_sold = true; }
        if e.role == 2 && !e.buy { linked_sold = true; }
        if e.x > peak { peak = e.x; peak_dt = e.dt; }
        let b = bins(&c.ev, i, peak, peak_dt, dev_sold, linked_sold);
        if f(i, &b) {
            // fill at the first trade in a later slot (one-slot delay)
            return c.ev[i + 1..].iter().find(|p| p.ds > e.ds).map_or(e.x, |p| p.x);
        }
    }
    c.ev.iter().take_while(|p| p.dt <= HOLD_MS).last().map_or(1.0, |p| p.x)
}

fn ret(x: f64) -> f64 { x * (1.0 - FEE) * (1.0 - FEE) - 1.0 }

struct Stats { n: usize, mean: f64, se: f64, median: f64, win: f64, rug_mean: f64, up5_keep3: f64, up5_mean: f64 }

fn stats(coins: &[&Coin], xs: &[f64]) -> Stats {
    let r: Vec<f64> = xs.iter().map(|&x| ret(x)).collect();
    let n = r.len();
    let mean = r.iter().sum::<f64>() / n as f64;
    let var = r.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n as f64 - 1.0);
    let mut s = r.clone();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let sub = |pick: &dyn Fn(&Coin) -> bool| -> Vec<usize> { (0..n).filter(|&i| pick(coins[i])).collect() };
    let rug = sub(&|c| c.class == "rug");
    let up5 = sub(&|c| c.liq_ath >= 5.0);
    let avg = |idx: &[usize]| idx.iter().map(|&i| r[i]).sum::<f64>() / idx.len().max(1) as f64;
    Stats {
        n, mean, se: (var / n as f64).sqrt(), median: s[n / 2], win: r.iter().filter(|&&v| v > 0.0).count() as f64 / n as f64,
        rug_mean: avg(&rug), up5_mean: avg(&up5),
        up5_keep3: up5.iter().filter(|&&i| xs[i] >= 3.0).count() as f64 / up5.len().max(1) as f64,
    }
}

fn row(name: &str, s: &Stats) -> String {
    format!("| {name} | {} | {:+.1} % ± {:.1} | {:+.1} % | {:.0} % | {:+.1} % | {:+.1} % | {:.0} % |",
        s.n, 100.0 * s.mean, 196.0 * s.se, 100.0 * s.median, 100.0 * s.win, 100.0 * s.rug_mean, 100.0 * s.up5_mean, 100.0 * s.up5_keep3)
}

fn main() {
    let txt = std::fs::read_to_string("data/intel/entity/guard_stream.tsv").expect("read guard_stream.tsv");
    let mut lines = txt.lines();
    let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
    let col = |n: &str| head.iter().position(|h| *h == n).unwrap();
    let (im, ic, ids, idt, ix, isol, ib, ir, icl, ia) =
        (col("mint"), col("create_ms"), col("ds"), col("dt_ms"), col("x"), col("sol"), col("buy"), col("role"), col("class"), col("liq_ath"));
    let mut coins: Vec<Coin> = Vec::new();
    let mut last = String::new();
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        if f[im] != last {
            last = f[im].to_string();
            coins.push(Coin { create_ms: f[ic].parse().unwrap(), class: f[icl].to_string(), liq_ath: f[ia].parse().unwrap_or(1.0), ev: Vec::new() });
        }
        let c = coins.last_mut().unwrap();
        c.ev.push(Ev { ds: f[ids].parse().unwrap_or(0), dt: f[idt].parse().unwrap_or(0), x: f[ix].parse().unwrap_or(1.0),
            sol: f[isol].parse().unwrap_or(0.0), buy: f[ib] == "1", role: f[ir].parse().unwrap_or(0) });
    }
    // GUARD_ENTRY=late: our buy fills after every block-0 trade (the dev's buy and the other block-0 buyers), so the
    // entry is the last block-0 price and the guard starts on the next trade. Default "dev": the dev's own price.
    // A coin with no trade after block 0 stays in (sold at the entry price: return = minus the fees).
    let late = std::env::var("GUARD_ENTRY").is_ok_and(|v| v == "late");
    if late {
        for c in coins.iter_mut() {
            let k = c.ev.iter().rposition(|p| p.ds == 0).unwrap_or(0);
            let e0 = c.ev[k].x;
            c.ev.drain(..=k);
            for p in c.ev.iter_mut() { p.x /= e0; }
        }
    }
    coins.sort_by_key(|c| c.create_ms);
    let n = coins.len();
    let (ta, tb) = (coins[n * 50 / 100].create_ms, coins[n * 70 / 100].create_ms);
    let train: Vec<&Coin> = coins.iter().filter(|c| c.create_ms < ta - PURGE_MS).collect();
    let val: Vec<&Coin> = coins.iter().filter(|c| c.create_ms >= ta && c.create_ms < tb - PURGE_MS).collect();
    let test: Vec<&Coin> = coins.iter().filter(|c| c.create_ms >= tb).collect();

    // evidence table from train coins: counts per (feature, bin) for bad / good trades
    let mut cnt = [[[1.0f64; 2]; NB]; NF]; // Laplace smoothing
    let (mut nbad, mut ngood) = (0.0f64, 0.0f64);
    for c in &train {
        let ev = &c.ev;
        let m = ev.iter().take_while(|p| p.dt <= HOLD_MS).count();
        // best price after the next slot, from the end backwards
        let mut fut = vec![0.0f64; m];
        let mut best = 0.0f64;
        let mut j = m;
        for i in (0..m).rev() {
            while j > 0 && ev[j - 1].ds > ev[i].ds { j -= 1; best = best.max(ev[j].x); }
            fut[i] = best;
        }
        walk(c, |i, b| {
            if i < m {
                let bad = fut[i] < GOOD_UP * ev[i].x;
                for (k, &v) in b.iter().enumerate() { cnt[k][v][bad as usize] += 1.0; }
                if bad { nbad += 1.0 } else { ngood += 1.0 }
            }
            false
        });
    }
    let mut llr = [[0.0f64; NB]; NF];
    for k in 0..NF {
        let (sb, sg): (f64, f64) = (cnt[k].iter().map(|v| v[1]).sum(), cnt[k].iter().map(|v| v[0]).sum());
        for v in 0..NB { llr[k][v] = (cnt[k][v][1] / sb).ln() - (cnt[k][v][0] / sg).ln(); }
    }
    let prior = (nbad / ngood).ln();

    let guard = |set: &[&Coin], alpha: f64, th: f64, k: usize| -> Vec<f64> {
        set.iter().map(|c| {
            let (mut s, mut run) = (0.0f64, 0usize);
            walk(c, |_, b| {
                let e: f64 = prior + (0..NF).map(|f| llr[f][b[f]]).sum::<f64>();
                s = (1.0 - alpha) * s + alpha * e;
                run = if s > th { run + 1 } else { 0 };
                run >= k
            })
        }).collect()
    };
    // guard + moonshot mode: the guard decides until the price first reaches G x our entry; from then on only a wide
    // trailing stop (sell when the price falls W below its peak) can sell, so a riser's normal dips do not sell it.
    let guard_moon = |set: &[&Coin], alpha: f64, th: f64, k: usize, g: f64, w: f64| -> Vec<f64> {
        set.iter().map(|c| {
            let (mut s, mut run, mut pk, mut moon) = (0.0f64, 0usize, 1.0f64, false);
            walk(c, |i, b| {
                let x = c.ev[i].x;
                pk = pk.max(x);
                moon = moon || x >= g;
                if moon { return x < pk * (1.0 - w); }
                let e: f64 = prior + (0..NF).map(|f| llr[f][b[f]]).sum::<f64>();
                s = (1.0 - alpha) * s + alpha * e;
                run = if s > th { run + 1 } else { 0 };
                run >= k
            })
        }).collect()
    };
    let trail = |set: &[&Coin], d: f64| -> Vec<f64> {
        set.iter().map(|c| { let mut pk = 1.0f64; walk(c, |i, _| { pk = pk.max(c.ev[i].x); c.ev[i].x < pk * (1.0 - d) }) }).collect()
    };
    let check10 = |set: &[&Coin], th: f64| -> Vec<f64> {
        set.iter().map(|c| { let mut done = false; walk(c, |i, _| { let e = &c.ev[i]; if done || e.dt < 10_000 { return false; } done = true; e.x < th }) }).collect()
    };
    let hold = |set: &[&Coin]| -> Vec<f64> { set.iter().map(|c| walk(c, |_, _| false)).collect() };
    let mean_ret = |xs: &[f64]| xs.iter().map(|&x| ret(x)).sum::<f64>() / xs.len() as f64;

    // choose settings on validation (mean return per trade)
    let mut best_g = (f64::MIN, 0.0, 0.0, 0usize);
    for alpha in [0.1, 0.2, 0.4, 0.7, 1.0] {
        for th in [0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0] {
            for k in [1usize, 2, 3, 5] {
                let m = mean_ret(&guard(&val, alpha, th, k));
                if m > best_g.0 { best_g = (m, alpha, th, k); }
            }
        }
    }
    let mut best_m = (f64::MIN, 0.0, 0.0, 0usize, 0.0, 0.0);
    for alpha in [0.2, 0.4, 0.7, 1.0] {
        for th in [0.0, 0.5, 1.0, 2.0] {
            for k in [1usize, 3, 5] {
                for g in [1.5, 2.0, 3.0] {
                    for w in [0.3, 0.45, 0.6] {
                        let m = mean_ret(&guard_moon(&val, alpha, th, k, g, w));
                        if m > best_m.0 { best_m = (m, alpha, th, k, g, w); }
                    }
                }
            }
        }
    }
    let gm = |set: &[&Coin]| guard_moon(set, best_m.1, best_m.2, best_m.3, best_m.4, best_m.5);
    let mut best_t = (f64::MIN, 0.0);
    for d in [0.1, 0.2, 0.3, 0.4, 0.5, 0.6] { let m = mean_ret(&trail(&val, d)); if m > best_t.0 { best_t = (m, d); } }
    let mut best_c = (f64::MIN, 0.0);
    for th in [0.5, 0.7, 0.8, 0.9, 1.0, 1.2, 1.5] { let m = mean_ret(&check10(&val, th)); if m > best_c.0 { best_c = (m, th); } }

    let mut r = String::new();
    writeln!(r, "# Position guard replay, entry = {} (newest 30 % of coins, never used for learning or settings)\n", if late { "after every block-0 trade (realistic)" } else { "the dev's block-0 price (optimistic)" }).unwrap();
    writeln!(r, "Coin bands (rug, 5x, 10x+) are measured from the dev's price, as in every other report.\n").unwrap();
    writeln!(r, "Coins: {} learn, {} settings, {} test. Buy at block-0 price, sell fills 1 slot after the decision, fee {:.0} % per side, max hold {} s.\n",
        train.len(), val.len(), test.len(), 100.0 * FEE, HOLD_MS / 1000).unwrap();
    writeln!(r, "Settings from validation: guard alpha {} limit {} confirmations {}; trailing stop {:.0} %; 10-s check sells below {}x.\n",
        best_g.1, best_g.2, best_g.3, 100.0 * best_t.1, best_c.1).unwrap();
    writeln!(r, "Guard + moonshot mode: alpha {} limit {} confirmations {}; moonshot mode from {}x, then sell only {:.0} % below the peak.\n",
        best_m.1, best_m.2, best_m.3, best_m.4, 100.0 * best_m.5).unwrap();
    writeln!(r, "| Exit rule | coins | mean return ± 95 % | median | win | mean on rugs | mean on ≥5x coins | ≥5x coins sold at ≥3x |\n|---|--:|--:|--:|--:|--:|--:|--:|").unwrap();
    writeln!(r, "{}", row("hold 600 s", &stats(&test, &hold(&test)))).unwrap();
    writeln!(r, "{}", row("10-s check", &stats(&test, &check10(&test, best_c.1)))).unwrap();
    writeln!(r, "{}", row("trailing stop", &stats(&test, &trail(&test, best_t.1)))).unwrap();
    writeln!(r, "{}", row("guard", &stats(&test, &guard(&test, best_g.1, best_g.2, best_g.3)))).unwrap();
    writeln!(r, "{}", row("**guard + moonshot mode**", &stats(&test, &gm(&test)))).unwrap();
    // by class, guard vs hold
    writeln!(r, "\n| Coin result | coins | hold 600 s | guard | guard + moonshot mode | trailing stop |\n|---|--:|--:|--:|--:|--:|").unwrap();
    let mut by: HashMap<&str, Vec<&Coin>> = HashMap::new();
    for c in &test {
        let band = if c.class == "migrated" { "migrated" } else if c.liq_ath >= 10.0 { "10x+" } else if c.liq_ath >= 5.0 { "5-10x" }
            else if c.liq_ath >= 2.0 { "2-5x" } else if c.class == "rug" { "rug" } else { "flat/dead" };
        by.entry(band).or_default().push(c);
    }
    for band in ["rug", "flat/dead", "2-5x", "5-10x", "10x+", "migrated"] {
        if let Some(set) = by.get(band) {
            writeln!(r, "| {band} | {} | {:+.1} % | {:+.1} % | {:+.1} % | {:+.1} % |", set.len(), 100.0 * mean_ret(&hold(set)),
                100.0 * mean_ret(&guard(set, best_g.1, best_g.2, best_g.3)), 100.0 * mean_ret(&gm(set)), 100.0 * mean_ret(&trail(set, best_t.1))).unwrap();
        }
    }
    writeln!(r, "\nEvidence per feature bin (log-likelihood ratio, > 0 = looks like a rug / no upside left), learned on the oldest coins:\n").unwrap();
    let names = ["seconds since launch", "price / peak", "price / entry", "trade kind", "net SOL last 5 s", "trades last 5 s", "dev sold, linked sold", "seconds since last peak"];
    for (k, nm) in names.iter().enumerate() {
        let v: Vec<String> = (0..NB).filter(|&b| cnt[k][b][0] + cnt[k][b][1] > 2.0).map(|b| format!("{b}:{:+.2}", llr[k][b])).collect();
        writeln!(r, "- {nm}: {}", v.join(" ")).unwrap();
    }
    std::fs::write(if late { "reports/intel/guard_late.md" } else { "reports/intel/guard_dev.md" }, &r).expect("write report");
    print!("{r}");
}
