//! REAL data tools (no synthetic data). Run from wallet_intel/. Endpoints/keys come from .rpc.env
//! (names only are ever printed).
//!   live probe                 — replay depth of the gRPC provider (from_slot ladder)
//!   live capture <minutes>     — Yellowstone S1 (Pump.fun + PumpSwap) + S2 (System) into data/intel/live
//!   live shred <minutes>       — ShredStream proxy: entries/s, Pump creates seen, first-seen times
//!   live sniper <minutes>      — Algorithm 4: every Pump create on ShredStream is looked up in the RAM list
//!                                (exec_cards.tsv); a wallet in RAM = BUY at once; decisions -> staging alg4_hits
//!   live udp <seconds>         — count raw shred UDP packets on the registered port
//!   live analyze               — loader + pipeline on the captured real data; writes reports/intel/live/
#![allow(clippy::type_complexity)]

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::time::Instant;

use intel::capture::{Engine, SourceMsg, TxSource};
use intel::codec::b58_encode;
use intel::decode::Programs;
use intel::grpc_live::{self, now_ms, GrpcSource};
use intel::h2::H2;
use intel::loader;
use intel::stats;
use intel::store::Store;
use intel::types::*;

fn env() -> HashMap<String, String> {
    std::fs::read_to_string(".rpc.env").unwrap_or_default().lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()
}

fn programs() -> Programs {
    let v = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("vendor");
    Programs::load(&std::fs::read_to_string(v.join("pump.json")).unwrap(), &std::fs::read_to_string(v.join("pump_amm.json")).unwrap()).unwrap()
}

fn source(e: &HashMap<String, String>, pr: &Programs, minutes: u64, with_s2: bool) -> GrpcSource {
    let mut filters = vec![("s1".to_string(), vec![b58_encode(&pr.pump_id), b58_encode(&pr.amm_id)])];
    if with_s2 {
        filters.push(("s2".to_string(), vec![b58_encode(&pr.system_id)]));
    }
    GrpcSource::new(e["GRPC_ADDR"].clone(), filters, minutes)
}

/// 30 Nov fix: s2 = System Program minus txs touching Token / Token-2022 / Pump.fun / PumpSwap (swaps; Pump txs
/// still come through s1), successful txs only. Full s2 lagged ~2,880 slots in 10 min (STEP_LOG 30 Nov 05:50).
const PUMP_MINT_AUTHORITY: &str = "TSLvdd1pWpHVjahSpsvCXUbgwsL3JAcvokwaKt1eokM";
const S2_EXCLUDE: [&str; 2] = ["TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA", "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb"];
fn source_lean(e: &HashMap<String, String>, pr: &Programs, minutes: u64) -> GrpcSource {
    let mut g = source(e, pr, minutes, true);
    let mut ex: Vec<String> = S2_EXCLUDE.iter().map(|s| s.to_string()).collect();
    ex.push(b58_encode(&pr.pump_id));
    ex.push(b58_encode(&pr.amm_id));
    // 30 Nov 14:00 (G9): txs touching a Jito tip account are dropped AT THE SERVER. Evidence: the stream needs
    // ~0.35 MB/s average, the link delivers ~0.56 MB/s at most (drain while catching up), bursts built lag up to
    // 731 s and the provider ended the stream (stops 12:47, 13:28). Jito-tip txs = 315,535 of 1,390,899 txs (23 %)
    // in capture 13; clean creator fundings carrying a tip = 11 of 820 (1.3 %, funding_pos_v2). Undo: file
    // config/keep_jito_txs.
    if !Path::new("config/keep_jito_txs").exists() {
        ex.extend(intel::live_sink::JITO_TIPS.iter().map(|s| s.to_string()));
    }
    g.exclude = vec![("s2".to_string(), ex)];
    g.failed_false = true;
    g
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let e = env();
    let pr = programs();
    let _ = std::fs::create_dir_all("reports/intel/live");
    match args.get(1).map(String::as_str) {
        Some("probe") => probe(&e, &pr),
        Some("capture") => {
            let min = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30);
            let g = match args.get(3).map(String::as_str) {
                Some("s1only") => source(&e, &pr, min, false),
                Some("lean") => source_lean(&e, &pr, min),
                // 30 Nov: s1 = Pump.fun CREATE txs only (mint-authority PDA; chkkey on real raw: 80/80 creates,
                // 2 of 146,697 other txs) + s2 lean. Full s1 (all Pump trades) cannot be followed on this link.
                Some("detect") => {
                    let mut g = source_lean(&e, &pr, min);
                    for f in g.filters.iter_mut().filter(|(n, _)| n == "s1") {
                        f.1 = vec![PUMP_MINT_AUTHORITY.to_string()];
                    }
                    g
                }
                Some("s2lean") => {
                    let mut g = source_lean(&e, &pr, min);
                    g.filters.retain(|(n, _)| n == "s2");
                    g
                }
                // T5 (1 Dec): for the Frankfurt VPS next to the gRPC node — s1 = ALL Pump.fun + PumpSwap txs (every
                // trade, so the slot-0..2 trades of every coin reach `early_trades`) + s2 lean, sink on. Too heavy for
                // the home link (~0.56 MB/s, see "detect" above).
                Some("detectfull") => source_lean(&e, &pr, min),
                _ => source(&e, &pr, min, true),
            };
            // `detect` / `detectfull`: live filter sink on (only funding_pos + sampled transfers_neg reach the disk)
            let sink = if matches!(args.get(3).map(String::as_str), Some("detect" | "detectfull")) {
                let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").expect("config/intel.toml")).expect("config parse");
                Some(intel::live_sink::SinkCfg::from_config(&conf).expect("sink config"))
            } else {
                None
            };
            capture(&pr, g, sink)
        }
        Some("shred") => shred(&e, &pr, args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10)),
        Some("sniper") => sniper(&e, &pr, args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60)),
        Some("udp") => udp(&e, args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20)),
        Some("analyze") => analyze(&pr),
        Some("backtest") => backtest(),
        Some("retention") => {
            let st = Store::open(Path::new("data/intel/live")).unwrap();
            let pol = intel::store::Policy { raw_keep_ms: 48 * HOUR, compact_keep_ms: 14 * DAY, candidate_keep_ms: 6 * HOUR };
            match intel::store::run_retention(&st, now_ms(), &pol, &HashSet::new()) {
                Ok(d) => println!("{} retention: {} partitions deleted", now_ms(), d.len()),
                Err(e) => println!("{} retention error: {e}", now_ms()),
            }
        }
        Some("checkcreate") => {
            use intel::funder::History;
            let st = Store::open(Path::new("data/intel/live")).unwrap();
            let mut h = Rpc { n: 0, errors: 0, last_raw: String::new() };
            let (mut n, mut ok) = (0, 0);
            for hr in st.hours("staging", "launches") {
                for line in st.read_rows("staging", "launches", hr).unwrap().into_iter().take(6) {
                    let f: Vec<&str> = line.split('\t').collect();
                    n += 1;
                    match h.tx(f[0]) {
                        Some(t) => { let c = intel::funder::creates_by(&t, &pr, f[10]); println!("{}: success {} logs {} creates_by_creator {}", &f[0][..8], t.success, t.logs.len(), c.len()); if !c.is_empty() { ok += 1; } }
                        None => println!("{}: getTransaction failed: {}", &f[0][..8], h.last_raw.chars().take(200).collect::<String>()),
                    }
                }
            }
            println!("detected {ok}/{n}");
        }
        Some("drain") => {
            // read-only throughput test: raw gRPC messages, no decode, no store (is the cap network/provider or us?)
            let secs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60);
            let mut g = source_lean(&e, &pr, 1);
            if args.get(3).map(String::as_str) == Some("gzip") {
                g.headers.push(("grpc-accept-encoding".into(), "gzip".into()));
            }
            let f: Vec<(&str, Vec<String>)> = g.filters.iter().map(|(n, a)| (n.as_str(), a.clone())).collect();
            let req = grpc_live::subscribe_request_ex(&f, &g.exclude, true, 1, None);
            let mut h = H2::connect(&g.addr, "/geyser.Geyser/Subscribe", &g.headers, &req, false).unwrap();
            let t0 = Instant::now();
            let (mut n, mut last_bt, mut slot) = (0u64, None, 0u64);
            while t0.elapsed().as_secs() < secs {
                let Ok(Some(m)) = h.next_message() else { break };
                n += 1;
                if let Some(grpc_live::Update::Msg(SourceMsg::BlockMeta { slot: s, block_time, .. })) = grpc_live::parse_update(&m, 0) {
                    slot = s;
                    last_bt = block_time.or(last_bt);
                }
            }
            let el = t0.elapsed().as_secs_f64();
            let lag = last_bt.map_or("-".into(), |b: i64| ((now_ms() / 1000) as i64 - b).to_string());
            let line = format!("drain {el:.0}s msgs {n} ({:.0}/s) wire MB {:.1} ({:.2} MB/s) last slot {slot} lag_s {lag} compressed {} headers [{}]", n as f64 / el, h.bytes_in as f64 / 1e6, h.bytes_in as f64 / 1e6 / el, h.compressed, h.last_headers);
            println!("{line}");
            g.h2 = None;
        }
        Some("chkkey") => {
            // does key K appear in every create tx and in no other Pump tx? (raw store, real data)
            let k = intel::codec::key32(args.get(2).map(String::as_str).unwrap_or("")).expect("key");
            let st = Store::open(Path::new("data/intel/live")).unwrap();
            let (mut cr, mut cr_k, mut oth, mut oth_k) = (0u64, 0u64, 0u64, 0u64);
            for h in st.hours("raw", "tx") {
                for t in st.read_raw(h).unwrap() {
                    let d = intel::decode::decode(&t, &pr);
                    let has = t.keys.contains(&k);
                    if !d.creates.is_empty() {
                        cr += 1;
                        cr_k += has as u64;
                    } else {
                        oth += 1;
                        oth_k += has as u64;
                    }
                }
            }
            println!("create txs {cr} with key {cr_k}; other txs {oth} with key {oth_k}");
        }
        Some("eval") => eval(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60)),
        Some("link") => link(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0)),
        Some("stat") => stat(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0)),
        Some("pastlabel") => pastlabel(&pr, args.get(2).and_then(|s| s.parse().ok()).unwrap_or(40)),
        Some("funder") => funder_run(&pr, args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60)),
        Some("trace") => trace(&pr, args.get(2).and_then(|s| s.parse().ok()).unwrap_or(17)),
        Some("rawscan") => {
            let st = Store::open(Path::new("data/intel/live")).unwrap();
            let (mut n, mut ok, mut ev, mut cr, mut tr, mut xf, mut haspump) = (0, 0, 0, 0, 0, 0, 0);
            let mut ex: Option<intel::txview::TxView> = None;
            for h in st.hours("raw", "tx") {
                for t in st.read_raw(h).unwrap() {
                    n += 1;
                    if t.success { ok += 1; if ex.is_none() && t.keys.contains(&pr.pump_id) { ex = Some(t.clone()); } }
                    if t.keys.contains(&pr.pump_id) { haspump += 1; }
                    let d = intel::decode::decode(&t, &pr);
                    ev += d.pump_events_seen; cr += d.creates.len(); tr += d.trades.len(); xf += d.transfers.len();
                }
            }
            println!("raw {n} success {ok} has_pump_key {haspump} events {ev} creates {cr} trades {tr} transfers {xf}");
            if let Some(t) = ex { println!("example ok pump tx: top programs {:?} inner groups {} logs {:?}", t.top.iter().map(|c| b58_encode(&t.keys[c.program_idx as usize])).collect::<Vec<_>>(), t.inner.len(), t.logs.iter().take(6).collect::<Vec<_>>()); }
        }
        Some("rawinfo") => {
            let st = Store::open(Path::new("data/intel/live")).unwrap();
            for h in st.hours("raw", "tx").into_iter().take(1) {
                for t in st.read_raw(h).unwrap().into_iter().take(6) {
                    println!("  last logs: {:?}", t.logs.iter().rev().take(2).collect::<Vec<_>>());
                    let d = intel::decode::decode(&t, &pr);
                    println!("slot {} idx {} success {} fee {} keys {} signers {} top {} inner {} logs {} pre {} post {} -> creates {} trades {} transfers {} events_seen {} undecoded {}", t.slot, t.tx_index, t.success, t.fee, t.keys.len(), t.n_signers, t.top.len(), t.inner.len(), t.logs.len(), t.pre.len(), t.post.len(), d.creates.len(), d.trades.len(), d.transfers.len(), d.pump_events_seen, d.pump_events_undecoded);
                }
            }
        }
        _ => eprintln!("usage: live probe|capture <min> [s1only]|shred <min>|udp <sec>|analyze"),
    }
}

