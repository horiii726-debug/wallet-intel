//! curvestate — CURRENT on-chain state of every stored Pump.fun coin's bonding curve (getMultipleAccounts, 100
//! curves per RPC call; ~96 calls for ~9.6k coins). No AI, no per-trade calls.
//! Per coin: graduated (complete), real SOL left, multiple now vs launch price. Constant product: the launch price
//! is initial_virtual_quote / (k / initial_virtual_quote) and now vqr / vtr with k = vqr * vtr, so
//! multiple_now = (virtual_quote_now / initial_virtual_quote)^2 (exact, fees are outside the reserves).
//! Class now: GRADUATED | UP_NOW (>= 2x, real SOL >= 1) | ALIVE | DEAD (real SOL < 0.1 and not graduated) | MISSING.
//! This is the state NOW, not the ATH (the ATH needs each coin's history: a separate, owner-approved run).
//! Output data/intel/onchain/curve_state.tsv + reports/intel/onchain/curve_state.md. Key never printed.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};

const DB: &str = "data/intel/live/intel.duckdb";

fn url() -> String {
    std::fs::read_to_string(".rpc.env").unwrap_or_default().lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "HELIUS_RPC_URL" || k.trim() == "ALCHEMY_RPC_URL").map(|(_, v)| v.trim().to_string()).expect("ALCHEMY_RPC_URL missing")
}

/// POST the body through curl's stdin (the URL with the key never appears in errors we print)
fn post(u: &str, body: &str) -> Option<intel::json::Json> {
    for attempt in 0..4 {
        let mut ch = Command::new("curl").args(["-s", "--compressed", "-m", "60", "-X", "POST", "-H", "Content-Type: application/json", "--data-binary", "@-", u]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        ch.stdin.take()?.write_all(body.as_bytes()).ok()?;
        let o = ch.wait_with_output().ok()?;
        if let Ok(j) = intel::json::parse(&String::from_utf8_lossy(&o.stdout)) {
            if j.get("result").is_some() {
                return Some(j);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(800 << attempt));
    }
    None
}

fn u64_at(d: &[u8], off: usize) -> Option<u64> {
    d.get(off..off + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))
}

fn main() {
    let tmp = "data/intel/onchain/_l.tsv";
    let _ = std::fs::create_dir_all("data/intel/onchain");
    let has_files = std::fs::read_dir("data/intel/live/staging/launches").is_ok_and(|mut d| d.next().is_some());
    let stg = "read_csv('data/intel/live/staging/launches/*.tsv', delim='\\t', header=true, all_varchar=true, quote='', escape='', null_padding=true)";
    let src = if has_files { format!("(SELECT * FROM launches UNION ALL BY NAME SELECT * FROM {stg})") } else { "launches".into() };
    let q = format!("COPY (SELECT mint, any_value(bonding_curve), min(TRY_CAST(recv_ms AS BIGINT)), any_value(fee_payer), any_value(coalesce(non_sol_quote, '0')) FROM {src} GROUP BY mint ORDER BY 3) TO '{tmp}' (DELIMITER '\\t', HEADER false);");
    let ok = Command::new("tools/duckdb/duckdb.exe").args(["-no-agent", "-readonly", DB, "-c", &q]).output().is_ok_and(|o| o.status.success());
    assert!(ok, "launches export failed");
    let coins: Vec<Vec<String>> = std::fs::read_to_string(tmp).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect()).collect();
    let _ = std::fs::remove_file(tmp);
    let u = url();
    let now = intel::grpc_live::now_ms();
    let mut out = String::from("mint\tcurve\tcreate_ms\tcreator\tstate\tcomplete\treal_sol\tmultiple_now\tage_h\n");
    let mut cnt: BTreeMap<&str, u32> = BTreeMap::new();
    let mut mult: Vec<f64> = Vec::new();
    let (mut calls, mut failed) = (0, 0);
    for chunk in coins.chunks(100) {
        let keys: Vec<String> = chunk.iter().map(|c| format!("\"{}\"", c[1])).collect();
        let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"getMultipleAccounts","params":[[{}],{{"encoding":"base64","commitment":"confirmed"}}]}}"#, keys.join(","));
        calls += 1;
        let j = post(&u, &body);
        let vals = j.as_ref().and_then(|j| j.get("result")).and_then(|r| r.get("value")).and_then(|v| v.arr());
        for (i, c) in chunk.iter().enumerate() {
            let age_h = c[2].parse::<u64>().map_or(f64::NAN, |t| now.saturating_sub(t) as f64 / 3.6e6);
            let acc = vals.and_then(|v| v.get(i));
            let (state, complete, real, m) = match (vals, acc) {
                (None, _) => {
                    failed += 1;
                    ("RPC_FAILED", false, f64::NAN, f64::NAN)
                }
                (Some(_), Some(a)) if !a.is_null() => {
                    let d = a.get("data").and_then(|d| d.arr()).and_then(|x| x.first()).and_then(|s| s.str()).and_then(intel::codec::b64_decode).unwrap_or_default();
                    let (vqr, rq) = (u64_at(&d, 16), u64_at(&d, 32));
                    let complete = d.get(48).is_some_and(|b| *b == 1);
                    let init = u64_at(&d, 142).filter(|v| *v > 0).unwrap_or(30_000_000_000);
                    let m = vqr.map_or(f64::NAN, |v| (v as f64 / init as f64).powi(2));
                    let real = rq.map_or(f64::NAN, |r| r as f64 / 1e9);
                    let st = if c[4] == "1" || c[4] == "true" {
                        "NON_SOL_QUOTE"
                    } else if complete {
                        "GRADUATED"
                    } else if real < 0.1 {
                        "DEAD"
                    } else if m >= 2.0 && real >= 1.0 {
                        "UP_NOW"
                    } else {
                        "ALIVE"
                    };
                    (st, complete, real, m)
                }
                _ => ("MISSING", false, f64::NAN, f64::NAN),
            };
            *cnt.entry(state).or_default() += 1;
            if m.is_finite() && state != "GRADUATED" && state != "NON_SOL_QUOTE" {
                mult.push(m);
            }
            let _ = writeln!(out, "{}\t{}\t{}\t{}\t{state}\t{}\t{real:.3}\t{m:.3}\t{age_h:.1}", c[0], c[1], c[2], c[3], complete as u8);
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    std::fs::write("data/intel/onchain/curve_state.tsv", &out).unwrap();
    mult.sort_by(|a, b| a.total_cmp(b));
    let band = |lo: f64, hi: f64| mult.iter().filter(|m| **m >= lo && **m < hi).count();
    let mut rep = format!("# Bonding-curve state NOW of {} stored coins (getMultipleAccounts: {calls} calls, {failed} coins in failed calls)\n\nState counts: {cnt:?}\n\nMultiple NOW vs launch price (not graduated): ", coins.len());
    let _ = write!(rep, "< 1x {}, 1-2x {}, 2-5x {}, 5-10x {}, >= 10x {} (median {:.2}x)\n\nGRADUATED = the curve completed (moved to PumpSwap: the big risers). NOW is not the ATH.\n", band(0.0, 1.0), band(1.0, 2.0), band(2.0, 5.0), band(5.0, 10.0), band(10.0, f64::MAX), mult.get(mult.len() / 2).copied().unwrap_or(f64::NAN));
    let _ = std::fs::create_dir_all("reports/intel/onchain");
    std::fs::write("reports/intel/onchain/curve_state.md", &rep).unwrap();
    println!("{rep}");
}
