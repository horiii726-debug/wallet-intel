//! ftrace — FAST funder track-record investigation (owner 30 Nov). Rust, std only, RPC over curl (prebuilt).
//! For every funder A in the input list (many at once, worker threads):
//!   1. getSignaturesForAddress(A) (1 call) → >= 1000 = BUSY (exchange/bot pattern, not traced further)
//!   2. newest `ftrace_max_funder_tx` txs in BATCH getTransaction → outgoing SOL transfers A → recipients
//!   3. recipients' signatures in BATCH → intersect with the CREATE INDEX (all Pump CREATE sigs from the mint
//!      authority, 1 call per 1000 creates) → which recipients created a coin after the funding — no tx fetch
//!   4. create txs (batch) → mint, curve, dev; each coin's curve history (batch, thinned) → entry (+3 s), peak, last,
//!      trades, dev first-sell second → class moon / rug / quiet / down / flat / open
//!   5. funder verdict with the SAME rule as live (`live_sink::quality_verdict`) → one row per funder, written at once
//!
//! Budgets per funder (config) keep heavy wallets from blocking the rest: PARTIAL / INCOMPLETE, never "none".
//! Usage (from wallet_intel/): `ftrace index` (build/refresh data/intel/ftrace/create_index.tsv),
//! `ftrace run <file> [n]` (trace the first n addresses of <file>, 1st column), `ftrace loop <every_s> <max>`.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use intel::codec::b58_encode;
use intel::decode::{decode, Programs, Venue, XferKind};
use intel::json::Json;
use intel::live_sink::{quality_verdict, FamCfg, Rep};
use intel::txview::TxView;

const MINT_AUTH: &str = "TSLvdd1pWpHVjahSpsvCXUbgwsL3JAcvokwaKt1eokM";
const DIR: &str = "data/intel/ftrace";

static CALLS: AtomicU64 = AtomicU64::new(0);
static REQS: AtomicU64 = AtomicU64::new(0);
static LIMITED: AtomicU64 = AtomicU64::new(0);
/// recipients answered from the creator set (no RPC, S2)
static SET_HITS: AtomicU64 = AtomicU64::new(0);
static LAST_ERR: Mutex<String> = Mutex::new(String::new());

struct Cfg {
    workers: usize,
    batch: usize,
    max_funder_tx: usize,
    max_recipients: usize,
    max_coins: usize,
    coin_tx: usize,
    lookback_s: i64,
    min_lamports: u64,
    budget: Duration,
    watch_s: i64,
    feed_pages: usize,
    busy_transfers: usize,
    fresh_age_ms: i64,
    fresh_min_p: f64,
    fam: FamCfg,
    lp: intel::label::LabelParams,
}

fn cfg() -> Cfg {
    let c = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").expect("config/intel.toml")).expect("config");
    let g = |k: &str| c.get_f64(k).unwrap_or_else(|| panic!("config param {k} missing"));
    Cfg {
        workers: g("ftrace_workers") as usize,
        batch: g("ftrace_batch") as usize,
        max_funder_tx: g("ftrace_max_funder_tx") as usize,
        max_recipients: g("ftrace_max_recipients") as usize,
        max_coins: g("ftrace_max_coins") as usize,
        coin_tx: g("ftrace_coin_tx") as usize,
        lookback_s: (g("ftrace_lookback_d") * 86400.0) as i64,
        min_lamports: (g("ftrace_min_sol") * 1e9) as u64,
        budget: Duration::from_secs(g("ftrace_funder_budget_s") as u64),
        watch_s: g("live_watch_s") as i64,
        feed_pages: g("ftrace_feed_pages") as usize,
        busy_transfers: g("ftrace_busy_transfers") as usize,
        fresh_age_ms: (g("ftrace_fresh_age_min") * 60_000.0) as i64,
        fresh_min_p: g("ftrace_fresh_min_p"),
        fam: FamCfg::from_config(&c).expect("family config"),
        lp: intel::label::LabelParams::from_config(&c).expect("label config"),
    }
}

fn url() -> String {
    std::fs::read_to_string(".rpc.env").unwrap_or_default().lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "HELIUS_RPC_URL" || k.trim() == "HELIUS_RPC_URL_1" || k.trim() == "ALCHEMY_RPC_URL").map(|(_, v)| v.trim().to_string()).expect("HELIUS_RPC_URL or ALCHEMY_RPC_URL missing in .rpc.env")
}

fn now_s() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

/// one RPC provider with its own pacing (each provider's limit is global for it, not per thread).
/// owner 30 Nov: use every RPC we have. Alchemy keeps full history; Shyft (~31 h on its batch backend) and RPC Fast
/// (~40 h) answer null / [] for older data instead of an error → such answers are re-asked on a full-history provider.
struct Prov {
    name: String,
    url: String,
    full: bool,
    next: Mutex<Instant>,
    gap_us_per_call: AtomicU64,
    calls: AtomicU64,
}

static PROVS: std::sync::OnceLock<Vec<Prov>> = std::sync::OnceLock::new();

fn provs() -> &'static [Prov] {
    PROVS.get_or_init(|| {
        let env = std::fs::read_to_string(".rpc.env").unwrap_or_default();
        let get = |k: &str| env.lines().filter_map(|l| l.split_once('=')).find(|(x, _)| x.trim() == k).map(|(_, v)| v.trim().to_string()).filter(|v| !v.is_empty());
        let mut v = Vec::new();
        // owner 11 Dec: several Helius accounts at once; each key has its own limit, so each is its own provider
        let mut list: Vec<(String, String, bool)> = helius_keys().into_iter().enumerate().map(|(i, k)| (if i == 0 { "helius".to_string() } else { format!("helius{}", i + 1) }, k, true)).collect();
        for (name, key, full) in [("alchemy", "ALCHEMY_RPC_URL", true), ("shyft", "SHYFT_RPC_URL", false), ("rpcfast", "RPCFAST_RPC_URL", false)] {
            list.extend(get(key).map(|u| (name.to_string(), u, full)));
        }
        for (name, url, full) in list {
            v.push(Prov { name, url, full, next: Mutex::new(Instant::now()), gap_us_per_call: AtomicU64::new(20_000), calls: AtomicU64::new(0) });
        }
        assert!(v.iter().any(|p| p.full), "HELIUS_RPC_URL or ALCHEMY_RPC_URL missing in .rpc.env");
        v
    })
}

/// per-provider call counts for the progress line (names only, never URLs)
fn prov_counts() -> String {
    provs().iter().map(|p| format!("{} {}", p.name, p.calls.load(Ordering::Relaxed))).collect::<Vec<_>>().join(" ")
}

/// the eligible provider whose pacing slot frees up first
fn pick(full_only: bool) -> usize {
    let ps = provs();
    (0..ps.len()).filter(|&i| !full_only || ps[i].full).min_by_key(|&i| *ps[i].next.lock().unwrap()).unwrap()
}

fn pace(pi: usize, n_calls: usize) {
    let p = &provs()[pi];
    let wait = {
        let mut nx = p.next.lock().unwrap();
        let now = Instant::now();
        let start = (*nx).max(now);
        *nx = start + Duration::from_micros(p.gap_us_per_call.load(Ordering::Relaxed) * n_calls as u64);
        start.saturating_duration_since(now)
    };
    std::thread::sleep(wait);
}

fn adapt(pi: usize, limited: bool) {
    let p = &provs()[pi];
    let g = p.gap_us_per_call.load(Ordering::Relaxed);
    p.gap_us_per_call.store(if limited { (g * 3 / 2).min(500_000) } else { (g * 99 / 100).max(2_000) }, Ordering::Relaxed);
}