fn first_slot(src: &mut GrpcSource, n: usize) -> (Option<u64>, Option<String>, usize) {
    let mut first = None;
    let mut got = 0;
    for _ in 0..n {
        match src.next() {
            Ok(Some(SourceMsg::Tx(t))) => {
                first = first.or(Some(t.slot));
                got += 1;
            }
            Ok(Some(SourceMsg::BlockMeta { slot, .. })) => {
                first = first.or(Some(slot));
                got += 1;
            }
            Ok(None) => break,
            Err(intel::capture::SourceErr::Disconnected(x)) | Err(intel::capture::SourceErr::Fatal(x)) => return (first, Some(x), got),
        }
    }
    (first, None, got)
}

fn probe(e: &HashMap<String, String>, pr: &Programs) {
    println!("env names present: {:?}", e.keys().collect::<Vec<_>>());
    let mut src = source(e, pr, 3, false);
    if let Err(x) = src.connect(None) {
        println!("connect failed: {x}");
        return;
    }
    let t0 = Instant::now();
    let (head, err, got) = first_slot(&mut src, 50);
    println!("live: first slot {head:?}, msgs {got}, err {err:?}, {:.2}s", t0.elapsed().as_secs_f64());
    let Some(head) = head else { return };
    drop(src);
    std::thread::sleep(std::time::Duration::from_secs(2));
    let mut out = format!("# H1 replay-depth probe (REAL, {} )\n\n| depth | from_slot | result | first slot received | msgs |\n|---|---|---|---|---|\n", now_ms());
    for (label, slots) in [("1 min", SLOTS_PER_10MIN / 10), ("10 min", SLOTS_PER_10MIN), ("1 h", 6 * SLOTS_PER_10MIN), ("6 h", SLOTS_PER_DAY / 4), ("1 d", SLOTS_PER_DAY), ("3 d", 3 * SLOTS_PER_DAY), ("7 d", 7 * SLOTS_PER_DAY)] {
        let mut s = source(e, pr, 2, false);
        let from = head - slots;
        let res = s.connect(Some(from));
        let (f, err, got) = if res.is_ok() { first_slot(&mut s, 30) } else { (None, res.err(), 0) };
        let ok = f.is_some_and(|x| x <= from + slots / 100 + 50);
        println!("{label}: from {from} first {f:?} got {got} err {err:?} ok {ok}");
        writeln!(out, "| {label} | {from} | {} | {} | {got} |", if ok { "OK" } else { "FAIL" }, f.map_or(format!("- ({})", err.unwrap_or_default()), |x| x.to_string())).unwrap();
        drop(s);
        std::thread::sleep(std::time::Duration::from_secs(2));
        if !ok {
            break;
        }
    }
    std::fs::write("reports/intel/live/h1_replay_probe.md", out).unwrap();
}

/// wraps a GrpcSource: prints metrics every minute
struct Timed {
    g: GrpcSource,
    last: u64,
    n: u64,
    t0: Instant,
    log: std::fs::File,
}

impl TxSource for Timed {
    fn connect(&mut self, f: Option<u64>) -> Result<(), String> {
        self.g.connect(f)
    }
    fn next(&mut self) -> Result<Option<SourceMsg>, intel::capture::SourceErr> {
        let r = self.g.next();
        self.n += 1;
        let now = now_ms();
        if now - self.last >= 60_000 {
            self.last = now;
            let mb = self.g.bytes_in() as f64 / 1e6;
            let (qd, qmax, pings) = self.g.queue();
            // K29: lag per stage: provider (block time -> our reader), queue + processing (reader -> now)
            let lag = self.g.last_block_time.map_or("-".into(), |b| format!("{} (provider {} s, queue+processing {:.1} s)", (now / 1000) as i64 - b, (self.g.last_meta_recv_ms / 1000) as i64 - b, now.saturating_sub(self.g.last_meta_recv_ms) as f64 / 1000.0));
            let line = format!("{} {:.0}s msgs {} ({:.0}/s) MB {:.1} decode_err {} pings {pings} slot {} lag_s {lag} queue {qd} qmax {qmax} lagrc {}", now, self.t0.elapsed().as_secs_f64(), self.n, self.n as f64 / self.t0.elapsed().as_secs_f64(), mb, self.g.decode_errors, self.g.last_slot, self.g.lag_reconnects);
            println!("{line}");
            let _ = writeln!(self.log, "{line}");
        }
        r
    }
    fn supports_from_slot(&self) -> bool {
        true
    }
    fn set_watch(&mut self, a: &[String]) {
        self.g.set_watch(a)
    }
}

fn capture(pr: &Programs, g: GrpcSource, sink: Option<intel::live_sink::SinkCfg>) {
    let root = Path::new("data/intel/live");
    let st = Store::open(root).unwrap();
    let log = std::fs::OpenOptions::new().create(true).append(true).open("reports/intel/live/capture_log.txt").unwrap();
    let src = Timed { g, last: now_ms(), n: 0, t0: Instant::now(), log };
    let mut eng = Engine::new(src, pr, &st);
    // raw kept only for Pump/PumpSwap transactions (disk); every tx is still compacted
    eng.raw_programs = vec![pr.pump_id, pr.amm_id];
    if sink.is_some() {
        // owner 30 Nov: no raw tx on disk in the filtered mode (no real key is all 0xff, so nothing matches)
        eng.raw_programs = vec![[0xff; 32]];
    }
    if sink.is_some() {
        let conf = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").unwrap()).unwrap();
        eng.sink.fam_cfg = Some(intel::live_sink::FamCfg::from_config(&conf).expect("family config"));
        let n = seed_sink(&mut eng.sink);
        println!("seeded family records from DuckDB/staging: {n} rows");
        println!("creator outcome records for the simulation: {}", eng.sink.load_profiles());
        match intel::kfeat::load_history() {
            Ok(h) => {
                println!("create history: {} wallets", h.len());
                eng.sink.dev_hist = h;
            }
            Err(e) => println!("create history NOT loaded (starts empty): {e}"),
        }
        // T3 (1 Dec): the local network index from the same stored rows the training data uses
        match intel::netfeat::NetIndex::from_duckdb() {
            Ok(n) => {
                println!("network index: {} wallets with launches, {} funders, {} closed coins", n.launches.len(), n.funded.len(), n.beh.len());
                eng.sink.net = n;
            }
            Err(e) => println!("network index NOT loaded (net_* features start empty): {e}"),
        }
    }
    // owner 12 Dec: no empty memory after a restart. The window the last run saved is loaded first (only transfers
    // still inside the window), and the window length of this run is recorded for the ML-1 labels (dataset.rs).
    const WINDOW_FILE: &str = "data/intel/live/held_window.tsv";
    if let Some(cfg) = &sink {
        let win_ms = (cfg.window_slots as f64 * intel::types::FEAT_SLOT_S * 1000.0) as u64;
        let n = eng.sink.load_window(WINDOW_FILE, now_ms().saturating_sub(win_ms));
        println!("held transfers loaded from the last run: {n}");
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(intel::dataset::WINDOW_HISTORY).and_then(|mut f| {
            use std::io::Write as _;
            writeln!(f, "{}\t{win_ms}", now_ms())
        });
    }
    eng.sink.cfg = sink;
    let t0 = Instant::now();
    let res = eng.run(u64::MAX, &mut |ms| std::thread::sleep(std::time::Duration::from_millis(ms)));
    if eng.sink.cfg.is_some() {
        match eng.sink.save_window(WINDOW_FILE) {
            Ok(n) => println!("held transfers saved for the next run: {n}"),
            Err(e) => println!("held window NOT saved: {e}"),
        }
    }
    let m = &eng.metrics;
    let rep = format!(
        "# Live capture (REAL Yellowstone gRPC, commitment confirmed)\n\n- wall time {:.1} s, result {:?}\n- {}\n- gaps (unrecovered): {:?}\n- reconnects: {}\n- decode errors (protobuf): {}\n",
        t0.elapsed().as_secs_f64(),
        res.as_ref().err().map(|x| x.to_string()),
        m.report().replace('\n', "\n- "),
        eng.gaps.gaps,
        m.reconnects,
        eng.src.g.decode_errors
    );
    let rep = format!("{rep}- {}\n", eng.sink.report());
    std::fs::write("reports/intel/live/capture_report.md", &rep).unwrap();
    println!("{rep}");
}

/// DuckDB source for table `t`: loaded table ∪ staging files of the current hour (None if neither exists)
fn duck_src(t: &str) -> Option<String> {
    let duck = "tools/duckdb/duckdb.exe";
    let has_table = std::process::Command::new(duck)
        .args(["-no-agent", "-noheader", "-csv", "data/intel/live/intel.duckdb", "-c", &format!("SELECT count(*) FROM duckdb_tables() WHERE table_name='{t}'")])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "1");
    let has_files = std::fs::read_dir(format!("data/intel/live/staging/{t}")).is_ok_and(|mut d| d.next().is_some());
    let csv = format!("read_csv('data/intel/live/staging/{t}/*.tsv', delim='\\t', header=true, all_varchar=true, quote='', escape='', null_padding=true)");
    match (has_table, has_files) {
        (true, true) => Some(format!("(SELECT * FROM {t} UNION ALL BY NAME SELECT * FROM {csv})")),
        (true, false) => Some(format!("(SELECT * FROM {t})")),
        (false, true) => Some(format!("(SELECT * FROM {csv})")),
        _ => None,
    }
}

