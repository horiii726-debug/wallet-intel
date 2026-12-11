//! execcards — the RAM list for Algorithm 4 (owner 11 Dec): only wallets that RECEIVED a transfer (Algorithm 1)
//! and whose funder's record (Algorithm 2, `netfeat::report`) the installed ML-2 model judges good enough.
//!   - strict order: Algorithm 1 -> Algorithm 2 (our stream + the finished Helius trace of the funder) -> ML -> store;
//!     a transfer whose funder is not traced yet waits, and its funder is queued for `ftrace`;
//!   - no known-creator path, no 1 hour expiry: a card stays until its wallet creates a coin;
//!   - ML-1 (p_create of the transfer) must reach `alg4_min_p_create` (config/intel.toml);
//!   - without an installed ML-2 (owner 12 Dec): every wallet that passed everything before ML-2 is listed
//!     (buy-all), reason "LAYAK: no ML-2 yet"; once an ML-2 passes its test, it decides;
//!   - everything that is NOT listed goes to the training archive `transfer_archive` with the reason, never to RAM.
//!
//! Writes /dev/shm/wallet_intel/exec_cards.tsv in the VPS RAM (what `live sniper` loads into RAM), DuckDB tables exec_cards and
//! transfer_archive, and the funnel report reports/intel/ml/corong.md.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::Command;

use intel::alg4::{self, Card, TreeModel};