/// BATCH JSON-RPC: many (method, params) in ONE http request. Result per item (None = failed after retries).
/// Spread over all providers; a null / empty answer from a limited-history provider is re-asked on a full one.
fn batch(_u: &str, items: &[(String, String)]) -> Vec<Option<Json>> {
    let mut out: Vec<Option<Json>> = vec![None; items.len()];
    let mut need_full = vec![false; items.len()];
    let mut todo: Vec<usize> = (0..items.len()).collect();
    for attempt in 0..8u64 {
        if todo.is_empty() {
            break;
        }
        // items that a limited provider could not answer go to a full-history provider first
        let full_only = todo.iter().any(|&i| need_full[i]);
        let send: Vec<usize> = if full_only { todo.iter().copied().filter(|&i| need_full[i]).collect() } else { todo.clone() };
        let pi = pick(full_only);
        let prov = &provs()[pi];
        let u = prov.url.as_str();
        let mut body = String::from("[");
        for (k, &i) in send.iter().enumerate() {
            if k > 0 {
                body.push(',');
            }
            let _ = write!(body, r#"{{"jsonrpc":"2.0","id":{i},"method":"{}","params":{}}}"#, items[i].0, items[i].1);
        }
        body.push(']');
        pace(pi, send.len());
        CALLS.fetch_add(send.len() as u64, Ordering::Relaxed);
        prov.calls.fetch_add(send.len() as u64, Ordering::Relaxed);
        REQS.fetch_add(1, Ordering::Relaxed);
        let txt = std::process::Command::new("curl")
            .args(["-s", "--compressed", "-m", "90", "-X", "POST", "-H", "Content-Type: application/json", "--data-binary", "@-", u])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut ch| {
                ch.stdin.take().unwrap().write_all(body.as_bytes())?;
                ch.wait_with_output()
            })
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let mut limited = false;
        if !txt.starts_with('[') {
            *LAST_ERR.lock().unwrap() = txt.chars().take(300).collect();
        }
        match intel::json::parse(&txt) {
            Ok(j) => match j.arr() {
                Some(arr) => {
                    for r in arr.iter() {
                        let Some(id) = r.get("id").and_then(|x| x.u64()) else { continue };
                        let id = id as usize;
                        if id >= items.len() {
                            continue;
                        }
                        match r.get("error") {
                            None => {
                                let res = r.get("result").cloned().unwrap_or(Json::Null);
                                let empty = matches!(res, Json::Null) || res.arr().is_some_and(|a| a.is_empty());
                                if empty && !prov.full {
                                    need_full[id] = true; // maybe older than its history: ask Alchemy
                                } else {
                                    out[id] = Some(res);
                                }
                            }
                            Some(e) => {
                                limited = true;
                                *LAST_ERR.lock().unwrap() = format!("{:?}", e.get("message").and_then(|m| m.str())).chars().take(300).collect();
                            }
                        }
                    }
                }
                None => limited = true, // whole request refused (e.g. 429 object)
            },
            Err(_) => limited = true,
        }
        todo.retain(|&i| out[i].is_none());
        adapt(pi, limited);
        if limited {
            LIMITED.fetch_add(1, Ordering::Relaxed);
        }
        // only back off when refused; re-asking a limited provider's empties on Alchemy needs no wait
        if limited && !todo.is_empty() {
            std::thread::sleep(Duration::from_millis((400 * (attempt + 1)).min(4000)));
        }
    }
    out
}

fn chunked(u: &str, items: Vec<(String, String)>, n: usize) -> Vec<Option<Json>> {
    let mut out = Vec::with_capacity(items.len());
    for ch in items.chunks(n.max(1)) {
        out.extend(batch(u, ch));
    }
    out
}

