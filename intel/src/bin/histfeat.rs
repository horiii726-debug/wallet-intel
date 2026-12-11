//! histfeat — extra ML training rows from history (owner 30 Nov): for the coins already scanned by athscan
//! (data/intel/onchain/ath.tsv, the ~155-coin sample, NOT all 9k), rebuild the creator's LAST SOL funding before the
//! create from on-chain history, with the SAME feature code as live (live_sink::feat_row + f1::facts_from_tx).
//! Per coin: getSignaturesForAddress(creator, before = create sig, 20), up to 5 getTransaction (newest first) until
//! a SOL transfer >= 0.01 SOL INTO the creator is found, then getSignaturesForAddress(funder, before = funding sig,
//! 100) for the funder's activity (a_out_10m / a_out_1h = funder txs in the window, an upper bound of its outflows).
//! Look-ahead lock: every input is strictly before the create (funding before create, funder sigs before funding).
//! Output data/intel/ml/hist_rows.tsv = FEAT_HEADER + mint + ath_x + class (label = athscan ATH from launch price).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};

use intel::live_sink::FEAT_HEADER;

fn url() -> String {
    std::fs::read_to_string(".rpc.env").unwrap_or_default().lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "HELIUS_RPC_URL" || k.trim() == "ALCHEMY_RPC_URL").map(|(_, v)| v.trim().to_string()).expect("ALCHEMY_RPC_URL missing")
}

