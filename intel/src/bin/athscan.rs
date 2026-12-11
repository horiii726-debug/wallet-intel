//! athscan — ATH (peak) of every stored Pump.fun coin on its bonding curve, from on-chain history (owner yes 30 Nov
//! for ~110-125k RPC calls). Per coin: getSignaturesForAddress(curve, 1000) + up to MAX_TX getTransaction (all txs
//! when <= MAX_TX = exact; else the first 4 + 8 spread = ATH lower bound, flagged). Batched JSON-RPC (20 per HTTP
//! request, Alchemy), adaptive pacing, resumable (appends; done mints skipped). Needs curve_state.tsv (curvestate).
//! Multiple from the launch price at a trade = ((V0 + real_SOL) / V0)^2 (constant product, V0 = initial virtual SOL).
//! Class: GRADUATED | UP_THEN_RUG (ATH >= 2x, now dead) | RUG (now dead) | QUIET (< 30 txs) | UP_NOW (now >= 2x) |
//! DECLINE (now < 0.5 x ATH) | FLAT. Output data/intel/onchain/ath.tsv, reports/intel/onchain/ath_report.md.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};

const MAX_TX: usize = 12;
const BATCH: usize = 5;
/// owner 30 Nov ("not all 9000; the risers + part of the rug / quiet ones"): a DEAD curve with fewer txs than this is
/// only fully scanned for a 10 % hash sample (control group); the rest are written as DEAD_LOW_ACTIVITY (no tx reads)
const DEAD_MIN_SIGS: usize = 40;
const OUT: &str = "data/intel/onchain/ath.tsv";

fn url() -> String {
    std::fs::read_to_string(".rpc.env").unwrap_or_default().lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "HELIUS_RPC_URL" || k.trim() == "ALCHEMY_RPC_URL").map(|(_, v)| v.trim().to_string()).expect("ALCHEMY_RPC_URL missing")
}