fn sig_params(addr: &str, limit: usize, before: Option<&str>) -> (String, String) {
    let b = before.map(|s| format!(r#","before":"{s}""#)).unwrap_or_default();
    ("getSignaturesForAddress".into(), format!(r#"["{addr}",{{"limit":{limit},"commitment":"confirmed"{b}}}]"#))
}

fn tx_params(sig: &str) -> (String, String) {
    ("getTransaction".into(), format!(r#"["{sig}",{{"encoding":"json","maxSupportedTransactionVersion":1,"commitment":"confirmed"}}]"#)) // K1 (30 Nov): Pump.fun txs are version 1; 0 = error -32015
}

/// (sig, block time, failed), newest first
fn parse_sigs(j: &Json) -> Vec<(String, i64, bool)> {
    let one = |x: &Json| -> Option<(String, i64, bool)> {
        let failed = !x.get("err").is_none_or(|e| e.is_null());
        Some((x.get("signature")?.str()?.to_string(), x.get("blockTime").and_then(|b| b.i64()).unwrap_or(0), failed))
    };
    j.arr().map(|a| a.iter().filter_map(one).collect()).unwrap_or_default()
}

fn programs() -> Programs {
    let v = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("vendor");
    Programs::load(&std::fs::read_to_string(v.join("pump.json")).unwrap(), &std::fs::read_to_string(v.join("pump_amm.json")).unwrap()).unwrap()
}

// ---------------- create index ----------------

fn index(c: &Cfg) {
    let u = url();
    let _ = std::fs::create_dir_all(DIR);
    let path = format!("{DIR}/create_index.tsv");
    let old: Vec<(String, i64)> = std::fs::read_to_string(&path).unwrap_or_default().lines().filter_map(|l| l.split_once('\t').map(|(s, t)| (s.to_string(), t.parse().unwrap_or(0)))).collect();
    let known: HashSet<&str> = old.iter().map(|x| x.0.as_str()).collect();
    let stop = now_s() - c.lookback_s;
    let mut new = Vec::<(String, i64)>::new();
    let t0 = Instant::now();
    // pass 1: newest → until a known sig; pass 2: older than the oldest known → until the lookback (resumable)
    let oldest = old.iter().min_by_key(|x| x.1).map(|x| x.0.clone());
    // pass 1 (newest): stop at the first already-known sig; pass 2 (older than our oldest): stop at the lookback
    let passes: Vec<(bool, Option<String>)> = if old.is_empty() { vec![(true, None)] } else { vec![(true, None), (false, oldest)] };
    for (newest_pass, start) in passes {
        let mut before = start;
        'pages: loop {
            let r = batch(&u, &[sig_params(MINT_AUTH, 1000, before.as_deref())]);
            let Some(j) = r[0].as_ref() else {
                println!("index page failed (kept what we have, rerun to resume): {}", LAST_ERR.lock().unwrap());
                break;
            };
            let page = parse_sigs(j);
            if page.is_empty() {
                break;
            }
            for (s, bt, failed) in &page {
                if (newest_pass && known.contains(s.as_str())) || *bt < stop {
                    break 'pages;
                }
                if !failed && !known.contains(s.as_str()) {
                    new.push((s.clone(), *bt));
                }
            }
            before = page.last().map(|x| x.0.clone());
            if new.len() % 20_000 < 1000 {
                println!("index: +{} new so far, at {}", new.len(), page.last().map_or(0, |x| x.1));
            }
        }
    }
    let mut all: Vec<(String, i64)> = new.into_iter().chain(old).filter(|x| x.1 >= stop).collect();
    all.sort_by_key(|b| std::cmp::Reverse(b.1));
    all.dedup_by(|a, b| a.0 == b.0);
    let mut out = String::new();
    for (s, t) in &all {
        let _ = writeln!(out, "{s}\t{t}");
    }
    std::fs::write(&path, out).unwrap();
    println!("create index: {} creates over {:.1} days, calls {} in {:.0}s", all.len(), (all.first().map_or(0, |x| x.1) - all.last().map_or(0, |x| x.1)) as f64 / 86400.0, CALLS.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
}

// ---------------- Goldsky Feeds (parsed wallet transfers, no RPC) ----------------

struct FeedX {
    from: String,
    to: String,
    out: bool,
    lamports: u64,
    ts: i64,
}

fn feeds_key() -> Option<String> {
    env_get("GOLDSKY_FEEDS_API_KEY").or_else(|| env_get("GOLDSKY_API_KEY"))
}

static FEED_REQS: AtomicU64 = AtomicU64::new(0);

/// Feeds rate limit is per key (Starter: 5 req/s): one global pacer
fn feed_pace() {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    let wait = {
        let mut g = NEXT.lock().unwrap();
        let now = Instant::now();
        let start = g.map_or(now, |n| n.max(now));
        *g = Some(start + Duration::from_millis(210));
        start.saturating_duration_since(now)
    };
    std::thread::sleep(wait);
}

/// "2026-11-30T01:54:57.000Z" → unix seconds (UTC)
fn iso_s(s: &str) -> i64 {
    let n = |a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    let (y, m, d) = (n(0, 4), n(5, 7), n(8, 10));
    let (yy, mm) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468) * 86400 + n(11, 13) * 3600 + n(14, 16) * 60 + n(17, 19)
}

/// newest-first native SOL transfers of `addr`, up to `max_pages` × 100. Returns (transfers, more pages exist, ok)
fn feed_transfers(key: &str, addr: &str, max_pages: usize) -> (Vec<FeedX>, bool, bool) {
    let mut out = Vec::new();
    let mut token: Option<String> = None;
    for _ in 0..max_pages {
        let mut url = format!("https://edge.goldsky.com/data/feeds/wallets/transfers?address={addr}&transfer_type=native&key={key}");
        if let Some(t) = &token {
            url.push_str(&format!("&page_token={t}"));
        }
        let mut got = None;
        for attempt in 0..5u64 {
            feed_pace();
            FEED_REQS.fetch_add(1, Ordering::Relaxed);
            let txt = std::process::Command::new("curl").args(["-s", "--compressed", "-m", "30", &url]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            if let Ok(j) = intel::json::parse(&txt) {
                if j.get("data").and_then(|d| d.arr()).is_some() {
                    got = Some(j);
                    break;
                }
            }
            *LAST_ERR.lock().unwrap() = txt.replace(key, "<key>").chars().take(200).collect();
            std::thread::sleep(Duration::from_millis(500 * (attempt + 1)));
        }
        let Some(j) = got else { return (out, false, false) };
        for r in j.get("data").and_then(|d| d.arr()).unwrap_or(&[]) {
            let g = |k: &str| r.get(k).and_then(|v| v.str()).unwrap_or("");
            out.push(FeedX {
                from: g("from_address").to_string(),
                to: g("to_address").to_string(),
                out: g("direction") == "out" && g("from_address") == addr,
                lamports: g("amount_raw").parse().unwrap_or(0),
                ts: iso_s(g("block_timestamp")),
            });
        }
        token = j.get("pagination").and_then(|p| p.get("next_page_token")).and_then(|t| t.str()).map(String::from);
        if token.is_none() {
            return (out, false, true);
        }
    }
    (out, true, true)
}

// ---------------- Helius Wallet API (parsed wallet transfers: in AND out in one call, owner 11 Dec) ----------------

/// (REST base, key) from HELIUS_RPC_URL = https://mainnet.helius-rpc.com/?api-key=KEY
/// every Helius RPC URL in .rpc.env: HELIUS_RPC_URL (or HELIUS_RPC_URL_1), then HELIUS_RPC_URL_2 .. HELIUS_RPC_URL_9 (one per account)
fn helius_keys() -> Vec<String> {
    ["HELIUS_RPC_URL".to_string(), "HELIUS_RPC_URL_1".to_string()].into_iter().chain((2..=9).map(|i| format!("HELIUS_RPC_URL_{i}"))).filter_map(|k| env_get(&k)).collect()
}

/// (base, key) of every Helius account, for the Wallet API
fn helius_wallets() -> Vec<(String, String)> {
    helius_keys().iter().filter_map(|u| {
        let key = u.split("api-key=").nth(1)?.split('&').next()?.to_string();
        let base = u.split('?').next()?.trim_end_matches('/').to_string();
        (!key.is_empty() && base.starts_with("https://")).then_some((base, key))
    }).collect()
}

/// Wallet API pacing: 4 req/s PER KEY; returns the key index whose slot frees first and waits for that slot
fn helius_pace(n_keys: usize) -> usize {
    static NEXT: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
    let (i, wait) = {
        let mut g = NEXT.lock().unwrap();
        let now = Instant::now();
        g.resize(n_keys.max(1), now);
        let i = (0..g.len()).min_by_key(|&i| g[i]).unwrap_or(0);
        let start = g[i].max(now);
        g[i] = start + Duration::from_millis(250);
        (i, start.saturating_duration_since(now))
    };
    std::thread::sleep(wait);
    i
}

/// one page of /v1/wallet/{addr}/transfers → SOL transfers of `addr` (in and out) + next cursor
fn helius_page(addr: &str, txt: &str) -> Option<(Vec<FeedX>, Option<String>)> {
    let j = intel::json::parse(txt).ok()?;
    let data = j.get("data").and_then(|d| d.arr())?;
    let mut out = Vec::new();
    for r in data {
        let g = |k: &str| r.get(k).and_then(|v| v.str()).unwrap_or("");
        if !(g("symbol") == "SOL" || g("mint").starts_with("So1111111111111111111111111111111111111111")) {
            continue;
        }
        let (dir, cp) = (g("direction"), g("counterparty").to_string());
        let ts = r.get("timestamp").and_then(|v| v.i64()).unwrap_or(0);
        let lamports = g("amountRaw").parse().unwrap_or(0);
        match dir {
            "out" => out.push(FeedX { from: addr.to_string(), to: cp, out: true, lamports, ts }),
            "in" => out.push(FeedX { from: cp, to: addr.to_string(), out: false, lamports, ts }),
            _ => {}
        }
    }
    let next = j.get("pagination").filter(|p| p.get("hasMore").and_then(|h| h.bool()).unwrap_or(false)).and_then(|p| p.get("nextCursor")).and_then(|t| t.str()).map(String::from);
    Some((out, next))
}

/// newest-first SOL transfers of `addr` from the Helius Wallet API, up to `max_pages` × 100 (same contract as
/// `feed_transfers`: transfers, more pages exist, ok)
fn helius_transfers(keys: &[(String, String)], addr: &str, max_pages: usize) -> (Vec<FeedX>, bool, bool) {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..max_pages {
        let mut got = None;
        for attempt in 0..5u64 {
            let (base, key) = &keys[helius_pace(keys.len())];
            let mut url = format!("{base}/v1/wallet/{addr}/transfers?limit=100&api-key={key}");
            if let Some(c) = &cursor {
                url.push_str(&format!("&cursor={c}"));
            }
            FEED_REQS.fetch_add(1, Ordering::Relaxed);
            let txt = std::process::Command::new("curl").args(["-s", "--compressed", "-m", "30", &url]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            if let Some(p) = helius_page(addr, &txt) {
                got = Some(p);
                break;
            }
            *LAST_ERR.lock().unwrap() = keys.iter().fold(txt, |t, (_, k)| t.replace(k.as_str(), "<key>")).chars().take(200).collect();
            std::thread::sleep(Duration::from_millis(500 * (attempt + 1)));
        }
        let Some((xs, next)) = got else { return (out, false, false) };
        out.extend(xs);
        cursor = next;
        if cursor.is_none() {
            return (out, false, true);
        }
    }
    (out, true, true)
}

// ---------------- one funder ----------------

#[derive(Default)]
struct CoinRes {
    recipient: String,
    mint: String,
    create_bt: i64,
    fund_lamports: u64,
    fund_to_create_s: i64,
    class: &'static str,
    peak_x: Option<f64>,
    last_x: Option<f64>,
    n_trades: usize,
    dev_sell_s: Option<i64>,
    /// owner 12 Dec: seconds from create to the top price, and to the crash (price <= 20 % of the top, after it)
    peak_s: Option<i64>,
    rug_s: Option<i64>,
    graduated: bool,
    create_sig: String,
    /// unified label (label.rs, K7)
    label: &'static str,
}

/// S2.1 creator set: every stored CREATE (DuckDB `launches` + current staging hour) by fee payer, user and creator
/// → (time, create sig). Time = receive time (launches.block_time is never filled by the gRPC capture; receive is
/// 2-3 s after the block at p50). Coverage = from the first stored create to the newest, minus capture gaps
/// (> 5 min without any create, ~20 creates/min normally): a funding window touching a gap is NOT answered here.
struct CreatorSet {
    by: HashMap<[u8; 32], Vec<(i64, String)>>,
    start: i64,
    end: i64,
    gaps: Vec<(i64, i64)>,
}

impl CreatorSet {
    fn load() -> CreatorSet {
        let mut by: HashMap<[u8; 32], Vec<(i64, String)>> = HashMap::new();
        let mut start = i64::MAX;
        let mut times: Vec<i64> = Vec::new();
        let tmp = format!("{DIR}/creator_set_tmp.tsv");
        let has_files = std::fs::read_dir("data/intel/live/staging/launches").is_ok_and(|mut d| d.next().is_some());
        let stg = "read_csv('data/intel/live/staging/launches/*.tsv', delim='\\t', header=true, all_varchar=true, quote='', escape='', null_padding=true)";
        // offline PC (13 Dec): no live DuckDB; WI_PARQUET = folder of the Parquet export (launches/*.parquet)
        let parquet = std::env::var("WI_PARQUET").ok().filter(|_| !std::path::Path::new("data/intel/live/intel.duckdb").exists());
        let base = parquet.as_ref().map(|p| format!("read_parquet('{p}/launches/*.parquet')")).unwrap_or_else(|| "launches".to_string());
        let src = if has_files { format!("(SELECT sig, recv_ms, fee_payer, \"user\", creator FROM {base} UNION ALL BY NAME SELECT sig, recv_ms, fee_payer, \"user\", creator FROM {stg})") } else { base };
        let sql = format!("COPY (SELECT sig, TRY_CAST(recv_ms AS BIGINT) // 1000, fee_payer, \"user\", creator FROM {src}) TO '{tmp}' (DELIMITER '\\t', HEADER false);");
        let db = if parquet.is_some() { ":memory:" } else { "data/intel/live/intel.duckdb" };
        let ro: &[&str] = if parquet.is_some() { &[] } else { &["-readonly"] };
        let ok = std::process::Command::new("tools/duckdb/duckdb.exe").arg("-no-agent").args(ro).args([db, "-c", &sql]).output().is_ok_and(|o| o.status.success());
        if ok {
            for l in std::fs::read_to_string(&tmp).unwrap_or_default().lines() {
                let f: Vec<&str> = l.split('\t').collect();
                let Some(bt) = f.get(1).and_then(|x| x.parse::<i64>().ok()) else { continue };
                start = start.min(bt);
                times.push(bt);
                let mut seen: Vec<[u8; 32]> = Vec::new();
                for w in f.iter().skip(2).take(3).filter_map(|x| intel::codec::key32(x)) {
                    if !seen.contains(&w) {
                        seen.push(w);
                        by.entry(w).or_default().push((bt, f[0].to_string()));
                    }
                }
            }
            let _ = std::fs::remove_file(&tmp);
        }
        for v in by.values_mut() {
            v.sort();
            v.dedup();
        }
        times.sort_unstable();
        let gaps = times.windows(2).filter(|w| w[1] - w[0] > 300).map(|w| (w[0], w[1])).collect();
        CreatorSet { by, start, end: times.last().copied().unwrap_or(0), gaps }
    }
    /// the 48 h window after a funding is fully observed (inside coverage, no capture gap)
    fn covers(&self, fund_bt: i64) -> bool {
        let to = (fund_bt + 48 * 3600).min(self.end);
        self.start != i64::MAX && fund_bt >= self.start + 60 && fund_bt <= self.end && !self.gaps.iter().any(|g| g.0 < to && g.1 > fund_bt)
    }
    fn creates_of(&self, w: &[u8; 32], from: i64, to: i64) -> impl Iterator<Item = &(i64, String)> {
        self.by.get(w).into_iter().flatten().filter(move |(t, _)| *t >= from && *t <= to)
    }
}
/// owner 12 Dec "a coin judged once is not judged again": the closed result of every coin already in
/// funder_coins.tsv (latest row per create sig, current label version), reused by every later trace and retry.
/// Fields kept: mint, class, peak_x, last_x, n_trades, dev_sell_s, graduated, label, peak_s, rug_s.
type Cached = (String, &'static str, Option<f64>, Option<f64>, usize, Option<i64>, bool, &'static str, Option<i64>, Option<i64>);

/// the fixed class / label words, so a cached row needs no leaked strings; anything else is not reused
fn word(s: &str) -> Option<&'static str> {
    const W: [&str; 20] = ["moon", "rug", "quiet", "down", "flat", "open", "unknown", "unresolved", "OPEN", "NO_TRADES", "GRADUATED", "DEV_SELF_DUMP", "RUG_LIKE", "HEALTHY", "QUIET", "DECLINE", "FLAT", "UNKNOWN_LIQ", "UNKNOWN", "UNRESOLVED"];
    W.iter().copied().find(|w| *w == s)
}

fn coin_cache() -> HashMap<String, Cached> {
    let mut m = HashMap::new();
    let ver = intel::label::LABEL_VERSION.to_string();
    for l in std::fs::read_to_string(format!("{DIR}/funder_coins.tsv")).unwrap_or_default().lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 16 || f[15] != ver {
            continue;
        }
        let (Some(class), Some(label)) = (word(f[6]), word(f[14])) else { continue };
        if !matches!(class, "moon" | "rug" | "quiet" | "down" | "flat") {
            m.remove(f[12]); // a newer open row: the coin is not closed any more in this file's order
            continue;
        }
        let o = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok());
        let oi = |i: usize| f.get(i).and_then(|v| v.parse::<i64>().ok());
        m.insert(f[12].to_string(), (f[2].to_string(), class, o(7), o(8), f[9].parse().unwrap_or(0), oi(10), f[11] == "1", label, oi(16), oi(17)));
    }
    m
}

static CACHE_HITS: AtomicU64 = AtomicU64::new(0);

fn trace_one(u: &str, pr: &Programs, idx: &HashMap<String, i64>, cs: &CreatorSet, c: &Cfg, a: &str, cache: &HashMap<String, Cached>) -> (String, Vec<CoinRes>) {
    let t0 = Instant::now();
    let calls0 = CALLS.load(Ordering::Relaxed);
    let over = || t0.elapsed() > c.budget;
    let mut status = "OK";
    let head = |st: &str, extra: String| format!("{a}\t{st}\t{extra}");
    let akey = intel::codec::key32(a).unwrap_or([0; 32]);
    let mut recips: HashMap<[u8; 32], (i64, u64)> = HashMap::new(); // recipient → (first funding time, lamports)
    // parent = who funded A: largest incoming SOL transfer (>= min) in the pages read (trace-up to the main wallet)
    let mut parent: Option<(String, u64)> = None;
    // 1+2. funder's SOL transfers, already parsed (in AND out, so the parent is known): Goldsky Feeds, else the
    // Helius Wallet API (owner 11 Dec); per-transaction RPC only if neither is configured
    let parsed = if let Some(fk) = feeds_key() { Some(feed_transfers(&fk, a, c.feed_pages)) } else { Some(helius_wallets()).filter(|k| !k.is_empty()).map(|k| helius_transfers(&k, a, c.feed_pages)) };
    let (n_hist, n_read) = if let Some((xs, more, ok)) = parsed {
        if !ok {
            return (head("PROVIDER_ERROR", format!("feeds failed\t{}", now_s())), vec![]);
        }
        if more && xs.len() >= c.busy_transfers {
            return (head("BUSY_LIMITED", format!("{}+ transfers\t{}", xs.len(), now_s())), vec![]);
        }
        if more {
            status = "PARTIAL";
        }
        for x in xs.iter().filter(|x| !x.out && x.to == a && x.from != a && x.lamports >= c.min_lamports) {
            if parent.as_ref().is_none_or(|p| x.lamports > p.1) {
                parent = Some((x.from.clone(), x.lamports));
            }
        }
        for x in xs.iter().filter(|x| x.out && x.lamports >= c.min_lamports) {
            let Some(to) = intel::codec::key32(&x.to) else { continue };
            let e = recips.entry(to).or_insert((x.ts, x.lamports));
            if x.ts < e.0 {
                *e = (x.ts, x.lamports);
            }
        }
        (xs.len(), xs.len())
    } else {
        let r = batch(u, &[sig_params(a, 1000, None)]);
        let Some(j) = r[0].as_ref() else { return (head("PROVIDER_ERROR", format!("sigs failed\t{}", now_s())), vec![]) };
        let sigs = parse_sigs(j);
        if sigs.len() >= 1000 {
            return (head("BUSY_LIMITED", format!("{} sigs\t{}", sigs.len(), now_s())), vec![]);
        }
        let want: Vec<&(String, i64, bool)> = sigs.iter().filter(|s| !s.2).take(c.max_funder_tx).collect();
        let txs = chunked(u, want.iter().map(|s| tx_params(&s.0)).collect(), c.batch);
        let mut tx_fail = 0;
        for (s, t) in want.iter().zip(txs.iter()) {
            let Some(tv) = t.as_ref().and_then(|j| TxView::from_rpc_json(j).ok()) else {
                tx_fail += 1;
                continue;
            };
            for x in decode(&tv, pr).transfers.iter().filter(|x| x.from == akey && x.kind == XferKind::Transfer && x.lamports >= c.min_lamports) {
                let e = recips.entry(x.to).or_insert((s.1, x.lamports));
                if s.1 < e.0 {
                    *e = (s.1, x.lamports);
                }
            }
        }
        if tx_fail > 0 || sigs.len() > c.max_funder_tx {
            status = "PARTIAL";
        }
        (sigs.len(), want.len())
    };
    // 3. recipients' signatures ∩ create index (newest fundings first)
    let mut rl: Vec<([u8; 32], (i64, u64))> = recips.into_iter().collect();
    rl.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
    rl.truncate(c.max_recipients);
    // K2 / S2 (30 Nov): fundings inside the creator-set coverage are answered from the set (every stored CREATE,
    // no RPC); only older fundings still read the recipient's signatures, now 1000 instead of the newest 100
    let mut creates: Vec<(String, String, i64, i64, u64)> = Vec::new(); // (recipient, create sig, create bt, fund bt, lamports)
    let (in_set, rpc_rl): (Vec<_>, Vec<_>) = rl.iter().partition(|(_, (fbt, _))| cs.covers(*fbt));
    for (r, (fbt, lam)) in &in_set {
        for (cbt, sig) in cs.creates_of(r, *fbt, fbt + 48 * 3600) {
            creates.push((b58_encode(r), sig.clone(), *cbt, *fbt, *lam));
        }
    }
    SET_HITS.fetch_add(in_set.len() as u64, Ordering::Relaxed);
    let rsig = chunked(u, rpc_rl.iter().map(|(r, _)| sig_params(&b58_encode(r), 1000, None)).collect(), c.batch);
    for ((r, (fbt, lam)), s) in rpc_rl.iter().zip(rsig.iter()) {
        let Some(s) = s else {
            status = "PARTIAL";
            continue;
        };
        for (sig, bt, _) in parse_sigs(s) {
            if let Some(&cbt) = idx.get(&sig) {
                if cbt >= *fbt && cbt <= fbt + 48 * 3600 {
                    creates.push((b58_encode(r), sig, cbt, *fbt, *lam));
                }
            }
            let _ = bt;
        }
    }
    let n_creators = creates.iter().map(|c| c.0.clone()).collect::<HashSet<_>>().len();
    creates.sort_by_key(|x| std::cmp::Reverse(x.2));
    creates.truncate(c.max_coins);
    // 4. create txs → mint / curve / dev, then each coin's curve history (shared with `recheck`)
    // coins already closed in funder_coins.tsv are reused, not fetched again
    let mut coins = Vec::new();
    let (hit, creates): (Vec<_>, Vec<_>) = creates.into_iter().partition(|x| cache.contains_key(&x.1));
    for cr in &hit {
        let k = &cache[&cr.1];
        CACHE_HITS.fetch_add(1, Ordering::Relaxed);
        coins.push(CoinRes { recipient: cr.0.clone(), create_sig: cr.1.clone(), create_bt: cr.2, fund_lamports: cr.4, fund_to_create_s: cr.2 - cr.3,
            mint: k.0.clone(), class: k.1, peak_x: k.2, last_x: k.3, n_trades: k.4, dev_sell_s: k.5, graduated: k.6, label: k.7, peak_s: k.8, rug_s: k.9 });
    }
    let ctx = chunked(u, creates.iter().map(|x| tx_params(&x.1)).collect(), c.batch);
    let now = now_s();
    for (cr, t) in creates.iter().zip(ctx.iter()) {
        if over() {
            status = "PARTIAL";
            break;
        }
        match judge(u, pr, c, cr, t.as_ref(), now) {
            Some(res) => coins.push(res),
            None => status = "PARTIAL",
        }
    }
    // 5. verdict with the live rule
    let mut rep = Rep { creators: n_creators as u32, ..Default::default() };
    let mut sells: Vec<i64> = Vec::new();
    for c in &coins {
        match c.class {
            "open" | "unknown" => continue,
            "moon" => rep.moons += 1,
            "rug" => rep.rugs += 1,
            "quiet" => rep.quiet += 1,
            "down" => rep.down += 1,
            _ => {}
        }
        rep.finals += 1;
        if let Some(s) = c.dev_sell_s {
            sells.push(s);
        }
    }
    sells.sort();
    let akey2 = akey;
    let mut m = HashMap::new();
    m.insert(akey2, rep.clone());
    let (verdict, lb) = quality_verdict(&[akey2], &m, &c.fam);
    let extra = format!(
        "{}\t{}\t{}\t{n_creators}\t{}\t{}\t{}\t{}\t{}\t{}\t{lb:.3}\t{}\t{verdict}\t{}\t{:.1}\t{}",
        n_hist,
        n_read,
        rl.len(),
        coins.len(),
        rep.finals,
        rep.moons,
        rep.rugs,
        rep.quiet,
        rep.down,
        sells.get(sells.len() / 2).map_or("-".into(), |s| s.to_string()),
        CALLS.load(Ordering::Relaxed) - calls0,
        t0.elapsed().as_secs_f64(),
        parent.as_ref().map_or("-", |p| p.0.as_str())
    );
    // K3 (30 Nov): explicit profile states; traced_at (unix s) is always the last column
    let st = match status {
        "OK" if rl.is_empty() => "NO_RELEVANT_HISTORY_FOUND",
        "OK" => "COMPLETE",
        s => s,
    };
    (head(st, format!("{extra}\t{}", now_s())), coins)
}

/// one coin: create tx (already fetched or None) → mint / curve / dev → curve history (thinned) → unified label
/// (label.rs, K7). `cr` = (recipient, create sig, create bt, fund bt, lamports). None = create tx unreadable.
fn judge(u: &str, pr: &Programs, c: &Cfg, cr: &(String, String, i64, i64, u64), t: Option<&Json>, now: i64) -> Option<CoinRes> {
    let tv = t.and_then(|j| TxView::from_rpc_json(j).ok())?;
    let d = decode(&tv, pr);
    let cc = d.creates.first()?;
    let (mint, curve, dev) = (cc.mint, b58_encode(&cc.bonding_curve), tv.keys.first().copied().unwrap_or([0; 32]));
    let mut res = CoinRes { recipient: cr.0.clone(), create_sig: cr.1.clone(), mint: b58_encode(&mint), create_bt: cr.2, fund_lamports: cr.4, fund_to_create_s: cr.2 - cr.3, class: "open", label: "OPEN", ..Default::default() };
    if cr.2 + c.watch_s > now {
        return Some(res); // window still open: not judged (recheck later, K4)
    }
    let cs = batch(u, &[sig_params(&curve, 1000, None)]);
    let Some(cs) = cs[0].as_ref() else {
        res.class = "unknown";
        res.label = "UNKNOWN";
        return Some(res);
    };
    let mut win: Vec<(String, i64, bool)> = parse_sigs(cs).into_iter().filter(|s| !s.2 && s.1 >= cr.2 && s.1 <= cr.2 + c.watch_s).collect();
    win.reverse(); // oldest first
    res.n_trades = win.len();
    // thin: first 2/3 of the budget from the start (entry, early peak, dev sell), rest spread, plus the last
    let k = c.coin_tx.min(win.len());
    let mut pick: Vec<usize> = (0..(k * 2 / 3).min(win.len())).collect();
    let rest = k - pick.len();
    if rest > 0 && win.len() > pick.len() {
        let (lo, n) = (pick.len(), win.len() - pick.len());
        pick.extend((0..rest).map(|i| lo + i * n / rest));
        pick.push(win.len() - 1);
    }
    pick.sort();
    pick.dedup();
    let ttx = chunked(u, pick.iter().map(|&i| tx_params(&win[i].0)).collect(), c.batch);
    let mut pts: Vec<(i64, f64, f64, bool, bool)> = Vec::new(); // (t, price, liq SOL, is_dev, is_buy)
    for (&i, t) in pick.iter().zip(ttx.iter()) {
        let Some(tv) = t.as_ref().and_then(|j| TxView::from_rpc_json(j).ok()) else { continue };
        let dd = decode(&tv, pr);
        res.graduated |= dd.migrations.iter().any(|m| m.mint == mint);
        for tr in dd.trades.iter().filter(|tr| tr.venue == Venue::Curve && tr.mint == Some(mint) && tr.price_den > 0) {
            pts.push((win[i].1, tr.price_num as f64 / tr.price_den as f64, tr.liq_lamports as f64 / 1e9, tr.user == dev, tr.is_buy));
        }
    }
    pts.sort_by_key(|x| x.0);
    if let Some((ip, top)) = pts.iter().enumerate().max_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).map(|(i, p)| (i, p.1)) {
        res.peak_s = Some(pts[ip].0 - cr.2);
        res.rug_s = pts[ip..].iter().find(|p| p.1 <= 0.2 * top).map(|p| p.0 - cr.2);
    }
    let mut acc = intel::label::Acc::default();
    for p in &pts {
        acc.push((p.0 - cr.2) as f64, p.1, p.2, p.3, p.4, &c.lp);
    }
    let o = acc.finish(res.graduated, (now - cr.2) as f64, c.watch_s as f64, &c.lp);
    let l = o.label.unwrap_or(intel::label::Label::Open);
    res.dev_sell_s = o.dev_first_sell_s.map(|s| s as i64);
    res.peak_x = o.peak_x;
    res.last_x = o.last_x;
    res.class = l.class();
    res.label = l.name();
    Some(res)
}

/// latest row per funder of funder_history.tsv: (status, traced_at, attempts); traced_at = last column (0 = old row)
fn history_state() -> HashMap<String, (String, i64, u32)> {
    let mut m: HashMap<String, (String, i64, u32)> = HashMap::new();
    for l in std::fs::read_to_string(format!("{DIR}/funder_history.tsv")).unwrap_or_default().lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 2 {
            continue;
        }
        let at = f.last().and_then(|x| x.parse::<i64>().ok()).filter(|x| *x > 1_000_000_000).unwrap_or(0);
        let e = m.entry(f[0].to_string()).or_insert((String::new(), 0, 0));
        e.2 += (f[1] != "RECHECK") as u32;
        e.0 = f[1].to_string();
        e.1 = e.1.max(at);
    }
    m
}

/// K3 retry rule for one funder: latest status, its trace time (unix s), number of traces so far
fn retry_due(st: &str, at: i64, n: u32, now: i64) -> bool {
    let (wait, max) = match st {
        "PARTIAL" | "PROVIDER_ERROR" | "INCOMPLETE" => (1800, 3),
        "BUSY" | "BUSY_LIMITED" => (86_400, 2),
        _ => (i64::MAX, 0),
    };
    n < max && now.saturating_sub(at) >= wait
}

/// K4 recheck rule: a coin created at `cbt`, last checked at `checked`, is due when a checkpoint passed since
fn cp_due(cbt: i64, checked: i64, now: i64, cps: &[i64]) -> bool {
    cps.iter().any(|&cp| now >= cbt + cp && checked < cbt + cp)
}

/// K3 (30 Nov): which funders are done and which are due for a retry. Done = COMPLETE / NO_RELEVANT_HISTORY_FOUND
/// (and old OK rows). PARTIAL / PROVIDER_ERROR (old INCOMPLETE): retry after 30 min, at most 3 traces; BUSY_LIMITED
/// (old BUSY): once more after 24 h. Returns (done set, due retries oldest first).
fn retry_plan(now: i64) -> (HashSet<String>, Vec<String>) {
    let mut done = HashSet::new();
    let mut due: Vec<(i64, String)> = Vec::new();
    for (a, (st, at, n)) in history_state() {
        if retry_due(&st, at, n, now) {
            due.push((at, a));
        } else {
            done.insert(a);
        }
    }
    due.sort();
    (done, due.into_iter().map(|x| x.1).collect())
}

/// K4 (30 Nov): OPEN / UNKNOWN history coins are judged again 2 h after create (end of the watch window),
/// then at 6 h and 48 h; after the 48 h check a still open coin becomes UNRESOLVED (explicit, never "none").
/// New coin rows are appended (latest row per funder+mint wins) and each touched funder gets a RECHECK row in
/// funder_history.tsv with its counts recomputed from its latest coin rows (the live sink reads those).
fn recheck(c: &Cfg, max: usize) {
    let now = now_s();
    let cpath = format!("{DIR}/funder_coins.tsv");
    let Ok(txt) = std::fs::read_to_string(&cpath) else { return };
    let mut latest: HashMap<(String, String), Vec<String>> = HashMap::new();
    let mut order: Vec<(String, String)> = Vec::new();
    for l in txt.lines().skip(1) {
        let f: Vec<String> = l.split('\t').map(String::from).collect();
        if f.len() < 12 {
            continue;
        }
        let k = (f[0].clone(), f[2].clone());
        if latest.insert(k.clone(), f).is_none() {
            order.push(k);
        }
    }
    let cps = [c.watch_s, 6 * 3600, 48 * 3600];
    let mut jobs: Vec<Vec<String>> = Vec::new();
    for k in &order {
        let f = &latest[k];
        if !(f[6] == "open" || f[6] == "unknown") {
            continue;
        }
        let (Ok(cbt), true) = (f[3].parse::<i64>(), f.get(12).is_some_and(|s| s.len() > 30)) else { continue };
        let checked = f.get(13).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
        if cp_due(cbt, checked, now, &cps) {
            jobs.push(f.clone());
        }
    }
    if jobs.is_empty() {
        return;
    }
    jobs.truncate(max);
    let u = url();
    let pr = programs();
    let ctx = chunked(&u, jobs.iter().map(|f| tx_params(&f[12])).collect(), c.batch);
    let mut touched: HashSet<String> = HashSet::new();
    let mut out = String::new();
    let (mut n_closed, mut n_open) = (0, 0);
    for (f, t) in jobs.iter().zip(ctx.iter()) {
        let cbt: i64 = f[3].parse().unwrap_or(0);
        let fbt = cbt - f[5].parse::<i64>().unwrap_or(0);
        let cr = (f[1].clone(), f[12].clone(), cbt, fbt, f[4].parse().unwrap_or(0));
        let mut res = judge(&u, &pr, c, &cr, t.as_ref(), now).unwrap_or(CoinRes { recipient: f[1].clone(), create_sig: f[12].clone(), mint: f[2].clone(), create_bt: cbt, fund_lamports: cr.4, fund_to_create_s: cbt - fbt, class: "unknown", label: "UNKNOWN", ..Default::default() });
        if (res.class == "open" || res.class == "unknown") && now >= cbt + 48 * 3600 {
            res.class = "unresolved";
            res.label = "UNRESOLVED";
        }
        if res.class == "open" || res.class == "unknown" {
            n_open += 1;
        } else {
            n_closed += 1;
        }
        out.push_str(&coin_line(&f[0], &res, now));
        touched.insert(f[0].clone());
    }
    let mut g = std::fs::OpenOptions::new().append(true).open(&cpath).unwrap();
    let _ = g.write_all(out.as_bytes());
    // funder summaries from the latest coin rows (re-read: includes the rows just written)
    let mut per: HashMap<String, Vec<(String, Option<i64>)>> = HashMap::new();
    let mut last: HashMap<(String, String), (String, Option<i64>)> = HashMap::new();
    for l in std::fs::read_to_string(&cpath).unwrap_or_default().lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 12 && touched.contains(f[0]) {
            last.insert((f[0].to_string(), f[2].to_string()), (f[6].to_string(), f[10].parse().ok()));
        }
    }
    for ((a, _), v) in last {
        per.entry(a).or_default().push(v);
    }
    let hist = std::fs::read_to_string(format!("{DIR}/funder_history.tsv")).unwrap_or_default();
    let mut prev: HashMap<&str, Vec<&str>> = HashMap::new();
    for l in hist.lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 17 {
            prev.insert(f[0], f);
        }
    }
    let mut hout = String::new();
    for (a, cs) in &per {
        let Some(p) = prev.get(a.as_str()) else { continue };
        let mut rep = Rep { creators: p[5].parse().unwrap_or(0), ..Default::default() };
        let mut sells: Vec<i64> = Vec::new();
        for (cl, ds) in cs {
            match cl.as_str() {
                "open" | "unknown" | "unresolved" => continue,
                "moon" => rep.moons += 1,
                "rug" => rep.rugs += 1,
                "quiet" => rep.quiet += 1,
                "down" => rep.down += 1,
                _ => {}
            }
            rep.finals += 1;
            if let Some(s) = ds {
                sells.push(*s);
            }
        }
        sells.sort();
        let key = intel::codec::key32(a).unwrap_or([0; 32]);
        let mut m = HashMap::new();
        m.insert(key, rep.clone());
        let (verdict, lb) = quality_verdict(&[key], &m, &c.fam);
        let parent = p.get(17).copied().unwrap_or("-");
        let _ = writeln!(
            hout,
            "{a}\tRECHECK\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{lb:.3}\t{}\t{verdict}\t0\t0.0\t{parent}\t{now}",
            p[2], p[3], p[4], p[5], cs.len(), rep.finals, rep.moons, rep.rugs, rep.quiet, rep.down,
            sells.get(sells.len() / 2).map_or("-".into(), |s| s.to_string())
        );
    }
    let mut h = std::fs::OpenOptions::new().append(true).open(format!("{DIR}/funder_history.tsv")).unwrap();
    let _ = h.write_all(hout.as_bytes());
    println!("recheck: {} coins (closed {n_closed}, still open {n_open}), {} funders updated, calls {}", jobs.len(), per.len(), CALLS.load(Ordering::Relaxed));
}

