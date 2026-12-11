//! exitbt — exit + take-profit backtest on the followed coins' real curve trades (owner 1 Dec: "TP / exit must be
//! really good"; each wallet's character differs -> per wallet / family exit, never one number for all).
//! Read-only on DuckDB. Report reports/intel/exit/exit_tp_backtest.md; data/intel/models/exit_CURRENT.tsv only when
//! the chosen policy is positive on TEST and beats the plan-only exit there.
//!
//! Trade: buy at the first trade of the coin (block 0, right after the dev; optimistic). Our sell lands LATENCY later: its
//! fill = the last curve price at or before (decision time + LATENCY). Costs COST round trip.
//! Planned exit per coin (owner rule): P10 of the first sells known BEFORE this create — the dev wallet's own (>= 3),
//! else its family's (wallets with the same first funder, >= 3), else all coins — minus latency minus buffer; a coin
//! whose plan is < MIN_HOLD s is not traded (its dev dumps too fast).
//! Policy knobs: take-profit multiple (only on a trade with >= 1 SOL liquidity, the L3 rule: thin-curve prices are not
//! sellable), early exit when the dev's first sell is seen, buffer. Chosen on TRAIN (oldest 60 % of coins) by mean net
//! return (multiples capped at 5x so a thin-curve spike cannot decide); TEST (newest 40 %) only reports.

use intel::trade_label::{self, Exit, TCoin, COST, LATENCY, MIN_HOLD};
use std::fmt::Write as _;

/// take-profit multiples searched: none, then 1.2x .. 6.0x every 0.2 (owner 11 Dec: simulate thousands of settings)
fn tps() -> Vec<f64> {
    std::iter::once(0.0).chain((0..25).map(|k| (12 + 2 * k) as f64 / 10.0)).collect()
}
/// buffers before the planned exit
fn buffers() -> Vec<f64> {
    vec![0.0, 0.5, 1.0, 2.0, 5.0]
}
/// max hold (s) for a wallet without its own / family sell record; 0 = the population P10 (about 1 s)
const HOLDS: [f64; 7] = [0.0, 5.0, 15.0, 30.0, 60.0, 120.0, 300.0];
/// stop-loss below our entry before the take-profit; 0 = none
const STOPS: [f64; 3] = [0.0, 0.3, 0.5];
/// share sold at the take-profit (1 = all; less = a runner chases a moonshot)
const FRACS: [f64; 3] = [1.0, 0.5, 0.25];
/// the runner's trailing drop from its peak
const TRAILS: [f64; 3] = [0.2, 0.35, 0.5];

#[derive(Default)]
struct Res {
    n: usize,
    net: Vec<f64>,
    before_dev: usize,
    tp_hits: usize,
}

/// one setting: the exit and whether blacklisted devs are skipped
type Setting = (Exit, bool);

/// our trades on the coins `ix` (`black[i]` = devqual as-of BLACKLIST, skipped when the setting says so)
fn run(coins: &[TCoin], black: &[bool], ix: &[usize], s: Setting) -> Res {
    run_from(coins, black, ix, s, trade_label::ENTRY_S)
}

/// [`run`] with our buy at the first trade >= `entry` seconds (block 0 = 0, block 1 = one slot)
fn run_from(coins: &[TCoin], black: &[bool], ix: &[usize], s: Setting, entry: f64) -> Res {
    let mut r = Res::default();
    for &i in ix {
        if s.1 && black[i] {
            continue;
        }
        let Some(t) = trade_label::trade_exit_from(coins, i, s.0, entry) else { continue };
        r.n += 1;
        r.tp_hits += t.tp_hit as usize;
        r.before_dev += t.before_dev as usize;
        r.net.push(t.net);
    }
    r
}

fn stats(r: &Res) -> (f64, f64, f64, f64) {
    let n = r.net.len().max(1) as f64;
    let mut v = r.net.clone();
    v.sort_by(|a, b| a.total_cmp(b));
    (v.iter().sum::<f64>() / n, v.get(v.len() / 2).copied().unwrap_or(f64::NAN), v.iter().filter(|&&x| x > 0.0).count() as f64 / n, r.before_dev as f64 / n)
}

