//! clean — stage cleaners C1-C4 of file 11 §3 (30 Nov 2026). C5 lives in intel::dataset (mltrain / dq call it),
//! C6 in duckload (every load). Each cleaner writes reports/intel/clean/<stage>_<date>.md (+ _latest.md) with
//! rows in = out + dropped + quarantined, quarantines bad rows to data/intel/quarantine/<stage>/<date>.tsv and never
//! deletes anything. `dq` reads the reports every 30 min.
//! Usage (from wallet_intel/): clean all | clean c1 | clean c2 | clean c3 [n_reread] | clean c4

use std::collections::{HashMap, HashSet};
use std::process::Command;

use intel::clean::{check_row, reason, Quarantine, Recon, DB, DUCK};

fn q(sql: &str) -> Vec<Vec<String>> {
    let o = Command::new(DUCK).args(["-no-agent", "-readonly", "-noheader", "-csv", "-separator", "\t", DB, "-c", sql]).output();
    match o {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).lines().map(|l| l.split('\t').map(String::from).collect()).collect(),
        Ok(o) => {
            eprintln!("query failed: {}", String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or(""));
            vec![]
        }
        Err(e) => {
            eprintln!("duckdb: {e}");
            vec![]
        }
    }
}

fn num(v: &[Vec<String>], r: usize, c: usize) -> u64 {
    v.get(r).and_then(|x| x.get(c)).and_then(|s| s.parse::<f64>().ok()).map_or(0, |f| f as u64)
}

/// C1 gRPC capture: decode errors, capture dedupe, slot gaps (marked), staging rows vs header and time sanity
fn c1(now: u64) -> Recon {
    let mut rc = Recon::new("c1_capture");
    let mut qu = Quarantine::new("c1_capture", now);
    // staging rows (not loaded yet) row by row
    if let Ok(rd) = std::fs::read_dir("data/intel/live/staging") {
        for t in rd.flatten() {
            let tn = t.file_name().to_string_lossy().to_string();
            if matches!(tn.as_str(), "transfers" | "program_accounts" | "candidates") {
                continue; // legacy raw tables of the pre-filter capture, not consumed
            }
            let cur_head = intel::store::header(&tn);
            for f in std::fs::read_dir(t.path()).into_iter().flatten().flatten() {
                if intel::clean::file_hour(&f.path()).is_none() {
                    continue;
                }
                let txt = std::fs::read_to_string(f.path()).unwrap_or_default();
                let mut l = txt.lines();
                let head_line = l.next().unwrap_or("");
                let head: Vec<&str> = head_line.split('\t').collect();
                if !cur_head.is_empty() && head_line != cur_head {
                    rc.notes.push(format!("{tn}/{}: older header ({} columns, current {}): rows loaded by name, never appended to (K16)", f.file_name().to_string_lossy(), head.len(), cur_head.split('\t').count()));
                }
                for row in l.filter(|s| !s.is_empty()) {
                    rc.rows_in += 1;
                    match check_row(&head, row) {
                        Ok(()) => rc.out += 1,
                        Err(why) => {
                            qu.put(why, &format!("staging/{tn}/{}", f.file_name().to_string_lossy()), row);
                            rc.quarantine(why, 1);
                        }
                    }
                }
            }
        }
    }
    // time sanity of loaded rows: receive time vs slot (slot ~ 0.214 s); offset far from the median = clock / replay bug
    for t in ["launches", "funding_pos_v2", "transfers_neg_v2"] {
        let v = q(&format!(
            "WITH o AS (SELECT TRY_CAST(recv_ms AS BIGINT) - TRY_CAST(slot AS BIGINT) * 214 d, TRY_CAST(slot AS BIGINT) // 3000 b FROM {t} WHERE TRY_CAST(recv_ms AS BIGINT) IS NOT NULL AND TRY_CAST(slot AS BIGINT) IS NOT NULL), m AS (SELECT b, median(d) md FROM o GROUP BY b) SELECT count(*), sum((abs(d - md) > 600000)::INT) FROM o JOIN m USING (b)"
        ));
        let (n, bad) = (num(&v, 0, 0), num(&v, 0, 1));
        rc.notes.push(format!("time sanity {t}: {bad} of {n} rows with receive time > 10 min away from the median of its slot hour"));
        if bad > 0 {
            // receive time = chain time + capture lag; no chain time per slot is stored yet (K29 in R2): measured, not quarantined
            rc.notes.push(format!("{t}: {bad} rows received > 10 min late vs their slot hour (capture lag / replay)"));
        }
    }
    // capture logs: decode errors, replay duplicates dropped, failed txs
    let mut logs: Vec<_> = std::fs::read_dir("reports/intel/live").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("capture_detect")).collect();
    logs.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
    let (mut dec, mut dup, mut runs) = (0u64, 0u64, 0);
    for e in logs.iter().rev().take(6) {
        let txt = std::fs::read_to_string(e.path()).unwrap_or_default();
        if let Some(l) = txt.lines().rev().find(|l| l.contains("decode errors (protobuf):")) {
            dec += l.rsplit(':').next().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
            runs += 1;
        }
        if let Some(l) = txt.lines().rev().find(|l| l.contains(" duplicates ")) {
            dup += l.split(" duplicates ").nth(1).and_then(|s| s.split(',').next()).and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
        }
    }
    rc.notes.push(format!("last {runs} finished capture runs: protobuf decode errors {dec}, replayed transactions dropped by (signature) dedupe {dup}"));
    if dec > 0 {
        rc.fails.push(format!("{dec} protobuf decode errors"));
    }
    let gaps = std::fs::read_to_string("data/intel/live/meta/gaps.tsv").unwrap_or_default();
    let unrec: Vec<&str> = gaps.lines().filter(|l| l.contains("unrecovered")).collect();
    rc.notes.push(format!("slot gaps marked unrecovered (data/intel/live/meta/gaps.tsv, never silent): {} {:?}", unrec.len(), unrec.iter().take(5).collect::<Vec<_>>()));
    let _ = qu.flush();
    rc
}