/// K4 for rows written before 30 Nov 13:45 (no create sig stored): their funder is traced once more after the
/// coin's watch window closed (at most 3 traces in total), which writes fresh coin rows with the sig.
fn legacy_open(c: &Cfg, now: i64, done: &HashSet<String>) -> Vec<String> {
    let st = history_state();
    let mut out: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    let mut latest: HashMap<(String, String), (String, i64, bool)> = HashMap::new();
    for l in std::fs::read_to_string(format!("{DIR}/funder_coins.tsv")).unwrap_or_default().lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 12 {
            latest.insert((f[0].to_string(), f[2].to_string()), (f[6].to_string(), f[3].parse().unwrap_or(0), f.len() > 12));
        }
    }
    for ((a, _), (cl, cbt, has_sig)) in latest {
        let traces = st.get(&a).map_or(0, |x| x.2);
        if (cl == "open" || cl == "unknown") && !has_sig && now >= cbt + c.watch_s && traces < 3 && done.contains(&a) && seen.insert(a.clone()) {
            out.push(a);
        }
    }
    out.sort();
    out
}
fn coin_line(funder: &str, x: &CoinRes, now: i64) -> String {
    let o = |v: Option<f64>| v.map_or("-".into(), |v| format!("{v:.3}"));
    format!(
        "{funder}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{now}\t{}\t{}\t{}\t{}\n",
        x.recipient,
        x.mint,
        x.create_bt,
        x.fund_lamports,
        x.fund_to_create_s,
        x.class,
        o(x.peak_x),
        o(x.last_x),
        x.n_trades,
        x.dev_sell_s.map_or("-".into(), |v| v.to_string()),
        x.graduated as u8,
        x.create_sig,
        x.label,
        intel::label::LABEL_VERSION,
        x.peak_s.map_or("-".into(), |v| v.to_string()),
        x.rug_s.map_or("-".into(), |v| v.to_string())
    )
}