fn duck(args: &[&str]) -> Result<String, String> {
    for i in 0..20 {
        let o = Command::new(intel::clean::DUCK).args(args).output().map_err(|e| e.to_string())?;
        if o.status.success() {
            return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
        }
        let e = String::from_utf8_lossy(&o.stderr).into_owned();
        if !(e.contains("being used by another process") || e.contains("lock")) || i == 19 {
            return Err(e.chars().take(400).collect());
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
    unreachable!()
}

fn rows(sql: &str) -> Vec<Vec<String>> {
    duck(&["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", intel::clean::DB, "-c", sql])
        .expect("duckdb")
        .lines()
        .map(|l| l.split('\t').map(|v| v.trim_matches('"').to_string()).collect())
        .collect()
}

/// (p ML-2 shadow, p ML-1, funder, recipient, report, current reason)
type ShadowRow = (f64, f64, String, String, Vec<f64>, &'static str);

fn main() {
    let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").expect("config/intel.toml")).expect("config parse");
    let min_p = conf.get_f64("alg4_min_p_create").unwrap_or(0.05);
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let ml2 = TreeModel::load(alg4::ML2_PATH, &alg4::ml2_names());
    // newest ML-2 candidate even when it has not passed: its predictions are only reported, never decide RAM
    let shadow = TreeModel::load(alg4::ML2_SHADOW_PATH, &alg4::ml2_names());
    // the RAM guard: a sender whose earlier coins lost money for our fast trade is kept out of RAM (owner 11 Dec);
    // it blocks only once autotune has confirmed it on newer data, otherwise it is counted (shadow)
    let guard = intel::netfeat::RamGuard::load();
    let mut guard_shadow = 0usize;
    let mut shadow_rows: Vec<ShadowRow> = Vec::new();
    // first create of every wallet (fee payer / user / creator) -> a recipient that already created is done
    let mut created: HashMap<String, Vec<u64>> = HashMap::new();
    for r in rows("SELECT w, TRY_CAST(recv_ms AS BIGINT) t FROM (SELECT recv_ms, unnest([fee_payer, \"user\", creator]) w FROM launches) WHERE w IS NOT NULL AND t IS NOT NULL") {
        if let (Some(w), Some(t)) = (r.first(), r.get(1).and_then(|t| t.parse().ok())) {
            created.entry(w.clone()).or_default().push(t);
        }
    }
    // strict order (owner 11 Dec): Algorithm 1 -> Algorithm 2 (incl. the Helius trace) -> ML -> store.
    // The report is built from our stream AND the finished RPC traces; a funder whose trace is not finished waits.
    let mut net = intel::netfeat::NetIndex::with_ftrace().expect("network index");
    // our simulated fast trade on every followed coin: the sender record (report + guard) counts it, same as training
    if let Ok(coins) = intel::trade_label::load() {
        net.add_trade_results(intel::trade_label::results(&coins, intel::trade_label::active_exit().0));
    }
    let trace = intel::netfeat::trace_state();
    let helius = std::fs::read_to_string(".rpc.env").unwrap_or_default().lines().any(|l| l.split_once('=').is_some_and(|(k, v)| k.trim() == "HELIUS_RPC_URL" && !v.trim().is_empty()));
    // funders already waiting in ftrace's queue (DuckDB table + this hour's staging files)
    let mut queued: std::collections::HashSet<String> = rows("SELECT DISTINCT funder FROM funder_queue").into_iter().filter_map(|r| r.into_iter().next()).collect();
    if let Ok(rd) = std::fs::read_dir("data/intel/live/staging/funder_queue") {
        for e in rd.flatten() {
            queued.extend(std::fs::read_to_string(e.path()).unwrap_or_default().lines().skip(1).filter_map(|l| l.split('\t').next().map(String::from)));
        }
    }
    let mut enqueue: Vec<String> = Vec::new();
    let mut log: Vec<String> = Vec::new();
    let scored = rows("SELECT sig, TRY_CAST(recv_ms AS BIGINT), \"from\", \"to\", coalesce(TRY_CAST(lamports AS DOUBLE), 0) / 1e9, coalesce(TRY_CAST(p_create AS DOUBLE), 0), coalesce(lamports, '0') FROM ml_scores WHERE TRY_CAST(recv_ms AS BIGINT) IS NOT NULL ORDER BY 2");
    let (mut cards, mut archive): (HashMap<String, Card>, Vec<String>) = (HashMap::new(), Vec::new());
    let mut why_count: HashMap<&str, u64> = HashMap::new();
    for r in &scored {
        let [sig, t, from, to, sol, pc, lamports] = r.as_slice() else { continue };
        let (Ok(t), Ok(sol), Ok(pc)) = (t.parse::<u64>(), sol.parse::<f64>(), pc.parse::<f64>()) else { continue };
        let alg2 = trace.get(from).is_some_and(|s| intel::netfeat::alg2_done(&s.0, s.1));
        let rep = net.report(from, to, t, sol);
        let p_good = if alg2 { ml2.as_ref().map(|m| m.p(&rep)) } else { None };
        let why = if created.get(to).is_some_and(|v| v.iter().any(|&c| c > t)) {
            "already created a coin (card done)"
        } else if !alg2 {
            if queued.insert(from.clone()) {
                enqueue.push(format!("{from}\t{t}\t{lamports}\t{to}\t{pc:.6}"));
            }
            "waiting for Algorithm 2 (Helius history not finished)"
        } else if guard.blocks(&net.history(from, to, t)) {
            "Algorithm 2: bad track record (our trades on its old coins lose)"
        } else if pc < min_p {
            "ML-1: create probability below the limit"
        } else if ml2.is_none() {
            // owner 12 Dec: until an ML-2 passes its test, RAM holds EVERY wallet that passed Algorithm 1, Algorithm 2,
            // the RAM guard and ML-1 (buy-all averaged +15.5 % on the ML-2 rows; simulation only, no order is sent)
            "LAYAK: no ML-2 yet (every ML-1 pass)"
        } else if ml2.as_ref().is_some_and(|m| p_good.unwrap_or(0.0) < m.threshold) {
            "ML-2: sender report card not good enough"
        } else {
            "LAYAK"
        };
        *why_count.entry(why).or_default() += 1;
        guard_shadow += (alg2 && !guard.active && guard.rejects(&net.history(from, to, t))) as usize;
        let p_shadow = if alg2 { shadow.as_ref().map(|m| m.p(&rep)) } else { None };
        if let Some(p) = p_shadow {
            shadow_rows.push((p, pc, from.clone(), to.clone(), rep.clone(), why));
        }
        // evaluation log (owner 11 Dec): EVERY decision, good or bad, with the model that made it
        log.push(format!("{sig}\t{t}\t{from}\t{to}\t{sol}\t{pc:.6}\t{}\t{}\t{}\t{}\t{why}",
            p_good.map_or("-".into(), |p| format!("{p:.6}")), p_shadow.map_or("-".into(), |p| format!("{p:.6}")),
            p_good.and(ml2.as_ref()).map_or("-", |m| m.name.as_str()), p_shadow.and(shadow.as_ref()).map_or("-", |m| m.name.as_str())));
        if why.starts_with("LAYAK") {
            let c = Card { wallet: to.clone(), funder: from.clone(), sol, funded_ms: t, p_create: pc, p_good: p_good.unwrap_or(0.0), rep };
            if cards.get(to).is_none_or(|o| o.p_good < c.p_good) {
                cards.insert(to.clone(), c);
            }
        } else {
            archive.push(format!("{sig}\t{t}\t{from}\t{to}\t{sol}\t{pc:.6}\t{}\t{}\t{why}", p_good.map_or("-".into(), |p| format!("{p:.6}")), p_shadow.map_or("-".into(), |p| format!("{p:.6}"))));
        }
    }
    // RAM file first (atomic rename), then the DuckDB copies
    let _ = std::fs::create_dir_all(std::path::Path::new(alg4::CARDS_PATH).parent().expect("cards dir"));
    let mut text = Card::header();
    let mut list: Vec<&Card> = cards.values().collect();
    list.sort_by(|a, b| b.p_good.total_cmp(&a.p_good));
    for c in &list {
        text.push('\n');
        text.push_str(&c.to_line());
    }
    text.push('\n');
    let tmp = format!("{}.tmp", alg4::CARDS_PATH);
    std::fs::write(&tmp, &text).expect("write cards");
    std::fs::rename(&tmp, alg4::CARDS_PATH).expect("publish cards");
    let ap = "data/intel/models/_transfer_archive.tsv";
    let mut at = String::from("sig\trecv_ms\tfrom\tto\tsol\tp_create\tp_good\tp_good_shadow\treason\n");
    for l in &archive {
        at.push_str(l);
        at.push('\n');
    }
    std::fs::write(ap, at).expect("write archive");
    duck(&["-no-agent", intel::clean::DB, "-c", &format!(
        "CREATE OR REPLACE TABLE exec_cards AS SELECT *, {now_ms}::BIGINT written_ms FROM read_csv('{}', delim='\\t', header=true, all_varchar=true, quote='');
         CREATE OR REPLACE TABLE transfer_archive AS SELECT * FROM read_csv('{ap}', delim='\\t', header=true, all_varchar=true, quote='');",
        alg4::CARDS_PATH)]).expect("write exec_cards / transfer_archive");
    let _ = std::fs::remove_file(ap);
    // decision log: append only what is new. Key = (sig, from, to, reason, model, shadow model): a transfer gets a
    // new row only when its decision or the model deciding it changed; re-running never doubles a row.
    let lp = "data/intel/models/_decision_log.tsv";
    let mut lt = String::from("sig\trecv_ms\tfrom\tto\tsol\tp_create\tp_good\tp_good_shadow\tmodel\tshadow_model\treason\n");
    for l in &log {
        lt.push_str(l);
        lt.push('\n');
    }
    std::fs::write(lp, lt).expect("write decision log");
    duck(&["-no-agent", intel::clean::DB, "-c", &format!(
        "CREATE TABLE IF NOT EXISTS ml_decision_log (sig VARCHAR, recv_ms VARCHAR, \"from\" VARCHAR, \"to\" VARCHAR, sol VARCHAR, p_create VARCHAR, p_good VARCHAR, p_good_shadow VARCHAR, model VARCHAR, shadow_model VARCHAR, reason VARCHAR, decided_ms BIGINT);
         INSERT INTO ml_decision_log SELECT DISTINCT ON (n.sig, n.\"from\", n.\"to\", n.reason, n.model, n.shadow_model) n.*, {now_ms}::BIGINT FROM read_csv('{lp}', delim='\\t', header=true, all_varchar=true, quote='') n
         WHERE NOT EXISTS (SELECT 1 FROM ml_decision_log o WHERE o.sig = n.sig AND o.\"from\" = n.\"from\" AND o.\"to\" = n.\"to\" AND o.reason = n.reason AND o.model = n.model AND o.shadow_model = n.shadow_model);")]).expect("append decision log");
    let _ = std::fs::remove_file(lp);
    let logged = rows(&format!("SELECT count(*), count(*) FILTER (decided_ms = {now_ms}) FROM ml_decision_log"));
    let (log_all, log_new) = logged.first().map_or(("?".to_string(), "?".to_string()), |r| (r.first().cloned().unwrap_or_default(), r.get(1).cloned().unwrap_or_default()));
    // funders that still need Algorithm 2 go to ftrace's queue (one row per funder, never twice)
    if !enqueue.is_empty() {
        let st = intel::store::Store::open(std::path::Path::new("data/intel/live")).expect("store");
        st.append_rows("staging", "funder_queue", now_ms / intel::types::HOUR, &enqueue).expect("queue for Algorithm 2");
    }
    // funnel report
    let mut r = format!("# Funnel: transfer (Alg 1) -> sender history (Alg 2) -> ML-1 -> ML-2 -> RAM (execcards {now_ms})\n\n");
    let _ = writeln!(r, "Strict order: a new transfer is scored by ML-2 and stored only AFTER Algorithm 2 (Helius history) has finished for its sender.\n\n- Helius in .rpc.env: **{}**\n- senders fully traced: {}\n- new senders sent to the Algorithm 2 queue this time: {}\n",
        if helius { "yes" } else { "NOT SET (every transfer waits)" }, trace.values().filter(|s| intel::netfeat::alg2_done(&s.0, s.1)).count(), enqueue.len());
    let _ = writeln!(r, "| stage | count |\n|---|--:|\n| candidate transfers scored by ML-1 (`ml_scores`) | {} |", scored.len());
    let mut wc: Vec<(&&str, &u64)> = why_count.iter().collect();
    wc.sort_by(|a, b| b.1.cmp(a.1));
    for (w, n) in wc {
        let _ = writeln!(r, "| {w} | {n} |");
    }
    let _ = writeln!(r, "| **wallets in RAM (exec_cards)** | **{}** |\n", cards.len());
    let _ = writeln!(r, "- RAM guard (Algorithm 2): reject a sender if >= {} of our trades on its old coins (including via parent wallets) average <= {:+.0} %; {}\n- ML-1 limit (`alg4_min_p_create`): {min_p}\n- ML-2: {}\n- Algorithm 4: a wallet in RAM that creates a coin = BUY at once (no more analysis, no ML-3)\n- the rejected ones are only stored in DuckDB `transfer_archive` (training material), not loaded into RAM.\n- evaluation log `ml_decision_log` (ALL decisions, good and bad, with the model that decided): {log_all} rows, {log_new} new this time.\n- no buy order is sent by the program yet: `live sniper` records BUY/SKIP decisions in `alg4_hits`.",
        guard.min_trades, guard.max_mean * 100.0, if guard.active { "ACTIVE (blocking)".to_string() } else { format!("shadow mode (not passed yet, not blocking; would reject {guard_shadow} transfers)") },
        ml2.as_ref().map_or("has not passed its test (list empty)".to_string(), |m| format!("{} (threshold {:.3})", m.name, m.threshold)));
    // shadow predictions: what ML-2 WOULD decide for every transfer whose funder finished Algorithm 2
    match &shadow {
        None => r.push_str("\n## ML-2 predictions (shadow)\n\nNo shadow model yet (autotune has not saved one).\n"),
        Some(m) => {
            let thr = m.threshold;
            let yes = shadow_rows.iter().filter(|x| x.0 >= thr).count();
            let _ = writeln!(r, "\n## ML-2 predictions (shadow): {}\n\nProbability that the recipient wallet's coin rises >= {}x, from the sender report card (gRPC + Helius). **Prediction only: does not decide RAM** until the model passes its test.\n\n- transfers whose sender finished Algorithm 2: {}\n- threshold (from validation data): {thr:.3} -> would go into RAM: **{yes}**, not: {}\n",
                m.name, intel::netfeat::MOON_X, shadow_rows.len(), shadow_rows.len() - yes);
            shadow_rows.sort_by(|a, b| b.0.total_cmp(&a.0));
            let short = |w: &str| format!("{}..{}", &w[..4.min(w.len())], &w[w.len().saturating_sub(4)..]);
            let back = |x: f64| (x.exp() - 1.0).round();
            r.push_str("| ML-2 probability | ML-1 probability | sender | recipient | creators funded before | their coins | bad coins / finished | shadow decision | status now |\n|--:|--:|---|---|--:|--:|--:|---|---|\n");
            // one line per (funder, recipient): its best-scored transfer
            let mut shown = std::collections::HashSet::new();
            for (p, pc, f, t, rep, why) in shadow_rows.iter().filter(|x| shown.insert((x.2.clone(), x.3.clone()))).take(20) {
                let k = back(rep[6]);
                let bad = if k > 0.0 { format!("{} / {k}", (rep[8] * (k + 2.0) - 1.0).round()) } else { "- (none yet)".to_string() };
                let _ = writeln!(r, "| {:.1} % | {:.1} % | {} | {} | {} | {} | {bad} | {} | {why} |", p * 100.0, pc * 100.0, short(f), short(t), back(rep[1]), back(rep[5]), if *p >= thr { "KEEP" } else { "no" });
            }
        }
    }
    let _ = std::fs::create_dir_all("reports/intel/ml");
    std::fs::write("reports/intel/ml/corong.md", &r).expect("write report");
    print!("{r}");
}
