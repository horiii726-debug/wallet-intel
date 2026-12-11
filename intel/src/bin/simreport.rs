//! simreport — paper-trading report of the live simulation (table `sim_trades`, written by the live sink; NO real
//! buy). Per decision (BUY / SKIP_BAD / LOW_P) and per p_create band: positions, win rate (net pnl > 1x) with Wilson
//! CI, average return, total return, profit factor (gross win / gross loss), coin outcome mix (moonshot / rug /
//! quiet / down / flat by label L3), exit reasons. < 30 filled positions = "too few, no claim".
//! Run from wallet_intel/: simreport  -> reports/intel/sim/sim_report.md

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::process::Command;

use intel::stats::{wilson, Z95};

fn rows() -> Vec<Vec<String>> {
    let tmp = "data/intel/sim_tmp.tsv";
    // K19: one data scope (table + clean staging)
    let Some(src) = intel::clean::src("sim_trades") else { return vec![] };
    // layout: mint decision p exit_reason pnl label create_slot creator_min_sell planned_exit dev_sell in_sample exit_slot
    let q = format!("COPY (SELECT mint, decision, p_create, exit_reason, pnl_x, label, any_value(create_slot), any_value(creator_min_sell_s), any_value(planned_exit_s), any_value(dev_first_sell_s), '-', coalesce(any_value(exit_slot), '-') FROM {src} GROUP BY ALL ORDER BY TRY_CAST(any_value(create_slot) AS BIGINT)) TO '{tmp}' (DELIMITER '\t', HEADER false);");
    let run = |q: &str| Command::new("tools/duckdb/duckdb.exe").args(["-no-agent", "-readonly", "data/intel/live/intel.duckdb", "-c", q]).output().is_ok_and(|o| o.status.success());
    // rows written before the exit_slot column existed: run without it
    let ok = run(&q) || run(&q.replace("coalesce(any_value(exit_slot), '-')", "'-'"));
    let r = if ok { std::fs::read_to_string(tmp).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect()).collect() } else { vec![] };
    let _ = std::fs::remove_file(tmp);
    r
}

#[derive(Default)]
struct G {
    n: u32,
    filled: u32,
    wins: u32,
    pnl: Vec<f64>,
    outcome: BTreeMap<String, u32>,
    exits: BTreeMap<String, u32>,
}

fn class(label: &str) -> &'static str {
    match label {
        "HEALTHY" | "GRADUATED" => "moonshot/up",
        "RUG_LIKE" | "DEV_SELF_DUMP" => "rug",
        "QUIET" | "NO_TRADES" => "quiet",
        "DECLINE" => "down",
        "FLAT" => "flat",
        _ => "open",
    }
}

fn line(name: &str, g: &G) -> String {
    let (lo, hi) = wilson(g.wins as f64, g.filled as f64, Z95);
    let gw: f64 = g.pnl.iter().map(|p| (p - 1.0).max(0.0)).sum();
    let gl: f64 = g.pnl.iter().map(|p| (1.0 - p).max(0.0)).sum();
    let avg = if g.pnl.is_empty() { f64::NAN } else { g.pnl.iter().sum::<f64>() / g.pnl.len() as f64 - 1.0 };
    let pf = if gl > 0.0 { format!("{:.2}", gw / gl) } else if gw > 0.0 { "inf".into() } else { "-".into() };
    let claim = if g.filled < 30 { " (TOO FEW, no claim)" } else { "" };
    format!(
        "| {name} | {} | {} | {}/{} = {:.1} % [CI {:.1}-{:.1} %]{claim} | {:+.1} % | {:+.2} | {pf} | {:?} | {:?} |",
        g.n,
        g.filled,
        g.wins,
        g.filled,
        if g.filled > 0 { 100.0 * g.wins as f64 / g.filled as f64 } else { 0.0 },
        100.0 * lo,
        100.0 * hi,
        100.0 * avg,
        g.pnl.iter().map(|p| p - 1.0).sum::<f64>(),
        g.outcome,
        g.exits
    )
}

/// backtest rows (simbt file) in the rows() layout: in_sample at index 10, exit_slot at 11
fn bt_rows(path: &str) -> Vec<Vec<String>> {
    std::fs::read_to_string(path).unwrap_or_default().lines().skip(1).map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        [0usize, 4, 3, 8, 9, 10, 2, 12, 13, 14, 15, 16].iter().map(|&i| f.get(i).copied().unwrap_or("-").to_string()).collect()
    }).collect()
}

fn main() {
    let bt = std::env::args().nth(1).as_deref() == Some("bt");
    if bt {
        let all = bt_rows("data/intel/sim/backtest_trades.tsv");
        let oos: Vec<Vec<String>> = all.iter().filter(|r| r.get(10).map(String::as_str) == Some("0")).cloned().collect();
        let txt = format!("{}\n\n---\n\n{}", report(&oos, "BACKTEST out-of-sample (coins created AFTER the model was trained)"), report(&all, "BACKTEST all stored coins (includes coins the model was trained on = optimistic)"));
        let _ = std::fs::create_dir_all("reports/intel/sim");
        std::fs::write("reports/intel/sim/backtest_report.md", &txt).unwrap();
        println!("{txt}");
        return;
    }
    let txt = report(&rows(), "live, NO real buy");
    let _ = std::fs::create_dir_all("reports/intel/sim");
    std::fs::write("reports/intel/sim/sim_report.md", &txt).unwrap();
    println!("{txt}");
}

