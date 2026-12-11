//! f1noise — F1 noise-filter report (10_ONCHAIN_DETECTION_MISSION.md P3). OFFLINE, 0 RPC calls.
//! Applies intel::f1::classify (the same function the live path will use) to labelled history rows written by
//! `cdata hist` / `cdata pre` (27-column layout; optional cols 27–29 = top_level, sender_signed, program_flow).
//!   positives  = funding into a creator before its CREATE (creator-first sample)  → "wrongly removed" if dropped
//!   random     = transfers from sampled blocks; label 1 = recipient created within 48 h (random positives)
//! Writes reports/intel/f1_noise.md.   usage: f1noise [hist_file] [more files ...]
use intel::f1::{classify, F1Cfg, XferFacts, F1};
use std::collections::BTreeMap;
use std::fmt::Write as _;

struct Row {
    kind: u8, // 0 creator-first positive, 1 random negative, 2 random positive
    f: XferFacts,
}

fn pct(k: usize, n: usize) -> String {
    if n == 0 {
        return "-".into();
    }
    let (lo, hi) = intel::stats::wilson(k as f64, n as f64, intel::stats::Z95);
    format!("{:.1} % [{:.1}, {:.1}] ({k}/{n})", 100.0 * k as f64 / n as f64, 100.0 * lo, 100.0 * hi)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let files: Vec<String> = if args.is_empty() {
        let h = "data/intel/hist/hist.tsv";
        vec![if std::path::Path::new(h).exists() { h.into() } else { "data/intel/hist/hist_partial.tsv".into() }]
    } else {
        args
    };
    let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").expect("config/intel.toml")).expect("config parse");
    let c = F1Cfg::from_config(&conf).expect("F1 config");
    let opt = |s: &str| s.parse::<usize>().ok();
    let mut rows: Vec<Row> = Vec::new();
    let mut src_counts: BTreeMap<String, usize> = BTreeMap::new();
    for file in &files {
        for l in std::fs::read_to_string(file).unwrap_or_else(|_| panic!("{file}")).lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 21 || f[0] == "kind" || f[20] != "ok" {
                continue;
            }
            let kind = match (f[0], f[1]) {
                ("pos", _) => 0,
                ("neg", "1") => 2,
                ("neg", _) => 1,
                _ => continue,
            };
            let flag = |i: usize| f.get(i).and_then(|s| match *s { "1" => Some(true), "0" => Some(false), _ => None });
            rows.push(Row {
                kind,
                f: XferFacts {
                    lamports: f[5].parse().unwrap_or(0),
                    a_prior_txs: opt(f[14]),
                    a_prior_capped: f[16] == "1",
                    a_is_cex: false,
                    b_fresh: f[13] == "1",
                    b_prior_txs: opt(f[17]),
                    b_prior_is_min: f[18] == "1",
                    n_fresh_in_tx: opt(f[10]).unwrap_or(0),
                    n_same_in_tx: opt(f[11]).unwrap_or(0),
                    top_level: flag(27),
                    sender_signed: flag(28),
                    program_flow: flag(29),
                },
            });
            *src_counts.entry(format!("{file} {}", ["creator-first positive", "random negative", "random positive"][kind as usize])).or_default() += 1;
        }
    }
    let n_of = |k: u8| rows.iter().filter(|r| r.kind == k).count();
    let (np, nn, nr) = (n_of(0), n_of(1), n_of(2));
    let mut r = String::new();
    let _ = writeln!(r, "# F1 noise filter — removed / wrongly removed per rule (P3)\n");
    let _ = writeln!(r, "Offline, 0 RPC calls, `intel::f1::classify` (the same function the live path uses). Rows with status `ok` only.\n");
    for (k, v) in &src_counts {
        let _ = writeln!(r, "- `{k}`: {v}");
    }
    let _ = writeln!(r, "\nConfig: min_fund {} SOL, busy_prior_min {}, bot_refill_prior_min {}, split_fresh_min {}, split_big {} SOL.\n", c.min_fund_lamports as f64 / 1e9, c.busy_prior_min, c.bot_refill_prior_min, c.split_fresh_min, c.split_big_lamports as f64 / 1e9);
    let _ = writeln!(r, "Wrongly removed = a creator funding (positive) the rule drops. Noise removed = a random transfer whose recipient did NOT create. Positives come from a creator-first sample, negatives from random blocks (not the same population; read shares, not counts).\n");
    if np < 30 {
        let _ = writeln!(r, "**Positives {np} < 30: too few — keep-rates of creator fundings are not reliable yet.**\n");
    }

    // 1. min_fund sweep (only the size rule)
    let _ = writeln!(r, "## 1. Size rule sweep (`min_fund_sol`)\n\n| min SOL | creator fundings kept | random noise kept | random positives kept |\n|---|---|---|---|");
    for t in [0.05, 0.1, 0.2, 0.4, 1.0] {
        let tl = (t * 1e9_f64).round() as u64;
        let kept = |k: u8| rows.iter().filter(|x| x.kind == k && x.f.lamports >= tl).count();
        let _ = writeln!(r, "| {t} | {} | {} | {} |", pct(kept(0), np), pct(kept(1), nn), pct(kept(2), nr));
    }

    // 2. each rule alone
    let _ = writeln!(r, "\n## 2. Each rule alone (other rules off)\n\n| rule | measurable rows (pos / noise) | noise removed | creator fundings wrongly removed |\n|---|---|---|---|");
    type RuleFn = Box<dyn Fn(&XferFacts) -> Option<bool>>;
    let rules: Vec<(String, RuleFn)> = vec![
        (format!("small (< {} SOL)", c.min_fund_lamports as f64 / 1e9), Box::new(move |f: &XferFacts| Some(f.lamports < c.min_fund_lamports))),
        (format!("infra split fresh (≥ {} same amount to ≥ {} fresh in one tx)", c.split_fresh_min, c.split_fresh_min), Box::new(move |f: &XferFacts| Some(f.n_same_in_tx >= c.split_fresh_min && f.n_fresh_in_tx >= c.split_fresh_min))),
        (format!("infra split big (≥ {} SOL, ≥ 2 same)", c.split_big_lamports as f64 / 1e9), Box::new(move |f: &XferFacts| Some(f.lamports >= c.split_big_lamports && f.n_same_in_tx >= 2))),
        ("program flow (inner / unsigned / swap tx)".into(), Box::new(|f: &XferFacts| match (f.top_level, f.sender_signed, f.program_flow) { (Some(t), Some(s), Some(p)) => Some(!t || !s || p), _ => None })),
        (format!("bot refill (recipient ≥ {} prior txs)", c.bot_refill_prior_min), Box::new(move |f: &XferFacts| f.b_prior_txs.and_then(|n| if n >= c.bot_refill_prior_min { Some(true) } else if f.b_prior_is_min { None } else { Some(false) }))),
        (format!("FUNDER_BUSY (sender ≥ {} prior txs) — kept, no funder trail", c.busy_prior_min), Box::new(move |f: &XferFacts| if f.a_prior_capped { Some(true) } else { f.a_prior_txs.map(|n| n >= c.busy_prior_min) })),
    ];
    for (name, rule) in &rules {
        let m = |k: u8| rows.iter().filter(|x| x.kind == k).filter_map(|x| rule(&x.f)).collect::<Vec<bool>>();
        let (mp, mn) = (m(0), m(1));
        let _ = writeln!(r, "| {name} | {} / {} | {} | {} |", mp.len(), mn.len(), pct(mn.iter().filter(|&&b| b).count(), mn.len()), pct(mp.iter().filter(|&&b| b).count(), mp.len()));
    }
    let _ = writeln!(r, "| CEX withdrawals (`cex_list`) | 0 / 0 | not run: `cex_list` is empty (no exchange wallet with a source link yet) | - |");
    let _ = writeln!(r, "| non-wallet recipients (program / token accounts, PDAs) | 0 / 0 | not run: no recipient-owner field in the collected rows | - |");
    let _ = writeln!(r, "| return flows (back to collector / own family) | 0 / 0 | not run: needs the family graph (F3) | - |");

    // 2b. bot refill sweep
    let _ = writeln!(r, "\n### Bot-refill threshold sweep (recipient prior txs)\n\n| recipient prior txs ≥ | noise removed | creator fundings wrongly removed |\n|---|---|---|");
    for t in [1usize, 5, 20, 50, 100] {
        // a lower-bound count below t is unknown for this threshold → not measurable (bug fix 29 Nov: positives'
        // recipient count was cut by the 100-signature list before the CREATE, so ≥ 100 looked like 0 % wrongly removed)
        let m = |k: u8| rows.iter().filter(|x| x.kind == k).filter_map(|x| x.f.b_prior_txs.and_then(|n| if n >= t { Some(true) } else if x.f.b_prior_is_min { None } else { Some(false) })).collect::<Vec<bool>>();
        let (mp, mn) = (m(0), m(1));
        let _ = writeln!(r, "| {t} | {} | {} |", pct(mn.iter().filter(|&&b| b).count(), mn.len()), pct(mp.iter().filter(|&&b| b).count(), mp.len()));
    }

    // 3. all rules together (config values)
    let _ = writeln!(r, "\n## 3. All rules together (config values)\n\n| verdict | creator fundings | random noise | random positives |\n|---|---|---|---|");
    let mut by: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    for x in &rows {
        let v = match classify(&x.f, &c) {
            F1::Drop(s) => format!("Drop {s}"),
            F1::NoTrail(s) => format!("NoTrail {s}"),
            F1::Keep => "Keep".into(),
        };
        by.entry(v).or_default()[x.kind as usize] += 1;
    }
    for (v, k) in &by {
        let _ = writeln!(r, "| {v} | {} | {} | {} |", pct(k[0], np), pct(k[1], nn), pct(k[2], nr));
    }
    let kept = |k: usize| by.iter().filter(|(v, _)| !v.starts_with("Drop")).map(|(_, a)| a[k]).sum::<usize>();
    let (kp, kn) = (kept(0), kept(1));
    if np > 0 && nn > 0 && kn > 0 {
        let lift = (kp as f64 / np as f64) / (kn as f64 / nn as f64);
        let _ = writeln!(r, "\nKept after F1 (Keep + NoTrail): creator fundings {}, noise {} → enrichment ×{lift:.2} (share of positives kept / share of noise kept).", pct(kp, np), pct(kn, nn));
    }
    let _ = std::fs::create_dir_all("reports/intel");
    std::fs::write("reports/intel/f1_noise.md", &r).unwrap();
    println!("{r}\nwritten reports/intel/f1_noise.md");
}
