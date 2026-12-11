//! ztrace — wallet history through the Zerion API instead of per-transaction RPC (owner 30 Nov: "use this so
//! cepat, sistem rpc dimatikan dulu"). ONE call per wallet returns its last 100 decoded transactions (sender,
//! recipient, SOL amount), instead of getSignaturesForAddress + up to 100 getTransaction.
//! Wallets = funders found by the gRPC filter (funder_queue), highest p_create first, not traced before.
//! Reputation without RPC: the wallet's OUTGOING SOL recipients are matched with OUR create index (launches seen by
//! gRPC: a create within 48 h after the funding) and OUR coin labels (data/intel/labels/coin_labels_L3.tsv).
//! Limits (measured 30 Nov): demo key = 300 calls / day, 1 / s -> the budget is read from the response headers and
//! the run stops at `reserve` calls left. Rows are appended to data/intel/ftrace/funder_history.tsv in the ftrace
//! format (the live sink ingests them), coins to funder_coins.tsv; every call is logged in
//! data/intel/ftrace/ztrace_log.tsv. Lower bound: creates before our capture started are not in the index.
//! Usage (from wallet_intel/): ztrace [max_wallets=280] [reserve=10]

use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::process::{Command, Stdio};

const DIR: &str = "data/intel/ftrace";

/// every Zerion key in .rpc.env (ZERION_API_KEY, ZERION_API_KEY_2 .. _9), used one after the other: a key is left
/// when its day budget reaches the reserve or it answers 429
fn keys() -> Vec<String> {
    let env = std::fs::read_to_string(".rpc.env").unwrap_or_default();
    let get = |name: &str| env.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == name).map(|(_, v)| v.trim().to_string()).filter(|v| !v.is_empty());
    let mut v: Vec<String> = get("ZERION_API_KEY").into_iter().collect();
    for i in 2..10 {
        v.extend(get(&format!("ZERION_API_KEY_{i}")));
    }
    assert!(!v.is_empty(), "ZERION_API_KEY missing in .rpc.env");
    v
}

fn b64(s: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in s.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                o.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                o.push('=');
            }
        }
    }
    o
}

/// (http status, body, day calls remaining)
fn get(auth: &str, wallet: &str) -> (u32, String, Option<i64>) {
    let url = format!("https://api.zerion.io/v1/wallets/{wallet}/transactions/?currency=usd&page%5Bsize%5D=100&filter%5Bchain_ids%5D=solana&filter%5Btrash%5D=no_filter");
    // the auth header goes through stdin (-H @-) so the key never appears in a process list
    let Ok(mut ch) = Command::new("curl").args(["-s", "-m", "60", "-D", "-", "-H", "@-", "-H", "accept: application/json", &url]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return (0, String::new(), None) };
    if let Some(mut i) = ch.stdin.take() {
        let _ = writeln!(i, "Authorization: Basic {auth}");
    }
    let Ok(o) = ch.wait_with_output() else { return (0, String::new(), None) };
    let txt = String::from_utf8_lossy(&o.stdout).to_string();
    let (head, body) = txt.split_once("\r\n\r\n").unwrap_or(("", &txt));
    let status = head.lines().next().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).unwrap_or(0);
    let rem = head.lines().find(|l| l.to_ascii_lowercase().starts_with("ratelimit-org-day-remaining:")).and_then(|l| l.split(':').nth(1)).and_then(|s| s.trim().parse().ok());
    (status, body.to_string(), rem)
}

