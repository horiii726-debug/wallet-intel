//! knownprofit — owner 12 Dec: "test the known-creator path on the data we have now". Read-only on DuckDB.
//! For every coin with a curve path (trade_label::load), our fast trade's net return with the active exit
//! (trade_label::active_exit, the same label as ML-2). Grouped by what the known-creator path knows BEFORE the create:
//!   - k = creates by the same fee payer up to and including this one (all of `launches`, as-of);
//!   - the wallet's own earlier trade results: coins created >= 5 min before this create (our trade is over by then).
//!
//! Every group: n, mean net return, share of winning trades, 95 % interval by bootstrap over WALLETS (one wallet's
//! coins move together). Whole period and the newest 40 % separately. Writes reports/intel/alg1/known_profit.md.

use std::collections::HashMap;
use std::fmt::Write as _;

const FIVE_MIN_SLOTS: u64 = 1402; // 300 s / 0.214 s

/// one traded coin: (wallet id, k, the wallet's earlier results as-of, our return, create slot)
type Row = (usize, u32, Vec<f64>, f64, u64);

fn ci(v: &[(usize, f64)], reps: usize) -> (f64, f64) {
    // v = (wallet id, return); resample wallets with replacement
    let mut by: HashMap<usize, Vec<f64>> = HashMap::new();
    for &(w, r) in v {
        by.entry(w).or_default().push(r);
    }
    let groups: Vec<&Vec<f64>> = by.values().collect();
    if groups.len() < 2 {
        return (f64::NAN, f64::NAN);
    }
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut means = Vec::with_capacity(reps);
    for _ in 0..reps {
        let (mut sum, mut n) = (0.0, 0usize);
        for _ in 0..groups.len() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let g = groups[(s % groups.len() as u64) as usize];
            sum += g.iter().sum::<f64>();
            n += g.len();
        }
        means.push(sum / n.max(1) as f64);
    }
    means.sort_by(|a, b| a.total_cmp(b));
    (means[reps * 25 / 1000], means[reps * 975 / 1000])
}

fn line(r: &mut String, name: &str, v: &[(usize, f64)]) {
    if v.is_empty() {
        let _ = writeln!(r, "| {name} | 0 | - | - | - | - |");
        return;
    }
    let n = v.len() as f64;
    let mean = v.iter().map(|x| x.1).sum::<f64>() / n;
    let win = v.iter().filter(|x| x.1 > 0.0).count() as f64 / n;
    let wallets = v.iter().map(|x| x.0).collect::<std::collections::HashSet<_>>().len();
    let (lo, hi) = ci(v, 2000);
    let _ = writeln!(r, "| {name} | {} | {wallets} | {:+.1} % | [{:+.1} %, {:+.1} %] | {:.1} % |", v.len(), mean * 100.0, lo * 100.0, hi * 100.0, win * 100.0);
}

