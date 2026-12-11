//! htrace — wallet history from OUR OWN gRPC data, no RPC (owner 30 Nov: "sistem rpc dimatikan", option 1).
//! The live sink writes every plain SOL transfer >= 0.01 SOL to `xfer_index`. For every funder found by the filter
//! (funder_queue) this program looks up, in DuckDB only:
//!   its outgoing SOL recipients (xfer_index) -> did a recipient CREATE a coin within 48 h after the funding
//!   (launches: fee payer / creator / user) -> that coin's label (data/intel/labels/coin_labels_L3.tsv)
//! and appends a funder_history.tsv row in the ftrace format (status PARTIAL = only the window our capture saw) when
//! the result is new or changed. The live sink ingests it like an ftrace row. Burner wallets live ~48-72 h, so after
//! 3 days of capture the window is complete. Usage (from wallet_intel/): htrace once | htrace loop <minutes>

use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::process::Command;

const DIR: &str = "data/intel/ftrace";

fn export(sql: &str, path: &str) -> Result<Vec<Vec<String>>, String> {
    let q = format!("COPY ({sql}) TO '{path}' (DELIMITER '\\t', HEADER false);");
    let o = Command::new(intel::clean::DUCK).args(["-no-agent", "-readonly", intel::clean::DB, "-c", &q]).output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).chars().take(300).collect());
    }
    let r = std::fs::read_to_string(path).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect()).collect();
    let _ = std::fs::remove_file(path);
    Ok(r)
}

fn once() -> String {
    let now_s = intel::grpc_live::now_ms() as i64 / 1000;
    let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").unwrap()).unwrap();
    let fc = intel::live_sink::FamCfg::from_config(&conf).expect("FamCfg");
    let (Some(xi), Some(fq), Some(la)) = (intel::clean::src("xfer_index"), intel::clean::src("funder_queue"), intel::clean::src("launches")) else {
        return "htrace: not run (xfer_index / funder_queue / launches not available yet; xfer_index starts with the new capture build)".into();
    };
    // funder -> recipient -> coin created within 48 h after the first funding of that recipient
    let rows = match export(
        &format!(
            "WITH f AS (SELECT DISTINCT funder FROM {fq}),
             o AS (SELECT x.\"from\" funder, x.\"to\" r, min(TRY_CAST(x.recv_ms AS BIGINT)) ft, sum(TRY_CAST(x.lamports AS BIGINT)) lam FROM {xi} x JOIN f ON x.\"from\" = f.funder GROUP BY 1, 2),
             l AS (SELECT DISTINCT TRY_CAST(recv_ms AS BIGINT) t, mint, unnest([fee_payer, creator, \"user\"]) w FROM {la}),
             c AS (SELECT o.funder, o.r, o.ft, o.lam, l.mint, l.t FROM o LEFT JOIN l ON l.w = o.r AND l.t >= o.ft AND l.t <= o.ft + 172800000)
             SELECT funder, r, ft, lam, coalesce(mint, '-'), coalesce(CAST(t AS VARCHAR), '-') FROM c"
        ),
        &format!("{DIR}/_ht.tsv"),
    ) {
        Ok(r) => r,
        Err(e) => return format!("htrace: export failed: {e}"),
    };
    let lab: HashMap<String, (String, Option<f64>)> = std::fs::read_to_string("data/intel/labels/coin_labels_L3.tsv").unwrap_or_default().lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        Some((f.first()?.to_string(), (f.get(3)?.to_string(), f.get(13).and_then(|x| x.parse().ok()))))
    }).collect();
    // per funder: recipients, coins
    let mut rec: HashMap<&str, HashSet<&str>> = HashMap::new();
    let mut coins: HashMap<&str, HashSet<(&str, &str)>> = HashMap::new();
    for r in &rows {
        if r.len() < 6 {
            continue;
        }
        rec.entry(&r[0]).or_default().insert(&r[1]);
        if r[4] != "-" {
            coins.entry(&r[0]).or_default().insert((&r[1], &r[4]));
        }
    }
    // last written result per funder (only new / changed results are appended)
    let state_path = format!("{DIR}/htrace_state.tsv");
    let mut state: HashMap<String, String> = std::fs::read_to_string(&state_path).unwrap_or_default().lines().filter_map(|l| l.split_once('\t').map(|(a, b)| (a.to_string(), b.to_string()))).collect();
    let mut hist = std::fs::OpenOptions::new().create(true).append(true).open(format!("{DIR}/funder_history.tsv")).unwrap();
    let (mut n_new, mut n_with_coins) = (0, 0);
    let mut funders: Vec<&&str> = rec.keys().collect();
    funders.sort();
    for f in funders {
        let rs = &rec[*f];
        let cs = coins.get(*f).cloned().unwrap_or_default();
        let creators: HashSet<&str> = cs.iter().map(|c| c.0).collect();
        let mut rep = intel::live_sink::Rep { creators: creators.len() as u32, ..Default::default() };
        let mut sells: Vec<i64> = Vec::new();
        for (_, m) in &cs {
            let Some((cls, sell)) = lab.get(*m) else { continue }; // a coin we did not follow: no label
            match cls.as_str() {
                "moon" => rep.moons += 1,
                "rug" => rep.rugs += 1,
                "quiet" => rep.quiet += 1,
                "down" => rep.down += 1,
                "flat" => {}
                _ => continue,
            }
            rep.finals += 1;
            if let Some(s) = sell {
                sells.push(*s as i64);
            }
        }
        sells.sort_unstable();
        let sig = format!("{} {} {} {} {} {} {}", rs.len(), rep.creators, cs.len(), rep.finals, rep.moons, rep.rugs, rep.quiet + rep.down);
        if state.get(*f) == Some(&sig) {
            continue;
        }
        let Some(akey) = intel::codec::key32(f) else { continue };
        let mut m = HashMap::new();
        m.insert(akey, rep.clone());
        let (verdict, lb) = intel::live_sink::quality_verdict(&[akey], &m, &fc);
        let _ = writeln!(
            hist,
            "{f}\tPARTIAL\t-\t-\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{lb:.3}\t{}\t{verdict}\t0\t0.0\t-\t{now_s}",
            rs.len(),
            rep.creators,
            cs.len(),
            rep.finals,
            rep.moons,
            rep.rugs,
            rep.quiet,
            rep.down,
            sells.get(sells.len() / 2).map_or("-".into(), |s| s.to_string())
        );
        state.insert(f.to_string(), sig);
        n_new += 1;
        n_with_coins += (!cs.is_empty()) as u32;
    }
    let mut st = String::new();
    for (k, v) in &state {
        st.push_str(&format!("{k}\t{v}\n"));
    }
    let _ = std::fs::write(&state_path, st);
    format!("htrace {now_s}: funders with outgoing SOL in the local index {}; rows written (new / changed) {n_new}, of them with created coins {n_with_coins}; no RPC calls", rec.len())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let every: Option<u64> = (a.get(1).map(String::as_str) == Some("loop")).then(|| a.get(2).and_then(|s| s.parse().ok()).unwrap_or(10));
    loop {
        let line = once();
        println!("{line}");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("reports/intel/live/htrace_log.txt") {
            let _ = writeln!(f, "{line}");
        }
        match every {
            Some(m) => std::thread::sleep(std::time::Duration::from_secs(m * 60)),
            None => break,
        }
    }
}
