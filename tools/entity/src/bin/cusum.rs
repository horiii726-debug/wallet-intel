//! cusum — market-change alarm (owner 14 Dec 2026), std only. Stage 10: tells the system when the market moved
//! away from what the models learned (example: 30 Nov 7.6 % of coins reached 2x, 11 Dec 16.7 %).
//! Page's CUSUM on an hourly share: S+ = max(0, S+ + (x - mu0 - k)), S- = max(0, S- + (mu0 - x - k)), with
//! x = the hour's share, mu0 = the share in the first REF_HOURS hours, k = half the smallest shift worth catching,
//! and each hour weighted by its coin count (a 5-coin hour says little). Alarm when S > h.
//! Usage: `cusum SERIES.tsv OUT.md` with SERIES columns: hour_ms, coins, rise (count), rug (count).
use std::fmt::Write as _;

const REF_HOURS: usize = 12;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 { eprintln!("usage: cusum SERIES.tsv OUT.md"); std::process::exit(2); }
    let txt = std::fs::read_to_string(&a[1]).expect("read series");
    let rows: Vec<(i64, f64, f64, f64)> = txt.lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        Some((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?, f.get(2)?.parse().ok()?, f.get(3)?.parse().ok()?))
    }).filter(|r| r.1 >= 20.0).collect();
    let mut r = String::from("# Market-change alarm (CUSUM), hourly, hours with at least 20 coins\n\n");
    for (name, col) in [("share of coins reaching 2x", 2usize), ("share of coins rugged", 3usize)] {
        let x: Vec<f64> = rows.iter().map(|t| if col == 2 { t.2 / t.1 } else { t.3 / t.1 }).collect();
        let w: Vec<f64> = rows.iter().map(|t| (t.1 / 100.0).min(3.0)).collect();
        let refn = REF_HOURS.min(x.len());
        let mu0 = x[..refn].iter().sum::<f64>() / refn.max(1) as f64;
        let sd = (x[..refn].iter().map(|v| (v - mu0).powi(2)).sum::<f64>() / (refn.max(2) - 1) as f64).sqrt().max(0.01);
        let (k, h) = (0.5 * sd, 5.0 * sd);
        let (mut sp, mut sn) = (0.0f64, 0.0f64);
        let mut alarms = Vec::new();
        for ((&xi, &wi), row) in x.iter().zip(&w).zip(&rows).skip(refn) {
            sp = (sp + wi * (xi - mu0 - k)).max(0.0);
            sn = (sn + wi * (mu0 - xi - k)).max(0.0);
            if sp > h || sn > h {
                alarms.push((row.0, xi, if sp > h { "up" } else { "down" }));
                sp = 0.0;
                sn = 0.0;
            }
        }
        writeln!(r, "## {name}\n\nReference (first {refn} hours): {:.1} % ± {:.1}. Alarm limit h = {:.3}.\n", 100.0 * mu0, 100.0 * sd, h).unwrap();
        writeln!(r, "| alarm hour (UTC ms) | that hour's share | direction |\n|---|--:|---|").unwrap();
        for (t, v, d) in alarms.iter().take(30) { writeln!(r, "| {t} | {:.1} % | {d} |", 100.0 * v).unwrap(); }
        writeln!(r, "\n{} alarms in {} hours after the reference.\n", alarms.len(), x.len().saturating_sub(refn)).unwrap();
    }
    std::fs::write(&a[2], &r).expect("write report");
    print!("{r}");
}