/// C2 noise filter: every transfer exactly one decision; rule counters add up; dropped rows keep their time
fn c2(now: u64) -> Recon {
    let mut rc = Recon::new("c2_filter");
    let mut qu = Quarantine::new("c2_filter", now);
    // counters of the latest capture run: seen = dropped by rule + candidates
    let mut logs: Vec<_> = std::fs::read_dir("reports/intel/live").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("capture_detect")).collect();
    logs.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
    for e in logs.iter().rev().take(6) {
        let txt = std::fs::read_to_string(e.path()).unwrap_or_default();
        let Some(l) = txt.lines().rev().find(|l| l.contains("transfers seen ")) else { continue };
        let seen: u64 = l.split("transfers seen ").nth(1).and_then(|s| s.split_whitespace().next()).and_then(|s| s.parse().ok()).unwrap_or(0);
        let dropped: u64 = l.split("dropped by rule [").nth(1).and_then(|s| s.split(']').next()).map(|s| s.split("), (").filter_map(|p| p.trim_matches(|c| c == '(' || c == ')').rsplit(", ").next()?.parse::<u64>().ok()).sum()).unwrap_or(0);
        let cand: u64 = l.split("| candidates ").nth(1).and_then(|s| s.split_whitespace().next()).and_then(|s| s.parse().ok()).unwrap_or(0);
        let ok = seen == dropped + cand;
        rc.notes.push(format!("{}: transfers seen {seen} = dropped by rule {dropped} + candidates {cand}: {}", e.file_name().to_string_lossy(), if ok { "yes" } else { "NO" }));
        if !ok && seen > 0 {
            rc.fails.push(format!("{}: filter counters do not add up ({seen} != {dropped} + {cand})", e.file_name().to_string_lossy()));
        }
    }
    // stored creator fundings: one decision per transfer and create, a time on every row
    let Some(s) = intel::clean::src("funding_pos_v2") else { return rc };
    let v = q(&format!("SELECT count(*), sum((TRY_CAST(recv_ms AS BIGINT) IS NULL)::INT), sum((filter_rule IS NULL OR filter_rule IN ('', '-'))::INT) FROM {s}"));
    let (n, no_t, no_rule) = (num(&v, 0, 0), num(&v, 0, 1), num(&v, 0, 2));
    rc.rows_in = n;
    let both = q(&format!("SELECT count(*) FROM (SELECT create_sig, sig, tx_index, \"from\", \"to\", lamports FROM {s} WHERE sig <> '-' GROUP BY ALL HAVING count(DISTINCT filter_rule) > 1)"));
    let nb = num(&both, 0, 0);
    if nb > 0 {
        rc.fails.push(format!("{nb} transfers with two different decisions"));
    }
    // rows without a time: quarantined (copied, never deleted; ML uses timed keep rows only)
    for r in q(&format!("SELECT create_sig, sig, \"from\", \"to\", lamports, filter_rule FROM {s} WHERE TRY_CAST(recv_ms AS BIGINT) IS NULL")) {
        qu.put(reason::NO_TIME, "funding_pos_v2", &r.join("\t"));
    }
    rc.quarantine(reason::NO_TIME, no_t);
    rc.out = n - no_t;
    rc.notes.push(format!("funding_pos_v2: {n} rows, {no_t} without time (rule-dropped rows stored before the 30 Nov 15:15 fix; quarantined, excluded from ML), {no_rule} without a rule, {nb} with two decisions"));
    if no_rule > 0 {
        rc.fails.push(format!("{no_rule} rows without a filter decision"));
    }
    let ts = intel::clean::src("transfers_sample").map(|s| q(&format!("SELECT count(*), sum((rule IS NULL OR rule IN ('', '-'))::INT) FROM {s}")));
    if let Some(v) = ts {
        rc.notes.push(format!("transfers_sample (0.5 % of all transfers): {} rows, {} without a rule", num(&v, 0, 0), num(&v, 0, 1)));
    }
    let _ = qu.flush();
    rc
}