fn done_set() -> HashSet<String> {
    std::fs::read_to_string(format!("{DIR}/funder_history.tsv")).unwrap_or_default().lines().filter_map(|l| l.split('\t').next().map(String::from)).collect()
}

fn run(c: &Cfg, file: &str, n: usize) {
    let done = done_set();
    let list: Vec<String> = std::fs::read_to_string(file).expect("input file").lines().filter_map(|l| l.split('\t').next().map(|s| s.trim().to_string())).filter(|s| s.len() >= 32 && !done.contains(s)).collect::<Vec<_>>().into_iter().take(n).collect();
    run_list(c, list, done.len());
}

/// queue from the live capture (funder_queue: staging files of the current hour + DuckDB table). Owner 11 Dec:
/// the funder whose transfer ML-1 gave the highest p_create first (Helius credits go where a coin is most likely),
/// then the newest. One entry per funder (its best p, its newest time).
fn queue_rows() -> Vec<(f64, i64, String)> {
    let mut rows: Vec<(f64, i64, String)> = Vec::new(); // (p_create, recv_ms, funder)
    let p = |v: Option<&&str>| v.and_then(|s| s.parse::<f64>().ok()).filter(|x| x.is_finite()).unwrap_or(0.0);
    if let Ok(rd) = std::fs::read_dir("data/intel/live/staging/funder_queue") {
        for e in rd.flatten() {
            for l in std::fs::read_to_string(e.path()).unwrap_or_default().lines().skip(1) {
                let f: Vec<&str> = l.split('\t').collect();
                if f.len() >= 2 {
                    rows.push((p(f.get(4)), f[1].parse().unwrap_or(0), f[0].to_string()));
                }
            }
        }
    }
    let tmp = format!("{DIR}/queue_tmp.tsv");
    let sql = format!("COPY (SELECT funder, max(TRY_CAST(recv_ms AS BIGINT)), coalesce(max(TRY_CAST(p_create AS DOUBLE)), 0) FROM funder_queue GROUP BY funder) TO '{tmp}' (DELIMITER '\\t', HEADER false);");
    let ok = std::process::Command::new("tools/duckdb/duckdb.exe").args(["-no-agent", "-readonly", "data/intel/live/intel.duckdb", "-c", &sql]).output().is_ok_and(|o| o.status.success());
    if ok {
        for l in std::fs::read_to_string(&tmp).unwrap_or_default().lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() >= 3 {
                rows.push((p(f.get(2)), f[1].parse().unwrap_or(0), f[0].to_string()));
            }
        }
        let _ = std::fs::remove_file(&tmp);
    }
    rows
}