/// unix seconds of "2026-11-30T03:14:55Z"
fn iso_s(s: &str) -> Option<i64> {
    let (d, t) = s.trim_end_matches('Z').split_once('T')?;
    let p: Vec<i64> = d.split('-').filter_map(|x| x.parse().ok()).collect();
    let q: Vec<i64> = t.split(':').filter_map(|x| x.parse::<f64>().ok().map(|v| v as i64)).collect();
    if p.len() != 3 || q.len() != 3 {
        return None;
    }
    let (y, m) = if p[1] <= 2 { (p[0] - 1, p[1] + 9) } else { (p[0], p[1] - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + p[2] - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400 + q[0] * 3600 + q[1] * 60 + q[2])
}

/// outgoing SOL transfers (recipient, unix s, lamports) and the number of transactions in the page
/// (recipient, unix s, lamports)
type Out = (String, i64, u64);

fn parse(body: &str, wallet: &str) -> Option<(Vec<Out>, usize, bool)> {
    let j = intel::json::parse(body).ok()?;
    let data = j.get("data")?.arr()?;
    let more = j.get("links").and_then(|l| l.get("next")).and_then(|n| n.str()).is_some_and(|s| !s.is_empty());
    let mut out = Vec::new();
    for tx in data {
        let Some(a) = tx.get("attributes") else { continue };
        if a.get("status").and_then(|s| s.str()) != Some("confirmed") {
            continue;
        }
        let Some(t) = a.get("mined_at").and_then(|s| s.str()).and_then(iso_s) else { continue };
        for tr in a.get("transfers").and_then(|x| x.arr()).into_iter().flatten() {
            let sym = tr.get("fungible_info").and_then(|f| f.get("symbol")).and_then(|s| s.str());
            let dir = tr.get("direction").and_then(|s| s.str());
            let to = tr.get("recipient").and_then(|s| s.str()).unwrap_or("");
            let from = tr.get("sender").and_then(|s| s.str()).unwrap_or("");
            if sym == Some("SOL") && dir == Some("out") && from == wallet && !to.is_empty() && to != wallet {
                let q = tr.get("quantity").and_then(|q| q.get("numeric")).and_then(|n| n.str()).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                let lam = (q * 1e9).round() as u64;
                if lam >= 10_000_000 {
                    out.push((to.to_string(), t, lam)); // >= 0.01 SOL like ftrace: dust / spam sends are no funding
                }
            }
        }
    }
    Some((out, data.len(), more))
}

fn duck_tsv(sql: &str, tmp: &str) -> Vec<Vec<String>> {
    let q = format!("COPY ({sql}) TO '{tmp}' (DELIMITER '\\t', HEADER false);");
    let ok = Command::new(intel::clean::DUCK).args(["-no-agent", "-readonly", intel::clean::DB, "-c", &q]).output().is_ok_and(|o| o.status.success());
    let v = if ok { std::fs::read_to_string(tmp).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect()).collect() } else { vec![] };
    let _ = std::fs::remove_file(tmp);
    v
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let max_w: usize = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(280);
    let reserve: i64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
    let auths: Vec<String> = keys().iter().map(|k| b64(format!("{k}:").as_bytes())).collect();
    let mut ki = 0usize;
    let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").unwrap()).unwrap();
    let fc = intel::live_sink::FamCfg::from_config(&conf).expect("FamCfg");
    // already traced wallets (ftrace or ztrace) are skipped
    let done: HashSet<String> = std::fs::read_to_string(format!("{DIR}/funder_history.tsv")).unwrap_or_default().lines().filter_map(|l| l.split('\t').next().map(String::from)).collect();
    let Some(fq) = intel::clean::src("funder_queue") else { panic!("funder_queue not available") };
    // owner 30 Nov "take what matters, not just anything": priority 0 = funders of wallets that REALLY created a coin
    // (clean keep fundings: family reputation + ML labels), priority 1 = queued funders by p_create, highest first.
    // Already traced wallets (ftrace / ztrace / BUSY hubs) are skipped.
    let fp = intel::clean::src("funding_pos_v2").unwrap_or_else(|| "(SELECT NULL \"from\", NULL filter_rule LIMIT 0)".into());
    let mut seen_w: HashSet<String> = HashSet::new();
    let wallets: Vec<(String, f64)> = duck_tsv(
        &format!("SELECT funder, p, prio FROM (SELECT \"from\" funder, max(TRY_CAST(recv_ms AS BIGINT)) t, NULL::DOUBLE p, 0 prio FROM {fp} WHERE filter_rule = 'keep' GROUP BY 1 UNION ALL SELECT funder, max(TRY_CAST(recv_ms AS BIGINT)) t, max(TRY_CAST(p_create AS DOUBLE)) p, 1 prio FROM {fq} GROUP BY 1) ORDER BY prio, p DESC NULLS LAST, t DESC"),
        &format!("{DIR}/_zq.tsv"),
    )
    .into_iter()
    .filter(|r| r.len() >= 3 && !done.contains(&r[0]) && intel::codec::key32(&r[0]).is_some() && seen_w.insert(r[0].clone()))
    .map(|r| (r[0].clone(), if r[2] == "0" { f64::INFINITY } else { r[1].parse().unwrap_or(f64::NAN) }))
    .collect();
    println!("ztrace priority: {} funders of real creators first, then the queue by p_create", wallets.iter().filter(|w| w.1.is_infinite()).count());
    // our create index: wallet -> (create unix s, create sig, mint)
    let la = intel::clean::src("launches").expect("launches");
    let mut creates: HashMap<String, Vec<(i64, String, String)>> = HashMap::new();
    for r in duck_tsv(&format!("SELECT TRY_CAST(recv_ms AS BIGINT) // 1000, sig, mint, fee_payer, \"user\", creator FROM {la}"), &format!("{DIR}/_zl.tsv")) {
        let Some(t) = r.first().and_then(|x| x.parse::<i64>().ok()) else { continue };
        let mut seen = HashSet::new();
        for w in r.iter().skip(3) {
            if w != "-" && seen.insert(w.clone()) {
                creates.entry(w.clone()).or_default().push((t, r[1].clone(), r[2].clone()));
            }
        }
    }
    let idx_start = creates.values().flatten().map(|c| c.0).min().unwrap_or(0);
    // our labels: mint -> (class, dev first sell s, liquid peak)
    let lab: HashMap<String, (String, Option<f64>, String)> = std::fs::read_to_string("data/intel/labels/coin_labels_L3.tsv").unwrap_or_default().lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        Some((f.first()?.to_string(), (f.get(3)?.to_string(), f.get(13).and_then(|x| x.parse().ok()), f.get(6).unwrap_or(&"-").to_string())))
    }).collect();
    println!("ztrace: {} wallets to trace (funder_queue, highest p_create first, not traced before), max {max_w}; create index {} wallets since {idx_start}", wallets.len(), creates.len());
    let mut hist = std::fs::OpenOptions::new().create(true).append(true).open(format!("{DIR}/funder_history.tsv")).unwrap();
    let mut coins_f = std::fs::OpenOptions::new().create(true).append(true).open(format!("{DIR}/funder_coins.tsv")).unwrap();
    let log_new = !std::path::Path::new(&format!("{DIR}/ztrace_log.tsv")).exists();
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(format!("{DIR}/ztrace_log.tsv")).unwrap();
    if log_new {
        let _ = writeln!(log, "funder\tp_create\thttp\ttxs\tmore\tsol_out_recipients\tcreators\tcoins\tstatus\tday_calls_left\tunix_s");
    }
    let (mut n_ok, mut n_fail, mut n_cre) = (0, 0, 0);
    for (k, (w, p)) in wallets.iter().take(max_w).enumerate() {
        std::thread::sleep(std::time::Duration::from_millis(1100)); // 1 call / s
        let t0 = std::time::Instant::now();
        let (mut http, mut body, mut rem) = get(&auths[ki], w);
        while http == 429 && ki + 1 < auths.len() {
            ki += 1; // this key's budget is used up: next key
            println!("{k}: key {} answered 429, switching to key {}", ki, ki + 1);
            (http, body, rem) = get(&auths[ki], w);
        }
        let now = intel::grpc_live::now_ms() as i64 / 1000;
        if http == 429 {
            println!("{k}: 429 on every key, stop (day budgets used up)");
            break;
        }
        let low = rem.is_some_and(|r| r <= reserve);
        let stop_after = low && ki + 1 >= auths.len(); // the last key reached its reserve
        if low && ki + 1 < auths.len() {
            ki += 1;
            println!("{k}: key {ki} at its reserve, switching to key {}", ki + 1);
        }
        let Some((outs, ntx, more)) = (http == 200).then(|| parse(&body, w)).flatten() else {
            n_fail += 1;
            let _ = writeln!(log, "{w}\t{p}\t{http}\t-\t-\t-\t-\t-\tPROVIDER_ERROR\t{}\t{now}", rem.map_or("-".into(), |r| r.to_string()));
            if stop_after {
                break;
            }
            continue;
        };
        // recipients of this wallet's SOL that created a coin within 48 h after the funding (our index)
        let mut found: Vec<(String, i64, u64, i64, String, String)> = Vec::new();
        let recips: HashSet<&str> = outs.iter().map(|o| o.0.as_str()).collect();
        for (r, ft, lam) in &outs {
            for (ct, sig, mint) in creates.get(r).map(|v| v.as_slice()).unwrap_or(&[]) {
                if *ct >= *ft && *ct <= ft + 48 * 3600 && !found.iter().any(|f| f.4 == *sig) {
                    found.push((r.clone(), *ft, *lam, *ct, sig.clone(), mint.clone()));
                }
            }
        }
        let creators: HashSet<&str> = found.iter().map(|f| f.0.as_str()).collect();
        let mut rep = intel::live_sink::Rep { creators: creators.len() as u32, ..Default::default() };
        let mut sells: Vec<i64> = Vec::new();
        for f in &found {
            // a coin we did not follow has no label: "unlabelled", NOT an open coin to recheck
            let (cls, sell, peak) = lab.get(&f.5).cloned().unwrap_or(("unlabelled".into(), None, "-".into()));
            match cls.as_str() {
                "moon" => rep.moons += 1,
                "rug" => rep.rugs += 1,
                "quiet" => rep.quiet += 1,
                "down" => rep.down += 1,
                "flat" => {}
                _ => {
                    let _ = writeln!(coins_f, "{w}\t{}\t{}\t{}\t{}\t{}\t{cls}\t-\t-\t-\t-\t-", f.0, f.5, f.3, f.2, f.3 - f.1);
                    continue;
                }
            }
            rep.finals += 1;
            if let Some(s) = sell {
                sells.push(s as i64);
            }
            let _ = writeln!(coins_f, "{w}\t{}\t{}\t{}\t{}\t{}\t{cls}\t{peak}\t-\t-\t{}\t-", f.0, f.5, f.3, f.2, f.3 - f.1, sell.map_or("-".into(), |s| format!("{s:.0}")));
        }
        sells.sort_unstable();
        let akey = intel::codec::key32(w).unwrap();
        let mut m = HashMap::new();
        m.insert(akey, rep.clone());
        let (verdict, lb) = intel::live_sink::quality_verdict(&[akey], &m, &fc);
        // states: PARTIAL = more history exists than the one page read; NO_RELEVANT_HISTORY_FOUND = page read, no create
        let status = if found.is_empty() && !more { "NO_RELEVANT_HISTORY_FOUND" } else if more { "PARTIAL" } else { "COMPLETE" };
        let _ = writeln!(
            hist,
            "{w}\t{status}\t{ntx}\t{ntx}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{lb:.3}\t{}\t{verdict}\t1\t{:.1}\t-\t{now}",
            recips.len(),
            rep.creators,
            found.len(),
            rep.finals,
            rep.moons,
            rep.rugs,
            rep.quiet,
            rep.down,
            sells.get(sells.len() / 2).map_or("-".into(), |s| s.to_string()),
            t0.elapsed().as_secs_f64()
        );
        let _ = writeln!(log, "{w}\t{p}\t{http}\t{ntx}\t{more}\t{}\t{}\t{}\t{status}\t{}\t{now}", recips.len(), rep.creators, found.len(), rem.map_or("-".into(), |r| r.to_string()));
        n_ok += 1;
        n_cre += (!found.is_empty()) as u32;
        if k % 20 == 0 {
            println!("{k}: ok {n_ok} with creators {n_cre} failed {n_fail}; day calls left {rem:?}");
        }
        if stop_after {
            println!("day budget reserve reached on the last key ({rem:?} left): stop");
            break;
        }
    }
    println!("ztrace done: traced {n_ok}, wallets whose recipients created coins {n_cre}, provider failures {n_fail}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn iso_and_b64() {
        assert_eq!(iso_s("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_s("2026-11-30T03:14:55Z"), Some(1_796_008_495));
        assert_eq!(b64(b"ab:"), "YWI6");
        assert_eq!(b64(b"a"), "YQ==");
    }
    #[test]
    fn parse_outgoing_sol_only() {
        let w = "W1";
        let body = r#"{"links":{"next":""},"data":[
          {"attributes":{"status":"confirmed","mined_at":"1970-01-01T00:01:40Z","transfers":[
            {"fungible_info":{"symbol":"SOL"},"direction":"out","quantity":{"numeric":"1.5"},"sender":"W1","recipient":"R1"},
            {"fungible_info":{"symbol":"USDC"},"direction":"out","quantity":{"numeric":"9"},"sender":"W1","recipient":"R2"},
            {"fungible_info":{"symbol":"SOL"},"direction":"in","quantity":{"numeric":"2"},"sender":"X","recipient":"W1"}]}},
          {"attributes":{"status":"failed","mined_at":"1970-01-01T00:01:40Z","transfers":[
            {"fungible_info":{"symbol":"SOL"},"direction":"out","quantity":{"numeric":"3"},"sender":"W1","recipient":"R3"}]}}]}"#;
        let (o, n, more) = parse(body, w).unwrap();
        assert_eq!(n, 2);
        assert!(!more);
        assert_eq!(o, vec![("R1".to_string(), 100, 1_500_000_000)]);
    }
}