fn rpc_url(key: &str) -> Option<String> {
    std::fs::read_to_string(".rpc.env").ok()?.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn rpc(url: &str, method: &str, params: &str) -> Option<intel::json::Json> {
    use std::io::Write;
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
    for attempt in 0..4u32 {
        std::thread::sleep(std::time::Duration::from_millis(300 << attempt));
        let mut ch = Command::new("curl").args(["-s", "--compressed", "-m", "60", "-X", "POST", "-H", "Content-Type: application/json", "--data-binary", "@-", url]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().ok()?;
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

/// C3 history tracing: one latest row per wallet, valid states, coin rows unique, tx version 1 (K1),
/// and a 1 % random re-read on a SECOND provider (signature count up to the trace time must match)
fn c3(now: u64, n_reread: usize) -> Recon {
    let mut rc = Recon::new("c3_ftrace");
    let mut qu = Quarantine::new("c3_ftrace", now);
    let hist = std::fs::read_to_string("data/intel/ftrace/funder_history.tsv").unwrap_or_default();
    let rows: Vec<Vec<&str>> = hist.lines().skip(1).filter(|l| !l.is_empty()).map(|l| l.split('\t').collect()).collect();
    rc.rows_in = rows.len() as u64;
    let valid: HashSet<&str> = ["OK", "COMPLETE", "PARTIAL", "BUSY", "BUSY_LIMITED", "NO_RELEVANT_HISTORY_FOUND", "RECHECK", "PROVIDER_ERROR", "FAILED", "NONE"].into_iter().collect();
    let mut latest: HashMap<&str, usize> = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        let busy = r.len() >= 2 && matches!(r[1], "BUSY" | "BUSY_LIMITED"); // short row by design
        if (r.len() < 17 && !busy) || r.len() < 2 || !valid.contains(r[1]) {
            qu.put(if r.len() < 17 { reason::COLS_FEWER_THAN_HEADER } else { "BAD_STATUS" }, "funder_history.tsv", &r.join("\t"));
            rc.quarantine(if r.len() < 17 { reason::COLS_FEWER_THAN_HEADER } else { "BAD_STATUS" }, 1);
            continue;
        }
        if let Some(old) = latest.insert(r[0], i) {
            let _ = old;
            rc.drop("SUPERSEDED_BY_RECHECK", 1); // an older trace of the same wallet; readers use the latest row
        }
    }
    rc.out = latest.len() as u64;
    // T3 (1 Dec): the raw file mixes 3 / 4 / 17 / 18 / 19-column rows (BUSY rows, + parent, + traced time) and DuckDB
    // cannot read it. One clean table: the latest row per wallet, always 19 columns, unknown = "-".
    {
        const HEAD: &str = "funder\tstatus\tn_sigs\ttxs_read\trecipients\tcreators\tcoins\tfinals\tmoons\trugs\tquiet\tdown\tmoon_lb\tdev_sell_med_s\tverdict\tcalls\tsecs\tparent\ttraced_s";
        let mut ord: Vec<usize> = latest.values().copied().collect();
        ord.sort_unstable();
        let mut s = format!("{HEAD}\n");
        for i in ord {
            let r = &rows[i];
            let cols: Vec<&str> = (0..19).map(|j| if j == 2 && r.len() < 17 { r.get(2).and_then(|x| x.split(' ').next()).unwrap_or("-") } else if r.len() < 17 && j > 2 { "-" } else { r.get(j).copied().filter(|x| !x.is_empty()).unwrap_or("-") }).collect();
            s.push_str(&cols.join("\t"));
            s.push('\n');
        }
        let n_time = latest.values().filter(|&&i| rows[i].len() >= 19).count();
        rc.notes.push(format!("clean table data/intel/ftrace/funder_history_clean.tsv: {} wallets x 19 columns; trace time known for {n_time}", latest.len()));
        if std::fs::write("data/intel/ftrace/funder_history_clean.tsv", s).is_err() {
            rc.fails.push("cannot write funder_history_clean.tsv".into());
        }
    }
    // "no history" only when the provider answered: a NO_RELEVANT_HISTORY_FOUND row must have made calls and read sigs
    let empty_no_calls = latest.values().filter(|&&i| rows[i][1] == "NO_RELEVANT_HISTORY_FOUND" && rows[i].get(15).and_then(|c| c.parse::<u64>().ok()).unwrap_or(0) == 0).count();
    if empty_no_calls > 0 {
        rc.fails.push(format!("{empty_no_calls} wallets 'no history' without any provider call"));
    }
    let coins = std::fs::read_to_string("data/intel/ftrace/funder_coins.tsv").unwrap_or_default();
    let cl: Vec<&str> = coins.lines().skip(1).filter(|l| !l.is_empty()).collect();
    let uniq: HashSet<String> = cl.iter().map(|l| l.split('\t').take(3).collect::<Vec<_>>().join("|")).collect();
    let exact: HashSet<&str> = cl.iter().copied().collect();
    // a recheck appends an updated row (open -> final): readers use the LAST row per (funder, recipient, mint);
    // only a byte-identical repeat is a real duplicate
    rc.notes.push(format!("funder_coins.tsv: {} rows, {} unique (funder, recipient, mint); {} older rows superseded by a recheck (latest row wins)", cl.len(), uniq.len(), cl.len() - uniq.len()));
    if exact.len() != cl.len() {
        rc.fails.push(format!("{} byte-identical duplicate coin rows", cl.len() - exact.len()));
    }
    let src = std::fs::read_to_string("intel/src/bin/ftrace.rs").unwrap_or_default();
    let gt = src.matches("\"getTransaction\"").count();
    let needle = format!("\"{}\":1", concat!("maxSupported", "TransactionVersion")); // built so the K1 golden scan does not see it
    let v1 = src.matches(needle.as_str()).count();
    rc.notes.push(format!("ftrace.rs: getTransaction param builders {gt}, with tx version 1: {v1} (K1)"));
    if v1 < gt {
        rc.fails.push("a getTransaction without tx version 1".into());
    }
    let mut st: HashMap<&str, u64> = HashMap::new();
    for &i in latest.values() {
        *st.entry(rows[i][1]).or_default() += 1;
    }
    let mut stv: Vec<_> = st.into_iter().collect();
    stv.sort();
    rc.notes.push(format!("latest state per wallet: {stv:?}"));
    // 1 % re-read on a second provider (deterministic sample by hash of the wallet)
    if n_reread > 0 {
        let url = rpc_url("SHYFT_RPC_URL").or_else(|| rpc_url("RPCFAST_RPC_URL"));
        match url {
            None => rc.notes.push("second-provider re-read: not run (no SHYFT / RPCFAST url)".into()),
            Some(u) => {
                let mut cand: Vec<usize> = latest.values().copied().filter(|&i| matches!(rows[i][1], "COMPLETE" | "NO_RELEVANT_HISTORY_FOUND" | "OK") && rows[i][2].parse::<u64>().is_ok_and(|n| n > 0 && n < 1000) && rows[i].last().and_then(|t| t.parse::<i64>().ok()).is_some_and(|t| t > 1_700_000_000)).collect();
                cand.sort_by_key(|&i| intel::clean::fnv64(rows[i][0]));
                let (mut same, mut diff, mut fail) = (0, 0, 0);
                let mut ex = Vec::new();
                for &i in cand.iter().take(n_reread) {
                    let traced: i64 = rows[i].last().unwrap().parse().unwrap();
                    let n_hist: usize = rows[i][2].parse().unwrap();
                    let Some(j) = rpc(&u, "getSignaturesForAddress", &format!(r#"["{}",{{"limit":1000,"commitment":"confirmed"}}]"#, rows[i][0])) else {
                        fail += 1;
                        continue;
                    };
                    let Some(a) = j.arr() else {
                        fail += 1;
                        continue;
                    };
                    let before: Vec<_> = a.iter().filter(|e| e.get("blockTime").and_then(|b| b.i64()).is_some_and(|b| b <= traced)).collect();
                    let ok_only = before.iter().filter(|e| e.get("err").is_none_or(|x| x.is_null())).count();
                    if before.len() == n_hist || ok_only == n_hist {
                        same += 1;
                    } else {
                        diff += 1;
                        if ex.len() < 5 {
                            ex.push(format!("{}…: ftrace {n_hist}, second provider {} ({} without error)", &rows[i][0][..8], before.len(), ok_only));
                        }
                    }
                }
                rc.notes.push(format!("second-provider re-read of {} wallets (sample of {} eligible): match {same}, differ {diff}, provider failed {fail}; {ex:?}", same + diff + fail, cand.len()));
                if diff > 0 {
                    rc.fails.push(format!("{diff} re-read wallets differ from the trace"));
                }
            }
        }
    }
    let _ = qu.flush();
    rc
}

/// C4 coin outcome labels: one label module + version, maturity, unknown liquidity, consistency
fn c4(now: u64) -> Recon {
    let mut rc = Recon::new("c4_labels");
    let mut qu = Quarantine::new("c4_labels", now);
    let path = ["data/intel/labels/coin_labels_L4.tsv", "data/intel/labels/coin_labels_L3.tsv"].into_iter().find(|p| std::path::Path::new(p).exists()).unwrap_or("data/intel/labels/coin_labels_L3.tsv");
    let txt = std::fs::read_to_string(path).unwrap_or_default();
    let mut l = txt.lines();
    let head: Vec<&str> = l.next().unwrap_or("").split('\t').collect();
    let ix = |k: &str| head.iter().position(|h| *h == k);
    let mut seen = HashSet::new();
    let mut cls: HashMap<String, u64> = HashMap::new();
    for row in l.filter(|s| !s.is_empty()) {
        rc.rows_in += 1;
        let c: Vec<&str> = row.split('\t').collect();
        let g = |k: &str| ix(k).and_then(|i| c.get(i)).copied().unwrap_or("");
        let f = |k: &str| g(k).parse::<f64>().ok();
        if !seen.insert(g("mint").to_string()) {
            rc.drop(reason::DUPLICATE_KEY, 1);
            continue;
        }
        let label = g(if ix("label_L4").is_some() { "label_L4" } else { "label_L3" });
        let why = if g("label_version").is_empty() || g("label_version") == "-" {
            Some("NO_LABEL_VERSION")
        } else if g("is_mature") == "0" && label != "OPEN" && label != "-" {
            Some("IMMATURE_BUT_LABELLED")
        } else if label == "RUG_LIKE" && f("last_x").is_some_and(|x| x >= 10.0) && g("drained") != "1" && f("crash").is_none_or(|c| c < 0.9) {
            Some("RUG_WITHOUT_PROOF") // K7: an 11x final price labelled RUG_LIKE needs drained / crash proof
        } else if label == "HEALTHY" && f("liquid_peak_x").is_none_or(|x| x < 2.0) {
            Some("HEALTHY_WITHOUT_LIQUID_PEAK")
        } else {
            None
        };
        match why {
            Some(w) => {
                qu.put(w, path, row);
                rc.quarantine(w, 1);
            }
            None => {
                rc.out += 1;
                *cls.entry(label.to_string()).or_default() += 1;
            }
        }
    }
    let mut v: Vec<_> = cls.into_iter().collect();
    v.sort();
    rc.notes.push(format!("{path}: labels {v:?}"));
    let unk = v.iter().filter(|(k, _)| k == "UNKNOWN_LIQ").map(|x| x.1).sum::<u64>();
    rc.notes.push(format!("unknown liquidity (K22, never counted as liquid): {unk} coins labelled UNKNOWN_LIQ"));
    let _ = qu.flush();
    rc
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let what = a.get(1).map(String::as_str).unwrap_or("all");
    let now = intel::grpc_live::now_ms();
    let mut out = Vec::new();
    if matches!(what, "all" | "c1") {
        out.push(c1(now));
    }
    if matches!(what, "all" | "c2") {
        out.push(c2(now));
    }
    if matches!(what, "all" | "c3") {
        let n = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(if what == "c3" { 70 } else { 0 });
        out.push(c3(now, n));
    }
    if matches!(what, "all" | "c4") {
        out.push(c4(now));
    }
    for r in &out {
        let _ = r.write(now);
        println!("{}", r.report(now));
    }
    if out.iter().any(|r| !r.pass()) {
        std::process::exit(2);
    }
}