/// owner 12 Dec: EVERY sender that funded a creator is traced (its other funded wallets = its record), newest first.
/// Read from funding_pos_v2 with any filter verdict (a dropped or flagged funding still names a real sender).
fn creator_funders() -> Vec<String> {
    let tmp = format!("{DIR}/creator_funders_tmp.tsv");
    let sql = format!("COPY (SELECT \"from\" FROM funding_pos_v2 WHERE length(\"from\") >= 32 GROUP BY \"from\" ORDER BY max(coalesce(TRY_CAST(recv_ms AS BIGINT), 0)) DESC) TO '{tmp}' (DELIMITER '\\t', HEADER false);");
    let ok = std::process::Command::new("tools/duckdb/duckdb.exe").args(["-no-agent", "-readonly", "data/intel/live/intel.duckdb", "-c", &sql]).output().is_ok_and(|o| o.status.success());
    let v = if ok { std::fs::read_to_string(&tmp).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|a| a.len() >= 32).collect() } else { vec![] };
    let _ = std::fs::remove_file(&tmp);
    v
}

/// owner 11 Dec (Algorithm 2 must finish before the coin is born): fresh lane = senders of the last `max_age_ms`
/// whose recipient has ML-1 p >= `min_p`, newest first; stale or unlikely transfers never block it
fn fresh_lane(rows: &[(f64, i64, String)], now_ms: i64, max_age_ms: i64, min_p: f64) -> Vec<String> {
    let mut best: HashMap<&str, i64> = HashMap::new();
    for (p, t, a) in rows {
        if *p >= min_p && *t >= now_ms - max_age_ms {
            let e = best.entry(a.as_str()).or_insert(*t);
            *e = (*e).max(*t);
        }
    }
    let mut v: Vec<(i64, &str)> = best.into_iter().map(|(a, t)| (t, a)).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    v.into_iter().map(|(_, a)| a.to_string()).collect()
}