fn grid() -> Vec<Setting> {
    let mut g = Vec::new();
    for sb in [false, true] {
        for &tp in &tps() {
            for &frac in if tp > 0.0 { &FRACS[..] } else { &FRACS[..1] } {
                for &trail in if frac < 1.0 { &TRAILS[..] } else { &[0.0][..] } {
                    for dev_trigger in [false, true] {
                        for &buffer in &buffers() {
                            for &hold in &HOLDS {
                                for &stop in &STOPS {
                                    g.push((Exit { tp, frac, trail, dev_trigger, buffer, hold, stop }, sb));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    g
}

/// mean net of every setting on `ix` (settings with < 30 trades get -inf), all cores
fn score_all(coins: &[TCoin], black: &[bool], ix: &[usize], g: &[Setting]) -> Vec<(f64, usize)> {
    let cores = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    std::thread::scope(|sc| {
        let h: Vec<_> = (0..cores).map(|c| sc.spawn(move || g.iter().skip(c).step_by(cores).map(|&s| {
            let r = run(coins, black, ix, s);
            (if r.n >= 30 { stats(&r).0 } else { f64::NEG_INFINITY }, r.n)
        }).enumerate().map(|(j, v)| (c + j * cores, v)).collect::<Vec<_>>())).collect();
        let mut out = vec![(f64::NEG_INFINITY, 0); g.len()];
        for h in h {
            for (k, v) in h.join().expect("thread") {
                out[k] = v;
            }
        }
        out
    })
}

fn best_of(sc: &[(f64, usize)], keep: impl Fn(usize) -> bool) -> Option<usize> {
    (0..sc.len()).filter(|&k| keep(k) && sc[k].0.is_finite()).max_by(|&a, &b| sc[a].0.total_cmp(&sc[b].0).then(b.cmp(&a)))
}

fn show(s: Setting) -> String {
    let x = s.0;
    let tp = if x.tp > 0.0 { format!("TP {:.1}x", x.tp) } else { "tanpa TP".into() };
    let runner = if x.frac < 1.0 { format!(", sell {:.0} % at TP, the rest exits when {:.0} % below the peak / dev sells", x.frac * 100.0, x.trail * 100.0) } else { ", sell all at TP".into() };
    let hold = if x.hold > 0.0 { format!("wallets with no sell history held max {} s", x.hold) } else { "wallets with no sell history use the population sell time".into() };
    let stop = if x.stop > 0.0 { format!("stop-loss -{:.0} %", x.stop * 100.0) } else { "tanpa stop-loss".into() };
    format!("{tp}{runner}, {hold}, {stop}, exit when the dev sells {}, delay {} s, skip blacklist {}", x.dev_trigger, x.buffer, s.1)
}

/// liquid peak of coin i as a multiple of our entry price (0 = no entry)
fn peak_x(c: &TCoin) -> f64 {
    let Some((t0, e)) = c.entry() else { return 0.0 };
    c.path.iter().filter(|p| p.0 > t0 && p.2 >= 1.0).map(|p| p.1 / e).fold(1.0, f64::max)
}

fn main() {
    let coins = trade_label::load().expect("load followed coins");
    let black_set: std::collections::HashSet<String> = std::fs::read_to_string("data/intel/ml/devqual_scores.tsv").unwrap_or_default().lines().skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.get(5) == Some(&"BLACKLIST")).then(|| f[0].to_string())
        }).collect();
    let black: Vec<bool> = coins.iter().map(|c| black_set.contains(&c.mint)).collect();
    let n = coins.len();
    let cut = n * 6 / 10;
    let (ix_tr, ix_te): (Vec<usize>, Vec<usize>) = ((0..cut).collect(), (cut..n).collect());
    let g = grid();
    let t0 = std::time::Instant::now();
    let tr = score_all(&coins, &black, &ix_tr, &g);
    let te = score_all(&coins, &black, &ix_te, &g);
    let mut rep = String::from("# Simulasi exit + take-profit (exitbt)\n\n");
    let _ = writeln!(rep, "Coins watched {n}: train = {cut} oldest, test = {} newest. **{} settings simulated** on train and test data in {:.1} s: TP none / 1.2x..6.0x step 0.2; share sold at TP 100 / 50 / 25 % (the rest = a runner chasing a moonshot, exits when the price is 20 / 35 / 50 % below the peak or the dev sells, cap {}x); wallets with no sell history: population sell time (~1 s) or hold max 5..300 s; stop-loss none / -30 / -50 %; exit when the dev sells yes/no before TP; delay 0..5 s before that wallet's sell time; skip blacklist yes/no. Coins that never reach TP are still sold at that wallet's sell time (rug safety). Latency {LATENCY} s, costs {:.0} % (+{:.0} % for the runner sale). Settings are chosen ONLY on train data; test data is only reported.\n", n - cut, g.len(), t0.elapsed().as_secs_f64(), trade_label::RUNNER_CAP, COST * 100.0, trade_label::RUNNER_COST * 100.0);
    let mut order: Vec<usize> = (0..g.len()).filter(|&k| tr[k].0.is_finite()).collect();
    order.sort_by(|&a, &b| tr[b].0.total_cmp(&tr[a].0).then(a.cmp(&b)));
    rep.push_str("| rank on TRAIN | setting | TRAIN trades | TRAIN mean | TEST trades | TEST mean |\n|--:|---|--:|--:|--:|--:|\n");
    for (r, &k) in order.iter().take(15).enumerate() {
        let _ = writeln!(rep, "| {} | {} | {} | {:+.3} | {} | {:+.3} |", r + 1, show(g[k]), tr[k].1, tr[k].0, te[k].1, te[k].0);
    }
    rep.push_str("\nWalk-forward (choose on older coins, score on the next block):\n\n| train coins | coins scored | chosen | mean in block |\n|--:|--:|---|--:|\n");
    let mut wf_pos = 0;
    for (a, b) in [(0.4, 0.55), (0.55, 0.7), (0.7, 0.85), (0.85, 1.0)] {
        let (ia, ib) = ((n as f64 * a) as usize, (n as f64 * b) as usize);
        let (fit, blk): (Vec<usize>, Vec<usize>) = ((0..ia).collect(), (ia..ib).collect());
        if let Some(k) = best_of(&score_all(&coins, &black, &fit, &g), |_| true) {
            let r = stats(&run(&coins, &black, &blk, g[k]));
            wf_pos += (r.0 > 0.0) as usize;
            let _ = writeln!(rep, "| {ia} | {} | {} | {:+.3} |", blk.len(), show(g[k]), r.0);
        }
    }
    // moonshots and rugs without a rise on TEST: what the chosen exit gets vs the best sell-everything exit
    let moon: Vec<usize> = ix_te.iter().copied().filter(|&i| peak_x(&coins[i]) >= 10.0).collect();
    let rugnr: Vec<usize> = ix_te.iter().copied().filter(|&i| peak_x(&coins[i]) > 0.0 && peak_x(&coins[i]) < 2.0 && coins[i].dev_sell.is_some()).collect();
    let best_all = best_of(&tr, |k| g[k].0.frac >= 1.0);
    let best = best_of(&tr, |_| true);
    if let (Some(ka), Some(kb)) = (best_all, best) {
        let _ = writeln!(rep, "\nOn TEST data: {} moonshot coins (peak >= 10x), {} rugs without a rise (peak < 2x, dev sold).\n\n| exit | mean on moonshots | best on moonshots | mean on rugs without a rise |\n|---|--:|--:|--:|", moon.len(), rugnr.len());
        for (name, k) in [("best sell-all", ka), ("best overall (chosen)", kb)] {
            let m = run(&coins, &black, &moon, g[k]);
            let _ = writeln!(rep, "| {name}: {} | {:+.3} | {:+.3} | {:+.3} |", show(g[k]), stats(&m).0, m.net.iter().copied().fold(f64::NEG_INFINITY, f64::max), stats(&run(&coins, &black, &rugnr, g[k])).0);
        }
    }
    // owner 11 Dec: our target is block 0 (< 10 ms after the create is seen); how much does one block later cost?
    if let Some(k) = best {
        let _ = writeln!(rep, "\nEntry in block 0 (our target) vs block 1, chosen setting, TEST data:\n\n| entry | trades | mean | profitable | moonshots traded (of {}) | mean on moonshots | mean on rugs without a rise |\n|---|--:|--:|--:|--:|--:|--:|", moon.len());
        for (name, s) in [("blok 0 (bersamaan create, < 10 ms)", 0.0), ("blok 1 (satu blok sesudahnya)", LATENCY)] {
            let a = run_from(&coins, &black, &ix_te, g[k], s);
            let m = run_from(&coins, &black, &moon, g[k], s);
            let rg = run_from(&coins, &black, &rugnr, g[k], s);
            let (sa, sm, sr) = (stats(&a), stats(&m), stats(&rg));
            let _ = writeln!(rep, "| {name} | {} | {:+.3} | {:.1} % | {} | {:+.3} | {:+.3} |", a.n, sa.0, sa.2 * 100.0, m.n, sm.0, sr.0);
        }
    }
    // the trade label for ML-2: the best exit on TRAIN without the blacklist (ML judges wallets itself)
    if let Some(k) = best_of(&tr, |k| !g[k].1) {
        let x = g[k].0;
        let _ = std::fs::create_dir_all("data/intel/models");
        std::fs::write("data/intel/models/trade_setting.tsv", format!("take_profit_x\t{}\nsell_share\t{}\ntrail\t{}\nexit_on_dev_sell\t{}\nbuffer_s\t{}\nhold_s\t{}\nstop_loss\t{}\nchosen_on\ttrain {cut} coins, {} settings\n", x.tp, x.frac, x.trail, x.dev_trigger, x.buffer, x.hold, x.stop, g.len())).expect("write trade setting");
        let _ = writeln!(rep, "\nML-2 label (best on TRAIN, no blacklist): {} -> data/intel/models/trade_setting.tsv", show(g[k]));
    }
    let base = stats(&run(&coins, &black, &ix_te, (Exit { tp: 0.0, frac: 1.0, trail: 0.0, dev_trigger: false, buffer: 0.0, hold: 0.0, stop: 0.0 }, false)));
    if let Some(k) = best {
        let t = stats(&run(&coins, &black, &ix_te, g[k]));
        let _ = writeln!(rep, "\n**Chosen on TRAIN (mean {:+.3}): {}** -> TEST mean {:+.3}, median {:+.3}, profitable {:.1} %, exit before the dev sells {:.1} %. Sell-time only on TEST: {:+.3}. Profitable walk-forward blocks: {wf_pos} of 4.", tr[k].0, show(g[k]), t.0, t.1, t.2 * 100.0, t.3 * 100.0, base.0);
        let x = g[k].0;
        if t.0 > 0.0 && t.0 > base.0 && wf_pos >= 3 {
            let f = format!("exit policy exitbt v4\nhold_without_record_s\t{}\nstop_loss\t{}\nrule\tper wallet (>=3 known sells) else family (same first funder, >=3) else population: P10 of known first sells\nlatency_s\t{LATENCY}\nbuffer_s\t{}\nmin_hold_s\t{MIN_HOLD}\ntake_profit_x\t{}\nsell_share\t{}\nrunner_trail\t{}\ntp_min_liquidity_sol\t1\nexit_on_dev_sell\t{}\nskip_blacklist\t{}\n", x.hold, x.stop, x.buffer, x.tp, x.frac, x.trail, x.dev_trigger, g[k].1);
            std::fs::write("data/intel/models/exit_CURRENT.tsv", f).expect("write exit policy");
            let _ = writeln!(rep, "\nINSTALLED: data/intel/models/exit_CURRENT.tsv (TEST positive, better than sell-time only, and >= 3 of 4 walk-forward blocks profitable).");
        } else {
            let _ = std::fs::remove_file("data/intel/models/exit_CURRENT.tsv");
            let _ = writeln!(rep, "\nNOT installed: needs TEST mean > 0, better than sell-time only, and >= 3 of 4 walk-forward blocks profitable.");
        }
    }
    let _ = writeln!(rep, "\nLimits: entry in block 0 right after the dev's buy is optimistic (our order must land in the same block); the price impact of our own order is not counted yet; dev = create fee payer.");
    let _ = std::fs::create_dir_all("reports/intel/exit");
    std::fs::write("reports/intel/exit/exit_tp_backtest.md", &rep).expect("write report");
    print!("{rep}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tens_of_thousands_of_settings() {
        assert_eq!(tps().len(), 26);
        assert!((tps()[1] - 1.2).abs() < 1e-12 && (tps()[25] - 6.0).abs() < 1e-12);
        // (1 no-TP + 25 TP x (1 sell-all + 2 shares x 3 trails)) x dev 2 x buffers 5 x holds 7 x stops 3 x blacklist 2
        assert_eq!(grid().len(), (1 + 25 * 7) * 2 * 5 * 7 * 3 * 2);
        assert!(grid().iter().all(|s| s.0.frac >= 1.0 || s.0.tp > 0.0));
    }

    #[test]
    fn best_skips_unscored() {
        let sc = [(f64::NEG_INFINITY, 3), (0.1, 40), (0.3, 50), (0.3, 60)];
        assert_eq!(best_of(&sc, |_| true), Some(2)); // tie -> the earlier setting
        assert_eq!(best_of(&sc, |k| k < 2), Some(1));
        assert_eq!(best_of(&sc[..1], |_| true), None);
    }
}