static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// one batched POST (array of (method, params)); results in input order, None = failed after retries
fn batch(u: &str, items: &[(String, String)], gap_ms: &mut u64) -> Vec<Option<intel::json::Json>> {
    let body = format!("[{}]", items.iter().enumerate().map(|(i, (m, p))| format!(r#"{{"jsonrpc":"2.0","id":{i},"method":"{m}","params":{p}}}"#)).collect::<Vec<_>>().join(","));
    for attempt in 0..6 {
        std::thread::sleep(std::time::Duration::from_millis(*gap_ms));
        CALLS.fetch_add(items.len() as u64, std::sync::atomic::Ordering::Relaxed);
        let Ok(mut ch) = Command::new("curl").args(["-s", "--compressed", "-m", "90", "-X", "POST", "-H", "Content-Type: application/json", "--data-binary", "@-", u]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { continue };
        if let Some(mut si) = ch.stdin.take() {
            let _ = si.write_all(body.as_bytes());
        }
        let Ok(o) = ch.wait_with_output() else { continue };
        let txt = String::from_utf8_lossy(&o.stdout);
        if let Ok(intel::json::Json::Arr(v)) = intel::json::parse(&txt) {
            let mut res: Vec<Option<intel::json::Json>> = vec![None; items.len()];
            let mut limited = false;
            for e in v {
                let id = e.get("id").and_then(|x| x.u64()).unwrap_or(u64::MAX) as usize;
                if e.get("error").is_some() {
                    limited = true;
                }
                if let (Some(slot), Some(r)) = (res.get_mut(id), e.get("result")) {
                    *slot = Some(r.clone());
                }
            }
            if limited {
                *gap_ms = (*gap_ms * 2).min(8000);
            } else {
                *gap_ms = (*gap_ms * 9 / 10).max(400);
            }
            if res.iter().all(|r| r.is_some()) || attempt == 5 {
                return res;
            }
        } else {
            *gap_ms = (*gap_ms * 2).min(8000);
        }
        let _ = attempt;
    }
    vec![None; items.len()]
}

fn main() {
    let u = url();
    let pr = {
        let v = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("vendor");
        intel::decode::Programs::load(&std::fs::read_to_string(v.join("pump.json")).unwrap(), &std::fs::read_to_string(v.join("pump_amm.json")).unwrap()).unwrap()
    };
    let state = std::fs::read_to_string("data/intel/onchain/curve_state.tsv").expect("run curvestate first");
    let coins: Vec<Vec<String>> = state.lines().skip(1).map(|l| l.split('\t').map(String::from).collect()).filter(|f: &Vec<String>| f.len() >= 9 && f[4] != "NON_SOL_QUOTE" && f[4] != "MISSING" && f[4] != "RPC_FAILED").collect();
    if !std::path::Path::new(OUT).exists() {
        std::fs::write(OUT, "mint\tclass\tath_x\tath_exact\tnow_x\tnow_state\treal_sol_peak\tn_sigs\ttx_read\tt_ath_s\tdev_first_sell_s\n").unwrap();
    }
    let done: HashSet<String> = std::fs::read_to_string(OUT).unwrap_or_default().lines().skip(1).filter_map(|l| l.split('\t').next().map(String::from)).collect();
    let mut todo: Vec<&Vec<String>> = coins.iter().filter(|c| !done.contains(&c[0])).collect();
    todo.sort_by_key(|c| (c[4] == "DEAD") as u8); // living / graduated / rising first, then the dead ones
    println!("athscan: {} coins, {} already done, {} to scan (estimated <= {} calls)", coins.len(), done.len(), todo.len(), todo.len() * (1 + MAX_TX));
    let mut gap = 1000u64;
    let t0 = std::time::Instant::now();
    for (k, group) in todo.chunks(BATCH).enumerate() {
        // 1. signatures of each curve (oldest last)
        let sig_items: Vec<(String, String)> = group.iter().map(|c| ("getSignaturesForAddress".to_string(), format!(r#"["{}",{{"limit":1000,"commitment":"confirmed"}}]"#, c[1]))).collect();
        let sres = batch(&u, &sig_items, &mut gap);
        // 2. pick txs per coin, all in batches of BATCH
        let mut picks: Vec<(usize, String, i64)> = Vec::new(); // (coin idx in group, sig, block time)
        let mut nsig = vec![0usize; group.len()];
        for (i, r) in sres.iter().enumerate() {
            let Some(arr) = r.as_ref().and_then(|j| j.arr()) else { continue };
            let mut s: Vec<(String, i64)> = arr.iter().filter(|e| e.get("err").is_none_or(|x| x.is_null())).filter_map(|e| Some((e.get("signature")?.str()?.to_string(), e.get("blockTime").and_then(|b| b.i64()).unwrap_or(0)))).collect();
            s.reverse(); // oldest first
            nsig[i] = s.len();
            let h = group[i][0].bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
            if group[i][4] == "DEAD" && s.len() < DEAD_MIN_SIGS && h % 10 != 0 {
                continue; // low-activity dead coin outside the 10 % control sample: no tx reads
            }
            let idx: Vec<usize> = if s.len() <= MAX_TX { (0..s.len()).collect() } else {
                let mut v: Vec<usize> = (0..4).collect();
                v.extend((0..8).map(|j| 4 + j * (s.len() - 5) / 7));
                v.sort_unstable();
                v.dedup();
                v
            };
            for j in idx {
                picks.push((i, s[j].0.clone(), s[j].1));
            }
        }
        let mut peak = vec![0f64; group.len()];
        let mut t_peak = vec![0i64; group.len()];
        let mut first_bt = vec![i64::MAX; group.len()];
        let mut dev_sell = vec![None::<i64>; group.len()];
        let mut read = vec![0usize; group.len()];
        for p in &picks {
            first_bt[p.0] = first_bt[p.0].min(p.2);
        }
        for ch in picks.chunks(BATCH) {
            let items: Vec<(String, String)> = ch.iter().map(|p| ("getTransaction".to_string(), format!(r#"["{}",{{"encoding":"json","maxSupportedTransactionVersion":1,"commitment":"confirmed"}}]"#, p.1))).collect();
            let tr = batch(&u, &items, &mut gap);
            for (p, t) in ch.iter().zip(tr.iter()) {
                let Some(tv) = t.as_ref().and_then(|j| intel::txview::TxView::from_rpc_json(j).ok()) else { continue };
                read[p.0] += 1;
                let mint = intel::codec::key32(&group[p.0][0]).unwrap_or([0; 32]);
                let creator = intel::codec::key32(&group[p.0][3]).unwrap_or([1; 32]);
                for x in intel::decode::decode(&tv, &pr).trades.iter().filter(|x| x.mint == Some(mint) && x.venue == intel::decode::Venue::Curve) {
                    let liq = x.liq_lamports as f64 / 1e9;
                    if liq > peak[p.0] {
                        peak[p.0] = liq;
                        t_peak[p.0] = p.2;
                    }
                    if x.user == creator && !x.is_buy && dev_sell[p.0].is_none() {
                        dev_sell[p.0] = Some(p.2);
                    }
                }
            }
        }
        let mut out = String::new();
        for (i, c) in group.iter().enumerate() {
            let now_x: f64 = c[7].parse().unwrap_or(f64::NAN);
            let now_real: f64 = c[6].parse().unwrap_or(f64::NAN);
            let v0 = 30.0;
            let ath = ((v0 + peak[i]) / v0).powi(2).max(if now_x.is_finite() { now_x } else { 1.0 });
            let exact = nsig[i] <= MAX_TX && read[i] == nsig[i];
            let low = c[4] == "DEAD" && nsig[i] < DEAD_MIN_SIGS && read[i] == 0 && nsig[i] > 0;
            if low {
                let _ = writeln!(out, "{}\tDEAD_LOW_ACTIVITY\t-\t0\t{now_x:.3}\t{}\t-\t{}\t0\t-\t-", c[0], c[4], nsig[i]);
                continue;
            }
            let class = if c[4] == "GRADUATED" {
                "GRADUATED"
            } else if now_real < 0.1 && ath >= 2.0 {
                "UP_THEN_RUG"
            } else if now_real < 0.1 {
                "RUG"
            } else if nsig[i] < 30 {
                "QUIET"
            } else if now_x >= 2.0 {
                "UP_NOW"
            } else if now_x < 0.5 * ath {
                "DECLINE"
            } else {
                "FLAT"
            };
            let b0 = if first_bt[i] == i64::MAX { 0 } else { first_bt[i] };
            let _ = writeln!(out, "{}\t{class}\t{ath:.3}\t{}\t{now_x:.3}\t{}\t{:.3}\t{}\t{}\t{}\t{}", c[0], exact as u8, c[4], peak[i], nsig[i], read[i], t_peak[i] - b0, dev_sell[i].map_or("-".into(), |d| (d - b0).to_string()));
        }
        let mut f = std::fs::OpenOptions::new().append(true).open(OUT).unwrap();
        let _ = f.write_all(out.as_bytes());
        if k % 10 == 0 {
            println!("{} / {} coins, calls {}, gap {} ms, {:.0} s", (k + 1) * BATCH, todo.len(), CALLS.load(std::sync::atomic::Ordering::Relaxed), gap, t0.elapsed().as_secs_f64());
        }
    }
    report();
}

fn report() {
    let txt = std::fs::read_to_string(OUT).unwrap_or_default();
    let rows: Vec<Vec<&str>> = txt.lines().skip(1).map(|l| l.split('\t').collect()).collect();
    let mut cls: BTreeMap<&str, u32> = BTreeMap::new();
    let mut bands: BTreeMap<&str, u32> = BTreeMap::new();
    for r in &rows {
        *cls.entry(r[1]).or_default() += 1;
        let a: f64 = r[2].parse().unwrap_or(1.0);
        let b = match a {
            a if a >= 10.0 => "f >= 10x",
            a if a >= 5.0 => "e 5-10x",
            a if a >= 3.0 => "d 3-5x",
            a if a >= 2.0 => "c 2-3x",
            a if a >= 1.5 => "b 1.5-2x",
            _ => "a < 1.5x",
        };
        *bands.entry(b).or_default() += 1;
    }
    let exact = rows.iter().filter(|r| r[3] == "1").count();
    let rep = format!("# ATH of {} coins (bonding curve, from the launch price; {exact} exact, the rest sampled = lower bound)\n\nClass: {cls:?}\n\nATH bands: {bands:?}\n\nGRADUATED = curve completed (~15x+ on the curve, then PumpSwap; post-graduation not included). UP_THEN_RUG = reached >= 2x then the curve was emptied.\n", rows.len());
    let _ = std::fs::create_dir_all("reports/intel/onchain");
    std::fs::write("reports/intel/onchain/ath_report.md", &rep).unwrap();
    println!("{rep}");
}