/// best p_create first, then the newest; one entry per funder
fn rank_queue(rows: Vec<(f64, i64, String)>) -> Vec<(i64, String)> {
    let mut best: HashMap<String, (f64, i64)> = HashMap::new();
    for (p, t, a) in rows {
        let e = best.entry(a).or_insert((p, t));
        e.0 = e.0.max(p);
        e.1 = e.1.max(t);
    }
    let mut v: Vec<(f64, i64, String)> = best.into_iter().map(|(a, (p, t))| (p, t, a)).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    v.into_iter().map(|(_, t, a)| (t, a)).collect()
}

/// continuous mode: every `every_s`, trace the newest `max` queued funders not traced yet (owner: no idle)
fn lp(c: &Cfg, every_s: u64, max: usize) {
    loop {
        index(c); // newest creates only (stops at the first known sig): keeps the create index current
        // K4: OPEN history coins at +2 h / +6 h / +48 h. 12 Dec: at most 3 per round (one big coin can take minutes and
        // the recheck ran before any sender was traced, so the round stalled for 15+ minutes)
        recheck(c, 3);
        let (done, retries) = retry_plan(now_s());
        let legacy = legacy_open(c, now_s(), &done);
        let mut seen = HashSet::new();
        // parents first (trace-up to the main wallet, <= max_hops), then the newest live funders
        let mut hop: HashMap<String, usize> = HashMap::new();
        let mut parents: Vec<String> = Vec::new();
        for l in std::fs::read_to_string(format!("{DIR}/funder_history.tsv")).unwrap_or_default().lines().skip(1) {
            let f: Vec<&str> = l.split('\t').collect();
            let Some(p) = f.get(17).filter(|p| p.len() >= 32) else { continue };
            let h = hop.get(f[0]).copied().unwrap_or(0) + 1;
            let e = hop.entry(p.to_string()).or_insert(h);
            *e = (*e).min(h);
            if *e <= c.fam.max_hops {
                parents.push(p.to_string());
            }
        }
        // K3: parents, then retries / legacy OPEN re-traces (<= 1/4 of the round), then the newest live funders
        let redo: Vec<String> = retries.into_iter().chain(legacy).take(max / 4).collect();
        // fresh lane first (new likely creators), then parents, retries, and the rest of the queue
        let rows = queue_rows();
        let fresh: Vec<String> = fresh_lane(&rows, now_s() * 1000, c.fresh_age_ms, c.fresh_min_p).into_iter().filter(|a| !done.contains(a)).collect();
        println!("loop: fresh lane {} senders (ML-1 p >= {}, last {} min)", fresh.len(), c.fresh_min_p, c.fresh_age_ms / 60_000);
        // owner 12 Dec: then every untraced sender that funded a creator (only 70 of 735 were traced)
        let cf: Vec<String> = creator_funders().into_iter().filter(|a| !done.contains(a)).collect();
        println!("loop: creator-funder lane {} senders not traced yet", cf.len());
        // fresh lane and creator-funder lane share the round half and half (alternating), so neither starves the other
        let (mut fa, mut cb) = (fresh.into_iter(), cf.into_iter());
        let mut mixed: Vec<String> = Vec::new();
        loop {
            let (x, y) = (fa.next(), cb.next());
            if x.is_none() && y.is_none() {
                break;
            }
            mixed.extend(x);
            mixed.extend(y);
        }
        // owner 12 Dec: a pass-through sender has no history of its own; its parent holds it. Parents used to wait
        // behind 3,000+ queued senders (758 of 1,560 never traced), so untraced parents now take the first third.
        let mut pseen: HashSet<&String> = HashSet::new();
        let par_first: Vec<String> = parents.iter().filter(|a| !done.contains(*a) && pseen.insert(*a)).take(max / 3).cloned().collect();
        println!("loop: parent lane {} untraced parents first (of {} known parents)", par_first.len(), parents.len());
        let list: Vec<String> = par_first.into_iter().chain(mixed).chain(parents.into_iter().filter(|a| !done.contains(a))).chain(redo).chain(rank_queue(rows).into_iter().map(|x| x.1).filter(|a| !done.contains(a))).filter(|a| a.len() >= 32 && seen.insert(a.clone())).take(max).collect();
        if list.is_empty() {
            println!("loop: queue empty");
        } else {
            run_list(c, list, done.len());
        }
        std::thread::sleep(Duration::from_secs(every_s));
    }
}

fn run_list(c: &Cfg, list: Vec<String>, n_done: usize) {
    let u = url();
    let pr = programs();
    let _ = std::fs::create_dir_all(DIR);
    let cs = CreatorSet::load();
    println!("creator set: {} wallets, coverage {}..{} with {} capture gaps", cs.by.len(), cs.start, cs.end, cs.gaps.len());
    let idx: HashMap<String, i64> = std::fs::read_to_string(format!("{DIR}/create_index.tsv")).expect("run `ftrace index` first").lines().filter_map(|l| l.split_once('\t').map(|(s, t)| (s.to_string(), t.parse().unwrap_or(0)))).collect();
    let fpath = format!("{DIR}/funder_history.tsv");
    let cpath = format!("{DIR}/funder_coins.tsv");
    if !std::path::Path::new(&fpath).exists() {
        std::fs::write(&fpath, "funder\tstatus\tn_sigs\ttxs_read\trecipients\tcreators\tcoins\tfinals\tmoons\trugs\tquiet\tdown\tmoon_lb\tdev_sell_med_s\tverdict\tcalls\tsecs\n").unwrap();
        std::fs::write(&cpath, "funder\trecipient\tmint\tcreate_bt\tfund_lamports\tfund_to_create_s\tclass\tpeak_x\tlast_x\tcurve_sigs\tdev_first_sell_s\tgraduated\tcreate_sig\tchecked_at\tlabel\tlabel_version\tpeak_s\trug_s\n").unwrap();
    }
    let done_n = n_done;
    let cache = coin_cache();
    println!("ftrace: {} funders to trace ({} already done), index {} creates, {} workers, batch {}, {} closed coins reused from earlier traces", list.len(), done_n, idx.len(), c.workers, c.batch, cache.len());
    let next = AtomicUsize::new(0);
    let fout = Mutex::new(std::fs::OpenOptions::new().append(true).open(&fpath).unwrap());
    let cout = Mutex::new(std::fs::OpenOptions::new().append(true).open(&cpath).unwrap());
    let t0 = Instant::now();
    let fin = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..c.workers {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= list.len() {
                    break;
                }
                let (row, coins) = trace_one(&u, &pr, &idx, &cs, c, &list[i], &cache);
                {
                    let mut g = cout.lock().unwrap();
                    let now = now_s();
                    for x in &coins {
                        let _ = g.write_all(coin_line(&list[i], x, now).as_bytes());
                    }
                }
                let _ = writeln!(fout.lock().unwrap(), "{row}");
                let d = fin.fetch_add(1, Ordering::Relaxed) + 1;
                println!("{d}/{} {:.0}s calls {} reqs {} limited {} [{}] | {row}", list.len(), t0.elapsed().as_secs_f64(), CALLS.load(Ordering::Relaxed), REQS.load(Ordering::Relaxed), LIMITED.load(Ordering::Relaxed), prov_counts());
            });
        }
    });
    println!("ftrace done: {} funders, recipients from creator set {}, coins reused {}, calls {}, http requests {}, limited {}, {:.0}s", list.len(), SET_HITS.load(Ordering::Relaxed), CACHE_HITS.load(Ordering::Relaxed), CALLS.load(Ordering::Relaxed), REQS.load(Ordering::Relaxed), LIMITED.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
}