/// owner 12 Dec "ATH nya": price ATH of every coin with a curve path = highest trade price / our entry price
/// (the first trade, block 0). "sellable" ATH = highest price on a trade with >= 1 SOL liquidity (thin-curve
/// prices cannot be sold into, the same rule as trade_label). Grouped like the profit table, plus a guess from the
/// wallet's EARLIER coins: did any of them reach 2x (only coins created >= 1 h before, so their ATH is known).
fn ath_section(rep: &mut String, coins: &[intel::trade_label::TCoin], k_of: &HashMap<String, u32>) {
    const HOUR_SLOTS: u64 = 16_822; // 3600 s / 0.214 s
    struct A {
        k: u32,
        ath: f64,
        sell_ath: f64,
        s_ath: f64,
        past: Vec<f64>,
    }
    let mut past: HashMap<&str, Vec<(u64, f64)>> = HashMap::new();
    let mut v: Vec<A> = Vec::new();
    for c in coins {
        let Some((_, e)) = c.entry() else { continue };
        let (mut ath, mut s_ath, mut sell) = (1.0f64, 0.0, 0.0f64);
        for &(age, px, liq) in &c.path {
            if px / e > ath {
                ath = px / e;
                s_ath = age;
            }
            if liq >= 1.0 {
                sell = sell.max(px / e);
            }
        }
        let p: Vec<f64> = past.get(c.dev.as_str()).map(|x| x.iter().filter(|y| y.0 + HOUR_SLOTS <= c.cs).map(|y| y.1).collect()).unwrap_or_default();
        v.push(A { k: k_of.get(&c.mint).copied().unwrap_or(1), ath, sell_ath: sell, s_ath, past: p });
        past.entry(c.dev.as_str()).or_default().push((c.cs, ath));
    }
    let med = |mut x: Vec<f64>| -> f64 {
        if x.is_empty() {
            return f64::NAN;
        }
        x.sort_by(|a, b| a.total_cmp(b));
        x[x.len() / 2]
    };
    let _ = writeln!(rep, "\n## Coin ATH (price high / our block-0 entry), {} coins with a curve path\n\n\
        sellable = only prices on trades with >= 1 SOL liquidity. Earlier coins = the same wallet's coins created >= 1 h before.\n\n\
        | group | coins | median ATH | ATH >= 1.5x | ATH >= 2x | ATH >= 5x | ATH >= 10x | sellable >= 2x | median s to ATH |\n|---|--:|--:|--:|--:|--:|--:|--:|--:|", v.len());
    type Group = (String, Box<dyn Fn(&A) -> bool>);
    let groups: Vec<Group> = vec![
        ("every coin".into(), Box::new(|_| true)),
        ("new wallet (k = 1)".into(), Box::new(|a| a.k == 1)),
        ("known creator (k >= 2)".into(), Box::new(|a| a.k >= 2)),
        ("  k = 2".into(), Box::new(|a| a.k == 2)),
        ("  k = 3-9".into(), Box::new(|a| (3..=9).contains(&a.k))),
        ("  k = 10+".into(), Box::new(|a| a.k >= 10)),
        ("known, an earlier coin reached 2x".into(), Box::new(|a| a.past.iter().any(|x| *x >= 2.0))),
        ("known, earlier coins never reached 2x".into(), Box::new(|a| !a.past.is_empty() && a.past.iter().all(|x| *x < 2.0))),
        ("known, earlier coins unknown yet (< 1 h)".into(), Box::new(|a| a.k >= 2 && a.past.is_empty())),
    ];
    for (name, f) in &groups {
        let g: Vec<&A> = v.iter().filter(|a| f(a)).collect();
        let n = g.len().max(1) as f64;
        let pct = |t: f64| 100.0 * g.iter().filter(|a| a.ath >= t).count() as f64 / n;
        let _ = writeln!(rep, "| {name} | {} | {:.2}x | {:.1} % | {:.1} % | {:.1} % | {:.1} % | {:.1} % | {:.0} |", g.len(),
            med(g.iter().map(|a| a.ath).collect()), pct(1.5), pct(2.0), pct(5.0), pct(10.0),
            100.0 * g.iter().filter(|a| a.sell_ath >= 2.0).count() as f64 / n, med(g.iter().map(|a| a.s_ath).collect()));
    }
}