/// live eval <horizon_min>: how good is WATCH, measured on real data only.
///   label  = the recipient created a coin (payer / user / creator of a launch) within horizon after the transfer
///   WATCH  = `scores` rows (verdict WATCH); base = `transfers_neg_v2` (hash sample of ALL candidates, same filter)
///   only rows whose horizon has closed; coin quality from coin_outcome (MOON / FINAL classes) for WATCH creates
/// Writes reports/intel/live/watch_eval.md. Fewer than 30 positives → "too few", no accuracy claim.
fn eval(horizon_min: u64) {
    let (Some(sc), Some(ng), Some(la)) = (duck_src("scores"), duck_src("transfers_neg_v2"), duck_src("launches")) else {
        println!("eval: scores / transfers_neg_v2 / launches not available yet");
        let _ = std::fs::write("reports/intel/live/watch_eval.md", "# WATCH eval\n\nnot run: tables not available yet\n");
        return;
    };
    let co = duck_src("coin_outcome").unwrap_or_else(|| "(SELECT NULL::VARCHAR event, NULL::VARCHAR mint, NULL::VARCHAR peak_x, NULL::VARCHAR last_x WHERE false)".into());
    let h_ms = horizon_min * 60_000;
    let now = now_ms();
    let sql = format!(
        "WITH l AS (SELECT CAST(recv_ms AS BIGINT) t, mint, fee_payer, \"user\", creator FROM {la}),
 w AS (SELECT DISTINCT \"to\" b, CAST(recv_ms AS BIGINT) t FROM {sc} WHERE verdict='WATCH' AND CAST(recv_ms AS BIGINT) + {h_ms} <= {now}),
 n AS (SELECT DISTINCT \"to\" b, CAST(recv_ms AS BIGINT) t FROM {ng} WHERE CAST(recv_ms AS BIGINT) + {h_ms} <= {now}),
 wl AS (SELECT w.b, w.t, (SELECT min(l.mint) FROM l WHERE (l.fee_payer=w.b OR l.\"user\"=w.b OR l.creator=w.b) AND l.t > w.t AND l.t <= w.t + {h_ms}) mint FROM w),
 nl AS (SELECT n.b, n.t, EXISTS (SELECT 1 FROM l WHERE (l.fee_payer=n.b OR l.\"user\"=n.b OR l.creator=n.b) AND l.t > n.t AND l.t <= n.t + {h_ms}) hit FROM n),
 c AS (SELECT mint, max((event='MOON')::INT) moon, max(CASE WHEN event='FINAL' THEN TRY_CAST(last_x AS DOUBLE) END) last_x FROM {co} GROUP BY mint)
SELECT 'watch', count(*), count(mint), NULL, NULL, NULL FROM wl
UNION ALL SELECT 'base', count(*), sum(hit::INT), NULL, NULL, NULL FROM nl
UNION ALL SELECT 'watch_coins', count(*), sum(coalesce(c.moon,0)), sum((c.last_x IS NOT NULL AND c.last_x <= 0.1)::INT), sum((c.moon IS NULL)::INT), NULL FROM wl JOIN c USING (mint) WHERE wl.mint IS NOT NULL"
    );
    let out = std::process::Command::new("tools/duckdb/duckdb.exe").args(["-no-agent", "-noheader", "-csv", "data/intel/live/intel.duckdb", "-c", &sql]).output();
    let txt = out.map(|o| format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))).unwrap_or_default();
    let mut r = format!("# WATCH eval (REAL, horizon {horizon_min} min, run at {now})\n\n");
    let mut vals: HashMap<String, Vec<f64>> = HashMap::new();
    for l in txt.lines() {
        let f: Vec<&str> = l.split(',').collect();
        if f.len() >= 3 {
            vals.insert(f[0].to_string(), f[1..].iter().map(|x| x.parse().unwrap_or(0.0)).collect());
        }
    }
    let ci = |k: f64, n: f64| {
        let (a, b) = intel::stats::wilson(k, n, intel::stats::Z95);
        format!("{k:.0}/{n:.0} = {:.3} [95 % CI {a:.3}, {b:.3}]", if n > 0.0 { k / n } else { 0.0 })
    };
    let (w, b) = (vals.get("watch").cloned().unwrap_or_default(), vals.get("base").cloned().unwrap_or_default());
    let (wn, wk) = (w.first().copied().unwrap_or(0.0), w.get(1).copied().unwrap_or(0.0));
    let (bn, bk) = (b.first().copied().unwrap_or(0.0), b.get(1).copied().unwrap_or(0.0));
    let _ = writeln!(r, "- WATCH recipients that created a coin: {}", ci(wk, wn));
    let _ = writeln!(r, "- base (random candidates, same filter): {}", ci(bk, bn));
    if let Some(cv) = vals.get("watch_coins") {
        let _ = writeln!(r, "- WATCH coins with an outcome row: {:.0}; moon (>= 2x) {}; rug (last <= 0.1x) {:.0}", cv[0], ci(cv[1], cv[0]), cv[2]);
    }
    let verdict = if wk < 30.0 { "TOO FEW positives (< 30): no accuracy claim" } else { "enough positives for a first measurement" };
    let _ = writeln!(r, "\n**{verdict}**\n\nraw duckdb output:\n```\n{}\n```", txt.trim());
    std::fs::write("reports/intel/live/watch_eval.md", &r).unwrap();
    println!("{r}");
}

/// restart seed: family records from DuckDB (loaded hours) + staging (current hour) family_links / coin_outcome,
/// exported by tools/duckdb/duckdb.exe to a temp file, applied to the sink, file deleted. Returns rows applied.
fn seed_sink(sink: &mut intel::live_sink::LiveSink) -> usize {
    let duck = "tools/duckdb/duckdb.exe";
    let db = "data/intel/live/intel.duckdb";
    let has_table = |t: &str| -> bool {
        std::process::Command::new(duck)
            .args(["-no-agent", "-noheader", "-csv", db, "-c", &format!("SELECT count(*) FROM duckdb_tables() WHERE table_name='{t}'")])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "1")
    };
    let has_files = |t: &str| std::fs::read_dir(format!("data/intel/live/staging/{t}")).is_ok_and(|mut d| d.next().is_some());
    let src = |t: &str| -> Option<String> {
        let csv = format!("read_csv('data/intel/live/staging/{t}/*.tsv', delim='\\t', header=true, all_varchar=true, quote='', escape='', null_padding=true)");
        match (has_table(t), has_files(t)) {
            (true, true) => Some(format!("(SELECT * FROM {t} UNION ALL BY NAME SELECT * FROM {csv})")),
            (true, false) => Some(t.to_string()),
            (false, true) => Some(format!("(SELECT * FROM {csv})")),
            _ => None,
        }
    };
    let mut parts = Vec::new();
    if let Some(s) = src("family_links") {
        parts.push(format!("SELECT 'L' k, create_slot s, wallet w, family f, NULL px, NULL lx, '0' nt, NULL ds FROM {s}"));
    }
    if let Some(s) = src("coin_outcome") {
        parts.push(format!("SELECT event k, slot s, dev w, family f, peak_x px, last_x lx, n_trades nt, dev_first_sell_s ds FROM {s}"));
    }
    if let Some(s) = src("launches") {
        // S2: every stored create -> the payer's own launch count (creator set; G3 "own history at birth")
        parts.push(format!("SELECT 'C' k, slot s, fee_payer w, '' f, NULL px, NULL lx, '0' nt, NULL ds FROM {s}"));
    }
    if parts.is_empty() {
        return 0;
    }
    let tmp = "data/intel/live/seed_tmp.tsv";
    let sql = format!("COPY ({}) TO '{tmp}' (DELIMITER '\\t', HEADER false);", parts.join(" UNION ALL "));
    let ok = (0..3).any(|_| {
        let r = std::process::Command::new(duck).args(["-no-agent", db, "-c", &sql]).output().is_ok_and(|o| o.status.success());
        if !r {
            std::thread::sleep(std::time::Duration::from_secs(2)); // DuckDB file busy (duckload): retry
        }
        r
    });
    if !ok {
        println!("seed: duckdb export failed (records start empty)");
        return 0;
    }
    let txt = std::fs::read_to_string(tmp).unwrap_or_default();
    let _ = std::fs::remove_file(tmp);
    let mut n = 0;
    for l in txt.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 8 {
            continue;
        }
        let fam: Vec<[u8; 32]> = f[3].split(',').filter_map(intel::codec::key32).collect();
        let num = |s: &str| s.parse::<f64>().ok();
        sink.seed(f[0], f[1].parse().unwrap_or(0), intel::codec::key32(f[2]), &fam, num(f[4]), num(f[5]), f[6].parse().unwrap_or(0), num(f[7]).map(|v| v as f32));
        n += 1;
    }
    n
}

/// live link: for every captured CREATE (recv_ms >= since_ms), the newest captured SOL transfer INTO its fee payer
/// before the create (same capture only, as-of). Counts creates with a captured funding, secs funding→create,
/// amount bands, and how many 0.5–20 SOL top-level transfers were followed by a create of the recipient.
fn link(since_ms: u64) {
    let st = Store::open(Path::new("data/intel/live")).unwrap();
    // to -> list of (slot, recv_ms, lamports, top_level, from)
    let mut into: HashMap<String, Vec<(u64, u64, u64, bool, String)>> = HashMap::new();
    let (mut t_min, mut n_band) = (u64::MAX, 0u64);
    for h in st.hours("staging", "transfers") {
        for line in st.read_rows("staging", "transfers", h).unwrap() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 11 || f[10] != "Transfer" {
                continue;
            }
            let recv: u64 = f[6].parse().unwrap_or(0);
            if recv < since_ms {
                continue;
            }
            t_min = t_min.min(recv);
            let lam: u64 = f[9].parse().unwrap_or(0);
            let top = f[4] == "-";
            if top && (500_000_000..=20_000_000_000).contains(&lam) {
                n_band += 1;
            }
            into.entry(f[8].to_string()).or_default().push((f[1].parse().unwrap_or(0), recv, lam, top, f[7].to_string()));
        }
    }
    let (mut n_cr, mut n_linked, mut n_band_linked) = (0u64, 0u64, 0u64);
    let mut secs: Vec<f64> = Vec::new();
    let mut bands: HashMap<&'static str, u64> = HashMap::new();
    let mut funders: HashMap<String, u64> = HashMap::new();
    let mut rows = String::new();
    for h in st.hours("staging", "launches") {
        for line in st.read_rows("staging", "launches", h).unwrap() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 12 {
                continue;
            }
            let recv: u64 = f[6].parse().unwrap_or(0);
            let slot: u64 = f[1].parse().unwrap_or(0);
            if recv < since_ms {
                continue;
            }
            n_cr += 1;
            let payer = f[11];
            let best = into.get(payer).and_then(|v| v.iter().filter(|x| x.0 < slot).max_by_key(|x| x.0));
            if let Some((fs, _, lam, top, from)) = best {
                n_linked += 1;
                let dt = (slot - fs) as f64 * SLOT_S;
                secs.push(dt);
                let b = match *lam {
                    l if l < 50_000_000 => "<0.05",
                    l if l < 500_000_000 => "0.05-0.5",
                    l if l <= 20_000_000_000 => "0.5-20",
                    _ => ">20",
                };
                *bands.entry(b).or_default() += 1;
                if *top && b == "0.5-20" {
                    n_band_linked += 1;
                }
                *funders.entry(from.clone()).or_default() += 1;
                let _ = writeln!(rows, "{}\t{payer}\t{from}\t{lam}\t{top}\t{fs}\t{slot}\t{dt:.1}", f[0]);
            }
        }
    }
    secs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| if secs.is_empty() { f64::NAN } else { secs[((secs.len() - 1) as f64 * p) as usize] };
    let multi = funders.values().filter(|&&c| c >= 2).count();
    let mut bs: Vec<_> = bands.into_iter().collect();
    bs.sort();
    let rep = format!(
        "# Live link: funding -> CREATE (REAL capture, recv_ms >= {since_ms}, first transfer {t_min})\n\n- creates {n_cr}; with a captured SOL transfer into the payer before the create: {n_linked} ({:.1} %)\n- funding amount bands {bs:?}\n- secs funding->create (slots*0.214): p25 {:.1} p50 {:.1} p75 {:.1}\n- funders funding >= 2 creators in this window: {multi} (of {} distinct)\n- top-level 0.5-20 SOL transfers {n_band}; followed by a create of the recipient {n_band_linked} ({:.3} %)\n\nrows: data/intel/live/link_rows.tsv (create sig, payer, funder, lamports, top_level, fund slot, create slot, secs)\n",
        if n_cr == 0 { 0.0 } else { 100.0 * n_linked as f64 / n_cr as f64 },
        q(0.25),
        q(0.5),
        q(0.75),
        funders.len(),
        if n_band == 0 { 0.0 } else { 100.0 * n_band_linked as f64 / n_band as f64 }
    );
    std::fs::write("data/intel/live/link_rows.tsv", rows).unwrap();
    std::fs::write("reports/intel/live/link_report.md", &rep).unwrap();
    println!("{rep}");
}

/// volume stats of a capture from the staging rows (recv_ms >= since_ms): transfers/min, size bands, creates
fn stat(since_ms: u64) {
    let st = Store::open(Path::new("data/intel/live")).unwrap();
    let (mut t_min, mut t_max) = (u64::MAX, 0u64);
    let (mut n, mut ge005, mut band, mut top_band, mut sys_transfer) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut kinds: HashMap<String, u64> = HashMap::new();
    let mut slots: std::collections::BTreeSet<u64> = Default::default();
    for h in st.hours("staging", "transfers") {
        for line in st.read_rows("staging", "transfers", h).unwrap() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 11 {
                continue;
            }
            let recv: u64 = f[6].parse().unwrap_or(0);
            if recv < since_ms {
                continue;
            }
            t_min = t_min.min(recv);
            t_max = t_max.max(recv);
            if let Ok(s) = f[1].parse::<u64>() {
                slots.insert(s);
            }
            let lam: u64 = f[9].parse().unwrap_or(0);
            n += 1;
            *kinds.entry(f[10].to_string()).or_default() += 1;
            let is_top = f[4] == "-" && f[10] == "Transfer";
            if is_top {
                sys_transfer += 1;
            }
            if lam >= 50_000_000 {
                ge005 += 1;
            }
            if (500_000_000..=20_000_000_000).contains(&lam) {
                band += 1;
                if is_top {
                    top_band += 1;
                }
            }
        }
    }
    let mut creates = 0u64;
    for h in st.hours("staging", "launches") {
        for line in st.read_rows("staging", "launches", h).unwrap() {
            if line.split('\t').nth(6).and_then(|x| x.parse::<u64>().ok()).is_some_and(|r| r >= since_ms) {
                creates += 1;
            }
        }
    }
    let mins = (t_max.saturating_sub(t_min) as f64 / 60_000.0).max(1e-9);
    let (s0, s1) = (slots.first().copied().unwrap_or(0), slots.last().copied().unwrap_or(0));
    let span = s1.saturating_sub(s0) + 1;
    let slot_line = format!("- slots with a transfer row: {} of span {span} ({s0}..{s1}) = {:.1} %\n", slots.len(), 100.0 * slots.len() as f64 / span as f64);
    let pct = |x: u64| if n == 0 { 0.0 } else { 100.0 * x as f64 / n as f64 };
    let mut ks: Vec<_> = kinds.into_iter().collect();
    ks.sort();
    let rep = format!(
        "# Live capture stats (REAL, staging rows recv_ms >= {since_ms})\n\n- window {mins:.1} min\n- transfers {n} ({:.0}/min); kinds {ks:?}\n- top-level System Transfer {sys_transfer} ({:.1} %)\n- >= 0.05 SOL {ge005} ({:.1} %)\n- 0.5-20 SOL {band} ({:.1} %, {:.0}/min); of them top-level Transfer {top_band} ({:.0}/min)\n- creates (launch rows) {creates} ({:.1}/min)\n",
        n as f64 / mins,
        pct(sys_transfer),
        pct(ge005),
        pct(band),
        band as f64 / mins,
        top_band as f64 / mins,
        creates as f64 / mins
    ) + &slot_line;
    std::fs::write("reports/intel/live/capture_stats.md", &rep).unwrap();
    println!("{rep}");
}

fn shred(e: &HashMap<String, String>, pr: &Programs, minutes: u64) {
    let key = e.get("SHRED_API_KEY").cloned().unwrap_or_default();
    let addr = e["SHRED_GRPC_ADDR"].clone();
    let mut h = match H2::connect(&addr, "/shredstream.ShredstreamProxy/SubscribeEntries", &[("x-api-key".into(), key)], &[], true) {
        Ok(h) => h,
        Err(x) => {
            println!("shred connect failed: {x}");
            return;
        }
    };
    let create_discs: Vec<Vec<u8>> = pr.pump.ixs.iter().filter(|i| i.name == "create" || i.name == "create_v2").map(|i| i.disc.clone()).collect();
    let end = now_ms() + minutes * 60_000;
    let (mut n_msg, mut n_tx, mut n_err, mut n_pump) = (0u64, 0u64, 0u64, 0u64);
    let mut slot_first: HashMap<u64, u64> = HashMap::new();
    let mut creates = String::from("sig\tslot\trecv_ms\n");
    let t0 = Instant::now();
    let mut last_print = now_ms();
    while now_ms() < end {
        let m = match h.next_message() {
            Ok(Some(m)) => m,
            Ok(None) => {
                println!("shred: server ended stream");
                break;
            }
            Err(x) => {
                println!("shred error: {x}");
                break;
            }
        };
        let t = now_ms();
        n_msg += 1;
        match grpc_live::parse_shred_entry(&m) {
            Some((slot, txs)) => {
                slot_first.entry(slot).or_insert(t);
                for tx in txs {
                    n_tx += 1;
                    let Some(pi) = tx.keys.iter().position(|k| *k == pr.pump_id) else { continue };
                    n_pump += 1;
                    if tx.ixs.iter().any(|(p, _, d)| *p as usize == pi && create_discs.iter().any(|c| d.starts_with(c))) {
                        let _ = writeln!(creates, "{}\t{slot}\t{t}", b58_encode(&tx.sig));
                    }
                }
            }
            None => {
                n_err += 1;
                if n_err <= 3 {
                    println!("DEBUG {}", grpc_live::shred_debug(&m));
                }
            }
        }
        if t - last_print > 30_000 {
            last_print = t;
            println!("shred {:.0}s: entries msgs {n_msg}, txs {n_tx}, pump txs {n_pump}, parse errors {n_err}, MB {:.1}", t0.elapsed().as_secs_f64(), h.bytes_in as f64 / 1e6);
        }
    }
    let nc = creates.lines().count() - 1;
    std::fs::write("data/intel/live/shred_creates.tsv", &creates).unwrap();
    let mut sf = String::from("slot\tfirst_ms\n");
    for (s, t) in &slot_first {
        let _ = writeln!(sf, "{s}\t{t}");
    }
    std::fs::write("data/intel/live/shred_slots.tsv", sf).unwrap();
    let rep = format!("# ShredStream proxy test (REAL)\n\n- {:.0} s: entry messages {n_msg}, transactions {n_tx}, Pump txs {n_pump}, Pump creates {nc}, parse errors {n_err}, MB {:.1}, slots {}\n", t0.elapsed().as_secs_f64(), h.bytes_in as f64 / 1e6, slot_first.len());
    std::fs::write("reports/intel/live/shred_report.md", &rep).unwrap();
    println!("{rep}");
}

/// Algorithm 4 (owner 11 Dec). RAM: the exec_cards list (reloaded every 30 s). For each Pump.fun create seen on
/// ShredStream (before it is confirmed): is any of its signers a wallet in the list? If yes: BUY at once, no analysis
/// at the create (everything was decided before the coin was born). The time from the ShredStream message to the
/// decision is measured in microseconds. Every hit is written to staging `alg4_hits` (duckload moves it to DuckDB).
/// Orders are NOT sent: the order sender is not built yet; the decision row is what a sender would act on.
fn sniper(e: &HashMap<String, String>, pr: &Programs, minutes: u64) {
    use intel::alg4;
    let Some(addr) = e.get("SHRED_GRPC_ADDR").cloned() else {
        println!("sniper: SHRED_GRPC_ADDR is not set in .rpc.env");
        return;
    };
    let key = e.get("SHRED_API_KEY").cloned().unwrap_or_default();
    let mut h = match H2::connect(&addr, "/shredstream.ShredstreamProxy/SubscribeEntries", &[("x-api-key".into(), key)], &[], true) {
        Ok(h) => h,
        Err(x) => {
            println!("sniper connect failed: {x}");
            return;
        }
    };
    let st = Store::open(Path::new("data/intel/live")).unwrap();
    let create_discs: Vec<Vec<u8>> = pr.pump.ixs.iter().filter(|i| i.name == "create" || i.name == "create_v2").map(|i| i.disc.clone()).collect();
    let load = || alg4::parse_cards(&std::fs::read_to_string(alg4::CARDS_PATH).unwrap_or_default());
    let mut cards = load();
    println!("sniper: {} wallets in RAM (a create by any of them = BUY at once)", cards.len());
    let (end, mut loaded_at) = (now_ms() + minutes * 60_000, now_ms());
    let (mut n_creates, mut n_buy) = (0u64, 0u64);
    while now_ms() < end {
        let m = match h.next_message() {
            Ok(Some(m)) => m,
            Ok(None) => break,
            Err(x) => {
                println!("sniper stream error: {x}");
                break;
            }
        };
        let got = std::time::Instant::now();
        let t = now_ms();
        let Some((slot, txs)) = grpc_live::parse_shred_entry(&m) else { continue };
        let mut rows = Vec::new();
        for tx in txs {
            let Some(pi) = tx.keys.iter().position(|k| *k == pr.pump_id) else { continue };
            let Some((_, acc, _)) = tx.ixs.iter().find(|(p, _, d)| *p as usize == pi && create_discs.iter().any(|c| d.starts_with(c))) else { continue };
            n_creates += 1;
            let signers: Vec<String> = tx.keys.iter().take(tx.n_signers).map(|k| b58_encode(k)).collect();
            let Some(hit) = alg4::decide(&cards, &signers) else { continue };
            let us = got.elapsed().as_micros();
            n_buy += 1;
            let mint = acc.first().and_then(|&i| tx.keys.get(i as usize)).map_or("-".into(), |k| b58_encode(k));
            println!("ALG4 BUY slot {slot} wallet {} mint {mint} ({us} µs from ShredStream message to decision)", hit.wallet);
            rows.push(format!("{}\t{slot}\t{t}\t{mint}\t{}\t{}\t{:.6}\t{:.6}\t-\tBUY\tcard in RAM: buy at once ({us} us)\t-", b58_encode(&tx.sig), hit.wallet, hit.funder, hit.p_create, hit.p_good));
        }
        if !rows.is_empty() {
            let _ = st.append_rows("staging", "alg4_hits", t / HOUR, &rows);
        }
        // reload the RAM list only after the message is handled, never before a decision
        if t - loaded_at > 30_000 {
            cards = load();
            loaded_at = t;
        }
    }
    println!("sniper done: creates {n_creates}, wallets in RAM {}, buy decisions {n_buy} (orders are not sent)", cards.len());
}

fn udp(e: &HashMap<String, String>, secs: u64) {
    let port = e.get("SHRED_UDP_PORT").cloned().unwrap_or("8001".into());
    let s = match std::net::UdpSocket::bind(format!("0.0.0.0:{port}")) {
        Ok(s) => s,
        Err(x) => {
            println!("udp bind failed: {x}");
            return;
        }
    };
    s.set_read_timeout(Some(std::time::Duration::from_secs(1))).unwrap();
    let end = now_ms() + secs * 1000;
    let (mut n, mut bytes) = (0u64, 0u64);
    let mut buf = [0u8; 2048];
    while now_ms() < end {
        if let Ok((k, _)) = s.recv_from(&mut buf) {
            n += 1;
            bytes += k as u64;
        }
    }
    let rep = format!("# Direct UDP shreds (REAL)\n\n- port {port}, {secs} s: {n} packets, {bytes} bytes\n");
    std::fs::write("reports/intel/live/udp_report.md", &rep).unwrap();
    println!("{rep}");
}

fn analyze(pr: &Programs) {
    let _ = pr;
    let st = Store::open(Path::new("data/intel/live")).unwrap();
    let ld = loader::load(&st, &[], u64::MAX / 4).unwrap();
    let w = &ld.world;
    let mut r = String::from("# Analysis of the captured REAL data\n\n");
    let (g3, gg) = (intel::gates::g3_reconcile(&st), intel::gates::g_gaps(&st));
    let g8 = intel::gates::g8_prices(w, 1.0, 1000.0);
    let t0 = w.transfers.first().map(|x| x.t).into_iter().chain(w.launches.first().map(|x| x.t)).min().unwrap_or(0);
    let t1 = w.transfers.last().map(|x| x.t).into_iter().chain(w.trades.last().map(|x| x.t)).max().unwrap_or(0);
    let mins = (t1.saturating_sub(t0)) as f64 / 60_000.0;
    writeln!(r, "Window: {mins:.1} min of capture. Wallets {}, transfers {}, launches (CREATE) {}, trades {}, loader rejects {}, duplicates removed {}.\n", w.n_wallets, w.transfers.len(), w.launches.len(), w.trades.len(), ld.rejects.len(), ld.duplicates_removed).unwrap();
    for g in [&g3, &gg, &g8] {
        writeln!(r, "- {} {}: {}", g.id, if g.pass { "PASS" } else { "FAIL" }, g.detail).unwrap();
    }
    let nsq = ld.launch_meta.iter().filter(|m| m.3).count();
    let mayhem = ld.launch_meta.iter().filter(|m| m.2 == Some(true)).count();
    let uc = ld.launch_meta.iter().zip(&w.launches).filter(|(m, l)| m.0 != l.creator).count();
    let mut variants: HashMap<String, usize> = HashMap::new();
    for m in &ld.launch_meta {
        *variants.entry(m.4.clone()).or_default() += 1;
    }
    writeln!(r, "\nLaunch universe: {} creates ({:.1}/min); user ≠ creator {}; mayhem {}; non-SOL quote {}; variants {:?}.\n", w.launches.len(), w.launches.len() as f64 / mins.max(1e-9), uc, mayhem, nsq, variants).unwrap();
    // funding of creators seen in the window (fresh = first seen in this capture: no warm-up yet)
    let ix = intel::graph::Index::build(w);
    let mut lead = Vec::new();
    let mut funded = 0;
    let mut funders: HashMap<W, HashSet<W>> = HashMap::new();
    for l in &w.launches {
        let f = ix.inc[l.creator as usize].iter().map(|&e| &w.transfers[e as usize]).rfind(|x| x.ord < l.ord && x.lamports >= LAMPORTS_PER_SOL / 10);
        if let Some(f) = f {
            funded += 1;
            lead.push((l.t - f.t) as f64 / 1000.0);
            funders.entry(f.from).or_default().insert(l.creator);
        }
    }
    let repeat = funders.values().filter(|s| s.len() >= 2).count();
    let repeat_creates: usize = funders.values().filter(|s| s.len() >= 2).map(|s| s.len()).sum();
    writeln!(r, "Creators with a material (≥ 0.1 SOL) funding seen in the window: {funded}/{} ; funding → CREATE lead p10/p50/p90 = {:.1} / {:.1} / {:.1} s.", w.launches.len(),
        stats::quantile(&lead, 0.1).unwrap_or(f64::NAN), stats::quantile(&lead, 0.5).unwrap_or(f64::NAN), stats::quantile(&lead, 0.9).unwrap_or(f64::NAN)).unwrap();
    writeln!(r, "Direct funders that funded ≥ 2 creators in the window: {repeat} (covering {repeat_creates} creates).\n").unwrap();
    // outcomes (1 h horizon) for coins whose window closed
    let p = intel::outcome::OutcomeParams { entry_delay_ms: 3000, horizon_ms: 10 * MIN, liq_floor_sol: 1.0, good_peak_mult: 2.0, crash_drop: 0.9, crash_window_ms: 60 * SEC, material_sell_frac: 0.25 };
    let (os, ds) = intel::features::launch_outcomes(w, &ix, &p);
    let closed: Vec<usize> = (0..os.len()).filter(|&i| !os[i].censored).collect();
    let mut lab: HashMap<String, usize> = HashMap::new();
    for &i in &closed {
        *lab.entry(format!("{:?}", os[i].label)).or_default() += 1;
    }
    let good = closed.iter().filter(|&&i| os[i].good).count();
    let fm: Vec<f64> = closed.iter().filter_map(|&i| ds[i].t_first_material.map(|t| t as f64 / 1000.0)).collect();
    writeln!(r, "Outcomes (entry ≥ 3 s, 10-min horizon, coins whose horizon closed: {}): labels {:?}; peak ≥ 2× from entry {}/{}; dev first material sell p10/p50/p90 = {:.1} / {:.1} / {:.1} s.\n", closed.len(), lab, good, closed.len(),
        stats::quantile(&fm, 0.1).unwrap_or(f64::NAN), stats::quantile(&fm, 0.5).unwrap_or(f64::NAN), stats::quantile(&fm, 0.9).unwrap_or(f64::NAN)).unwrap();
    // ShredStream vs gRPC detection of the same creates
    if let Ok(s) = std::fs::read_to_string("data/intel/live/shred_creates.tsv") {
        let sh: HashMap<String, u64> = s.lines().skip(1).filter_map(|l| { let f: Vec<&str> = l.split('\t').collect(); Some((f.first()?.to_string(), f.get(2)?.parse().ok()?)) }).collect();
        let mut d = Vec::new();
        for l in &w.launches {
            if let Some(&ts) = sh.get(&ld.sigs[l.sig as usize]) {
                d.push(l.t as f64 - ts as f64);
            }
        }
        writeln!(r, "ShredStream vs gRPC (confirmed) on the same CREATE signatures: matched {}/{} shred creates; gRPC arrives later by p10/p50/p90 = {:.0} / {:.0} / {:.0} ms.\n", d.len(), sh.len(),
            stats::quantile(&d, 0.1).unwrap_or(f64::NAN), stats::quantile(&d, 0.5).unwrap_or(f64::NAN), stats::quantile(&d, 0.9).unwrap_or(f64::NAN)).unwrap();
    }
    // families and pipeline (no warm-up possible in < 1 h: fresh = first seen in capture)
    let pp = intel::features::Params {
        warmup_end: t0,
        min_fund_lamports: LAMPORTS_PER_SOL / 10,
        fresh_max_age_ms: HOUR,
        fresh_max_prior_acts: 2,
        ev: intel::evidence::EvidenceParams { trace: intel::graph::TraceParams { window_ms: 8 * HOUR, max_hops: 5, max_hop_gap_ms: 30 * MIN, min_lamports: LAMPORTS_PER_SOL / 10 }, ret_window_ms: 2 * HOUR, ret_max_hops: 2, ret_min_lamports: LAMPORTS_PER_SOL / 10 },
        outcome: p,
        h_ms: 30 * MIN,
        half_life_ms: 1e15,
        shrink_a: 2.0,
        p0_create: 0.0,
        p0_good: 0.0,
        p0_rug: 0.0,
        base_good_ub: 1.0,
        base_rug_ub: 1.0,
        n_min: 2.0,
        markov_alpha: 0.5,
        idle_gap_ms: 30 * MIN,
        exit_margin_ms: 2000.0,
        sell_land_ms: 400.0,
        coverage_ok: true,
    };
    let tp = Instant::now();
    let pl = intel::features::run(w, &pp, None);
    let (_, fams) = intel::famcheck::families(w.n_wallets, &pl.fb.joins, u64::MAX);
    let fl: Vec<usize> = fams.values().map(|v| v.len()).collect();
    writeln!(r, "Pipeline on the window ({:.1} s): eligible fresh fundings {}, evidence edges {}, joins {}, families (size ≥ 2) {} (largest {}).", tp.elapsed().as_secs_f64(), pl.base.len(), pl.fb.edges.len(), pl.fb.joins.len(), fams.len(), fl.iter().max().unwrap_or(&0)).unwrap();
    let created_within = pl.base.iter().filter(|b| b.y(pp.h_ms)).count();
    writeln!(r, "Fresh funded wallets that created within 30 min (observed so far): {created_within}/{} = {:.4}.\n", pl.base.len(), created_within as f64 / pl.base.len().max(1) as f64).unwrap();
    writeln!(r, "Not possible yet in this window: SOP warm-up (48 h), kill test (needs ≥ 4 days after warm-up), reputation, Step 8 model, Q1–Q3 accuracy (04 §2.4: ≥ 10 days, or a deep gRPC replay).").unwrap();
    std::fs::write("reports/intel/live/analysis.md", &r).unwrap();
    println!("{r}");
}

/// Backtest of the user's algorithm on the REAL data already captured (no new capture, no synthetic).
/// The window is minutes long, so every step is scaled to minutes and every number is tagged with n/CI.
fn backtest() {
    use intel::killtest::{self, Mode};
    use intel::stats::{wilson, Z95};
    let st = Store::open(Path::new("data/intel/live")).unwrap();
    let ld0 = loader::load(&st, &[], u64::MAX / 4).unwrap();
    let t_last = ld0.world.transfers.iter().map(|x| x.t).chain(ld0.world.trades.iter().map(|x| x.t)).chain(ld0.world.launches.iter().map(|x| x.t)).max().unwrap_or(0);
    let ld = loader::load(&st, &[], t_last).unwrap(); // real end of observation: outcomes censored correctly
    let w = &ld.world;
    let t0 = w.transfers.iter().map(|x| x.t).chain(w.launches.iter().map(|x| x.t)).min().unwrap_or(0);
    let span = t_last - t0;
    let warm = t0 + span / 5; // first 20% of the window builds the graph (stand-in for the 48 h warm-up)
    let split = warm + (t_last - warm) / 2;
    let ci = |k: usize, n: usize| { let (a, b) = wilson(k as f64, n as f64, Z95); format!("{k}/{n} = {:.3} [{a:.3}, {b:.3}]", if n == 0 { 0.0 } else { k as f64 / n as f64 }) };
    let mut r = String::new();
    writeln!(r, "# Backtest on REAL captured data (Yellowstone gRPC, {:.1} min of data)\n", span as f64 / 60_000.0).unwrap();
    writeln!(r, "Data: {} wallets, {} SOL transfers, {} CREATE, {} curve trades (AMM trades without mint dropped: {}). Warm-up = first {:.1} min; earlier half → later half split at minute {:.1}.\n",
        w.n_wallets, w.transfers.len(), w.launches.len(), w.trades.len(), ld.rejects.len(), (warm - t0) as f64 / 60_000.0, (split - t0) as f64 / 60_000.0).unwrap();
    let outp = intel::outcome::OutcomeParams { entry_delay_ms: 3000, horizon_ms: 3 * MIN, liq_floor_sol: 1.0, good_peak_mult: 2.0, crash_drop: 0.9, crash_window_ms: 60 * SEC, material_sell_frac: 0.25 };
    let h = 5 * MIN;
    let p = intel::features::Params {
        warmup_end: warm,
        min_fund_lamports: LAMPORTS_PER_SOL / 10,
        fresh_max_age_ms: HOUR,
        fresh_max_prior_acts: 2,
        ev: intel::evidence::EvidenceParams { trace: intel::graph::TraceParams { window_ms: HOUR, max_hops: 5, max_hop_gap_ms: 30 * MIN, min_lamports: LAMPORTS_PER_SOL / 10 }, ret_window_ms: 30 * MIN, ret_max_hops: 2, ret_min_lamports: LAMPORTS_PER_SOL / 10 },
        outcome: outp,
        h_ms: h,
        half_life_ms: 1e15,
        shrink_a: 2.0,
        p0_create: 0.0,
        p0_good: 0.0,
        p0_rug: 0.0,
        base_good_ub: 1.0,
        base_rug_ub: 1.0,
        n_min: 2.0,
        markov_alpha: 0.5,
        idle_gap_ms: 10 * MIN,
        exit_margin_ms: 2000.0,
        sell_land_ms: 400.0,
        coverage_ok: true,
    };
    let pl = intel::features::run(w, &p, None);
    // Step 3 kill test
    writeln!(r, "## Step 3 kill test (repeat funders found in the earlier half, tested in the later half; H = 5 min)\n\n| mode | repeat funders | conversion of their fresh recipients | base rate (all fresh fundings) | creates in later half by them | lead median s |\n|---|---|---|---|---|---|").unwrap();
    for mode in [Mode::Direct, Mode::Upstream] {
        let k = killtest::run(&pl.base, &pl.rows, warm, split, t_last, h, mode, 0.0, 0.0);
        writeln!(r, "| {:?} | {} | {} | {} | {} | {} |", mode, k.n_repeat, ci(k.rep_k, k.rep_n), ci(k.base_k, k.base_n), k.per_day.iter().sum::<usize>(), k.lead_median_s.map_or("n/a".into(), |x| format!("{x:.0}"))).unwrap();
    }
    let closed: Vec<&intel::features::BaseEvent> = pl.base.iter().filter(|b| b.t + h <= t_last).collect();
    let pos = closed.iter().filter(|b| b.y(h)).count();
    writeln!(r, "\nBase rate over the whole window: fresh wallets funded ≥ 0.1 SOL that CREATE within 5 min: {}.\n", ci(pos, closed.len())).unwrap();
    // Step 4 families
    let (_, fams) = intel::famcheck::families(w.n_wallets, &pl.fb.joins, u64::MAX);
    let e5 = pl.fb.edges.iter().filter(|e| e.ev == intel::evidence::Ev::E5).count();
    writeln!(r, "## Step 4 families\n\nEvidence edges {} (return flows E5: {}), joins {}, families (size ≥ 2) {}, collector hits {}.\n", pl.fb.edges.len(), e5, pl.fb.joins.len(), fams.len(), pl.fb.collector_hits.len()).unwrap();
    // Step 6 outcomes (3-min horizon, entry ≥ 3 s, censored when the window ends first)
    let cl: Vec<usize> = (0..w.launches.len()).filter(|&i| !pl.outcomes[i].censored).collect();
    let mut lab: HashMap<String, usize> = HashMap::new();
    for &i in &cl {
        *lab.entry(format!("{:?}", pl.outcomes[i].label)).or_default() += 1;
    }
    let peaks: Vec<f64> = cl.iter().filter(|&&i| pl.outcomes[i].entry_t.is_some()).map(|&i| pl.outcomes[i].peak_mult).collect();
    let fm: Vec<f64> = (0..w.launches.len()).filter_map(|i| pl.devs[i].t_first_material.map(|t| t as f64 / 1000.0)).collect();
    writeln!(r, "## Step 6 outcomes (entry ≥ 3 s, 3-min horizon)\n\nCoins closed {} of {} (censored {}). Labels {:?}. Peak from reachable entry p50/p90/max = {} / {} / {}. Good (peak ≥ 2×): {}. Rug-like: {}. Dev first material sell p10/p50/p90 = {} / {} / {} s (n {}).\n",
        cl.len(), w.launches.len(), w.launches.len() - cl.len(), lab,
        stats::quantile(&peaks, 0.5).map_or("n/a".into(), |x| format!("{x:.2}×")), stats::quantile(&peaks, 0.9).map_or("n/a".into(), |x| format!("{x:.2}×")), peaks.iter().cloned().fold(f64::NAN, f64::max),
        ci(cl.iter().filter(|&&i| pl.outcomes[i].good).count(), cl.len()), ci(cl.iter().filter(|&&i| pl.outcomes[i].rug).count(), cl.len()),
        stats::quantile(&fm, 0.1).map_or("n/a".into(), |x| format!("{x:.1}")), stats::quantile(&fm, 0.5).map_or("n/a".into(), |x| format!("{x:.1}")), stats::quantile(&fm, 0.9).map_or("n/a".into(), |x| format!("{x:.1}")), fm.len()).unwrap();
    // Step 7 / 8 / Q3
    let q = pl.rows.iter().filter(|x| x.qualified()).count();
    let lq = pl.lrows.iter().filter(|x| x.qualified).count();
    writeln!(r, "## Steps 7–8 and Q1–Q3\n\nQUALIFIED families at any funding: {q} events; launches with a QUALIFIED family at CREATE: {lq}. GOOD-family trading signals: {}.\n", pl.lrows.iter().filter(|x| x.verdict == intel::reputation::Verdict::Good).count()).unwrap();
    writeln!(r, "Model training (Step 8) needs positives from qualified families: {} positives → not trainable on this window (04 §0.5: < 30 events = too few).\n", pl.rows.iter().filter(|x| x.qualified() && pl.base[x.base].y(h)).count()).unwrap();
    std::fs::write("reports/intel/live/backtest_real.md", &r).unwrap();
    println!("{r}");
}
// ---------------- funding trace from real transfers (public Solana RPC, logged, rate-limited) ----------------

const RPC: &str = "https://api.mainnet-beta.solana.com";

fn rpc(method: &str, params: &str, calls: &mut u64) -> Option<intel::json::Json> {
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
    for attempt in 0..4 {
        *calls += 1;
        std::thread::sleep(std::time::Duration::from_millis(130));
        let out = std::process::Command::new("curl").args(["-s", "-m", "20", "--connect-timeout", "10", "-X", "POST", "-H", "Content-Type: application/json", "--data", &body, &rpc_url()]).output().ok()?;
        let j = intel::json::parse(&String::from_utf8_lossy(&out.stdout)).ok();
        match j {
            Some(j) if j.get("error").is_none() => return j.get("result").cloned(),
            _ => std::thread::sleep(std::time::Duration::from_millis(1500 * (attempt + 1))),
        }
    }
    None
}

/// newest-first signatures (sig, slot, failed)
fn sigs_for(addr: &str, limit: usize, calls: &mut u64) -> Vec<(String, u64, bool)> {
    let p = format!(r#"["{addr}",{{"limit":{limit},"commitment":"confirmed"}}]"#);
    rpc("getSignaturesForAddress", &p, calls)
        .and_then(|r| r.arr().map(|a| a.to_vec()))
        .unwrap_or_default()
        .iter()
        .filter_map(|x| Some((x.get("signature")?.str()?.to_string(), x.get("slot")?.u64()?, !x.get("err").is_none_or(|e| e.is_null()))))
        .collect()
}

struct TxInfo {
    slot: u64,
    transfers: Vec<(String, String, u64)>,
    creators: Vec<String>,
}

fn get_tx(sig: &str, pr: &Programs, calls: &mut u64, cache: &mut HashMap<String, Option<TxInfo>>) -> Option<(u64, Vec<(String, String, u64)>, Vec<String>)> {
    if !cache.contains_key(sig) {
        let p = format!(r#"["{sig}",{{"encoding":"json","maxSupportedTransactionVersion":1,"commitment":"confirmed"}}]"#);
        let info = rpc("getTransaction", &p, calls).and_then(|j| intel::txview::TxView::from_rpc_json(&j).ok()).map(|t| {
            let d = intel::decode::decode(&t, pr);
            TxInfo { slot: t.slot, transfers: d.transfers.iter().map(|x| (b58_encode(&x.from), b58_encode(&x.to), x.lamports)).collect(), creators: d.creates.iter().map(|c| b58_encode(&c.creator)).collect() }
        });
        cache.insert(sig.to_string(), info);
    }
    cache[sig].as_ref().map(|i| (i.slot, i.transfers.clone(), i.creators.clone()))
}

fn trace(pr: &Programs, max_creators: usize) {
    let st = Store::open(Path::new("data/intel/live")).unwrap();
    let mut creators: Vec<(String, u64, String)> = Vec::new(); // (creator, create slot, mint)
    for hour in st.hours("staging", "launches") {
        for line in st.read_rows("staging", "launches", hour).unwrap() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() > 10 {
                creators.push((f[10].to_string(), f[1].parse().unwrap_or(0), f[7].to_string()));
            }
        }
    }
    creators.truncate(max_creators);
    let min = LAMPORTS_PER_SOL / 10;
    let mut calls = 0u64;
    let mut cache: HashMap<String, Option<TxInfo>> = HashMap::new();
    let mut rows = String::from("| # | creator | first material funder (SOL) | lead (slots) | chain to upstream | upstream busy? | upstream's other fresh recipients | of them created a coin | return flow to chain |\n|---|---|---|---|---|---|---|---|---|\n");
    let (mut n_funded, mut n_family, mut n_ret, mut sib_total, mut sib_created) = (0, 0, 0, 0, 0);
    let t0 = Instant::now();
    for (i, (c, cslot, _mint)) in creators.iter().enumerate() {
        let sigs = sigs_for(c, 30, &mut calls);
        let mut incoming: Vec<(u64, String, u64)> = Vec::new();
        let mut outgoing_after: Vec<(u64, String, u64)> = Vec::new();
        for (s, _, failed) in sigs.iter().rev() {
            if *failed {
                continue;
            }
            if let Some((slot, trs, _)) = get_tx(s, pr, &mut calls, &mut cache) {
                for (f, t, l) in trs {
                    if t == *c && f != *c && l >= min && slot <= *cslot {
                        incoming.push((slot, f.clone(), l));
                    }
                    if f == *c && t != *c && l >= min && slot > *cslot {
                        outgoing_after.push((slot, t.clone(), l));
                    }
                }
            }
        }
        let Some((fslot, funder, flam)) = incoming.first().cloned() else {
            let _ = writeln!(rows, "| {} | `{}…` | none seen in last 30 txs | - | - | - | - | - | - |", i + 1, &c[..6]);
            continue;
        };
        n_funded += 1;
        // walk up to 3 hops; stop at a busy wallet (≥ 100 txs within its newest page = hub/CEX-like)
        let mut chain = vec![funder.clone()];
        let mut cur = funder.clone();
        let mut cur_slot = fslot;
        let mut busy = false;
        for _ in 0..3 {
            let s2 = sigs_for(&cur, 100, &mut calls);
            if s2.len() >= 100 {
                busy = true;
                break;
            }
            let mut up = None;
            for (s, _, failed) in s2.iter().rev().take(25) {
                if *failed {
                    continue;
                }
                if let Some((slot, trs, _)) = get_tx(s, pr, &mut calls, &mut cache) {
                    if slot >= cur_slot {
                        continue;
                    }
                    if let Some((f, _, _)) = trs.iter().find(|(f, t, l)| *t == cur && *f != cur && *l >= min) {
                        up = Some((slot, f.clone()));
                        break;
                    }
                }
            }
            match up {
                Some((slot, f)) if !chain.contains(&f) => {
                    chain.push(f.clone());
                    cur = f;
                    cur_slot = slot;
                }
                _ => break,
            }
        }
        // siblings: other fresh recipients funded by the deepest non-busy upstream
        let top = if busy && chain.len() > 1 { chain[chain.len() - 2].clone() } else { chain.last().unwrap().clone() };
        let mut recips: Vec<String> = Vec::new();
        for (s, _, failed) in sigs_for(&top, 40, &mut calls).iter().take(40) {
            if *failed {
                continue;
            }
            if let Some((_, trs, _)) = get_tx(s, pr, &mut calls, &mut cache) {
                for (f, t, l) in trs {
                    if f == top && t != *c && l >= min && !recips.contains(&t) && !chain.contains(&t) {
                        recips.push(t);
                    }
                }
            }
            if recips.len() >= 10 {
                break;
            }
        }
        let mut created = 0;
        for rcp in &recips {
            let mut made = false;
            for (s, _, failed) in sigs_for(rcp, 8, &mut calls).iter() {
                if *failed {
                    continue;
                }
                if let Some((_, _, cr)) = get_tx(s, pr, &mut calls, &mut cache) {
                    if cr.contains(rcp) {
                        made = true;
                        break;
                    }
                }
            }
            created += made as usize;
        }
        sib_total += recips.len();
        sib_created += created;
        if created >= 1 {
            n_family += 1;
        }
        let ret = outgoing_after.iter().any(|(_, t, _)| chain.contains(t));
        n_ret += ret as usize;
        let _ = writeln!(rows, "| {} | `{}…` | `{}…` ({:.2}) | {} | {} hop(s) | {} | {} | {} | {} |", i + 1, &c[..6], &funder[..6], flam as f64 / 1e9, cslot.saturating_sub(fslot), chain.len(), if busy { "yes (stop)" } else { "no" }, recips.len(), created, if ret { "yes" } else { "no" });
        println!("creator {}/{} done, rpc calls {calls}, {:.0}s", i + 1, creators.len(), t0.elapsed().as_secs_f64());
        let _ = std::fs::write("reports/intel/live/trace_partial.md", &rows);
    }
    let ci = |k: usize, n: usize| { let (a, b) = intel::stats::wilson(k as f64, n as f64, intel::stats::Z95); format!("{k}/{n} = {:.3} [{a:.3}, {b:.3}]", if n == 0 { 0.0 } else { k as f64 / n as f64 }) };
    let rep = format!(
        "# Funding trace of REAL creators (history from Alchemy Solana RPC, decoded with the same decoder)\n\n{} creators from the gRPC capture; {calls} RPC calls; {:.0} s. Material = ≥ 0.1 SOL. Upstream stops at a wallet with ≥ 100 txs in its newest page (hub/CEX-like).\n\n{rows}\n## Summary\n\n- creators with a material funder seen: {}\n- creators whose upstream also funded other wallets that created a coin (family evidence, E3-type): {}\n- other fresh recipients of the same upstream that created a coin: {}\n- creators sending SOL back to their funding chain after CREATE (return flow, E5): {}\n\nLimits: only the newest 30 txs of each creator and 40 of each upstream are read; recipients checked = first 10; a wallet's coin creation is searched in its newest 8 txs. These are lower bounds.\n",
        creators.len(), t0.elapsed().as_secs_f64(), ci(n_funded, creators.len()), ci(n_family, n_funded), ci(sib_created, sib_total), ci(n_ret, n_funded)
    );
    std::fs::write("reports/intel/live/trace_real.md", &rep).unwrap();
    println!("{rep}");
}
// ================= 06 funder trace on REAL captured triggers + public RPC =================

struct Rpc {
    n: u64,
    errors: u64,
    last_raw: String,
}

impl Rpc {
    fn call(&mut self, method: &str, params: &str) -> Option<intel::json::Json> {
        let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
        for attempt in 0..5u64 {
            self.n += 1;
            std::thread::sleep(std::time::Duration::from_millis(110));
            let out = std::process::Command::new("curl").args(["-s", "-m", "25", "-X", "POST", "-H", "Content-Type: application/json", "--data", &body, &rpc_url()]).output().ok()?;
            let txt = String::from_utf8_lossy(&out.stdout).into_owned();
            if let Ok(j) = intel::json::parse(&txt) {
                if j.get("error").is_none() {
                    self.last_raw = txt;
                    return j.get("result").cloned();
                }
            }
            self.errors += 1;
            std::thread::sleep(std::time::Duration::from_millis(800 * (attempt + 1)));
        }
        None
    }
}

impl intel::funder::History for Rpc {
    fn sigs(&mut self, addr: &str, limit: usize) -> Vec<intel::funder::SigInfo> {
        let p = format!(r#"["{addr}",{{"limit":{},"commitment":"confirmed"}}]"#, limit.clamp(1, 1000));
        self.call("getSignaturesForAddress", &p)
            .and_then(|r| r.arr().map(|a| a.to_vec()))
            .unwrap_or_default()
            .iter()
            .filter_map(|x| Some(intel::funder::SigInfo { sig: x.get("signature")?.str()?.to_string(), slot: x.get("slot")?.u64()?, block_time: x.get("blockTime").and_then(|b| b.i64()), failed: !x.get("err").is_none_or(|e| e.is_null()) }))
            .collect()
    }
    fn tx(&mut self, sig: &str) -> Option<intel::txview::TxView> {
        let p = format!(r#"["{sig}",{{"encoding":"json","maxSupportedTransactionVersion":1,"commitment":"confirmed"}}]"#);
        let r = self.call("getTransaction", &p)?;
        intel::txview::TxView::from_rpc_json(&r).ok()
    }
    fn calls(&self) -> u64 {
        self.n
    }
}

fn funder_run(pr: &Programs, minutes: u64) {
    use intel::funder::{self, Cfg, History, Tracer, Verdict};
    use intel::stats::{quantile, wilson, Z95};
    let ci = |k: usize, n: usize| { let (a, b) = wilson(k as f64, n as f64, Z95); format!("{k}/{n} = {:.3} [{a:.3}, {b:.3}]", if n == 0 { 0.0 } else { k as f64 / n as f64 }) };
    let _ = std::fs::create_dir_all("reports/intel/funders");
    let _ = std::fs::create_dir_all("data/intel/funder");
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden");
    let _ = std::fs::create_dir_all(&golden);
    let cfg = Cfg { min_fund_lamports: LAMPORTS_PER_SOL / 20, max_tx: 60, max_recipients: 12, min_creators: 2, infra_max_per_day: 200.0, relay_window_slots: SLOTS_PER_10MIN, max_hops_up: 2, x_scan_tx: 8 };
    // ---- triggers = SOL transfers from the REAL gRPC capture (S2) ----
    let st = Store::open(Path::new("data/intel/live")).unwrap();
    let mut prog: HashSet<String> = HashSet::new();
    for h in st.hours("staging", "program_accounts") {
        for line in st.read_rows("staging", "program_accounts", h).unwrap() {
            if let Some(a) = line.split('\t').nth(2) {
                prog.insert(a.to_string());
            }
        }
    }
    let mut rows: Vec<(u64, u64, String, String, String, u64)> = Vec::new(); // (slot, tx_index, sig, from, to, lamports)
    for h in st.hours("staging", "transfers") {
        for line in st.read_rows("staging", "transfers", h).unwrap() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 11 {
                continue;
            }
            rows.push((f[1].parse().unwrap_or(0), f[2].parse().unwrap_or(0), f[0].to_string(), f[7].to_string(), f[8].to_string(), f[9].parse().unwrap_or(0)));
        }
    }
    rows.sort();
    let total = rows.len();
    let mut fan: HashMap<String, HashSet<String>> = HashMap::new();
    for r in &rows {
        fan.entry(r.3.clone()).or_default().insert(r.4.clone());
    }
    let mut seen: HashSet<String> = HashSet::new();
    let (mut d_material, mut d_self, mut d_notfirst, mut d_infra) = (0, 0, 0, 0);
    let mut cand = Vec::new();
    for r in &rows {
        let first_seen = seen.insert(r.4.clone()) && !seen.contains(&r.3) || !seen.contains(&r.4);
        let _ = first_seen;
        if r.5 < cfg.min_fund_lamports {
            d_material += 1;
        } else if r.3 == r.4 {
            d_self += 1;
        } else if prog.contains(&r.3) || fan[&r.3].len() > 50 {
            d_infra += 1;
        } else {
            cand.push(r.clone());
        }
    }
    // B must be first seen in this capture at this transfer (cheap pre-filter before the RPC freshness check)
    let mut first_at: HashMap<String, (u64, u64)> = HashMap::new();
    for r in &rows {
        first_at.entry(r.4.clone()).or_insert((r.0, r.1));
        first_at.entry(r.3.clone()).or_insert((r.0, r.1));
    }
    cand.retain(|r| {
        let ok = first_at.get(&r.4) == Some(&(r.0, r.1));
        if !ok {
            d_notfirst += 1;
        }
        ok
    });
    let mut rng = intel::rng::Rng::new(7);
    rng.shuffle(&mut cand); // outcome-blind order (L2/L5)
    let mut h = Rpc { n: 0, errors: 0, last_raw: String::new() };
    let mut tr = Tracer::default();
    let deadline = now_ms() + minutes * 60_000;
    let (mut verified, mut not_fresh, mut processed) = (0usize, 0usize, 0usize);
    let mut log = String::from("trigger_sig\tslot\tfunder\trecipient\tlamports\tverdict\tcheck_ms\tcalls\tcache\n");
    let mut events: Vec<(String, String, u64, Verdict)> = Vec::new(); // (A, B, slot, verdict)
    let (mut got_ff, mut got_cr) = (false, false);
    let t_start = Instant::now();
    for r in &cand {
        if now_ms() >= deadline {
            break;
        }
        processed += 1;
        // F0: freshness from the funding tx meta (B pre-balance 0) — the capture kept no meta for S2 txs
        let Some(tx) = h.tx(&r.2) else { not_fresh += 1; continue };
        let ff = funder::first_fundings(&tx, pr);
        if !ff.iter().any(|(f, t, _)| *f == r.3 && *t == r.4) {
            not_fresh += 1;
            continue;
        }
        if !got_ff {
            let _ = std::fs::write(golden.join("first_funding.json"), &h.last_raw);
            got_ff = true;
        }
        verified += 1;
        let hit = tr.cache.contains_key(&r.3);
        let c0 = h.calls();
        let t0 = Instant::now();
        let v = tr.process(&mut h, pr, &r.3, r.0, r.5, &cfg);
        let _ = writeln!(log, "{}\t{}\t{}\t{}\t{}\t{:?}\t{}\t{}\t{}", r.2, r.0, r.3, r.4, r.5, v, t0.elapsed().as_millis(), h.calls() - c0, if hit { "hit" } else { "miss" });
        events.push((r.3.clone(), r.4.clone(), r.0, v));
        if !got_cr {
            if let Some(c) = tr.checks.last().and_then(|q| q.creations.first()) {
                if h.tx(&c.create_sig).is_some() {
                    let _ = std::fs::write(golden.join("create_by_funded_wallet.json"), &h.last_raw);
                    got_cr = true;
                }
            }
        }
        if processed % 10 == 0 {
            println!("{:.0}s processed {processed}, verified fresh {verified}, calls {}, verdicts {:?}", t_start.elapsed().as_secs_f64(), h.calls(), tr.checks.iter().fold(HashMap::new(), |mut m, q| { *m.entry(format!("{:?}", q.verdict)).or_insert(0) += 1; m }));
        }
    }
    let step3_calls = h.calls();
    std::fs::write("data/intel/funder/step3_events.tsv", &log).unwrap();
    let mut vc: HashMap<Verdict, usize> = HashMap::new();
    for q in &tr.checks {
        *vc.entry(q.verdict).or_default() += 1;
    }
    let ms: Vec<f64> = tr.checks.iter().map(|q| q.ms as f64).collect();
    let calls_per: Vec<f64> = tr.checks.iter().map(|q| q.calls as f64).collect();
    let none_calls: Vec<f64> = tr.checks.iter().filter(|q| q.verdict == Verdict::None).map(|q| q.calls as f64).collect();
    let mut r3 = String::new();
    writeln!(r3, "# 06 step 3 — F0→F1→F2 on REAL triggers (captured Yellowstone S2 transfers) + Alchemy Solana RPC\n").unwrap();
    writeln!(r3, "Run {:.1} min (budget {minutes} min). RPC = public mainnet endpoint (no credits; calls counted). Caps for public RPC (06 defaults in brackets): max_tx {} [1000], max_recipients {} [50], recipient scan {} txs. min_fund 0.05 SOL, min_creators 2, relay window 10 min, ≤ 2 hops up.\n", t_start.elapsed().as_secs_f64() / 60.0, cfg.max_tx, cfg.max_recipients, cfg.x_scan_tx).unwrap();
    writeln!(r3, "## Funnel\n\n| stage | count |\n|---|---|").unwrap();
    writeln!(r3, "| captured SOL transfers (triggers) | {total} |\n| DROP not material (< 0.05 SOL) | {d_material} |\n| DROP A = B | {d_self} |\n| DROP A is infra (program account or > 50 recipients in window) | {d_infra} |\n| DROP B already seen earlier in the capture | {d_notfirst} |\n| candidates after free filters | {} |\n| processed within budget (seeded random order) | {processed} |\n| DROP B not fresh (pre-balance ≠ 0, checked on the funding tx) | {not_fresh} |\n| verified first fundings | {verified} |\n| F1 cache hits / misses | {} / {} |", cand.len(), tr.hits, tr.misses).unwrap();
    for v in [Verdict::None, Verdict::Weak, Verdict::Infra, Verdict::CreatorFunder] {
        writeln!(r3, "| F2 verdict {:?} | {} |", v, vc.get(&v).copied().unwrap_or(0)).unwrap();
    }
    writeln!(r3, "\n## Cost and speed\n\n- RPC calls {step3_calls} (errors/retries {}); per quick check p50/p95 = {:.0} / {:.0} calls; NONE checks p50 {:.0} calls.\n- Quick-check time p50 / p95 = {:.1} / {:.1} s (public RPC, ~110 ms pacing per call).\n",
        h.errors, quantile(&calls_per, 0.5).unwrap_or(f64::NAN), quantile(&calls_per, 0.95).unwrap_or(f64::NAN), quantile(&none_calls, 0.5).unwrap_or(f64::NAN), quantile(&ms, 0.5).unwrap_or(f64::NAN) / 1000.0, quantile(&ms, 0.95).unwrap_or(f64::NAN) / 1000.0).unwrap();
    writeln!(r3, "Golden fixtures saved from real txs: first funding {}, create by a funded wallet {}.\n", got_ff, got_cr).unwrap();
    std::fs::write("reports/intel/funders/step3_funnel.md", &r3).unwrap();
    println!("{r3}");

    // ================= step 4: F3 deep analysis (CREATOR_FUNDER only) =================
    let mut r4 = String::from("# 06 step 4 — F3 deep analysis of CREATOR_FUNDER funders (REAL)\n\n");
    let cfs: Vec<intel::funder::Quick> = tr.checks.iter().filter(|q| q.verdict == Verdict::CreatorFunder).cloned().collect();
    writeln!(r4, "{} CREATOR_FUNDER funders.\n\n| funder | via relay | first-funded seen | creators | conversion | dev first sell after CREATE (s) | money back to funder | upstream of funder | verdict |\n|---|---|---|---|---|---|---|---|---|", cfs.len()).unwrap();
    let cfg_deep = Cfg { max_recipients: 30, min_creators: usize::MAX, ..cfg };
    for q in &cfs {
        let s_ref = events.iter().find(|e| e.0 == q.funder).map_or(u64::MAX, |e| e.2);
        let d = funder::quick_check(&mut h, pr, &q.funder, s_ref, u64::MAX, &cfg_deep, cfg.max_hops_up); // full scan, no early stop
        let creations = if d.creations.len() >= q.creations.len() { d.creations.clone() } else { q.creations.clone() };
        let mut sells = Vec::new();
        let mut back = 0;
        for c in &creations {
            let ct = c.x_txs.iter().find(|(sl, _, _)| *sl == c.create_slot).and_then(|x| x.1);
            for (_, bt, t) in &c.x_txs {
                let dd = intel::decode::decode(t, pr);
                if dd.trades.iter().any(|x| b58_encode(&x.user) == c.x && !x.is_buy) {
                    if let (Some(a), Some(b)) = (ct, bt) {
                        sells.push((b - a) as f64);
                    }
                }
                if dd.transfers.iter().any(|x| b58_encode(&x.from) == c.x && b58_encode(&x.to) == q.funder) {
                    back += 1;
                }
            }
        }
        let upstream = d.oldest.as_ref().and_then(|o| h.tx(&o.sig)).and_then(|t| funder::first_fundings(&t, pr).into_iter().find(|(_, to, _)| *to == q.funder).map(|x| x.0));
        let short = |s: &str| format!("{}…{}", &s[..4], &s[s.len() - 4..]);
        let verdict = "TOO_FEW (coin outcomes not fetched on public RPC)";
        writeln!(r4, "| `{}` | {} | {} | {} | {} | {} | {}/{} | {} | {verdict} |", short(&q.funder), q.via_relay.as_deref().map_or("no".into(), &short), d.first_funded.len(), creations.len(), ci(creations.len(), d.first_funded.len().max(creations.len())),
            if sells.is_empty() { "n/a".into() } else { format!("p50 {:.0}", quantile(&sells, 0.5).unwrap()) }, back, creations.len(), upstream.as_deref().map_or("unknown".into(), &short)).unwrap();
        let mut dos = format!("# Funder {} (REAL, as-of slot {s_ref})\n\nVerdict: CREATOR_FUNDER; reputation TOO_FEW (outcomes not fetched).\n\n| burner | mint | funded slot | create slot | lag slots | funding SOL | create sig |\n|---|---|---|---|---|---|---|\n", short(&q.funder));
        for c in &creations {
            let _ = writeln!(dos, "| `{}` | `{}` | {} | {} | {} | {:.3} | `{}` |", short(&c.x), short(&c.mint), c.fund_slot, c.create_slot, c.create_slot.saturating_sub(c.fund_slot), c.fund_lamports as f64 / 1e9, c.create_sig);
        }
        let _ = std::fs::write(format!("reports/intel/funders/{}.md", short(&q.funder).replace('…', "_")), dos);
    }
    std::fs::write("reports/intel/funders/step4_deep.md", &r4).unwrap();
    println!("{r4}");

    // ================= step 5: §7 evaluation (did B create within H = 1 h?) =================
    let h_slots = 9_000u64;
    let label = |h: &mut Rpc, b: &str, s: u64| -> Option<u64> {
        for si in h.sigs(b, 30).into_iter().filter(|x| x.slot > s && x.slot <= s + h_slots && !x.failed) {
            if let Some(t) = h.tx(&si.sig) {
                if !funder::creates_by(&t, pr, b).is_empty() {
                    return Some(si.slot - s);
                }
            }
        }
        None
    };
    let mut groups: Vec<(&str, Vec<&(String, String, u64, Verdict)>)> = vec![
        ("B of CREATOR_FUNDER funders", events.iter().filter(|e| e.3 == Verdict::CreatorFunder).collect()),
        ("B of WEAK funders", events.iter().filter(|e| e.3 == Verdict::Weak).collect()),
        ("B of NONE funders (skip-miss check)", events.iter().filter(|e| e.3 == Verdict::None).collect()),
        ("all verified fresh B (base rate)", events.iter().collect()),
    ];
    let mut r5 = String::from("# 06 step 5 — §7 evaluation on REAL data (label: B creates within 1 h after the funding)\n\n| group | n checked | created within 1 h | lead p10 / p50 (s) |\n|---|---|---|---|\n");
    for (name, g) in groups.iter_mut() {
        rng.shuffle(g);
        let take: Vec<&&(String, String, u64, Verdict)> = g.iter().take(30).collect();
        let mut k = 0;
        let mut leads = Vec::new();
        for e in &take {
            if let Some(l) = label(&mut h, &e.1, e.2) {
                k += 1;
                leads.push(l as f64 * SLOT_S);
            }
        }
        writeln!(r5, "| {name} | {} | {} | {} / {} |", take.len(), ci(k, take.len()), quantile(&leads, 0.1).map_or("n/a".into(), |x| format!("{x:.0}")), quantile(&leads, 0.5).map_or("n/a".into(), |x| format!("{x:.0}"))).unwrap();
    }
    writeln!(r5, "\nTotal RPC calls {} (step 3: {step3_calls}). Groups are sampled (≤ 30, seeded) to bound calls; < 30 events = too few (04 §0.5).", h.calls()).unwrap();
    std::fs::write("reports/intel/funders/trace_eval.md", &r5).unwrap();
    println!("{r5}");
}
fn rpc_url() -> String {
    let e = env();
    e.get("HELIUS_RPC_URL").or_else(|| e.get("ALCHEMY_RPC_URL")).cloned().unwrap_or_else(|| RPC.to_string())
}

/// PAST data: funders' first-fundings that are ≥ 48 h old → did the funded wallet create a Pump.fun
/// coin within 24 h / 48 h? 4 worker threads, Alchemy RPC.
fn pastlabel(pr: &Programs, n_funders: usize) {
    use intel::funder::{self, History};
    let ev = std::fs::read_to_string("data/intel/funder/step3_events.tsv").unwrap_or_default();
    let mut funders: Vec<String> = ev.lines().skip(1).filter_map(|l| l.split('\t').nth(2).map(String::from)).collect();
    funders.sort();
    funders.dedup();
    intel::rng::Rng::new(11).shuffle(&mut funders);
    funders.truncate(n_funders);
    let mut h0 = Rpc { n: 0, errors: 0, last_raw: String::new() };
    let now_slot = h0.call("getSlot", "[]").and_then(|j| j.u64()).unwrap_or(0);
    let (d1, d2) = (SLOTS_PER_DAY, 2 * SLOTS_PER_DAY); // 24 h, 48 h in slots
    let cut = now_slot.saturating_sub(d2);
    let chunks: Vec<Vec<String>> = funders.chunks(funders.len().div_ceil(4).max(1)).map(|c| c.to_vec()).collect();
    let t0 = Instant::now();
    let res: Vec<Vec<(String, String, u64, Option<u64>)>> = std::thread::scope(|sc| {
        let hs: Vec<_> = chunks.into_iter().map(|ch| sc.spawn(move || {
            let mut h = Rpc { n: 0, errors: 0, last_raw: String::new() };
            let mut out = Vec::new();
            for f in ch {
                let sigs: Vec<_> = h.sigs(&f, 200).into_iter().filter(|s| s.slot < cut && !s.failed).collect();
                let mut recips = 0;
                for s in sigs.iter().take(25) {
                    let Some(t) = h.tx(&s.sig) else { continue };
                    for (from, to, lam) in funder::first_fundings(&t, pr) {
                        if from != f || lam < LAMPORTS_PER_SOL / 20 || recips >= 4 {
                            continue;
                        }
                        recips += 1;
                        // label: earliest CREATE by `to` after the funding (scan its oldest txs)
                        let xs: Vec<_> = h.sigs(&to, 100).into_iter().filter(|x| x.slot > s.slot && !x.failed).collect();
                        let mut lag = None;
                        for x in xs.iter().rev().take(10) {
                            if x.slot > s.slot + d2 {
                                break;
                            }
                            if let Some(tx) = h.tx(&x.sig) {
                                if !funder::creates_by(&tx, pr, &to).is_empty() {
                                    lag = Some(x.slot - s.slot);
                                    break;
                                }
                            }
                        }
                        out.push((f.clone(), to, s.slot, lag));
                    }
                    if recips >= 4 {
                        break;
                    }
                }
                println!("funder done ({} calls in this thread)", h.n);
            }
            out
        })).collect();
        hs.into_iter().map(|x| x.join().unwrap()).collect()
    });
    let all: Vec<_> = res.into_iter().flatten().collect();
    let ci = |k: usize, n: usize| { let (a, b) = intel::stats::wilson(k as f64, n as f64, intel::stats::Z95); format!("{k}/{n} = {:.3} [{a:.3}, {b:.3}]", if n == 0 { 0.0 } else { k as f64 / n as f64 }) };
    let k24 = all.iter().filter(|x| x.3.is_some_and(|l| l <= d1)).count();
    let k48 = all.iter().filter(|x| x.3.is_some_and(|l| l <= d2)).count();
    let funders_with = all.iter().filter(|x| x.3.is_some_and(|l| l <= d2)).map(|x| x.0.clone()).collect::<HashSet<_>>().len();
    let lags: Vec<f64> = all.iter().filter_map(|x| x.3).map(|l| l as f64 * SLOT_S / 3600.0).collect();
    let mut rep = format!("# PAST-data labels (REAL): first-fundings ≥ 48 h old by sampled funders → CREATE within 24 h / 48 h?\n\nFunders sampled {} (seeded, from the 06 step-3 funders), first-fundings checked {} (≤ 4 per funder, ≥ 0.05 SOL, funding older than slot {cut}), {:.0} s.\n\n| horizon | funded wallets that created a Pump.fun coin |\n|---|---|\n| 24 h | {} |\n| 48 h | {} |\n\nFunders with ≥ 1 such creator: {funders_with}. Funding → CREATE lag (h): {:?}.\n\nLimits: recipient scan = its oldest 10 txs after the funding; funders' newest 200 signatures, 25 older txs.\n",
        funders.len(), all.len(), t0.elapsed().as_secs_f64(), ci(k24, all.len()), ci(k48, all.len()), lags);
    let mut rows = String::from("funder\trecipient\tfund_slot\tcreate_lag_slots\n");
    for x in &all {
        let _ = writeln!(rows, "{}\t{}\t{}\t{}", x.0, x.1, x.2, x.3.map_or("-".into(), |l| l.to_string()));
    }
    std::fs::write("data/intel/funder/past_labels.tsv", rows).unwrap();
    rep.push('\n');
    std::fs::write("reports/intel/funders/past_labels_24h_48h.md", &rep).unwrap();
    println!("{rep}");
}