fn report(rs: &[Vec<String>], title: &str) -> String {
    let mut by_dec: BTreeMap<String, G> = BTreeMap::new();
    let mut by_band: BTreeMap<String, G> = BTreeMap::new();
    for r in rs {
        if r.len() < 6 {
            continue;
        }
        let p: f64 = r[2].parse().unwrap_or(0.0);
        let pnl: f64 = r[4].parse().unwrap_or(1.0);
        let band = match p {
            p if p >= 0.7 => "p >= 0.7",
            p if p >= 0.5 => "p 0.5-0.7",
            p if p >= 0.3 => "p 0.3-0.5",
            p if p >= 0.1 => "p 0.1-0.3",
            _ => "p 0.05-0.1",
        };
        for g in [by_dec.entry(r[1].clone()).or_default(), by_band.entry(band.to_string()).or_default()] {
            g.n += 1;
            *g.outcome.entry(class(&r[5]).to_string()).or_default() += 1;
            *g.exits.entry(r[3].clone()).or_default() += 1;
            if r[3] != "NO_ENTRY" {
                g.filled += 1;
                g.wins += (pnl > 1.0) as u32;
                g.pnl.push(pnl);
            }
        }
    }
    let head = "| group | coins | filled | win rate | avg return / trade | total return (units of 1 stake) | profit factor | coin outcome (label L3) | exits |\n|---|---|---|---|---|---|---|---|---|\n";
    let mut out = format!("# Paper-trading simulation ({title}) — {} closed coins\n\nRules: config sim_* (decision at the coin's birth from data known before it; BUY = p_create >= sim_p_min and creator/family not bad; entry first trade >= 3 s; TP 2x at real liquidity, SL 0.5x, else exit after 2 h, drained = 0; cost 5 % round trip). Win = net pnl > 1x. SKIP_BAD / LOW_P are simulated as if bought, to check that skipping was right.\n\n## By decision\n\n{head}", rs.len());
    for (k, g) in &by_dec {
        let _ = writeln!(out, "{}", line(k, g));
    }
    let _ = writeln!(out, "\n## By p_create band (all decisions)\n\n{head}");
    for (k, g) in by_band.iter().rev() {
        let _ = writeln!(out, "{}", line(k, g));
    }
    // ---- $100 account, 1/4 Kelly + compounding (owner rule) - K26: a stake uses only trades CLOSED before it opens
    let horizon_slots = (7200.0 / intel::types::SLOT_S) as i64; // live_watch_s 7200 s: rows without exit_slot are known at the horizon end
    let buys: Vec<&Vec<String>> = rs.iter().filter(|r| r.len() >= 10 && r[1] == "BUY" && r[3] != "NO_ENTRY").collect();
    let tr: Vec<(i64, i64, f64)> = buys
        .iter()
        .map(|r| {
            let open: i64 = r[6].parse().unwrap_or(0);
            let close = r.get(11).and_then(|s| s.parse::<i64>().ok()).unwrap_or(open + horizon_slots);
            (open, close, r[4].parse().unwrap_or(1.0))
        })
        .collect();
    let (eqs, mdd) = intel::sim::kelly_equity(&tr, 100.0);
    let mut ord: Vec<usize> = (0..tr.len()).collect();
    ord.sort_by_key(|&i| (tr[i].0, i));
    let eq = ord.last().map_or(100.0, |&i| eqs[i].0);
    let mut ex = String::new();
    let mut prev = 100.0;
    for (n, &i) in ord.iter().enumerate() {
        let r = buys[i];
        let (e, frac) = eqs[i];
        let stake = prev * frac;
        if n < 25 {
            let how = if frac > 0.0 { format!("1/4 Kelly {:.1} % from {} closed trades", 100.0 * frac, tr.iter().filter(|t| t.1 <= tr[i].0 && t.0 < tr[i].0).count()) } else { "Kelly 0 / unknown (no closed win+loss before): stake 0".to_string() };
            let _ = writeln!(ex, "| {} | {} | {:.2} | creator sells {} s -> we exit {} s (this time dev sold {}) | {} | {:.2}x | ${stake:.2} | {:+.2} | ${e:.2} | {how} / {} |", n + 1, &r[0][..8.min(r[0].len())], r[2].parse::<f64>().unwrap_or(0.0), r[7], r[8], r[9], r[3], tr[i].2, e - prev, class(&r[5]));
        }
        prev = e;
    }
    let _ = writeln!(
        out,
        "\n## $100 account, 1/4 Kelly (BUY trades in time order; a stake uses only trades closed before it opened, K26)\n\ntrades {}, final equity ${eq:.2} ({:+.1} %), max drawdown {:.1} %{}\n\n| # | coin | p | creator sell plan | exit | net x | stake | P/L | equity | sizing / outcome |\n|---|---|---|---|---|---|---|---|---|---|\n{ex}",
        tr.len(),
        eq - 100.0,
        100.0 * mdd,
        if tr.len() < 30 { " - TOO FEW trades (< 30): no claim" } else { "" }
    );
    out
}