fn main() {
    let coins = intel::trade_label::load().expect("load coins");
    let (exit, src) = intel::trade_label::active_exit();
    let ret = intel::trade_label::results(&coins, exit);
    // k as-of from ALL creates (launches), not only the coins with a path
    let o = intel::clean::duck_output(&["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", intel::clean::DB, "-c",
        "SELECT mint, any_value(fee_payer), min(TRY_CAST(slot AS BIGINT)) s FROM launches GROUP BY mint ORDER BY s"]).expect("duckdb");
    let mut k_of: HashMap<String, u32> = HashMap::new();
    let mut seen: HashMap<String, u32> = HashMap::new();
    for l in String::from_utf8_lossy(&o.stdout).lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if let (Some(m), Some(d)) = (f.first(), f.get(1)) {
            let c = seen.entry(d.to_string()).or_default();
            *c += 1;
            k_of.insert(m.to_string(), *c);
        }
    }
    let mut wid: HashMap<String, usize> = HashMap::new();
    // per coin: (wallet id, k, past results of the same wallet (as-of), return, create slot)
    let mut past: HashMap<String, Vec<(u64, f64)>> = HashMap::new();
    let mut rows: Vec<Row> = Vec::new();
    for c in &coins {
        let Some(&r) = ret.get(&c.mint) else { continue };
        let n = wid.len();
        let w = *wid.entry(c.dev.clone()).or_insert(n);
        let k = k_of.get(&c.mint).copied().unwrap_or(1);
        let p: Vec<f64> = past.get(&c.dev).map(|v| v.iter().filter(|x| x.0 + FIVE_MIN_SLOTS <= c.cs).map(|x| x.1).collect()).unwrap_or_default();
        rows.push((w, k, p, r, c.cs));
        past.entry(c.dev.clone()).or_default().push((c.cs, r));
    }
    let mut rep = format!("# Known-creator path — our fast-trade profit by what is known before the create (12 Dec)\n\n\
        Program `knownprofit` (rules in its header). Exit: {src}. Coins with a curve path and a trade: {}. \
        Return = our net trade return after costs (the ML-2 label). 95 % interval = bootstrap over wallets.\n", rows.len());
    let cut = rows.len() * 60 / 100;
    for (title, part) in [("Whole period", &rows[..]), ("Newest 40 % (after the first 60 %)", &rows[cut..])] {
        let _ = writeln!(rep, "\n## {title}\n\n| group (known before the create) | coins | wallets | mean return | 95 % interval | winning trades |\n|---|--:|--:|--:|--:|--:|");
        let pick = |f: &dyn Fn(&Row) -> bool| -> Vec<(usize, f64)> { part.iter().filter(|x| f(x)).map(|x| (x.0, x.3)).collect() };
        line(&mut rep, "buy every coin", &pick(&|_| true));
        line(&mut rep, "new wallet (first create, k = 1)", &pick(&|x| x.1 == 1));
        line(&mut rep, "known creator (k >= 2)", &pick(&|x| x.1 >= 2));
        for (i, name) in intel::known::K_NAMES.iter().enumerate().skip(1) {
            line(&mut rep, &format!("  k = {name}"), &pick(&|x| intel::known::bucket(x.1) == i));
        }
        line(&mut rep, "known, no earlier trade of ours yet", &pick(&|x| x.1 >= 2 && x.2.is_empty()));
        line(&mut rep, "known, earlier trades average > 0", &pick(&|x| !x.2.is_empty() && x.2.iter().sum::<f64>() / x.2.len() as f64 > 0.0));
        line(&mut rep, "known, earlier trades average <= 0", &pick(&|x| !x.2.is_empty() && x.2.iter().sum::<f64>() / x.2.len() as f64 <= 0.0));
        line(&mut rep, "known, >= 3 earlier trades, average > 0", &pick(&|x| x.2.len() >= 3 && x.2.iter().sum::<f64>() / x.2.len() as f64 > 0.0));
        line(&mut rep, "known, >= 3 earlier trades, average <= 0", &pick(&|x| x.2.len() >= 3 && x.2.iter().sum::<f64>() / x.2.len() as f64 <= 0.0));
        line(&mut rep, "known, last earlier trade won", &pick(&|x| x.2.last().is_some_and(|v| *v > 0.0)));
        line(&mut rep, "known, last earlier trade lost", &pick(&|x| x.2.last().is_some_and(|v| *v <= 0.0)));
    }
    ath_section(&mut rep, &coins, &k_of);
    let _ = std::fs::create_dir_all("reports/intel/alg1");
    std::fs::write("reports/intel/alg1/known_profit.md", &rep).expect("write report");
    println!("{rep}");
}