fn env_get(k: &str) -> Option<String> {
    std::fs::read_to_string(".rpc.env").unwrap_or_default().lines().filter_map(|l| l.split_once('=')).find(|(x, _)| x.trim() == k).map(|(_, v)| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Goldsky Feeds wallet-transfers probe: which auth style works (key never printed), status + first chars of body
fn feedprobe(addr: &str) {
    let key = env_get("GOLDSKY_FEEDS_API_KEY").or_else(|| env_get("GOLDSKY_API_KEY")).expect("GOLDSKY key missing in .rpc.env");
    let base = format!("https://edge.goldsky.com/data/feeds/wallets/transfers?address={addr}&transfer_type=native");
    let tries: Vec<(&str, Vec<String>, String)> = vec![
        ("query key=", vec![], format!("{base}&key={key}")),
        ("header Authorization: Bearer", vec!["-H".into(), format!("Authorization: Bearer {key}")], base.clone()),
        ("header x-api-key", vec!["-H".into(), format!("x-api-key: {key}")], base.clone()),
    ];
    for (name, hdr, url) in tries {
        let mut args: Vec<String> = vec!["-s".into(), "--compressed".into(), "-m".into(), "30".into(), "-w".into(), "\nHTTP %{http_code}".into()];
        args.extend(hdr);
        args.push(url);
        let out = std::process::Command::new("curl").args(&args).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let safe = out.replace(&key, "<key>");
        let (body, code) = safe.rsplit_once("\nHTTP ").unwrap_or((&safe, "?"));
        println!("[{name}] HTTP {code} | {}", body.chars().take(400).collect::<String>().replace('\n', " "));
        if name == "query key=" {
            // full first record + everything after the data array (pagination), for the field names
            if let Ok(j) = intel::json::parse(body) {
                if let Some(r) = j.get("data").and_then(|d| d.arr()).and_then(|a| a.first()) {
                    println!("FIRST RECORD: {r:?}");
                }
                println!("N RECORDS: {:?}", j.get("data").and_then(|d| d.arr()).map(|a| a.len()));
                println!("PAGINATION: {:?}", j.get("pagination"));
            }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let c = cfg();
    match a.get(1).map(String::as_str) {
        Some("index") => index(&c),
        Some("loop") => lp(&c, a.get(2).and_then(|s| s.parse().ok()).unwrap_or(120), a.get(3).and_then(|s| s.parse().ok()).unwrap_or(200)),
        Some("feedprobe") => feedprobe(a.get(2).expect("wallet address")),
        Some("run") => run(&c, a.get(2).expect("input file"), a.get(3).and_then(|s| s.parse().ok()).unwrap_or(usize::MAX)),
        _ => eprintln!("usage: ftrace index | ftrace run <file> [n]"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_best_p_create_first() {
        let rows = vec![(0.01, 500, "A".to_string()), (0.9, 100, "B".to_string()), (0.2, 300, "C".to_string()), (0.5, 50, "A".to_string()), (0.2, 400, "D".to_string())];
        let q = rank_queue(rows);
        // B 0.9, A 0.5 (its best p, its newest time 500), then D before C (same p, D newer)
        assert_eq!(q, vec![(100, "B".to_string()), (500, "A".to_string()), (400, "D".to_string()), (300, "C".to_string())]);
    }

    #[test]
    fn fresh_lane_keeps_new_likely_senders_newest_first() {
        let rows = vec![(0.10, 9_000, "A".to_string()), (0.01, 9_500, "B".to_string()), (0.20, 1_000, "C".to_string()), (0.06, 9_900, "D".to_string()), (0.30, 8_000, "A".to_string())];
        // now 10 000, max age 5 000: C is stale, B unlikely; A (latest 9 000) after D (9 900)
        assert_eq!(fresh_lane(&rows, 10_000, 5_000, 0.05), vec!["D".to_string(), "A".to_string()]);
    }

    #[test]
    fn several_helius_keys_share_the_load() {
        // two keys: back-to-back pages go to different keys, neither waits
        let t = Instant::now();
        let (a, b) = (helius_pace(2), helius_pace(2));
        assert_ne!(a, b);
        assert!(t.elapsed() < Duration::from_millis(200));
    }

    #[test]
    fn helius_wallet_page_gives_in_and_out() {
        // shape of a real /v1/wallet/{a}/transfers answer (11 Dec): a relay wallet, 5.0317 SOL in then out
        let txt = r#"{"data":[{"signature":"s2","feePayer":"A","timestamp":1796982905,"direction":"out","counterparty":"B","mint":"So11111111111111111111111111111111111111111","symbol":"SOL","amount":5.03,"amountRaw":"5031696687","decimals":9},
            {"signature":"s0","timestamp":1796982904,"direction":"out","counterparty":"T","mint":"EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v","symbol":"USDC","amountRaw":"7","decimals":6},
            {"signature":"s1","feePayer":"P","timestamp":1796982904,"direction":"in","counterparty":"P","mint":"So11111111111111111111111111111111111111111","symbol":"SOL","amount":5.03,"amountRaw":"5031701687","decimals":9}],
            "pagination":{"hasMore":true,"nextCursor":"c1"}}"#;
        let (xs, next) = helius_page("A", txt).unwrap();
        assert_eq!(xs.len(), 2); // the USDC transfer is not SOL
        assert!(xs[0].out && xs[0].from == "A" && xs[0].to == "B" && xs[0].lamports == 5_031_696_687 && xs[0].ts == 1_796_982_905);
        assert!(!xs[1].out && xs[1].from == "P" && xs[1].to == "A"); // the parent (who funded A)
        assert_eq!(next.as_deref(), Some("c1"));
        let (_, last) = helius_page("A", r#"{"data":[],"pagination":{"hasMore":false}}"#).unwrap();
        assert!(last.is_none());
        assert!(helius_page("A", "Not Found").is_none());
        assert!(helius_page("A", r#"{"error":"rate limited"}"#).is_none());
    }

    #[test]
    fn s2_creator_set_coverage_and_lookup() {
        let w = [9u8; 32];
        let mut by = HashMap::new();
        by.insert(w, vec![(1_000, "a".to_string()), (5_000, "b".to_string())]);
        let cs = CreatorSet { by, start: 0, end: 200_000, gaps: vec![(10_000, 10_900)] };
        assert!(!cs.covers(30)); // before start + 60
        assert!(cs.covers(20_000)); // after the gap
        assert!(!cs.covers(9_000)); // 48 h window crosses the capture gap -> RPC fallback
        assert!(!cs.covers(300_000)); // after the newest create
        assert_eq!(cs.creates_of(&w, 900, 2_000).count(), 1);
        let t0 = std::time::Instant::now();
        for _ in 0..100_000 {
            std::hint::black_box(cs.creates_of(&w, 0, 10_000).count());
        }
        assert!(t0.elapsed().as_secs_f64() / 1e5 < 1e-3, "lookup must stay < 1 ms");
    }

    #[test]
    fn k3_retry_rules() {
        let now = 2_000_000_000;
        assert!(!retry_due("COMPLETE", 0, 1, now));
        assert!(!retry_due("NO_RELEVANT_HISTORY_FOUND", 0, 1, now));
        assert!(!retry_due("OK", 0, 1, now)); // old rows: done
        assert!(retry_due("PARTIAL", now - 1800, 1, now));
        assert!(!retry_due("PARTIAL", now - 60, 1, now)); // too soon
        assert!(!retry_due("PROVIDER_ERROR", now - 9999, 3, now)); // 3 traces max
        assert!(retry_due("BUSY_LIMITED", now - 86_400, 1, now));
        assert!(!retry_due("BUSY", now - 86_400, 2, now));
    }
    #[test]
    fn k4_checkpoints_2h_6h_48h() {
        let cps = [7200, 6 * 3600, 48 * 3600];
        let c = 1_000_000;
        assert!(!cp_due(c, 0, c + 3600, &cps)); // window still open
        assert!(cp_due(c, 0, c + 7200, &cps));
        assert!(!cp_due(c, c + 7300, c + 8000, &cps)); // checked after the 2 h point
        assert!(cp_due(c, c + 7300, c + 6 * 3600, &cps));
        assert!(cp_due(c, c + 6 * 3600 + 1, c + 48 * 3600, &cps));
        assert!(!cp_due(c, c + 48 * 3600 + 5, c + 60 * 3600, &cps)); // all checkpoints done
    }
}