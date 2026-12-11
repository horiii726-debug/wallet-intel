//! simbt — paper-trading BACKTEST on stored real data with the SAME code as the live simulation (file 11, R2):
//!   decision  = intel::sim::decide (K25, shared with live), creator = the create's FEE PAYER (as live);
//!   history   = intel::sim::backtest, event time (K24): a coin's outcome enters its creator's history only at its
//!               outcome time (create + horizon), as live; never right after the coin;
//!   family    = SKIP check as-of: quality_verdict over the coin's family chain (family_links) with each address's
//!               latest ftrace/ztrace row traced BEFORE the create (own counts; live also adds descendants: approx.);
//!   p         = CURRENT model on the creator's funding rows; coins created before the model's training time are
//!               IN-SAMPLE (marked) - claims use out-of-sample coins only;
//!   exit_slot = K26 (simreport books Kelly from trades closed before a new one opens).
//! Output data/intel/sim/backtest_trades.tsv; parity with the live decisions (sim_trades) in
//! reports/intel/sim/parity.md. Report with `simreport bt`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::Command;

use intel::sim::{BtCoin, BtTrade};

const DB: &str = "data/intel/live/intel.duckdb";

fn export(sql: &str, path: &str) -> Vec<Vec<String>> {
    let q = format!("COPY ({sql}) TO '{path}' (DELIMITER '\\t', HEADER false);");
    let o = Command::new("tools/duckdb/duckdb.exe").args(["-no-agent", "-readonly", DB, "-c", &q]).output().expect("duckdb");
    assert!(o.status.success(), "export failed: {}", String::from_utf8_lossy(&o.stderr));
    let rows = std::fs::read_to_string(path).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect()).collect();
    let _ = std::fs::remove_file(path);
    rows
}