static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn call(u: &str, method: &str, params: &str) -> Option<intel::json::Json> {
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
    for attempt in 0..5u32 {
        std::thread::sleep(std::time::Duration::from_millis(250 << attempt));
        CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut ch = Command::new("curl").args(["-s", "--compressed", "-m", "60", "-X", "POST", "-H", "Content-Type: application/json", "--data-binary", "@-", u]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        ch.stdin.take()?.write_all(body.as_bytes()).ok()?;
        let o = ch.wait_with_output().ok()?;
        if let Ok(j) = intel::json::parse(&String::from_utf8_lossy(&o.stdout)) {
            if let Some(r) = j.get("result") {
                return Some(r.clone());
            }
        }
    }
    None
}

fn sigs(u: &str, addr: &str, before: &str, limit: usize) -> Vec<(String, i64)> {
    call(u, "getSignaturesForAddress", &format!(r#"["{addr}",{{"before":"{before}","limit":{limit},"commitment":"confirmed"}}]"#))
        .and_then(|j| j.arr().map(|a| a.iter().filter(|e| e.get("err").is_none_or(|x| x.is_null())).filter_map(|e| Some((e.get("signature")?.str()?.to_string(), e.get("blockTime")?.i64()?))).collect()))
        .unwrap_or_default()
}

fn main() {
    let u = url();
    let pr = {
        let v = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("vendor");
        intel::decode::Programs::load(&std::fs::read_to_string(v.join("pump.json")).unwrap(), &std::fs::read_to_string(v.join("pump_amm.json")).unwrap()).unwrap()
    };
    let ath: Vec<Vec<String>> = std::fs::read_to_string("data/intel/onchain/ath.tsv").expect("ath.tsv").lines().skip(1).map(|l| l.split('\t').map(String::from).collect()).filter(|f: &Vec<String>| f.len() >= 3 && f[2] != "-").collect();
    // create sig + creator (fee payer) + create time per mint
    let tmp = "data/intel/ml/_l.tsv";
    let _ = std::fs::create_dir_all("data/intel/ml");
    let q = format!("COPY (SELECT mint, any_value(sig), any_value(fee_payer), min(TRY_CAST(recv_ms AS BIGINT)) FROM launches GROUP BY mint) TO '{tmp}' (DELIMITER '\\t', HEADER false);");
    let ok = Command::new("tools/duckdb/duckdb.exe").args(["-no-agent", "-readonly", "data/intel/live/intel.duckdb", "-c", &q]).output().is_ok_and(|o| o.status.success());
    assert!(ok, "launches export failed");
    let la: HashMap<String, (String, String, i64)> = std::fs::read_to_string(tmp).unwrap_or_default().lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        Some((f.first()?.to_string(), (f.get(1)?.to_string(), f.get(2)?.to_string(), f.get(3)?.parse().ok()?)))
    }).collect();
    let _ = std::fs::remove_file(tmp);
    let ncols = FEAT_HEADER.split('\t').count();
    let mut out = format!("{FEAT_HEADER}\tmint\tath_x\tclass\n");
    let (mut found, mut none) = (0, 0);
    let (mut rows, mut order): (HashMap<String, (f64, String)>, Vec<String>) = (HashMap::new(), Vec::new());
    for (k, a) in ath.iter().enumerate() {
        let Some((csig, creator, cms)) = la.get(&a[0]) else { none += 1; continue };
        let Some(ckey) = intel::codec::key32(creator) else { continue };
        let pre = sigs(&u, creator, csig, 20);
        let mut row = None;
        for (s, bt) in pre.iter().take(5) {
            let Some(tj) = call(&u, "getTransaction", &format!(r#"["{s}",{{"encoding":"json","maxSupportedTransactionVersion":1,"commitment":"confirmed"}}]"#)) else { continue };
            let Ok(mut tv) = intel::txview::TxView::from_rpc_json(&tj) else { continue };
            tv.recv_ms = (*bt as u64) * 1000;
            let d = intel::decode::decode(&tv, &pr);
            let Some(x) = d.transfers.iter().find(|x| x.to == ckey && x.from != ckey && x.lamports >= 10_000_000 && matches!(x.kind, intel::decode::XferKind::Transfer | intel::decode::XferKind::TransferWithSeed)) else { continue };
            if *bt * 1000 >= *cms {
                continue; // look-ahead lock: the funding must be before the create
            }
            let f = intel::f1::facts_from_tx(&tv, &d, x, 0);
            let base = intel::live_sink::feat_row(&tv, &d, x, &f);
            // funder activity strictly before the funding tx
            let fs = sigs(&u, &intel::codec::b58_encode(&x.from), s, 100);
            let n10 = fs.iter().filter(|(_, t)| *t >= bt - 600).count();
            let n60 = fs.iter().filter(|(_, t)| *t >= bt - 3600).count();
            let age = fs.last().map(|(_, t)| bt - t); // lower bound when 100 sigs were returned
            let since = fs.first().map(|(_, t)| bt - t);
            let b_creates_before = la.values().filter(|(_, c, t)| c == creator && *t < *cms).count();
            let ctx = format!(
                "{}\t{n10}\t{n60}\t-\t{}\t0\t0\t0\t0\t0\t0\t0\t-\t-\t{b_creates_before}\t0",
                age.map_or("-".into(), |v| v.to_string()),
                since.map_or("-".into(), |v| v.to_string())
            );
            let r = format!("{base}\t{ctx}");
            if r.split('\t').count() == ncols {
                row = Some(r);
            }
            break;
        }
        match row {
            Some(r) => {
                found += 1;
                // one row per funding transfer (owner 30 Nov, no duplicates): keep the coin with the best ATH
                let sig = r.split('\t').next().unwrap_or("").to_string();
                let ath_x: f64 = a[2].parse().unwrap_or(0.0);
                if rows.get(&sig).is_none_or(|(b, _): &(f64, String)| ath_x > *b) {
                    if !rows.contains_key(&sig) {
                        order.push(sig.clone());
                    }
                    rows.insert(sig, (ath_x, format!("{r}\t{}\t{}\t{}", a[0], a[2], a[1])));
                }
            }
            None => none += 1,
        }
        if k % 20 == 0 {
            println!("{k}/{} coins, rows {found}, without a funding row {none}, calls {}", ath.len(), CALLS.load(std::sync::atomic::Ordering::Relaxed));
        }
    }
    for s in &order {
        let _ = writeln!(out, "{}", rows[s].1);
    }
    std::fs::write("data/intel/ml/hist_rows.tsv", &out).unwrap();
    println!("histfeat: {} coins, funding rows {found}, unique fundings {}, without {none}, calls {}", ath.len(), order.len(), CALLS.load(std::sync::atomic::Ordering::Relaxed));
}