fn main() {
    let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").unwrap()).unwrap();
    let fc = intel::live_sink::FamCfg::from_config(&conf).unwrap();
    let lp = fc.lp.clone();
    let rules = intel::live_sink::sim_rules(&fc);
    let dc = intel::live_sink::sim_decide_cfg(&fc);
    let horizon = conf.get_f64("live_watch_s").unwrap();
    let model = intel::pcreate::Model::load_current().expect("CURRENT model");
    let model_ts: u64 = model.file.rsplit('_').next().and_then(|s| s.trim_end_matches(".txt").parse().ok()).unwrap_or(0);
    let _ = std::fs::create_dir_all("data/intel/sim");
    let (co, la, fp, fl, tr) = (
        intel::clean::src("coin_outcome").unwrap(),
        intel::clean::src("launches").unwrap(),
        intel::clean::src("funding_pos_v2").unwrap(),
        intel::clean::src("family_links").unwrap_or_else(|| "(SELECT NULL create_sig, NULL family LIMIT 0)".into()),
        intel::clean::src("trades").unwrap(),
    );
    // coins: mint, create_sig, create_slot, fee payer, create time ms, dev (for the dev-sell flag)
    let coins = export(
        &format!("SELECT c.mint, min(c.create_sig), min(TRY_CAST(c.create_slot AS BIGINT)) cs, coalesce(min(l.fee_payer), min(c.dev)), min(TRY_CAST(l.recv_ms AS BIGINT)), min(c.dev) FROM {co} c LEFT JOIN {la} l ON l.mint = c.mint GROUP BY c.mint ORDER BY cs"),
        "data/intel/sim/_c.tsv",
    );
    let cols = intel::live_sink::FEAT_HEADER.split('\t').map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(",");
    let funds = export(&format!("SELECT create_sig, {cols} FROM {fp} WHERE filter_rule = 'keep'"), "data/intel/sim/_f.tsv");
    let head: Vec<&str> = intel::live_sink::FEAT_HEADER.split('\t').collect();
    let mut p_of: HashMap<String, f64> = HashMap::new();
    for f in &funds {
        let x = intel::pcreate::feats(&|k: &str| head.iter().position(|h| *h == k).and_then(|i| f.get(i + 1)).map(|s| s.to_string()));
        let p = model.score(&x);
        let e = p_of.entry(f[0].clone()).or_insert(0.0);
        *e = e.max(p);
    }
    let fam: HashMap<String, Vec<String>> = export(&format!("SELECT create_sig, min(family) FROM {fl} GROUP BY create_sig"), "data/intel/sim/_fl.tsv").into_iter().filter(|r| r.len() >= 2).map(|r| (r[0].clone(), r[1].split(',').filter(|s| !s.is_empty() && *s != "-").map(String::from).collect())).collect();
    // ftrace / ztrace rows (address -> [(traced_at, own counts)]), used as-of the create time
    let mut hist: HashMap<String, Vec<(i64, intel::live_sink::Rep)>> = HashMap::new();
    for l in std::fs::read_to_string("data/intel/ftrace/funder_history.tsv").unwrap_or_default().lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 15 || !matches!(f[1], "OK" | "PARTIAL" | "COMPLETE" | "NO_RELEVANT_HISTORY_FOUND" | "RECHECK") {
            continue;
        }
        let Some(at) = f.last().and_then(|t| t.parse::<i64>().ok()).filter(|t| *t > 1_700_000_000) else { continue };
        let n = |i: usize| f[i].parse::<u32>().unwrap_or(0);
        hist.entry(f[0].to_string()).or_default().push((at, intel::live_sink::Rep { creators: n(5), finals: n(7), moons: n(8), rugs: n(9), quiet: n(10), down: n(11), ..Default::default() }));
    }
    let trades = export(
        &format!("SELECT mint, TRY_CAST(slot AS BIGINT) s, TRY_CAST(tx_index AS BIGINT) i, \"user\", is_buy, price_num, price_den, liq_lamports FROM {tr} WHERE mint IN (SELECT mint FROM {co}) ORDER BY mint, s, i"),
        "data/intel/sim/_t.tsv",
    );
    let mut by: HashMap<&str, Vec<&Vec<String>>> = HashMap::new();
    for t in &trades {
        by.entry(t[0].as_str()).or_default().push(t);
    }
    let (mut n_no_p, mut n_no_tr) = (0, 0);
    let mut bt: Vec<BtCoin> = Vec::new();
    let mut created_ms: HashMap<String, u64> = HashMap::new();
    for c in &coins {
        let (mint, sig, cs, payer, dev) = (c[0].as_str(), c[1].as_str(), c[2].parse::<i64>().unwrap_or(0), c[3].as_str(), c.get(5).map_or("", |s| s.as_str()));
        let Some(&p) = p_of.get(sig) else {
            n_no_p += 1;
            continue;
        };
        let Some(ts) = by.get(mint) else {
            n_no_tr += 1;
            continue;
        };
        let t_ms: u64 = c[4].parse().unwrap_or(0);
        created_ms.insert(mint.to_string(), t_ms);
        // family verdict as-of the create time (latest trace row before it, per chain address)
        let fam_verdict = fam.get(sig).map(|chain| {
            let mut keys = Vec::new();
            let mut rep = HashMap::new();
            for a in chain {
                let Some(k) = intel::codec::key32(a) else { continue };
                keys.push(k);
                if let Some(r) = hist.get(a).and_then(|v| v.iter().filter(|(at, _)| (*at as u64) * 1000 < t_ms).max_by_key(|(at, _)| *at)) {
                    rep.insert(k, r.1.clone());
                }
            }
            intel::live_sink::quality_verdict(&keys, &rep, &fc).0
        });
        let trades: Vec<BtTrade> = ts
            .iter()
            .filter_map(|t| {
                let (num, den) = (t[5].parse::<f64>().ok()?, t[6].parse::<f64>().ok()?);
                (den > 0.0).then(|| BtTrade { slot: t[1].parse().unwrap_or(cs), is_dev: t[3] == dev || t[3] == payer, is_buy: t[4] == "true" || t[4] == "1", price: num / den, liq: t[7].parse::<f64>().map(|l| l / 1e9).unwrap_or(f64::NAN) })
            })
            .collect();
        bt.push(BtCoin { mint: mint.to_string(), creator: payer.to_string(), create_slot: cs, p, family_verdict: fam_verdict, trades });
    }
    let res = intel::sim::backtest(&bt, &dc, &rules, &lp, horizon);
    let mut out = String::from("mint\tcreator\tcreate_slot\tp_create\tdecision\twhy\tentry_price\texit_x\texit_reason\tpnl_x\tlabel\tmodel\tcreator_min_sell_s\tplanned_exit_s\tdev_first_sell_s\tin_sample\texit_slot\n");
    let f1 = |v: Option<f64>| v.map_or("-".into(), |v| format!("{v:.1}"));
    for r in &res {
        let in_sample = created_ms.get(&r.mint).is_none_or(|t| *t == 0 || t / 1000 <= model_ts);
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{:.6}\t{}\t{}\t{}\t{:.4}\t{}\t{:.4}\t{}\tbt\t{}\t{}\t{}\t{}\t{}",
            r.mint,
            r.creator,
            r.create_slot,
            r.p,
            r.decision,
            r.why,
            r.entry.map_or("-".into(), |e| format!("{e:.6e}")),
            r.exit_x,
            r.exit_reason,
            r.pnl_x,
            r.label,
            f1(r.creator_min_sell_s),
            f1(r.planned_exit_s),
            f1(r.dev_first_sell_s),
            in_sample as u8,
            r.exit_slot
        );
    }
    std::fs::write("data/intel/sim/backtest_trades.tsv", &out).unwrap();
    // K25 parity: the same coins decided live (sim_trades) vs here
    let mut par = String::from("# Sim-vs-live decision parity (K25)\n\nSame coins: decision of the live simulation (sim_trades) vs the backtest (intel::sim::decide in both).\n\n");
    if let Some(st) = intel::clean::src("sim_trades") {
        let live: HashMap<String, (String, String)> = export(&format!("SELECT mint, decision, why FROM {st}"), "data/intel/sim/_st.tsv").into_iter().filter(|r| r.len() >= 3).map(|r| (r[0].clone(), (r[1].clone(), r[2].clone()))).collect();
        let (mut same, mut diff) = (0, 0);
        let mut ex = String::new();
        for r in &res {
            if let Some((d, why)) = live.get(&r.mint) {
                if d == r.decision {
                    same += 1;
                } else {
                    diff += 1;
                    if diff <= 15 {
                        let _ = writeln!(ex, "| {} | {d} ({why}) | {} ({}) |", &r.mint[..8.min(r.mint.len())], r.decision, r.why);
                    }
                }
            }
        }
        let _ = writeln!(par, "coins in both: {}; same decision {same}; different {diff}\n\n| coin | live | backtest |\n|---|---|---|\n{ex}", same + diff);
    }
    let _ = std::fs::create_dir_all("reports/intel/sim");
    std::fs::write("reports/intel/sim/parity.md", &par).unwrap();
    println!("simbt: {} coins, simulated {}, without p (no keep funding row) {n_no_p}, without stored trades {n_no_tr}; model {} (in-sample = created before {model_ts})\n{par}", coins.len(), res.len(), model.file);
}
