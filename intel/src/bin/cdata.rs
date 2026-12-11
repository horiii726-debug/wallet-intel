//! Creator-first dataset from PAST real data (Alchemy Solana RPC; key in .rpc.env, never printed). Run from wallet_intel/.
//!   cdata index <hours>              — every Pump.fun CREATE signature (txs touching the mint-authority PDA) back <hours>
//!                                      → data/intel/creators/index.tsv
//!   cdata sample <from_h> <to_h> <n> — n creates in [now-from_h, now-to_h]: creator + first material SOL funder → creators.tsv
//!   cdata funders <max_pages>        — per funder: first-fundings in [t_fund-48h, t_fund+48h]; did each funded wallet create
//!                                      a coin within 24 h / 48 h? → funded.tsv + reports/intel/creators/creator_first.md
#![allow(clippy::type_complexity)]

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use intel::codec::b58_encode;
use intel::decode::Programs;
use intel::json::Json;
use intel::txview::TxView;

const MINT_AUTH: &str = "TSLvdd1pWpHVjahSpsvCXUbgwsL3JAcvokwaKt1eokM";
const MIN_FUND: u64 = 50_000_000; // 0.05 SOL
const H: i64 = 3600;
const THREADS: usize = 6;
const DIR: &str = "data/intel/creators";

static CALLS: AtomicU64 = AtomicU64::new(0);
/// attempts that were rate-limited / busy and retried
static ERRS: AtomicU64 = AtomicU64::new(0);
/// logical requests that ended without a usable answer (unrecovered) — DQ2
static UNREC: AtomicU64 = AtomicU64::new(0);
/// getTransaction that still failed after all retries (data hole) — reported, never silent
static TXFAIL: AtomicU64 = AtomicU64::new(0);
/// adaptive gap between request starts (µs) — DQ3: grows on 429, shrinks slowly on success
static GAP_US: AtomicU64 = AtomicU64::new(180_000);
const GAP_MIN_US: u64 = 120_000;
const GAP_MAX_US: u64 = 1_000_000;
static RPCLOG: Mutex<Option<std::io::BufWriter<std::fs::File>>> = Mutex::new(None);

thread_local! {
    /// unrecovered request failures inside the current work item (one funder / one coin) → INCOMPLETE
    static ITEM_FAIL: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn item_reset() {
    ITEM_FAIL.with(|c| c.set(0));
}
fn item_fails() -> u64 {
    ITEM_FAIL.with(|c| c.get())
}
fn fail_mark() {
    UNREC.fetch_add(1, Ordering::Relaxed);
    ITEM_FAIL.with(|c| c.set(c.get() + 1));
}

fn url() -> String {
    std::fs::read_to_string(".rpc.env").unwrap_or_default().lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "HELIUS_RPC_URL" || k.trim() == "ALCHEMY_RPC_URL").map(|(_, v)| v.trim().to_string()).expect("ALCHEMY_RPC_URL missing in .rpc.env")
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// DQ1: one line per logical request: unix_ms, method, params hash, final status, attempts, retried
fn rpc_log(method: &str, params: &str, status: &str, attempts: u64) {
    let mut g = RPCLOG.lock().unwrap();
    if g.is_none() {
        let _ = std::fs::create_dir_all("data/intel/rpclog");
        let p = format!("data/intel/rpclog/rpc_{}.tsv", now_s());
        if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            *g = Some(std::io::BufWriter::new(f));
        }
    }
    if let Some(w) = g.as_mut() {
        use std::io::Write as _;
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let _ = writeln!(w, "{ms}\t{method}\t{:016x}\t{status}\t{attempts}", fnv(params));
    }
}

fn rpc_log_flush() {
    if let Some(w) = RPCLOG.lock().unwrap().as_mut() {
        use std::io::Write as _;
        let _ = w.flush();
    }
}

/// one RPC request with pacing + retries. `None` = unrecovered (counted, item marked INCOMPLETE).
fn call(u: &str, method: &str, params: &str) -> Option<Json> {
    call_opt(u, method, params, true)
}

/// `count_fail = false` for requests whose error is an expected answer (e.g. skipped slot in getBlock)
/// one RPC provider with its own pacing (rate limits are per provider)
struct Prov {
    name: &'static str,
    url: String,
    last: Mutex<Option<Instant>>,
    gap_us: AtomicU64,
    calls: AtomicU64,
    limited: AtomicU64,
}

/// providers from .rpc.env: ALCHEMY_RPC_URL (always) + RPCFAST_RPC_URL (if set). Names only are ever printed.
fn provs() -> &'static [Prov] {
    static P: std::sync::OnceLock<Vec<Prov>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let env = std::fs::read_to_string(".rpc.env").unwrap_or_default();
        let get = |k: &str| env.lines().filter_map(|l| l.split_once('=')).find(|(x, _)| x.trim() == k).map(|(_, v)| v.trim().to_string()).filter(|v| !v.is_empty());
        let mut v = Vec::new();
        // RPC Fast keeps only ~40 h of history (getFirstAvailableBlock 474,793,708 on 29 Nov) and answers "0 sigs" /
        // null for older data instead of an error → never used for history work unless RPC_USE_RPCFAST=1 (live phase)
        // process env RPC_USE_RPCFAST=1 also enables it (owner 30 Nov: use every RPC we have; fine for coins < 40 h old)
        let use_fast = get("RPC_USE_RPCFAST").as_deref() == Some("1") || std::env::var("RPC_USE_RPCFAST").as_deref() == Ok("1");
        for (name, key) in [("helius", "HELIUS_RPC_URL"), ("alchemy", "ALCHEMY_RPC_URL"), ("rpcfast", "RPCFAST_RPC_URL")] {
            if name == "rpcfast" && !use_fast && std::env::args().nth(1).as_deref() != Some("ping") {
                continue;
            }
            if let Some(url) = get(key) {
                v.push(Prov { name, url, last: Mutex::new(None), gap_us: AtomicU64::new(180_000), calls: AtomicU64::new(0), limited: AtomicU64::new(0) });
            }
        }
        assert!(!v.is_empty(), "no RPC url in .rpc.env");
        v
    })
}

fn prov_summary() -> String {
    provs().iter().map(|p| format!("{} calls {} limited {} gap {} ms", p.name, p.calls.load(Ordering::Relaxed), p.limited.load(Ordering::Relaxed), p.gap_us.load(Ordering::Relaxed) / 1000)).collect::<Vec<_>>().join("; ")
}

/// pick the provider whose next start slot is earliest (skipping `avoid`), wait for it, return its index
fn pick(avoid: Option<usize>) -> usize {
    let ps = provs();
    let now = Instant::now();
    let next_of = |p: &Prov| p.last.lock().unwrap().map_or(now, |l| l + std::time::Duration::from_micros(p.gap_us.load(Ordering::Relaxed)));
    let i = (0..ps.len()).filter(|&i| Some(i) != avoid || ps.len() == 1).min_by_key(|&i| next_of(&ps[i])).unwrap_or(0);
    let mut last = ps[i].last.lock().unwrap();
    let now = Instant::now();
    let next = last.map_or(now, |l| l + std::time::Duration::from_micros(ps[i].gap_us.load(Ordering::Relaxed)));
    if next > now {
        std::thread::sleep(next - now);
    }
    *last = Some(Instant::now());
    i
}

fn call_opt(_u: &str, method: &str, params: &str, count_fail: bool) -> Option<Json> {
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
    let mut status = "exhausted".to_string();
    let mut attempts = 0u64;
    let mut avoid: Option<usize> = None;
    let mut real_errs = 0;
    for attempt in 0..12u64 {
        let pi = pick(avoid);
        let p = &provs()[pi];
        let u = p.url.as_str();
        p.calls.fetch_add(1, Ordering::Relaxed);
        attempts = attempt + 1;
        CALLS.fetch_add(1, Ordering::Relaxed);
        let out = match std::process::Command::new("curl").args(["-s", "--compressed", "-m", "60", "-X", "POST", "-H", "Content-Type: application/json", "--data", &body, u]).output() {
            Ok(o) => o,
            Err(_) => {
                status = "curl_spawn".into();
                break;
            }
        };
        let txt = String::from_utf8_lossy(&out.stdout);
        let mut limited = true;
        if let Ok(j) = intel::json::parse(&txt) {
            match j.get("error") {
                // a null getTransaction result from one provider may be a history gap there: ask another provider once
                None if method == "getTransaction" && j.get("result").is_none_or(|r| r.is_null()) && provs().len() > 1 && real_errs == 0 => {
                    real_errs += 1;
                    avoid = Some(pi);
                    status = format!("null_{}", p.name);
                    continue;
                }
                None => {
                    let g = p.gap_us.load(Ordering::Relaxed);
                    p.gap_us.store((g * 98 / 100).max(GAP_MIN_US), Ordering::Relaxed);
                    rpc_log(method, params, &format!("ok_{}", p.name), attempts);
                    return j.get("result").cloned();
                }
                Some(e) => {
                    let m = format!("{:?}", e.get("message").and_then(|m| m.str()));
                    let code = e.get("code").and_then(|c| c.i64()).unwrap_or(0);
                    // only rate limits / server busy are retried; anything else is a real answer — but confirmed by a
                    // second provider when there is one (provider-specific limits / history depth)
                    if !(code == 429 || code == -32005 || code == -32429 || m.contains("ate limit") || m.contains("Too Many") || m.contains("timeout")) {
                        status = format!("rpc_err_{code}_{}", p.name);
                        limited = false;
                    }
                }
            }
        }
        if !limited {
            real_errs += 1;
            if provs().len() > 1 && real_errs == 1 {
                avoid = Some(pi);
                continue;
            }
            break;
        }
        avoid = None;
        ERRS.fetch_add(1, Ordering::Relaxed);
        p.limited.fetch_add(1, Ordering::Relaxed);
        let g = p.gap_us.load(Ordering::Relaxed);
        p.gap_us.store((g * 115 / 100).min(GAP_MAX_US), Ordering::Relaxed);
        std::thread::sleep(std::time::Duration::from_millis((300 * (attempt + 1)).min(3000)));
    }
    rpc_log(method, params, &status, attempts);
    if count_fail {
        fail_mark();
    }
    None
}

#[derive(Clone)]
struct Sig {
    sig: String,
    bt: i64,
    failed: bool,
}

/// newest first
fn sigs(u: &str, addr: &str, before: Option<&str>, limit: usize) -> Option<Vec<Sig>> {
    let b = before.map(|s| format!(r#","before":"{s}""#)).unwrap_or_default();
    let p = format!(r#"["{addr}",{{"limit":{limit},"commitment":"confirmed"{b}}}]"#);
    let r = call(u, "getSignaturesForAddress", &p)?;
    Some(r.arr()?.iter().filter_map(|x| Some(Sig { sig: x.get("signature")?.str()?.to_string(), bt: x.get("blockTime").and_then(|b| b.i64()).unwrap_or(0), failed: !x.get("err").is_none_or(|e| e.is_null()) })).collect())
}

fn tx(u: &str, sig: &str) -> Option<TxView> {
    let p = format!(r#"["{sig}",{{"encoding":"json","maxSupportedTransactionVersion":1,"commitment":"confirmed"}}]"#);
    let Some(j) = call(u, "getTransaction", &p) else {
        TXFAIL.fetch_add(1, Ordering::Relaxed);
        return None;
    };
    // null result (tx not found) or undecodable = data hole too
    let r = TxView::from_rpc_json(&j).ok();
    if r.is_none() {
        TXFAIL.fetch_add(1, Ordering::Relaxed);
        fail_mark();
    }
    r
}

fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync, label: &str) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    let t0 = Instant::now();
    std::thread::scope(|s| {
        for _ in 0..THREADS {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= items.len() {
                    break;
                }
                item_reset();
                let r = f(&items[i]);
                out.lock().unwrap()[i] = Some(r);
                let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                if d.is_multiple_of(25) || d == items.len() {
                    println!("{label} {d}/{} calls {} errs {} {:.0}s", items.len(), CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
                }
            });
        }
    });
    out.into_inner().unwrap().into_iter().map(|x| x.unwrap()).collect()
}

/// unified label thresholds (label.rs) from config/intel.toml
fn label_params() -> intel::label::LabelParams {
    static LP: std::sync::OnceLock<intel::label::LabelParams> = std::sync::OnceLock::new();
    LP.get_or_init(|| {
        let c = intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").expect("config/intel.toml")).expect("config");
        intel::label::LabelParams::from_config(&c).expect("label config")
    })
    .clone()
}
fn now_s() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

fn programs() -> Programs {
    let v = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("vendor");
    Programs::load(&std::fs::read_to_string(v.join("pump.json")).unwrap(), &std::fs::read_to_string(v.join("pump_amm.json")).unwrap()).unwrap()
}

/// sig → block time, successful CREATE txs only
fn load_index() -> HashMap<String, i64> {
    std::fs::read_to_string(format!("{DIR}/index.tsv")).expect("run `cdata index` first").lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        (f.len() >= 3 && f[2] == "0").then(|| (f[0].to_string(), f[1].parse().unwrap_or(0)))
    }).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let _ = std::fs::create_dir_all(DIR);
    let _ = std::fs::create_dir_all("reports/intel/creators");
    let num = |i: usize, d: i64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    match a.get(1).map(String::as_str) {
        Some("index") => index(num(2, 168)),
        Some("sample") => sample(num(2, 72), num(3, 70), num(4, 300) as usize),
        Some("funders") => funders(num(2, 10) as usize),
        Some("blocks") => blocks(num(2, 10) as usize, num(3, 72), num(4, 48)),
        Some("follow") => follow(num(2, 3) as usize),
        Some("expand") => expand(a.get(2).and_then(|s| s.parse().ok()).unwrap_or(3.0), a.get(3).and_then(|s| s.parse().ok()).unwrap_or(50.0), num(4, 5) as usize, num(5, 60) as usize),
        Some("coins") => coins(num(2, 300) as usize, a.get(3).cloned().unwrap_or_else(|| format!("{ODIR}/expand.tsv"))),
        Some("sreport") => sreport(),
        Some("deep") => deep(a[5..].to_vec(), num(2, 10) as usize, num(3, 3000) as usize, num(4, 500) as usize),
        Some("ping") => ping(),
        Some("classes") => classes(),
        Some("fromsig") => fromsig(a.get(2).cloned().expect("input: funder<TAB>mint<TAB>create_sig"), a.get(3).cloned().expect("output coins2 input file")),
        Some("coins2") => coins2(num(2, 400) as usize, a.get(3).cloned().unwrap_or_else(|| format!("{ODIR}/expand2.tsv")), a.get(4).cloned().unwrap_or_else(|| "coins2".into())),
        Some("golden") => golden(),
        Some("pre") => pre(num(2, 2000) as usize, num(3, 4000) as usize),
        Some("fund") => fund(num(2, 50) as usize, num(3, 800) as usize, a.get(4).is_some_and(|s| s == "go")),
        Some("hist") => hist(a.get(2).cloned().expect("coins.tsv of the owner's clean dataset"), num(3, 2000) as usize, num(4, 2000) as usize, num(5, 20764), num(6, 20775), num(7, 4000) as usize),
        Some("rep") => rep(a.get(2).cloned().unwrap_or_else(|| format!("{ODIR}/track_coins.tsv"))),
        Some("track") => track(a.get(2).map_or("est", |s| s.as_str()), a.get(3).map_or("auto", |s| s.as_str()), num(4, 30), num(5, 5000) as usize),
        _ => eprintln!("usage: cdata index <hours> | blocks <n> <from_h> <to_h> | follow <max_pages> | sample .. | funders .. | ping | golden"),
    }
    rpc_log_flush();
}

/// raw getTransaction response text (for golden fixtures), paced + retried like `call`
fn raw_tx(u: &str, sig: &str) -> Option<String> {
    let p = format!(r#"["{sig}",{{"encoding":"json","maxSupportedTransactionVersion":1,"commitment":"confirmed"}}]"#);
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"getTransaction","params":{p}}}"#);
    for attempt in 0..8u64 {
        std::thread::sleep(std::time::Duration::from_micros(GAP_US.load(Ordering::Relaxed)));
        CALLS.fetch_add(1, Ordering::Relaxed);
        let out = std::process::Command::new("curl").args(["-s", "--compressed", "-m", "60", "-X", "POST", "-H", "Content-Type: application/json", "--data", &body, u]).output().ok()?;
        let txt = String::from_utf8_lossy(&out.stdout).to_string();
        if let Ok(j) = intel::json::parse(&txt) {
            if j.get("error").is_none() && j.get("result").is_some_and(|r| !r.is_null()) {
                rpc_log("getTransaction", &p, "ok", attempt + 1);
                return Some(txt);
            }
        }
        ERRS.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(std::time::Duration::from_millis(500 * (attempt + 1)));
    }
    rpc_log("getTransaction", &p, "exhausted", 8);
    fail_mark();
    None
}

/// DQ6: save REAL txs as golden fixtures (tests/golden/real_<kind>.json), one per kind:
/// transfer, create, create_v2, buy, sell, migrate, amm_swap. Sources: our own data files (fundings, expand rows,
/// the graduated coin's curve + pool). Prints what it found; a missing kind is reported, not faked.
fn golden() {
    let (u, pr) = (url(), programs());
    let gdir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden");
    let _ = std::fs::create_dir_all(&gdir);
    let mut got: HashMap<&'static str, String> = HashMap::new();
    let save = |kind: &'static str, sig: &str, got: &mut HashMap<&'static str, String>| {
        if got.contains_key(kind) {
            return;
        }
        if let Some(raw) = raw_tx(&u, sig) {
            let _ = std::fs::write(gdir.join(format!("real_{kind}.json")), &raw);
            got.insert(kind, sig.to_string());
            println!("golden {kind}: {sig}");
        }
    };
    // System transfer to a fresh wallet (from sampled blocks)
    if let Some(sig) = std::fs::read_to_string(format!("{ODIR}/fundings.tsv")).unwrap_or_default().lines().next().and_then(|l| l.split('\t').nth(3)).map(String::from) {
        save("transfer", &sig, &mut got);
    }
    // creates found by expand (col 9 = create sig); variant decides create / create_v2
    let ex = std::fs::read_to_string(format!("{ODIR}/expand_partial.tsv")).unwrap_or_default();
    let csigs: Vec<String> = ex.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        (f.len() >= 13 && f[5] == "1").then(|| f[9].to_string())
    }).collect();
    // then CREATE-index sigs (spread over the index) until both variants are found, max 40 extra
    let mut isigs: Vec<String> = load_index().into_keys().collect();
    isigs.sort();
    let extra: Vec<String> = isigs.iter().step_by((isigs.len() / 40).max(1)).take(40).cloned().collect();
    for s in csigs.iter().take(12).chain(extra.iter()) {
        if got.contains_key("create") && got.contains_key("create_v2") {
            break;
        }
        let Some(t) = tx(&u, s) else { continue };
        if let Some(c) = intel::decode::decode(&t, &pr).creates.first() {
            println!("create variant {} {}", c.variant, s);
            let kind = match c.variant.as_str() { "create_v2" => "create_v2", "create" => "create", _ => continue };
            save(kind, s, &mut got);
        }
    }
    // the graduated coin HN74…: curve history → buy, sell, migrate; pool → amm swap
    let bc = "9q4PqUfWQ7wXurnSKjASwBSs1MMNuK3gZ1L7M27usyoa";
    let mut all: Vec<Sig> = Vec::new();
    let mut before: Option<String> = None;
    for _ in 0..5 {
        let Some(p) = sigs(&u, bc, before.as_deref(), 1000) else { break };
        let full = p.len() == 1000;
        before = p.last().map(|s| s.sig.clone());
        all.extend(p);
        if !full {
            break;
        }
    }
    let ok: Vec<&Sig> = all.iter().filter(|s| !s.failed).collect();
    println!("curve {bc}: {} sigs", ok.len());
    let mut pool: Option<String> = None;
    // oldest end (buys/sells), then newest end (migration)
    let probe: Vec<&&Sig> = ok.iter().rev().take(12).chain(ok.iter().take(25)).collect();
    for s in probe {
        let Some(t) = tx(&u, &s.sig) else { continue };
        let d = intel::decode::decode(&t, &pr);
        for tr in d.trades.iter().filter(|t| t.venue == intel::decode::Venue::Curve) {
            save(if tr.is_buy { "buy" } else { "sell" }, &s.sig, &mut got);
        }
        if let Some(m) = d.migrations.first() {
            save("migrate", &s.sig, &mut got);
            pool = pool.or(m.pool.map(|p| b58_encode(&p)));
        }
        if got.contains_key("buy") && got.contains_key("sell") && got.contains_key("migrate") {
            break;
        }
    }
    if let Some(p) = &pool {
        let ps = sigs(&u, p, None, 200).unwrap_or_default();
        for s in ps.iter().rev().filter(|s| !s.failed).take(15) {
            let Some(t) = tx(&u, &s.sig) else { continue };
            if intel::decode::decode(&t, &pr).trades.iter().any(|t| t.venue == intel::decode::Venue::Amm) {
                save("amm_swap", &s.sig, &mut got);
                break;
            }
        }
    }
    let kinds = ["transfer", "create", "create_v2", "buy", "sell", "migrate", "amm_swap"];
    let missing: Vec<&&str> = kinds.iter().filter(|k| !got.contains_key(**k)).collect();
    println!("golden saved {}/{}; missing {:?}; pool {:?}; calls {} unrecovered {}", got.len(), kinds.len(), missing, pool, CALLS.load(Ordering::Relaxed), UNREC.load(Ordering::Relaxed));
}

fn cfg() -> intel::config::Config {
    intel::config::Config::parse(&std::fs::read_to_string("config/intel.toml").expect("config/intel.toml missing")).expect("config parse")
}

fn cf(c: &intel::config::Config, k: &str) -> f64 {
    c.get_f64(k).unwrap_or_else(|| panic!("config param {k} missing"))
}

/// 09 §4.4 wallet classes per funder A (no RPC): from fundings.tsv (per tx) + expand2.tsv (per A) →
/// data/intel/funders/classes.tsv + reports/intel/funders/classes.md (creators per funder before / after the filter)
fn classes() {
    let c = cfg();
    let tol = (cf(&c, "split_identical_tol_sol") * 1e9) as i64;
    let (fresh_min, big) = (cf(&c, "split_fresh_min") as usize, (cf(&c, "split_big_sol") * 1e9) as u64);
    let plat_min = cf(&c, "platform_creators_min") as usize;
    // identical amounts within tolerance: bucket by rounding to tol
    let bucket = |l: u64| (l as i64 + tol / 2) / tol.max(1);
    let mut split: HashMap<String, String> = HashMap::new(); // A → evidence
    // (1) per tx in sampled blocks: identical amount to >= fresh_min fresh wallets
    let mut per_tx: HashMap<(String, String, i64), usize> = HashMap::new();
    let mut big_amt: HashMap<(String, i64), HashSet<String>> = HashMap::new();
    for l in std::fs::read_to_string(format!("{ODIR}/fundings.tsv")).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 6 {
            continue;
        }
        let lam: u64 = f[2].parse().unwrap_or(0);
        *per_tx.entry((f[0].to_string(), f[3].to_string(), bucket(lam))).or_default() += 1;
        if lam >= big {
            big_amt.entry((f[0].to_string(), bucket(lam))).or_default().insert(f[1].to_string());
        }
    }
    // (2) per A in expand2: same block time + identical amount to >= fresh_min fresh recipients (≈ one tx)
    let (blocks, _) = last_blocks(&std::fs::read_to_string(format!("{ODIR}/expand2.tsv")).unwrap_or_default());
    let mut per_bt: HashMap<(String, String, i64), usize> = HashMap::new();
    for (_, rows) in &blocks {
        for r in rows {
            let f: Vec<&str> = r.split('\t').collect();
            if f.len() >= 13 && f[1] != "-" {
                let lam: u64 = f[3].parse().unwrap_or(0);
                if f[2] == "1" {
                    *per_bt.entry((f[0].to_string(), f[4].to_string(), bucket(lam))).or_default() += 1;
                }
                if lam >= big {
                    big_amt.entry((f[0].to_string(), bucket(lam))).or_default().insert(f[1].to_string());
                }
            }
        }
    }
    for ((a, sig, b), n) in per_tx.iter().filter(|x| *x.1 >= fresh_min) {
        split.entry(a.clone()).or_insert(format!("{n} fresh x {:.3} SOL in tx {sig}", *b as f64 * tol as f64 / 1e9));
    }
    for ((a, bt, b), n) in per_bt.iter().filter(|x| *x.1 >= fresh_min) {
        split.entry(a.clone()).or_insert(format!("{n} fresh x {:.3} SOL at block time {bt}", *b as f64 * tol as f64 / 1e9));
    }
    for ((a, b), rs) in big_amt.iter().filter(|x| x.1.len() >= 2) {
        split.entry(a.clone()).or_insert(format!("{} wallets x {:.3} SOL (>= big split)", rs.len(), *b as f64 * tol as f64 / 1e9));
    }
    // per A: status, creators, class
    let mut out = String::from("funder\tclass\tstatus\tn_recip\tn_recip_fresh\tn_creators\tevidence\n");
    let mut cnt: HashMap<&str, (usize, usize, usize)> = HashMap::new(); // class → (A, A with >= 1 creator, creators)
    let (mut c_before, mut a1_before, mut a2_before) = (0usize, 0usize, 0usize);
    for (a, rows) in &blocks {
        let f0: Vec<&str> = rows[0].split('\t').collect();
        let status = f0.get(12).copied().unwrap_or("?");
        let ok_rows: Vec<Vec<&str>> = rows.iter().map(|r| r.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 13 && f[1] != "-").collect();
        let n_rec = ok_rows.len();
        let n_fresh = ok_rows.iter().filter(|f| f[2] == "1").count();
        let n_cr = ok_rows.iter().filter(|f| f[5] == "1").count();
        if status == "ok" {
            c_before += n_cr;
            a1_before += (n_cr >= 1) as usize;
            a2_before += (n_cr >= 2) as usize;
        }
        let (class, ev): (&str, String) = match status {
            "incomplete" => ("INCOMPLETE", format!("{} failed requests", f0.get(13).unwrap_or(&"?"))),
            "busy" => ("BUSY", "page cap or > 300 txs in +-48 h".into()),
            _ if split.contains_key(a) => ("INFRA_SPLIT", split[a].clone()),
            _ if n_cr >= plat_min => ("PLATFORM", format!("{n_cr} creators (likely, needs evidence)")),
            _ => ("ORDINARY", "-".into()),
        };
        let e = cnt.entry(class).or_default();
        e.0 += 1;
        e.1 += (n_cr >= 1) as usize;
        e.2 += n_cr;
        let _ = writeln!(out, "{a}\t{class}\t{status}\t{n_rec}\t{n_fresh}\t{n_cr}\t{ev}");
    }
    let _ = std::fs::create_dir_all("data/intel/funders");
    let _ = std::fs::create_dir_all("reports/intel/funders");
    std::fs::write("data/intel/funders/classes.tsv", &out).unwrap();
    let mut r = String::new();
    let _ = writeln!(r, "# Wallet classes of funders A (09 §4.4, item 3) — computed by `cdata classes`, no RPC\n");
    let _ = writeln!(r, "Input: `expand2.tsv` (clean expand v2, {} funders) + `fundings.tsv` (sampled blocks). Rules from `config/intel.toml`: INFRA_SPLIT = identical amount (± {} SOL) to ≥ {fresh_min} fresh wallets in one tx / same block time, or ≥ {} SOL identical to ≥ 2 wallets; BUSY = expand page cap / > 300 txs in ±48 h; CEX = list (empty: {}); PLATFORM = ≥ {plat_min} creators (likely). INCOMPLETE = unrecovered RPC error (no class, no verdict).\n", blocks.len(), cf(&c, "split_identical_tol_sol"), cf(&c, "split_big_sol"), c.decisions.get("cex_list").map_or("?", |s| s.as_str()));
    let _ = writeln!(r, "| class | funders A | A with ≥ 1 creator | creators |\n|---|---|---|---|");
    let mut cv: Vec<_> = cnt.iter().collect();
    cv.sort();
    for (k, v) in &cv {
        let _ = writeln!(r, "| {k} | {} | {} | {} |", v.0, v.1, v.2);
    }
    let ord = cnt.get("ORDINARY").copied().unwrap_or_default();
    let a2_after = blocks.iter().filter(|(a, _)| out.lines().any(|l| l.starts_with(a.as_str()) && l.split('\t').nth(1) == Some("ORDINARY") && l.split('\t').nth(5).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0) >= 2)).count();
    let _ = writeln!(r, "\nCreators per funder, status ok, before the class filter: creators {c_before}, A with ≥ 1 creator {a1_before}, A with ≥ 2 {a2_before}. After (ORDINARY only): creators {}, A with ≥ 1 {}, A with ≥ 2 {a2_after}.\n", ord.2, ord.1);
    let _ = writeln!(r, "Coverage limits (DQ13): recipients per A capped at 20 (expand), window ±48 h around the sampled funding — the full track record is item 5. CREATE index window 170 h.");
    std::fs::write("reports/intel/funders/classes.md", &r).unwrap();
    println!("{r}");
}

const FDIR: &str = "data/intel/funders";

fn label_class(l: &str) -> Option<bool> {
    match l {
        "RUG_LIKE" | "DEV_SELF_DUMP" | "QUIET" | "DECLINE" => Some(false),
        "HEALTHY" | "GRADUATED" | "WINNER" => Some(true),
        _ => None, // UNKNOWN / CENSORED / NO_LABEL: not closed
    }
}

/// 09 §5–§6.1: reputation of every tracked funder A (coins its recipients created AFTER A funded them), of its main
/// wallet M (union over its relays) and of every recipient R (its whole coin record in the index). Rules from
/// config/intel.toml. → data/intel/funders/funder_table.tsv, recipient_table.tsv, reports/intel/funders/reputation.md
fn rep(coins_file: String) {
    let c = cfg();
    let (bad_min, n_min) = (cf(&c, "bad_min"), cf(&c, "n_min_closed") as usize);
    // coin labels
    let mut lab: HashMap<String, (String, f64)> = HashMap::new(); // mint → (label, peak × at d = 3 s)
    for l in std::fs::read_to_string(&coins_file).expect("coins file").lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 5 {
            lab.insert(f[0].to_string(), (f[4].to_string(), f.get(10).and_then(|x| x.parse().ok()).unwrap_or(f64::NAN)));
        }
    }
    // funders + relay links
    let mut fs: HashMap<String, Vec<String>> = HashMap::new();
    for l in std::fs::read_to_string(format!("{FDIR}/track_funders.tsv")).unwrap_or_default().lines() {
        let f: Vec<String> = l.split('\t').map(String::from).collect();
        if f.len() >= 13 {
            fs.insert(f[0].clone(), f);
        }
    }
    let up_of = |a: &str| fs.get(a).filter(|f| f[10] == "1" && f[11] != "-").map(|f| f[11].clone());
    let main_of = |a: &str| -> String {
        let (mut m, mut seen) = (a.to_string(), HashSet::new());
        while let Some(u) = up_of(&m) {
            if !seen.insert(m.clone()) || !fs.contains_key(&u) {
                break;
            }
            m = u;
        }
        m
    };
    // recipient rows (one per coin)
    struct Rr {
        r: String,
        fresh: bool,
        #[allow(dead_code)]
        lam: u64,
        mint: Option<String>,
        delay: Option<i64>,
        st: String,
    }
    let mut by_a: HashMap<String, Vec<Rr>> = HashMap::new();
    for l in std::fs::read_to_string(format!("{FDIR}/track_recips.tsv")).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 13 {
            by_a.entry(f[0].to_string()).or_default().push(Rr { r: f[1].into(), fresh: f[2] == "1", lam: f[3].parse().unwrap_or(0), mint: (f[5] == "1").then(|| f[7].to_string()), delay: f[6].parse().ok(), st: f[12].into() });
        }
    }
    // record of a set of funders: (recipients, fresh, creators-after, coins-after mints)
    let record = |aset: &[String]| {
        let mut recips: HashSet<&str> = HashSet::new();
        let mut fresh: HashSet<&str> = HashSet::new();
        let mut creators: HashSet<&str> = HashSet::new();
        let mut coins: HashSet<&str> = HashSet::new();
        let mut incomplete = false;
        for a in aset {
            incomplete |= fs.get(a).is_none_or(|f| f[2] != "ok");
            for x in by_a.get(a).map(|v| v.as_slice()).unwrap_or(&[]) {
                recips.insert(&x.r);
                if x.fresh {
                    fresh.insert(&x.r);
                }
                incomplete |= x.st == "incomplete";
                if let (Some(m), Some(d)) = (&x.mint, x.delay) {
                    if d >= 0 {
                        creators.insert(&x.r);
                        coins.insert(m);
                    }
                }
            }
        }
        (recips.len(), fresh.len(), creators.len(), coins.into_iter().map(String::from).collect::<Vec<_>>(), incomplete)
    };
    let verdict = |n_cr: usize, coins: &[String], inc: bool, class_busy: bool| -> (String, usize, usize, usize, f64) {
        let (mut good, mut bad, mut closed, mut best) = (0, 0, 0, f64::NAN);
        for m in coins {
            if let Some((l, px)) = lab.get(m) {
                if let Some(g) = label_class(l) {
                    closed += 1;
                    if g { good += 1 } else { bad += 1 }
                }
                if px.is_finite() && !matches!(best.partial_cmp(px), Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)) {
                    best = *px;
                }
            }
        }
        let v = if inc {
            "INCOMPLETE"
        } else if class_busy {
            "BUSY"
        } else if n_cr == 0 {
            "NONE"
        } else if n_cr == 1 {
            "WEAK"
        } else if closed < n_min {
            "TOO_FEW"
        } else if intel::stats::wilson(bad as f64, closed as f64, intel::stats::Z95).0 >= bad_min {
            "SKIP_BAD"
        } else if intel::stats::wilson(good as f64, closed as f64, intel::stats::Z95).0 > 0.5 {
            "WATCH_GOOD"
        } else {
            "MIXED"
        };
        (v.to_string(), good, bad, closed, best)
    };
    let mut ft = String::from("funder\thop\tmain_wallet\tverdict\tmain_verdict\tn_recip\tn_fresh\tn_creators\tn_coins\tclosed\tgood\tbad\tbest_peak_x\tlabels\n");
    let mut rp = String::new();
    let _ = writeln!(rp, "# Funder reputation (09 §5–§6.1) — `cdata rep`, coins labelled by `cdata coins2` ({coins_file})\n");
    let _ = writeln!(rp, "Funder record = coins created by its recipients AFTER it funded them (index window). Main wallet M = followed up through relays (young, ≤ 20 txs, forwarded ≥ 80 %). Verdict rules (config): INCOMPLETE on any data error; NONE 0 creators; WEAK 1; TOO_FEW < {n_min} closed coins; SKIP_BAD bad Wilson LB ≥ {bad_min}; WATCH_GOOD good Wilson LB > 0.5; else MIXED. Bad = RUG_LIKE / DEV_SELF_DUMP / QUIET / DECLINE; good = HEALTHY / GRADUATED / WINNER.\n");
    let _ = writeln!(rp, "| funder | hop | main wallet | verdict (A / M) | recipients (fresh) | creators | coins closed: good / bad | best peak × (d 3 s) | labels |\n|---|---|---|---|---|---|---|---|---|");
    let mut keys: Vec<&String> = fs.keys().collect();
    keys.sort_by_key(|a| (fs[*a][1].clone(), (*a).clone()));
    let mut vcount: HashMap<String, usize> = HashMap::new();
    for a in keys {
        let f = &fs[a];
        let m = main_of(a);
        let (nr, nf, nc, coins, inc) = record(std::slice::from_ref(a));
        let (v, g, b, cl, best) = verdict(nc, &coins, inc, f[2] == "busy");
        // M's record = union of every tracked funder whose main wallet is M
        let group: Vec<String> = fs.keys().filter(|x| main_of(x) == m).cloned().collect();
        let (_, _, mnc, mcoins, minc) = record(&group);
        let (mv, ..) = verdict(mnc, &mcoins, minc, fs.get(&m).is_some_and(|x| x[2] == "busy"));
        let mut lmix: HashMap<&str, usize> = HashMap::new();
        for mm in &coins {
            *lmix.entry(lab.get(mm).map_or("NOT_LABELLED", |x| x.0.as_str())).or_default() += 1;
        }
        let mut lv: Vec<_> = lmix.into_iter().collect();
        lv.sort();
        let ls = lv.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ");
        // stricter of A and M wins (SKIP_BAD of M → all its relays)
        let fin = if mv == "SKIP_BAD" { "SKIP_BAD".to_string() } else { v.clone() };
        *vcount.entry(fin.clone()).or_default() += 1;
        let bs = if best.is_finite() { format!("{best:.2}") } else { "-".into() };
        let _ = writeln!(ft, "{a}\t{}\t{m}\t{fin}\t{mv}\t{nr}\t{nf}\t{nc}\t{}\t{cl}\t{g}\t{b}\t{bs}\t{ls}", f[1], coins.len());
        let _ = writeln!(rp, "| `{}` | {} | `{}` | {fin} / {mv} | {nr} ({nf}) | {nc} | {cl}: {g} / {b} | {bs} | {ls} |", &a[..8], f[1], &m[..8.min(m.len())]);
    }
    // recipients: whole coin record (before and after funding)
    let mut rr: HashMap<&str, (HashSet<&str>, HashSet<&str>)> = HashMap::new(); // R → (coins, funders)
    for (a, v) in &by_a {
        for x in v {
            let e = rr.entry(&x.r).or_default();
            e.1.insert(a);
            if let Some(m) = &x.mint {
                e.0.insert(m);
            }
        }
    }
    let mut rt = String::from("recipient\tn_funders\tn_coins\tclosed\tgood\tbad\tbest_peak_x\n");
    let mut creators: Vec<(&str, usize, usize, usize, usize, f64)> = Vec::new();
    for (r, (cs, fset)) in &rr {
        let (mut g, mut b, mut cl, mut best) = (0, 0, 0, f64::NAN);
        for m in cs {
            if let Some((l, px)) = lab.get(*m) {
                if let Some(x) = label_class(l) {
                    cl += 1;
                    if x { g += 1 } else { b += 1 }
                }
                if px.is_finite() && !matches!(best.partial_cmp(px), Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)) {
                    best = *px;
                }
            }
        }
        let _ = writeln!(rt, "{r}\t{}\t{}\t{cl}\t{g}\t{b}\t{}", fset.len(), cs.len(), if best.is_finite() { format!("{best:.2}") } else { "-".into() });
        if !cs.is_empty() {
            creators.push((r, cs.len(), cl, g, b, best));
        }
    }
    creators.sort_by_key(|x| std::cmp::Reverse(x.1));
    let mut vv: Vec<_> = vcount.into_iter().collect();
    vv.sort();
    let _ = writeln!(rp, "\nVerdicts: {vv:?}. Recipients {} (of which created ≥ 1 coin in the index: {}).\n", rr.len(), creators.len());
    let _ = writeln!(rp, "## Recipients that created coins (whole record in the index)\n\n| recipient | coins | closed: good / bad | best peak × |\n|---|---|---|---|");
    for (r, n, cl, g, b, best) in creators.iter().take(40) {
        let _ = writeln!(rp, "| `{}` | {n} | {cl}: {g} / {b} | {} |", &r[..8], if best.is_finite() { format!("{best:.2}") } else { "-".into() });
    }
    std::fs::write(format!("{FDIR}/funder_table.tsv"), &ft).unwrap();
    std::fs::write(format!("{FDIR}/recipient_table.tsv"), &rt).unwrap();
    let _ = std::fs::create_dir_all("reports/intel/funders");
    std::fs::write("reports/intel/funders/reputation.md", &rp).unwrap();
    println!("{rp}");
}

/// identical features for one funding transfer A → B in tx `t` (used for positives AND negatives):
/// (transfers from A in the tx, fresh wallets funded by A in the tx, recipients with the same amount, createAccount
/// present, B fresh)
fn fund_shape(t: &TxView, pr: &Programs, a: &str, b: &str, lam: u64) -> (usize, usize, usize, bool, bool) {
    let d = intel::decode::decode(t, pr);
    let from_a: Vec<&intel::decode::XferRow> = d.transfers.iter().filter(|x| b58_encode(&x.from) == a && x.lamports >= MIN_FUND).collect();
    let fresh = |k: &[u8; 32]| t.keys.iter().position(|x| x == k).is_some_and(|i| t.pre.get(i) == Some(&0));
    let n_fresh = from_a.iter().filter(|x| fresh(&x.to)).count();
    let n_same = from_a.iter().filter(|x| x.lamports.abs_diff(lam) <= 1_000_000).count();
    let has_ca = d.transfers.iter().any(|x| matches!(x.kind, intel::decode::XferKind::CreateAccount | intel::decode::XferKind::CreateAccountWithSeed));
    let bk = intel::codec::key32(b).unwrap_or([0; 32]);
    (from_a.len(), n_fresh, n_same, has_ca, fresh(&bk))
}

/// signatures of `w` strictly before `sig` (newest first, one page of `lim`): (count, age in h of the oldest, capped)
fn prior_of(u: &str, w: &str, sig: &str, bt: i64, lim: usize) -> Option<(usize, f64, bool)> {
    let p = sigs(u, w, Some(sig), lim)?;
    let age = p.last().map_or(0.0, |o| (bt - o.bt) as f64 / 3600.0);
    Some((p.len(), age, p.len() == lim))
}

/// PRE-CREATE transfer patterns (owner 29 Nov): for sampled CREATEs, the last SOL transfer into the creator before the
/// CREATE (= positive funding event) vs funding transfers to fresh wallets from sampled blocks whose recipient did NOT
/// create within 48 h (= negatives). The same feature function for both. → data/intel/pre/pre.tsv + report.
fn pre(n_pos: usize, n_neg: usize) {
    let (u, pr, idx) = (url(), programs(), load_index());
    let t0 = Instant::now();
    let dir = "data/intel/pre";
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::create_dir_all("reports/intel/pre");
    let (idx_min, idx_max) = (idx.values().copied().min().unwrap_or(0), idx.values().copied().max().unwrap_or(0));
    // positives: creates spread evenly over the index (successful only)
    let mut c: Vec<(i64, String)> = idx.iter().map(|(s, &t)| (t, s.clone())).collect();
    c.sort();
    let step = (c.len() as f64 / n_pos.max(1) as f64).max(1.0);
    let pos: Vec<(i64, String)> = (0..n_pos.min(c.len())).map(|i| c[(i as f64 * step) as usize].clone()).collect();
    // negatives: fundings.tsv rows (A → fresh B), funding time inside the index window − 48 h
    let mut neg: Vec<(String, String, u64, String, i64)> = Vec::new();
    for l in std::fs::read_to_string(format!("{ODIR}/fundings.tsv")).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 6 {
            let bt: i64 = f[5].parse().unwrap_or(0);
            if bt >= idx_min && bt + 48 * H <= idx_max {
                neg.push((f[0].into(), f[1].into(), f[2].parse().unwrap_or(0), f[3].into(), bt));
            }
        }
    }
    let nstep = (neg.len() as f64 / n_neg.max(1) as f64).max(1.0);
    let neg: Vec<_> = (0..n_neg.min(neg.len())).map(|i| neg[(i as f64 * nstep) as usize].clone()).collect();
    println!("pre: positives {} creates, negatives {} fundings (index {} h)", pos.len(), neg.len(), (idx_max - idx_min) / H);
    // resume (29 Nov): keep pre_partial.tsv; skip creates (by create sig, col 26) and fundings (by sig, col 6) that
    // already have a final row; `incomplete` rows are retried. pos status rows without the create sig are redone.
    let part = format!("{dir}/pre_partial.tsv");
    let (mut done_p, mut done_n) = (HashSet::new(), HashSet::new());
    for l in std::fs::read_to_string(&part).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 21 || f[20] == "incomplete" {
            continue;
        }
        if f[0] == "pos" && f.len() >= 27 {
            done_p.insert(f[26].to_string());
        } else if f[0] == "neg" {
            done_n.insert(f[6].to_string());
        }
    }
    let pos: Vec<(i64, String)> = pos.into_iter().filter(|(_, s)| !done_p.contains(s)).collect();
    let neg: Vec<_> = neg.into_iter().filter(|x| !done_n.contains(&x.3)).collect();
    println!("resume: already final pos {} neg {}; to do now pos {} neg {}", done_p.len(), done_n.len(), pos.len(), neg.len());
    let sink = Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&part).unwrap());
    let emit = |row: String| {
        use std::io::Write as _;
        let _ = sink.lock().unwrap().write_all(format!("{row}\n").as_bytes());
        row
    };
    // common row: kind label day A B lam fsig fbt delay_s n_out n_fresh n_same has_ca b_fresh a_prior a_age_h a_cap b_prior b_cap hour status
    let res_p = par_map(&pos, |(ct, csig)| {
        let st = |s: &str| emit(format!("pos\t1\t{}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t{s}\t-\t-\t-\t-\t{ct}\t{csig}", ct / 86400));
        let Some(t) = tx(&u, csig) else { return st("incomplete") };
        let Some(cr) = intel::decode::decode(&t, &pr).creates.first().cloned() else { return st("nocreate") };
        // the wallet that paid for the CREATE is the signer `user`; `creator` may be another wallet with no history
        // (29 Nov: 15/45 creators had 0 txs before the CREATE) → trace the payer then
        let mut w_key = cr.creator;
        let Some(mut prior) = sigs(&u, &b58_encode(&w_key), Some(csig), 100) else { return st("incomplete") };
        let mut traced = "creator";
        if prior.is_empty() && cr.user != cr.creator {
            w_key = cr.user;
            traced = "payer";
            let Some(p2) = sigs(&u, &b58_encode(&w_key), Some(csig), 100) else { return st("incomplete") };
            prior = p2;
        }
        let cre = b58_encode(&w_key);
        let (mint, bcv) = (b58_encode(&cr.mint), b58_encode(&cr.bonding_curve));
        let c_prior = prior.iter().filter(|s| idx.contains_key(&s.sig)).count();
        for s in prior.iter().filter(|s| !s.failed).take(15) {
            let Some(ft) = tx(&u, &s.sig) else { continue };
            if !ft.success {
                continue;
            }
            let d = intel::decode::decode(&ft, &pr);
            let Some(x) = d.transfers.iter().find(|x| x.kind == intel::decode::XferKind::Transfer && x.to == w_key && x.from != w_key && x.lamports >= MIN_FUND) else { continue };
            let a = b58_encode(&x.from);
            let (n_out, n_fr, n_same, ca, bfr) = fund_shape(&ft, &pr, &a, &cre, x.lamports);
            let Some((ap, aage, acap)) = prior_of(&u, &a, &s.sig, s.bt, 1000) else { return st("incomplete") };
            let bp = prior.iter().filter(|p| p.bt < s.bt).count();
            let status = if item_fails() > 0 { "incomplete" } else { "ok" };
            return emit(format!("pos\t1\t{}\t{a}\t{cre}\t{}\t{}\t{}\t{}\t{n_out}\t{n_fr}\t{n_same}\t{}\t{}\t{ap}\t{aage:.1}\t{}\t{bp}\t{}\t{}\t{status}\t{c_prior}\t{traced}\t{mint}\t{bcv}\t{ct}\t{csig}", s.bt / 86400, x.lamports, s.sig, s.bt, ct - s.bt, ca as u8, bfr as u8, acap as u8, (prior.len() == 100) as u8, (s.bt % 86400) / 3600));
        }
        let s = if item_fails() > 0 { "incomplete" } else if prior.is_empty() { "no_history" } else { "no_funding_in_15" };
        emit(format!("pos\t1\t{}\t-\t{cre}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t{}\t{}\t-\t{s}\t{c_prior}\t{traced}\t{mint}\t{bcv}\t{ct}\t{csig}", ct / 86400, prior.len(), (prior.len() == 100) as u8))
    }, "pre-pos");
    let res_n = par_map(&neg, |(a, b, lam, fsig, fbt)| {
        let st = |s: &str| emit(format!("neg\t-\t{}\t{a}\t{b}\t{lam}\t{fsig}\t{fbt}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t{s}", fbt / 86400));
        let Some(ft) = tx(&u, fsig) else { return st("incomplete") };
        let (n_out, n_fr, n_same, ca, bfr) = fund_shape(&ft, &pr, a, b, *lam);
        let Some((ap, aage, acap)) = prior_of(&u, a, fsig, *fbt, 1000) else { return st("incomplete") };
        let Some((bp, _, bcap)) = prior_of(&u, b, fsig, *fbt, 100) else { return st("incomplete") };
        // label: did B create within 48 h after the funding (CREATE index + decoded creator)
        let Some(later) = sigs(&u, b, None, 1000) else { return st("incomplete") };
        let cens = later.len() == 1000 && later.last().is_some_and(|x| x.bt > *fbt);
        let mut lab = 0;
        let mut delay = "-".to_string();
        for cs in later.iter().filter(|s| !s.failed && s.bt >= *fbt && s.bt <= fbt + 48 * H && idx.contains_key(&s.sig)).take(3) {
            if let Some(t) = tx(&u, &cs.sig) {
                if create_of(&t, &pr, b).is_some() {
                    lab = 1;
                    delay = (cs.bt - fbt).to_string();
                    break;
                }
            }
        }
        let status = if item_fails() > 0 { "incomplete" } else if cens { "censored" } else { "ok" };
        emit(format!("neg\t{lab}\t{}\t{a}\t{b}\t{lam}\t{fsig}\t{fbt}\t{delay}\t{n_out}\t{n_fr}\t{n_same}\t{}\t{}\t{ap}\t{aage:.1}\t{}\t{bp}\t{}\t{}\t{status}", fbt / 86400, ca as u8, bfr as u8, acap as u8, bcap as u8, (fbt % 86400) / 3600))
    }, "pre-neg");
    let mut out = String::from("kind\tlabel\tday\tA\tB\tlamports\tfund_sig\tfund_t\tdelay_to_create_s\tn_out_A_in_tx\tn_fresh_A_in_tx\tn_same_amount_in_tx\thas_create_account\tB_fresh\tA_prior_txs\tA_age_h\tA_prior_capped\tB_prior_txs\tB_prior_capped\thour_utc\tstatus\tcreator_prior_creates\ttraced_wallet\tmint\tbonding_curve\tcreate_t\tcreate_sig\n");
    drop((res_p, res_n));
    // final file from the WHOLE partial (earlier runs + this one): one row per key, last row wins
    let all = std::fs::read_to_string(&part).unwrap_or_default();
    let mut keyed: Vec<(String, String)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for l in all.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let k = match (f.first(), f.len()) {
            (Some(&"pos"), n) if n >= 27 => format!("p:{}", f[26]),
            (Some(&"neg"), n) if n >= 21 => format!("n:{}", f[6]),
            _ => continue, // old pos status rows without the create sig (redone in this run)
        };
        match at.get(&k) {
            Some(&i) => keyed[i].1 = l.to_string(),
            None => {
                at.insert(k.clone(), keyed.len());
                keyed.push((k, l.to_string()));
            }
        }
    }
    let rows: Vec<String> = keyed.into_iter().map(|x| x.1).collect();
    for r in &rows {
        out.push_str(r);
        out.push('\n');
    }
    std::fs::write(format!("{dir}/pre.tsv"), &out).unwrap();
    // expand-format file of all decoded positives → `cdata coins2 400 data/intel/pre/pre_coins.tsv pre_coins`
    let mut pc = String::new();
    for r in rows.iter().filter(|r| r.starts_with("pos\t")) {
        let f: Vec<&str> = r.split('\t').collect();
        if f.len() >= 27 && f[23].len() >= 32 {
            let _ = writeln!(pc, "{}\t{}\t-\t{}\t{}\t1\t{}\t{}\t{}\t{}\t{}\t{}\t{}", f[3], f[4], f[5], f[7], f[8], f[23], f[24], f[26], f[25], f[5], f[20]);
        }
    }
    std::fs::write(format!("{dir}/pre_coins.tsv"), &pc).unwrap();
    println!("pre done: requests {} retried {} unrecovered {} txfail {}, {:.0}s; {}", CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), UNREC.load(Ordering::Relaxed), TXFAIL.load(Ordering::Relaxed), t0.elapsed().as_secs_f64(), prov_summary());
    pre_report();
}

/// distributions of each feature: positives (fresh B, status ok) vs negatives (label 0, status ok), Wilson CIs + lift
fn pre_report() {
    let txt = std::fs::read_to_string("data/intel/pre/pre.tsv").expect("run `cdata pre` first");
    let rows: Vec<Vec<&str>> = txt.lines().skip(1).map(|l| l.split('\t').collect()).filter(|f: &Vec<&str>| f.len() >= 21).collect();
    let mut st: HashMap<String, usize> = HashMap::new();
    for f in &rows {
        *st.entry(format!("{}:{}", f[0], f[20])).or_default() += 1;
    }
    let p_all: Vec<&Vec<&str>> = rows.iter().filter(|f| f[0] == "pos" && f[20] == "ok").collect();
    let p: Vec<&&Vec<&str>> = p_all.iter().filter(|f| f[13] == "1").collect();
    let n: Vec<&Vec<&str>> = rows.iter().filter(|f| f[0] == "neg" && f[20] == "ok" && f[1] == "0").collect();
    let neg_pos = rows.iter().filter(|f| f[0] == "neg" && f[20] == "ok" && f[1] == "1").count();
    let mut r = String::new();
    let _ = writeln!(r, "# Transfer patterns BEFORE a CREATE vs ordinary fundings (PAST real data, `cdata pre`)\n");
    let mut sv: Vec<_> = st.iter().collect();
    sv.sort();
    let _ = writeln!(r, "Rows by kind:status {sv:?}.\n\nPositive = last SOL transfer (≥ 0.05 SOL, System Transfer) into a creator before its CREATE (newest 15 txs). Negative = funding ≥ 0.05 SOL to a fresh wallet from sampled blocks whose recipient did NOT create within 48 h. Main comparison uses positives where the creator was FRESH at the funding (same population as the negatives): {} of {} positives ok. Negatives whose recipient DID create: {neg_pos}. Not a base rate: positives and negatives are sampled separately; the table shows shares and the lift (share pos / share neg).\n", p.len(), p_all.len());
    let num = |f: &Vec<&str>, i: usize| f[i].parse::<f64>().unwrap_or(f64::NAN);
    let mut tab = |title: &str, i: usize, edges: &[(f64, &str)], scale: f64| {
        let _ = writeln!(r, "## {title}\n\n| bucket | positives | negatives | lift |\n|---|---|---|---|");
        let mut lo = f64::MIN;
        for (hi, name) in edges {
            let kp = p.iter().filter(|f| { let v = num(f, i) * scale; v >= lo && v < *hi }).count();
            let kn = n.iter().filter(|f| { let v = num(f, i) * scale; v >= lo && v < *hi }).count();
            let sp = kp as f64 / p.len().max(1) as f64;
            let sn = kn as f64 / n.len().max(1) as f64;
            let lift = if sn > 0.0 { format!("{:.2}", sp / sn) } else { "∞".into() };
            let _ = writeln!(r, "| {name} | {} | {} | {lift} |", ci(kp, p.len()), ci(kn, n.len()));
            lo = *hi;
        }
        let _ = writeln!(r);
    };
    tab("amount (SOL)", 5, &[(0.1, "< 0.1"), (0.5, "0.1–0.5"), (1.0, "0.5–1"), (2.0, "1–2"), (3.0, "2–3"), (6.0, "3–6"), (20.0, "6–20"), (f64::MAX, "≥ 20")], 1e-9);
    tab("transfers from A in the same tx", 9, &[(2.0, "1"), (3.0, "2"), (6.0, "3–5"), (f64::MAX, "≥ 6")], 1.0);
    tab("recipients with the same amount in the tx", 11, &[(2.0, "1"), (3.0, "2"), (6.0, "3–5"), (f64::MAX, "≥ 6")], 1.0);
    tab("A's txs before the funding (capped 1000)", 14, &[(3.0, "0–2"), (11.0, "3–10"), (101.0, "11–100"), (1000.0, "101–999"), (f64::MAX, "≥ 1000 (busy)")], 1.0);
    tab("A's age before the funding (h, from its oldest of ≤ 1000 txs)", 15, &[(1.0, "< 1 h"), (24.0, "1–24 h"), (168.0, "1–7 d"), (720.0, "7–30 d"), (f64::MAX, "> 30 d")], 1.0);
    tab("hour (UTC)", 19, &[(6.0, "00–05"), (12.0, "06–11"), (18.0, "12–17"), (24.0, "18–23")], 1.0);
    let ca_p = p.iter().filter(|f| f[12] == "1").count();
    let ca_n = n.iter().filter(|f| f[12] == "1").count();
    let _ = writeln!(r, "createAccount in the funding tx: positives {}, negatives {}.\n", ci(ca_p, p.len()), ci(ca_n, n.len()));
    let dl: Vec<f64> = p_all.iter().filter_map(|f| f[8].parse().ok()).collect();
    let q = |x: f64| intel::stats::quantile(&dl, x).map_or("n/a".into(), |v| format!("{:.0} s", v));
    let _ = writeln!(r, "Delay funding → CREATE (all ok positives) p10 / p50 / p90: {} / {} / {}.\n", q(0.1), q(0.5), q(0.9));
    // creator types (all decoded positives): funded right before vs self-funded / serial
    let pp: Vec<&Vec<&str>> = rows.iter().filter(|f| f[0] == "pos" && (f[20] == "ok" || f[20] == "no_funding_in_15")).collect();
    let nf = pp.iter().filter(|f| f[20] == "no_funding_in_15").count();
    let serial = |v: &[&&Vec<&str>]| v.iter().filter(|f| f.get(21).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0) >= 1).count();
    let nf_rows: Vec<&&Vec<&str>> = pp.iter().filter(|f| f[20] == "no_funding_in_15").collect();
    let fu_rows: Vec<&&Vec<&str>> = pp.iter().filter(|f| f[20] == "ok").collect();
    let _ = writeln!(r, "## Creator types\n\n- no SOL transfer in (≥ 0.05) in the newest 15 txs before the CREATE (self-funded / trading money): {}\n- of those, created another coin before (in their newest 100 txs, CREATE index): {}\n- funded creators that created before: {}\n", ci(nf, pp.len()), ci(serial(&nf_rows), nf_rows.len()), ci(serial(&fu_rows), fu_rows.len()));
    let _ = writeln!(r, "Next: these are univariate shares only. A predictive claim needs the day-split test with wallets disjoint between train and test (09 §12).");
    std::fs::write("reports/intel/pre/pre_patterns.md", &r).unwrap();
    println!("{r}");
}

/// funder list for `track`: "auto" = ORDINARY funders with >= 1 creator in classes.tsv; else a file with one address
/// per line (first column)
/// HISTORICAL detection dataset from the owner's clean coin table (`bersih/coins.tsv`: every Pump.fun CREATE of the
/// full days d0..d1, creator + payer + time). Owner 29 Nov: "the creators are already there, find who funded them and
/// check the pattern". Same row layout and feature function as `pre` (→ `ptrain pattern`).
///   positives = the last SOL transfer (System Transfer ≥ 0.05 SOL) into a sampled creator before its CREATE
///               (newest 15 txs before the CREATE; payer traced when the creator has no history)
///   negatives = SOL transfers ≥ 0.05 SOL from blocks sampled over the SAME days (all to fresh wallets + up to 2 to old
///               wallets per block); features from the block tx itself, label OFFLINE from the coin table (the recipient
///               created as creator or payer within 48 h) — the table is complete for these days, so no RPC for labels.
/// Resumable: data/intel/hist/hist_partial.tsv (pos key = mint, neg key = sig + recipient); blocks in hist_blocks.tsv.
fn hist(coins_file: String, n_pos: usize, n_blocks: usize, d0: i64, d1: i64, n_neg: usize) {
    let (u, pr) = (url(), programs());
    let t0 = Instant::now();
    let dir = "data/intel/hist";
    let _ = std::fs::create_dir_all(dir);
    let (c0, c1) = (d0 * 86400, d1 * 86400);
    let mut by_w: HashMap<String, Vec<i64>> = HashMap::new();
    let mut creates: Vec<(i64, String, String, String)> = Vec::new(); // create time, creator, payer, mint
    for l in std::fs::read_to_string(&coins_file).expect("coins file").lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 10 || f[1] != "pump" {
            continue;
        }
        let bt: i64 = f[2].parse().unwrap_or(0);
        if bt == 0 {
            continue;
        }
        for w in [f[4], f[5]] {
            if w.len() >= 32 {
                by_w.entry(w.to_string()).or_default().push(bt);
            }
        }
        if bt >= c0 && bt < c1 && f[4].len() >= 32 {
            creates.push((bt, f[4].into(), f[5].into(), f[0].into()));
        }
    }
    for v in by_w.values_mut() {
        v.sort();
        v.dedup();
    }
    creates.sort();
    let created_within = |w: &str, t: i64| -> Option<i64> { by_w.get(w)?.iter().find(|&&c| c >= t && c <= t + 48 * H).map(|c| c - t) };
    let prior_creates = |w: &str, t: i64| by_w.get(w).map_or(0, |v| v.iter().filter(|&&c| c < t).count());
    let step = (creates.len() as f64 / n_pos.max(1) as f64).max(1.0);
    let pos: Vec<(i64, String, String, String)> = (0..n_pos.min(creates.len())).map(|i| creates[(i as f64 * step) as usize].clone()).collect();
    println!("hist: coin table {} creates in days {d0}..{d1}, wallets with creates {}; positives sampled {}", creates.len(), by_w.len(), pos.len());

    // ---- blocks over the same days (negative frame); written once, reused on resume
    let bfile = format!("{dir}/hist_blocks.tsv");
    if !std::path::Path::new(&bfile).exists() {
        let cur = call(&u, "getSlot", r#"[{"commitment":"confirmed"}]"#).and_then(|j| j.u64()).expect("getSlot");
        let bt = |s: u64| call(&u, "getBlockTime", &format!("[{s}]")).and_then(|j| j.i64());
        let (b1, b0) = (bt(cur - 1000).unwrap_or(0), bt(cur - 101_000).unwrap_or(0));
        let sps = 100_000.0 / (b1 - b0).max(1) as f64;
        let now = b1;
        // slot of a time: rate guess, then 2 corrections from the real block time
        let slot_of = |t: i64| -> u64 {
            let mut s = cur - 1000 - ((now - t) as f64 * sps) as u64;
            for _ in 0..2 {
                if let Some(b) = (0..5).find_map(|k| bt(s + k)) {
                    s = (s as i64 - ((b - t) as f64 * sps) as i64) as u64;
                }
            }
            s
        };
        let (s_from, s_to) = (slot_of(c0), slot_of(c1 - 48 * H));
        let st = ((s_to - s_from) / n_blocks.max(1) as u64).max(1);
        let slots: Vec<u64> = (0..n_blocks as u64).map(|i| s_from + i * st).collect();
        println!("blocks: {n_blocks} from slot {s_from} to {s_to} ({sps:.3} slots/s)");
        let res = par_map(&slots, |&s0| {
            for s in s0..s0 + 5 {
                let Some(b) = get_block(&u, s) else { continue };
                let btime = b.get("blockTime").and_then(|x| x.i64()).unwrap_or(0);
                let txs = b.get("transactions").and_then(|t| t.arr()).unwrap_or(&[]);
                let (mut fresh_rows, mut old_rows) = (Vec::new(), Vec::new());
                for t in txs {
                    let (Some(tr), Some(me)) = (t.get("transaction"), t.get("meta")) else { continue };
                    let j = Json::Obj(vec![("slot".into(), Json::Num(s.to_string())), ("blockTime".into(), Json::Num(btime.to_string())), ("transaction".into(), tr.clone()), ("meta".into(), me.clone())]);
                    let Ok(v) = TxView::from_rpc_json(&j) else { continue };
                    if !v.success {
                        continue;
                    }
                    let d = intel::decode::decode(&v, &pr);
                    let sig = b58_encode(&v.sig);
                    let mut seen = HashSet::new();
                    for x in d.transfers.iter().filter(|x| x.kind == intel::decode::XferKind::Transfer && x.lamports >= MIN_FUND && x.from != x.to) {
                        let (a, r) = (b58_encode(&x.from), b58_encode(&x.to));
                        if !seen.insert(r.clone()) {
                            continue;
                        }
                        let (n_out, n_fr, n_same, ca, bfr) = fund_shape(&v, &pr, &a, &r, x.lamports);
                        let row = format!("{a}\t{r}\t{}\t{sig}\t{s}\t{btime}\t{n_out}\t{n_fr}\t{n_same}\t{}\t{}", x.lamports, ca as u8, bfr as u8);
                        if bfr { fresh_rows.push(row) } else { old_rows.push((fnv(&format!("{sig}{r}")), row)) }
                    }
                }
                old_rows.sort();
                fresh_rows.extend(old_rows.into_iter().take(2).map(|x| x.1));
                return (1usize, fresh_rows);
            }
            (0, vec![])
        }, "hist-blocks");
        let mut out = String::new();
        let nb: usize = res.iter().map(|r| r.0).sum();
        for (_, rows) in &res {
            for r in rows {
                out.push_str(r);
                out.push('\n');
            }
        }
        std::fs::write(&bfile, &out).unwrap();
        println!("blocks read {nb}/{n_blocks}, transfer rows {}", out.lines().count());
    }
    let neg: Vec<Vec<String>> = std::fs::read_to_string(&bfile).unwrap_or_default().lines().map(|l| l.split('\t').map(String::from).collect::<Vec<_>>()).filter(|f| f.len() >= 11 && f[5].parse::<i64>().is_ok_and(|t| t >= c0 && t + 48 * H <= c1)).collect();
    // 29 Nov: ≈ 20 transfers per block → hash-sample n_neg of them over ALL sampled blocks (even in time; rows already
    // finished outside the sample stay in the partial file and are used too)
    let mut neg = neg;
    neg.sort_by_key(|f| fnv(&format!("{}{}", f[3], f[1])));
    neg.truncate(n_neg);

    // ---- resume
    let part = format!("{dir}/hist_partial.tsv");
    let (mut done_p, mut done_n) = (HashSet::new(), HashSet::new());
    for l in std::fs::read_to_string(&part).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 27 || f[20] == "incomplete" {
            continue;
        }
        if f[0] == "pos" {
            done_p.insert(f[23].to_string());
        } else {
            done_n.insert(format!("{}{}", f[6], f[4]));
        }
    }
    let pos: Vec<_> = pos.into_iter().filter(|x| !done_p.contains(&x.3)).collect();
    let neg: Vec<_> = neg.into_iter().filter(|f| !done_n.contains(&format!("{}{}", f[3], f[1]))).collect();
    println!("resume: final pos {} neg {}; to do pos {} neg {}; estimate ≈ {} calls", done_p.len(), done_n.len(), pos.len(), neg.len(), pos.len() * 12 + neg.len() * 2);
    let sink = Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&part).unwrap());
    let emit = |row: String| {
        use std::io::Write as _;
        let _ = sink.lock().unwrap().write_all(format!("{row}\n").as_bytes());
    };
    // row layout = `pre`: kind label day A B lam fsig fbt delay n_out n_fresh n_same has_ca B_fresh A_prior A_age_h
    // A_cap B_prior B_cap hour status creator_prior_creates traced mint bonding_curve create_t create_sig
    par_map(&neg, |f| {
        let (a, b, lam, sig, fbt) = (&f[0], &f[1], &f[2], &f[3], f[5].parse::<i64>().unwrap_or(0));
        let pa = prior_of(&u, a, sig, fbt, 1000);
        let pb = prior_of(&u, b, sig, fbt, 100);
        let (lab, delay) = created_within(b, fbt).map_or(("0", "-".to_string()), |d| ("1", d.to_string()));
        let head = format!("neg\t{lab}\t{}\t{a}\t{b}\t{lam}\t{sig}\t{fbt}\t{delay}\t{}\t{}\t{}\t{}\t{}", fbt / 86400, f[6], f[7], f[8], f[9], f[10]);
        let tail = format!("{}\tblock\t-\t-\t-\t-", prior_creates(b, fbt));
        match (pa, pb) {
            (Some((ap, aage, acap)), Some((bp, _, bcap))) if item_fails() == 0 => emit(format!("{head}\t{ap}\t{aage:.1}\t{}\t{bp}\t{}\t{}\tok\t{tail}", acap as u8, bcap as u8, (fbt % 86400) / 3600)),
            _ => emit(format!("{head}\t-\t-\t-\t-\t-\t{}\tincomplete\t{tail}", (fbt % 86400) / 3600)),
        }
    }, "hist-neg");
    par_map(&pos, |(ct, cr, payer, mint)| {
        let st = |s: &str, traced: &str, csig: &str| emit(format!("pos\t1\t{}\t-\t{cr}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t{s}\t{}\t{traced}\t{mint}\t-\t{ct}\t{csig}", ct / 86400, prior_creates(cr, *ct)));
        // 1. the PAYER's (signer's) signatures back past the CREATE (≤ 3 pages, else too busy to read). Test 29 Nov:
        // the `creator` of a Pump.fun create is an argument and is often not an account of the create tx, so its
        // signature list may not contain the CREATE (3/10 "nocreate"); the payer signs it and always does.
        let (lw, traced): (&String, &str) = if payer.len() >= 32 { (payer, "payer") } else { (cr, "creator") };
        // Test 2 (29 Nov): 6/10 payers had > 3,000 txs after an 8–22-day-old CREATE → find the CREATE from the MINT
        // instead (its oldest signature; most coins die with < 1,000 txs), then read the payer only BEFORE it.
        let (mut ms, mut before, mut reached) = (Vec::<Sig>::new(), None::<String>, false);
        for _ in 0..3 {
            let Some(p) = sigs(&u, mint, before.as_deref(), 1000) else { return st("incomplete", traced, "-") };
            let full = p.len() == 1000;
            before = p.last().map(|s| s.sig.clone());
            ms.extend(p);
            if !full {
                reached = true;
                break;
            }
        }
        if !reached {
            return st("busy_coin", traced, "-");
        }
        // 2. the CREATE tx = one of the oldest successful signatures of the mint, decoded, same mint
        let mut csig = None;
        for s in ms.iter().rev().filter(|s| !s.failed).take(3) {
            if let Some(t) = tx(&u, &s.sig) {
                if intel::decode::decode(&t, &pr).creates.iter().any(|c| b58_encode(&c.mint) == *mint) {
                    csig = Some(s.sig.clone());
                    break;
                }
            }
        }
        let Some(csig) = csig else { return st(if item_fails() > 0 { "incomplete" } else { "nocreate" }, traced, "-") };
        let w = lw.clone();
        let Some(prior) = sigs(&u, &w, Some(csig.as_str()), 100) else { return st("incomplete", traced, &csig) };
        let wk = intel::codec::key32(&w).unwrap_or([0; 32]);
        for s in prior.iter().filter(|s| !s.failed).take(15) {
            let Some(ft) = tx(&u, &s.sig) else { continue };
            if !ft.success {
                continue;
            }
            let d = intel::decode::decode(&ft, &pr);
            let Some(x) = d.transfers.iter().find(|x| x.kind == intel::decode::XferKind::Transfer && x.to == wk && x.from != wk && x.lamports >= MIN_FUND) else { continue };
            let a = b58_encode(&x.from);
            let (n_out, n_fr, n_same, ca, bfr) = fund_shape(&ft, &pr, &a, &w, x.lamports);
            let Some((ap, aage, acap)) = prior_of(&u, &a, &s.sig, s.bt, 1000) else { return st("incomplete", traced, &csig) };
            let bp = prior.iter().filter(|p| p.bt < s.bt).count();
            let status = if item_fails() > 0 { "incomplete" } else { "ok" };
            return emit(format!("pos\t1\t{}\t{a}\t{w}\t{}\t{}\t{}\t{}\t{n_out}\t{n_fr}\t{n_same}\t{}\t{}\t{ap}\t{aage:.1}\t{}\t{bp}\t{}\t{}\t{status}\t{}\t{traced}\t{mint}\t-\t{ct}\t{csig}", s.bt / 86400, x.lamports, s.sig, s.bt, ct - s.bt, ca as u8, bfr as u8, acap as u8, (prior.len() == 100) as u8, (s.bt % 86400) / 3600, prior_creates(cr, *ct)));
        }
        st(if item_fails() > 0 { "incomplete" } else if prior.is_empty() { "no_history" } else { "no_funding_in_15" }, traced, &csig)
    }, "hist-pos");
    // final: one row per key (last wins)
    let mut keyed: Vec<String> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for l in std::fs::read_to_string(&part).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 27 {
            continue;
        }
        let k = if f[0] == "pos" { format!("p{}", f[23]) } else { format!("n{}{}", f[6], f[4]) };
        match at.get(&k) {
            Some(&i) => keyed[i] = l.to_string(),
            None => {
                at.insert(k, keyed.len());
                keyed.push(l.to_string());
            }
        }
    }
    let mut out = String::from("kind\tlabel\tday\tA\tB\tlamports\tfund_sig\tfund_t\tdelay_to_create_s\tn_out_A_in_tx\tn_fresh_A_in_tx\tn_same_amount_in_tx\thas_create_account\tB_fresh\tA_prior_txs\tA_age_h\tA_prior_capped\tB_prior_txs\tB_prior_capped\thour_utc\tstatus\tcreator_prior_creates\ttraced_wallet\tmint\tbonding_curve\tcreate_t\tcreate_sig\n");
    let mut stc: HashMap<String, usize> = HashMap::new();
    for r in &keyed {
        let f: Vec<&str> = r.split('\t').collect();
        *stc.entry(format!("{}:{}:{}", f[0], f[1], f[20])).or_default() += 1;
        out.push_str(r);
        out.push('\n');
    }
    std::fs::write(format!("{dir}/hist.tsv"), &out).unwrap();
    let mut sv: Vec<_> = stc.into_iter().collect();
    sv.sort();
    println!("hist done: rows by kind:label:status {sv:?}; requests {} retried {} unrecovered {} txfail {}, {:.0}s; {}", CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), UNREC.load(Ordering::Relaxed), TXFAIL.load(Ordering::Relaxed), t0.elapsed().as_secs_f64(), prov_summary());
}

/// FUNDER RECORD for the `hist` events (owner 29 Nov: "for a new wallet do not analyse the recipient, analyse who
/// funded it: which creator wallets it sent SOL to and how their coins went"). Per funder A of a `hist` row (all
/// positives; negatives only when A is not busy, i.e. < 1000 prior txs, hash-sampled up to `max_neg` funders): the
/// newest `max_tx` signatures before A's LATEST event, every one decoded → A's outgoing SOL transfers (≥ 0.05 SOL)
/// and incoming ones (who funds the funder = trace-up). Whether a recipient created and how its coin went is looked
/// up OFFLINE later (owner coin table) by `ptrain fund`, as-of each event. Output data/intel/hist/fund_xfers.tsv
/// (dir A counterparty bt lamports cp_fresh sig), one `done` row per funder (resume). Prints the call estimate first;
/// runs above 50k calls only with the `go` argument (owner rule).
fn fund(max_tx: usize, max_neg: usize, go: bool) {
    let (u, pr) = (url(), programs());
    let t0 = Instant::now();
    let dir = "data/intel/hist";
    let src = if std::path::Path::new(&format!("{dir}/hist.tsv")).exists() { format!("{dir}/hist.tsv") } else { format!("{dir}/hist_partial.tsv") };
    // A → (latest event time, its sig, prior tx count, is positive)
    let mut fa: HashMap<String, (i64, String, usize, bool)> = HashMap::new();
    for l in std::fs::read_to_string(&src).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 27 || f[20] != "ok" || f[3].len() < 32 {
            continue;
        }
        let (t, ap, capped, pos) = (f[7].parse::<i64>().unwrap_or(0), f[14].parse::<usize>().unwrap_or(0), f[16] == "1", f[0] == "pos");
        if capped {
            continue; // busy funder (≥ 1000 prior txs): class BUSY for positives AND negatives alike (no record either way)
        }
        let e = fa.entry(f[3].to_string()).or_insert((0, String::new(), ap, false));
        if t > e.0 {
            (e.0, e.1, e.2) = (t, f[6].to_string(), ap);
        }
        e.3 |= pos;
    }
    let mut pos_f: Vec<(String, (i64, String, usize, bool))> = fa.iter().filter(|x| x.1 .3).map(|(a, v)| (a.clone(), v.clone())).collect();
    let mut neg_f: Vec<(String, (i64, String, usize, bool))> = fa.iter().filter(|x| !x.1 .3).map(|(a, v)| (a.clone(), v.clone())).collect();
    neg_f.sort_by_key(|x| fnv(&x.0));
    neg_f.truncate(max_neg);
    pos_f.sort_by(|a, b| a.0.cmp(&b.0));
    let out = format!("{dir}/fund_xfers.tsv");
    let done: HashSet<String> = std::fs::read_to_string(&out).unwrap_or_default().lines().filter_map(|l| { let f: Vec<&str> = l.split('\t').collect(); (f.first() == Some(&"done") && f.get(2).is_some_and(|s| *s != "incomplete")).then(|| f[1].to_string()) }).collect();
    let list: Vec<(String, (i64, String, usize, bool))> = pos_f.into_iter().chain(neg_f).filter(|x| !done.contains(&x.0)).collect();
    let est: usize = list.iter().map(|x| 1 + x.1 .2.min(max_tx)).sum();
    println!("fund: source {src}; funders to do {} (positives' funders {}), already done {}; estimate ≈ {est} calls (max_tx {max_tx})", list.len(), list.iter().filter(|x| x.1 .3).count(), done.len());
    if est > 50_000 && !go {
        println!("estimate > 50,000 calls → not started (owner rule). Re-run with `go` after the owner says yes.");
        return;
    }
    let sink = Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&out).unwrap());
    par_map(&list, |(a, (_, sig, _, _))| {
        let mut rows: Vec<String> = Vec::new();
        let status = match sigs(&u, a, Some(sig), max_tx) {
            None => "incomplete",
            Some(ss) => {
                let ak = intel::codec::key32(a).unwrap_or([0; 32]);
                for s in ss.iter().filter(|s| !s.failed) {
                    let Some(t) = tx(&u, &s.sig) else { continue };
                    if !t.success {
                        continue;
                    }
                    let fresh = |k: &[u8; 32]| t.keys.iter().position(|x| x == k).is_some_and(|i| t.pre.get(i) == Some(&0));
                    for x in intel::decode::decode(&t, &pr).transfers.iter().filter(|x| x.kind == intel::decode::XferKind::Transfer && x.lamports >= MIN_FUND && x.from != x.to) {
                        if x.from == ak {
                            rows.push(format!("out\t{a}\t{}\t{}\t{}\t{}\t{}", b58_encode(&x.to), s.bt, x.lamports, fresh(&x.to) as u8, s.sig));
                        } else if x.to == ak {
                            rows.push(format!("in\t{a}\t{}\t{}\t{}\t{}\t{}", b58_encode(&x.from), s.bt, x.lamports, fresh(&x.to) as u8, s.sig));
                        }
                    }
                }
                if item_fails() > 0 { "incomplete" } else if ss.len() == max_tx { "capped" } else { "complete" }
            }
        };
        rows.push(format!("done\t{a}\t{status}"));
        use std::io::Write as _;
        let mut w = sink.lock().unwrap();
        for r in &rows {
            let _ = w.write_all(format!("{r}\n").as_bytes());
        }
    }, "fund");
    println!("fund done: requests {} retried {} unrecovered {} txfail {}, {:.0}s; {}", CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), UNREC.load(Ordering::Relaxed), TXFAIL.load(Ordering::Relaxed), t0.elapsed().as_secs_f64(), prov_summary());
}

fn track_list(src: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if src == "auto" {
        for l in std::fs::read_to_string(format!("{FDIR}/classes.tsv")).expect("run `cdata classes` first").lines().skip(1) {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() >= 6 && f[1] == "ORDINARY" && f[5].parse::<usize>().unwrap_or(0) >= 1 {
                v.push(f[0].to_string());
            }
        }
    } else {
        v = std::fs::read_to_string(src).expect("list file").lines().filter_map(|l| l.split('\t').next()).filter(|s| s.len() >= 32).map(String::from).collect();
    }
    let mut seen = HashSet::new();
    v.retain(|a| seen.insert(a.clone()));
    v
}

/// 09 §4.2 + §4.3: FULL track record of each funder A over `lookback_d` days (every recipient, new and old, every coin
/// they created inside the CREATE index window) + relay detection and trace up (≤ 3 hops) to the main wallet M.
///   track est <list>  — signatures only (cheap): tx counts and a computed call estimate, nothing else
///   track run <list>  — the full pass; per A written at once to data/intel/funders/track_{recips,funders}.tsv;
///                       resume skips A already final; INCOMPLETE on any unrecovered request
fn track(mode: &str, src: &str, lookback_d: i64, max_tx: usize) {
    let (u, pr) = (url(), programs());
    let t0 = Instant::now();
    let _ = std::fs::create_dir_all(FDIR);
    let list = track_list(src);
    let now = now_s();
    let since = now - lookback_d * 86400;
    let pages = max_tx / 1000 + 1;
    if mode == "est" {
        let res = par_map(&list, |a| sigs_window(&u, a, since, now, pages).map(|(s, c)| (s.len(), c)), "track-est");
        let (mut n_tx, mut busy, mut fail, mut est) = (0usize, 0usize, 0usize, 0usize);
        let mut sizes: Vec<f64> = Vec::new();
        for r in &res {
            match r {
                None => fail += 1,
                Some((n, c)) if *n > max_tx || !c => busy += 1,
                Some((n, _)) => {
                    n_tx += n;
                    sizes.push(*n as f64);
                    // pages + every tx + per tx at most one new recipient needing sigs + up to 3 create checks (upper bound)
                    est += n / 1000 + 1 + n + n * 2;
                }
            }
        }
        let q = |p: f64| intel::stats::quantile(&sizes, p).map_or("n/a".into(), |x| format!("{x:.0}"));
        println!("track est: funders {} (busy > {max_tx} txs or page cap {busy}, sig fetch failed {fail}); txs in {lookback_d} d: total {n_tx}, per A p50 {} p90 {} max {}; estimated calls upper bound {est} (+ trace-up hops); sig calls used {}", list.len(), q(0.5), q(0.9), q(1.0), CALLS.load(Ordering::Relaxed));
        return;
    }
    let idx = load_index();
    let (idx_min, idx_max) = (idx.values().copied().min().unwrap_or(0), idx.values().copied().max().unwrap_or(0));
    let rec_path = format!("{FDIR}/track_recips.tsv");
    let fun_path = format!("{FDIR}/track_funders.tsv");
    let mut done: HashMap<String, String> = HashMap::new();
    for l in std::fs::read_to_string(&fun_path).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 3 {
            done.insert(f[0].to_string(), f[2].to_string());
        }
    }
    let sink = Mutex::new((
        std::fs::OpenOptions::new().create(true).append(true).open(&rec_path).unwrap(),
        std::fs::OpenOptions::new().create(true).append(true).open(&fun_path).unwrap(),
    ));
    // one funder: (summary row, recipient rows, up-sender if relay)
    let one = |a: &String, hop: usize| -> (String, Vec<String>, Option<String>) {
        let Some((ss, complete)) = sigs_window(&u, a, since, now, pages) else {
            return (format!("{a}\t{hop}\tincomplete\t-\t-\t-\t-\t-\t-\t-\t-\t-\t{}", item_fails()), vec![], None);
        };
        if ss.len() > max_tx || !complete {
            return (format!("{a}\t{hop}\tbusy\t{}\t-\t-\t-\t-\t-\t-\t-\t-\t0", ss.len()), vec![], None);
        }
        let mut first: HashMap<String, (i64, u64, bool, usize, u64)> = HashMap::new();
        let (mut sol_in, mut sol_out) = (0u64, 0u64);
        let mut first_in: Option<(i64, String, u64)> = None;
        for s in &ss {
            let Some(t) = tx(&u, &s.sig) else { continue };
            if !t.success {
                continue;
            }
            for x in intel::decode::decode(&t, &pr).transfers.iter().filter(|x| x.kind == intel::decode::XferKind::Transfer || x.kind == intel::decode::XferKind::CreateAccount) {
                let (from, to) = (b58_encode(&x.from), b58_encode(&x.to));
                if to == *a && from != *a {
                    sol_in += x.lamports;
                    if first_in.as_ref().is_none_or(|f| s.bt < f.0) && x.lamports >= 10_000_000 {
                        first_in = Some((s.bt, from.clone(), x.lamports));
                    }
                }
                if from == *a && to != *a {
                    sol_out += x.lamports;
                    if x.lamports >= MIN_FUND && x.kind == intel::decode::XferKind::Transfer {
                        let fresh = t.keys.iter().position(|k| *k == x.to).is_some_and(|i| t.pre.get(i) == Some(&0));
                        let e = first.entry(to).or_insert((s.bt, x.lamports, fresh, 0, 0));
                        if s.bt < e.0 {
                            (e.0, e.1, e.2) = (s.bt, x.lamports, fresh);
                        }
                        e.3 += 1;
                        e.4 += x.lamports;
                    }
                }
            }
        }
        let mut recips: Vec<(String, (i64, u64, bool, usize, u64))> = first.into_iter().collect();
        recips.sort_by_key(|x| x.1 .0);
        let mut rows = Vec::new();
        let mut n_cr = 0;
        for (r, (rt, lam, fresh, n, tot)) in &recips {
            // owner 29 Nov: the recipient's WHOLE coin record inside the CREATE index window (before and after the
            // funding; col 6 = create time − funding time, negative = created before A funded it), up to 20 coins
            let cov = *rt >= idx_min && *rt <= idx_max;
            let mut hits: Vec<String> = Vec::new();
            let mut st = if cov { "ok" } else { "not_covered" };
            let mut after48 = false;
            if cov {
                match sigs_window(&u, r, idx_min, idx_max, 5) {
                    None => st = "incomplete",
                    Some((bs, complete)) => {
                        if !complete {
                            st = "busy_recipient";
                        }
                        for c in bs.iter().filter(|s| idx.contains_key(&s.sig)).take(20) {
                            if let Some(t) = tx(&u, &c.sig) {
                                if let Some((m, bc)) = create_of(&t, &pr, r) {
                                    let d = c.bt - rt;
                                    after48 |= (0..=48 * H).contains(&d);
                                    hits.push(format!("1\t{d}\t{m}\t{bc}\t{}\t{}", c.sig, c.bt));
                                }
                            }
                        }
                    }
                }
            }
            n_cr += after48 as usize;
            if hits.is_empty() {
                hits.push("0\t-\t-\t-\t-\t-".to_string());
            }
            // same column layout as expand (cols 0–12) + n transfers + total lamports; one row per coin
            for hit in hits {
                rows.push(format!("{a}\t{r}\t{}\t{lam}\t{rt}\t{hit}\t{lam}\t{st}\t{n}\t{tot}", *fresh as u8));
            }
        }
        let life_h = (ss.last().map_or(0, |s| s.bt) - ss.first().map_or(0, |s| s.bt)) as f64 / 3600.0;
        let relay = life_h < 24.0 && ss.len() <= 20 && sol_in > 0 && sol_out as f64 >= 0.8 * sol_in as f64;
        let status = if item_fails() > 0 { "incomplete" } else { "ok" };
        let up = first_in.as_ref().map(|f| f.1.clone());
        let sum = format!("{a}\t{hop}\t{status}\t{}\t{}\t{}\t{n_cr}\t{life_h:.1}\t{:.3}\t{:.3}\t{}\t{}\t{}", ss.len(), recips.len(), recips.iter().filter(|x| x.1 .2).count(), sol_in as f64 / 1e9, sol_out as f64 / 1e9, relay as u8, if relay { up.clone().unwrap_or("-".into()) } else { "-".into() }, item_fails());
        (sum, rows, if relay && status == "ok" { up } else { None })
    };
    let mut todo: Vec<(String, usize)> = list.iter().filter(|a| !done.get(*a).is_some_and(|s| s != "incomplete")).map(|a| (a.clone(), 0)).collect();
    println!("track run: funders {} (already final {}), lookback {lookback_d} d, index window {} h", list.len(), list.len() - todo.len(), (idx_max - idx_min) / H);
    let mut processed: HashSet<String> = done.iter().filter(|(_, s)| s.as_str() != "incomplete").map(|(a, _)| a.clone()).collect();
    for hop in 0..=3usize {
        if todo.is_empty() {
            break;
        }
        for (a, _) in &todo {
            processed.insert(a.clone());
        }
        let ups = par_map(&todo, |(a, h)| {
            let (sum, rows, up) = one(a, *h);
            use std::io::Write as _;
            let mut g = sink.lock().unwrap();
            for r in &rows {
                let _ = g.0.write_all(format!("{r}\n").as_bytes());
            }
            let _ = g.1.write_all(format!("{sum}\n").as_bytes());
            let _ = g.0.flush();
            let _ = g.1.flush();
            up
        }, &format!("track-hop{hop}"));
        todo = ups.into_iter().flatten().filter(|x| !processed.contains(x)).collect::<HashSet<_>>().into_iter().map(|x| (x, hop + 1)).collect();
        if hop == 3 && !todo.is_empty() {
            println!("trace-up stopped at 3 hops with {} senders left", todo.len());
        }
    }
    println!("track done: requests {} retried {} unrecovered {} txfail {}, {:.0}s", CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), UNREC.load(Ordering::Relaxed), TXFAIL.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
}

/// RPC alive check: getSlot + getHealth (2 calls), no key printed
fn ping() {
    // each provider directly: slot, an old tx (history depth, 23 Nov create of HN74), signatures of an address
    let old_tx = r#"["3o6aesXNhQNSBdpHoscPNzXaYtfqywg2Jbrg1FtWFa3p7XntG6Hprk7wR36J9MudgdvtbdNBzve4wGGLkcLPKKn1",{"encoding":"json","maxSupportedTransactionVersion":1,"commitment":"confirmed"}]"#;
    let sg = r#"["9q4PqUfWQ7wXurnSKjASwBSs1MMNuK3gZ1L7M27usyoa",{"limit":1000,"commitment":"confirmed"}]"#;
    for p in provs() {
        let one = |m: &str, params: &str| -> String {
            let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{m}","params":{params}}}"#);
            let t = Instant::now();
            let o = std::process::Command::new("curl").args(["-s", "--compressed", "-m", "60", "-X", "POST", "-H", "Content-Type: application/json", "--data", &body, &p.url]).output();
            let txt = o.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let res = match intel::json::parse(&txt) {
                Ok(j) => match (j.get("error"), j.get("result")) {
                    (Some(e), _) => format!("error {:?} {:?}", e.get("code").and_then(|c| c.i64()), e.get("message").and_then(|m| m.str())),
                    (None, Some(r)) if r.is_null() => "null".into(),
                    (None, Some(r)) => r.u64().map(|x| x.to_string()).or_else(|| r.arr().map(|a| format!("{} items", a.len()))).unwrap_or_else(|| "ok".into()),
                    _ => "no result".into(),
                },
                Err(_) => format!("not json ({} bytes)", txt.len()),
            };
            format!("{m}: {res} ({} ms)", t.elapsed().as_millis())
        };
        println!("{}: {} | {} | {}", p.name, one("getSlot", r#"[{"commitment":"confirmed"}]"#), one("getTransaction", old_tx), one("getSignaturesForAddress", sg));
    }
}

fn index(hours: i64) {
    let u = url();
    let stop = now_s() - hours * H;
    let t0 = Instant::now();
    let mut out = String::new();
    let (mut before, mut n, mut first_bt, mut last_bt) = (None::<String>, 0usize, 0i64, 0i64);
    loop {
        let mut got = None;
        for k in 0..6u64 {
            got = sigs(&u, MINT_AUTH, before.as_deref(), 1000);
            if got.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(2 + 2 * k));
        }
        let Some(page) = got else { println!("page failed 6x, stopping"); break };
        if page.is_empty() {
            break;
        }
        for s in &page {
            let _ = writeln!(out, "{}\t{}\t{}", s.sig, s.bt, s.failed as u8);
        }
        n += page.len();
        if first_bt == 0 {
            first_bt = page[0].bt;
        }
        last_bt = page.last().unwrap().bt;
        before = Some(page.last().unwrap().sig.clone());
        if n % 20_000 < 1000 {
            println!("index {n} sigs, back {:.1} h, {:.0}s", (first_bt - last_bt) as f64 / 3600.0, t0.elapsed().as_secs_f64());
        }
        if last_bt < stop {
            break;
        }
    }
    std::fs::write(format!("{DIR}/index.tsv"), out).unwrap();
    println!("index done: {n} sigs over {:.1} h ({:.0} creates/h), calls {}, {:.0}s", (first_bt - last_bt) as f64 / 3600.0, n as f64 * 3600.0 / (first_bt - last_bt).max(1) as f64, CALLS.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
}

fn sample(from_h: i64, to_h: i64, n: usize) {
    let (u, pr, idx) = (url(), programs(), load_index());
    let now = now_s();
    let mut c: Vec<(i64, String)> = idx.iter().filter(|(_, &t)| t >= now - from_h * H && t <= now - to_h * H).map(|(s, &t)| (t, s.clone())).collect();
    c.sort();
    let step = (c.len() as f64 / n as f64).max(1.0);
    let pick: Vec<(i64, String)> = (0..n.min(c.len())).map(|i| c[(i as f64 * step) as usize].clone()).collect();
    println!("creates in window {}, sampled {}", c.len(), pick.len());
    let rows = par_map(&pick, |(bt, sig)| {
        let mut row = format!("{sig}\t{bt}");
        let Some(t) = tx(&u, sig) else { return format!("{row}\tTXFAIL") };
        let d = intel::decode::decode(&t, &pr);
        let Some(cr) = d.creates.first() else { return format!("{row}\tNOCREATE") };
        let (creator, mint) = (b58_encode(&cr.creator), b58_encode(&cr.mint));
        // creator history before the CREATE (up to 3 pages)
        let mut prior: Vec<Sig> = Vec::new();
        let mut before = sig.clone();
        for _ in 0..3 {
            let Some(p) = sigs(&u, &creator, Some(&before), 1000) else { break };
            let full = p.len() == 1000;
            if let Some(l) = p.last() {
                before = l.sig.clone();
            }
            prior.extend(p);
            if !full {
                break;
            }
        }
        let capped = prior.len() >= 3000;
        let prior_creates = prior.iter().filter(|s| idx.contains_key(&s.sig)).count();
        let later = sigs(&u, &creator, None, 1000).unwrap_or_default();
        let later_creates = later.iter().filter(|s| s.bt > *bt && idx.contains_key(&s.sig)).count();
        let _ = write!(row, "\t{creator}\t{mint}\t{}\t{}\t{prior_creates}\t{later_creates}", prior.len(), capped as u8);
        // SOL the creator held right before the CREATE (pre-balance in the create tx)
        let pre_sol = t.keys.iter().position(|k| *k == cr.creator).and_then(|i| t.pre.get(i).copied()).unwrap_or(0);
        // last incoming SOL transfer (≥ 0.01 SOL) before the CREATE, newest 10 txs
        let mut last_in = "-\t0\t0\t0".to_string();
        'li: for s in prior.iter().filter(|s| !s.failed).take(10) {
            let Some(lt) = tx(&u, &s.sig) else { continue };
            if !lt.success {
                continue;
            }
            if let Some(x) = intel::decode::decode(&lt, &pr).transfers.iter().find(|x| x.kind == intel::decode::XferKind::Transfer && x.to == cr.creator && x.from != cr.creator && x.lamports >= 10_000_000) {
                let fresh = lt.keys.iter().position(|k| *k == x.to).is_some_and(|i| lt.pre.get(i) == Some(&0));
                last_in = format!("{}\t{}\t{}\t{}", b58_encode(&x.from), x.lamports, s.bt, fresh as u8);
                break 'li;
            }
        }
        let extra = format!("\tX\t{pre_sol}\t{last_in}");
        // first material SOL funding of the creator (oldest first, 12 txs)
        if !capped {
            for s in prior.iter().rev().filter(|s| !s.failed).take(12) {
                let Some(ft) = tx(&u, &s.sig) else { continue };
                if let Some((f, _, l)) = intel::funder::first_fundings(&ft, &pr).into_iter().find(|(f, to, l)| *to == creator && *l >= MIN_FUND && *f != creator) {
                    return format!("{row}\t{f}\t{}\t{}\t{l}{extra}", s.sig, s.bt);
                }
            }
        }
        format!("{row}\tNOFUNDER\t-\t-\t-{extra}")
    }, "sample");
    let mut out = String::new();
    for r in &rows {
        out.push_str(r);
        out.push('\n');
    }
    std::fs::write(format!("{DIR}/creators.tsv"), out).unwrap();
    println!("sample done: calls {} errs {}", CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed));
}

#[allow(dead_code)]
struct FunderOut {
    funder: String,
    status: &'static str,
    txs_seen: usize,
    rows: Vec<String>,
}

fn funders(max_pages: usize) {
    let (u, pr, idx) = (url(), programs(), load_index());
    let t0 = Instant::now();
    let txt = std::fs::read_to_string(format!("{DIR}/creators.tsv")).unwrap();
    let mut by_f: HashMap<String, Vec<(i64, String)>> = HashMap::new(); // funder → (fund time, sample creator)
    let (mut n_rows, mut n_fund) = (0, 0);
    for l in txt.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        n_rows += 1;
        if f.len() >= 13 {
            n_fund += 1;
            by_f.entry(f[9].to_string()).or_default().push((f[11].parse().unwrap_or(0), f[2].to_string()));
        }
    }
    let list: Vec<(String, Vec<(i64, String)>)> = by_f.into_iter().collect();
    println!("creators {n_rows}, with funder {n_fund}, distinct funders {}", list.len());
    let res = par_map(&list, |(f, fs)| {
        let tmin = fs.iter().map(|x| x.0).min().unwrap() - 48 * H;
        let tmax = fs.iter().map(|x| x.0).max().unwrap() + 48 * H;
        let sample_c: HashSet<&str> = fs.iter().map(|x| x.1.as_str()).collect();
        let mut win: Vec<Sig> = Vec::new();
        let (mut before, mut seen, mut reached) = (None::<String>, 0usize, false);
        for _ in 0..max_pages {
            let Some(p) = sigs(&u, f, before.as_deref(), 1000) else { break };
            seen += p.len();
            let full = p.len() == 1000;
            before = p.last().map(|s| s.sig.clone());
            let last_bt = p.last().map_or(0, |s| s.bt);
            win.extend(p.into_iter().filter(|s| !s.failed && s.bt >= tmin && s.bt <= tmax));
            if !full || last_bt < tmin {
                reached = true;
                break;
            }
        }
        let mut o = FunderOut { funder: f.clone(), status: "ok", txs_seen: seen, rows: vec![] };
        if !reached {
            o.status = "busy_pages";
            return o;
        }
        if win.len() > 400 {
            o.status = "busy_window";
            return o;
        }
        let mut seen_b: HashSet<String> = HashSet::new();
        for s in win.iter().rev() {
            let Some(t) = tx(&u, &s.sig) else { continue };
            for (from, b, l) in intel::funder::first_fundings(&t, &pr) {
                if from != *f || l < MIN_FUND || b == *f || !seen_b.insert(b.clone()) {
                    continue;
                }
                let bs = sigs(&u, &b, None, 1000).unwrap_or_default();
                let censored = bs.len() == 1000 && bs.last().is_some_and(|x| x.bt > s.bt);
                let mut delay: Option<i64> = None;
                let mut cands: Vec<&Sig> = bs.iter().filter(|x| x.bt >= s.bt && x.bt <= s.bt + 48 * H && idx.contains_key(&x.sig)).collect();
                cands.sort_by_key(|x| x.bt);
                for c in cands.iter().take(3) {
                    if let Some(ct) = tx(&u, &c.sig) {
                        if !intel::funder::creates_by(&ct, &pr, &b).is_empty() {
                            delay = Some(c.bt - s.bt);
                            break;
                        }
                    }
                }
                let y24 = delay.is_some_and(|d| d <= 24 * H);
                let y48 = delay.is_some();
                o.rows.push(format!("{f}\t{b}\t{}\t{}\t{l}\t{}\t{}\t{}\t{}\t{}\t{}", s.sig, s.bt, y24 as u8, y48 as u8, delay.map_or("-".into(), |d| d.to_string()), bs.len(), censored as u8, sample_c.contains(b.as_str()) as u8));
            }
        }
        o
    }, "funders");
    let mut tsv = String::new();
    let mut st: HashMap<&str, usize> = HashMap::new();
    for r in &res {
        *st.entry(r.status).or_default() += 1;
        for x in &r.rows {
            tsv.push_str(x);
            tsv.push('\n');
        }
    }
    std::fs::write(format!("{DIR}/funded.tsv"), &tsv).unwrap();
    report(&res, n_rows, n_fund, &st, max_pages, t0.elapsed().as_secs_f64());
}

fn ci(k: usize, n: usize) -> String {
    let (a, b) = intel::stats::wilson(k as f64, n as f64, intel::stats::Z95);
    format!("{k}/{n} = {:.3} [{a:.3}, {b:.3}]", if n == 0 { 0.0 } else { k as f64 / n as f64 })
}

fn report(res: &[FunderOut], n_rows: usize, n_fund: usize, st: &HashMap<&str, usize>, max_pages: usize, secs: f64) {
    // as-of signal: for each funded wallet B (not a sampled creator), how many earlier recipients of the same funder
    // had already created a coin BEFORE B was funded
    struct R {
        bt: i64,
        y24: bool,
        y48: bool,
        delay: Option<i64>,
        sample: bool,
        censored: bool,
    }
    let (mut base24, mut base48, mut n_base) = (0, 0, 0);
    let mut by_prior: [(usize, usize, usize); 3] = [(0, 0, 0); 3]; // prior positives 0 / 1 / ≥2 → (n, y24, y48)
    let (mut f_ok, mut f_pos2, mut f_pos1) = (0, 0, 0);
    let mut fan = Vec::new();
    for r in res.iter().filter(|r| r.status == "ok") {
        f_ok += 1;
        let mut v: Vec<R> = r.rows.iter().map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            R { bt: f[3].parse().unwrap_or(0), y24: f[5] == "1", y48: f[6] == "1", delay: f[7].parse().ok(), sample: f[10] == "1", censored: f[9] == "1" }
        }).collect();
        v.sort_by_key(|x| x.bt);
        fan.push(v.len() as f64);
        let pos = v.iter().filter(|x| x.y48).count();
        f_pos1 += (pos >= 1) as usize;
        f_pos2 += (pos >= 2) as usize;
        for (i, b) in v.iter().enumerate() {
            if b.sample || b.censored {
                continue;
            }
            n_base += 1;
            base24 += b.y24 as usize;
            base48 += b.y48 as usize;
            let prior = v[..i].iter().filter(|x| x.delay.is_some_and(|d| x.bt + d < b.bt)).count().min(2);
            let e = &mut by_prior[prior];
            e.0 += 1;
            e.1 += b.y24 as usize;
            e.2 += b.y48 as usize;
        }
    }
    let q = |p: f64| intel::stats::quantile(&fan, p).map_or("n/a".into(), |x| format!("{x:.0}"));
    let mut r = String::new();
    let _ = writeln!(r, "# Creator-first dataset (PAST real data, Alchemy RPC)\n");
    let _ = writeln!(r, "CREATE index = signatures touching the Pump.fun mint-authority PDA `{MINT_AUTH}` (every create / create_v2). A funded wallet \"created a coin\" only if a decoded CreateEvent names it as creator (verified per tx).\n");
    let _ = writeln!(r, "Run: {n_rows} sampled creates, {n_fund} with a first material funder (≥ 0.05 SOL, System first-funding of a fresh wallet). Funders: {} distinct, status {:?}. RPC calls {}, errors {}, {secs:.0} s. Funder page cap {max_pages} × 1000 txs.\n", res.len(), st, CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed));
    let _ = writeln!(r, "## Funders (status ok: {f_ok})\n\n- funders whose fresh recipients created ≥ 1 coin within 48 h: {}\n- funders with ≥ 2 creator recipients (positives, \"creator-funders\"): {}\n- fresh recipients per funder in ±48 h window p50 / p90 / max: {} / {} / {}\n", ci(f_pos1, f_ok), ci(f_pos2, f_ok), q(0.5), q(0.9), q(1.0));
    let _ = writeln!(r, "## Label rates for funded wallets (sampled creators excluded; censored excluded)\n\n- all: creates within 24 h {}, within 48 h {}\n", ci(base24, n_base), ci(base48, n_base));
    let _ = writeln!(r, "| earlier recipients of the same funder that had already created (as-of) | n | creates ≤ 24 h | creates ≤ 48 h |\n|---|---|---|---|");
    for (k, name) in ["0", "1", "≥ 2"].iter().enumerate() {
        let e = by_prior[k];
        let _ = writeln!(r, "| {name} | {} | {} | {} |", e.0, ci(e.1, e.0), ci(e.2, e.0));
    }
    let _ = writeln!(r, "\nLimits: busy funders (page cap hit or > 400 txs in window) are skipped (CEX/hub-like); a recipient with 1,000 newer txs than its funding is censored; only System first-fundings count (relays through other programs are missed).");
    std::fs::write("reports/intel/creators/creator_first.md", &r).unwrap();
    println!("{r}");
}

// ============ on-chain first: every SOL funding A → fresh B in sampled blocks, then follow B ============

const ODIR: &str = "data/intel/onchain";

fn get_block(u: &str, slot: u64) -> Option<Json> {
    let p = format!(r#"[{slot},{{"encoding":"json","maxSupportedTransactionVersion":1,"transactionDetails":"full","rewards":false,"commitment":"confirmed"}}]"#);
    call_opt(u, "getBlock", &p, false)
}

/// n blocks spread evenly over [now-from_h, now-to_h]; System Transfer ≥ 0.05 SOL to a wallet whose pre-balance was 0
fn blocks(n: usize, from_h: i64, to_h: i64) {
    let (u, pr) = (url(), programs());
    let _ = std::fs::create_dir_all(ODIR);
    let _ = std::fs::create_dir_all("reports/intel/onchain");
    let t0 = Instant::now();
    let cur = call(&u, "getSlot", r#"[{"commitment":"confirmed"}]"#).and_then(|j| j.u64()).expect("getSlot");
    // slot rate measured from block times 100k slots apart
    let bt = |s: u64| call(&u, "getBlockTime", &format!("[{s}]")).and_then(|j| j.i64());
    let (b1, b0) = (bt(cur - 1000).unwrap_or(0), bt(cur - 101_000).unwrap_or(0));
    let sps = 100_000.0 / (b1 - b0).max(1) as f64;
    let s_from = cur - (from_h as f64 * 3600.0 * sps) as u64;
    let s_to = cur - (to_h as f64 * 3600.0 * sps) as u64;
    let step = ((s_to - s_from) / n.max(1) as u64).max(1);
    let slots: Vec<u64> = (0..n as u64).map(|i| s_from + i * step).collect();
    println!("slot now {cur}, {sps:.3} slots/s, blocks {n} from slot {s_from} to {s_to}");
    let res = par_map(&slots, |&s0| {
        for s in s0..s0 + 5 {
            let Some(b) = get_block(&u, s) else { continue };
            let btime = b.get("blockTime").and_then(|x| x.i64()).unwrap_or(0);
            let txs = b.get("transactions").and_then(|t| t.arr()).unwrap_or(&[]);
            let mut rows = Vec::new();
            for t in txs {
                let (Some(tr), Some(me)) = (t.get("transaction"), t.get("meta")) else { continue };
                let j = Json::Obj(vec![("slot".into(), Json::Num(s.to_string())), ("blockTime".into(), Json::Num(btime.to_string())), ("transaction".into(), tr.clone()), ("meta".into(), me.clone())]);
                let Ok(v) = TxView::from_rpc_json(&j) else { continue };
                if !v.success {
                    continue;
                }
                let d = intel::decode::decode(&v, &pr);
                for x in d.transfers.iter().filter(|x| x.kind == intel::decode::XferKind::Transfer && x.lamports >= MIN_FUND && x.from != x.to) {
                    let Some(i) = v.keys.iter().position(|k| *k == x.to) else { continue };
                    if v.pre.get(i) == Some(&0) && v.post.get(i).is_some_and(|&p| p > 0) {
                        rows.push(format!("{}\t{}\t{}\t{}\t{s}\t{btime}", b58_encode(&x.from), b58_encode(&x.to), x.lamports, b58_encode(&v.sig)));
                    }
                }
            }
            return (txs.len(), rows);
        }
        (0, vec![])
    }, "blocks");
    let mut out = String::new();
    let (mut ntx, mut nb) = (0, 0);
    for (k, rows) in &res {
        ntx += k;
        nb += (*k > 0) as usize;
        for r in rows {
            out.push_str(r);
            out.push('\n');
        }
    }
    let nf = out.lines().count();
    std::fs::write(format!("{ODIR}/fundings.tsv"), &out).unwrap();
    println!("blocks read {nb}/{n}, txs {ntx}, fresh fundings >= 0.05 SOL {nf}, calls {} errs {}, {:.0}s", CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
}

/// follow each funded wallet B forward: did B create a Pump.fun coin within 10 min / 1 h / 24 h / 48 h?
fn follow(max_pages: usize) {
    let (u, pr, idx) = (url(), programs(), load_index());
    let t0 = Instant::now();
    let txt = std::fs::read_to_string(format!("{ODIR}/fundings.tsv")).expect("run `cdata blocks` first");
    let mut seen = HashSet::new();
    let items: Vec<(String, String, u64, i64)> = txt
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 6 && seen.insert(f[1].to_string())).then(|| (f[0].to_string(), f[1].to_string(), f[2].parse().unwrap_or(0), f[5].parse().unwrap_or(0)))
        })
        .collect();
    let idx_min = idx.values().copied().min().unwrap_or(0);
    println!("fundings {}, distinct B {}, index covers from {} h ago", txt.lines().count(), items.len(), (now_s() - idx_min) / H);
    let res = par_map(&items, |(_a, b, _l, ft)| {
        // B's txs (newest first); page back until we pass the funding time
        let mut all: Vec<Sig> = Vec::new();
        let mut before: Option<String> = None;
        let mut censored = true;
        for _ in 0..max_pages {
            let Some(p) = sigs(&u, b, before.as_deref(), 1000) else {
                return (usize::MAX, true, 0, None); // RPC error, not censoring
            };
            let full = p.len() == 1000;
            before = p.last().map(|s| s.sig.clone());
            let past = p.last().is_some_and(|s| s.bt <= *ft);
            all.extend(p);
            if !full || past {
                censored = false;
                break;
            }
        }
        let win: Vec<&Sig> = all.iter().filter(|s| s.bt >= *ft && s.bt <= ft + 48 * H && !s.failed).collect();
        let mut cands: Vec<&Sig> = win.iter().copied().filter(|s| idx.contains_key(&s.sig)).collect();
        cands.sort_by_key(|s| s.bt);
        let mut hit: Option<(i64, String)> = None;
        for c in cands.iter().take(3) {
            if let Some(t) = tx(&u, &c.sig) {
                if let Some(m) = intel::funder::creates_by(&t, &pr, b).first() {
                    hit = Some((c.bt - ft, m.clone()));
                    break;
                }
            }
        }
        (win.len(), censored, cands.len(), hit)
    }, "follow");
    let mut tsv = String::new();
    let wins = [(600, "<= 10 min"), (3600, "<= 1 h"), (24 * H, "<= 24 h"), (48 * H, "<= 48 h")];
    let mut cnt = [0usize; 4];
    let (mut n_ok, mut n_cens, mut n_err) = (0, 0, 0);
    let mut by_a: HashMap<&str, (usize, usize)> = HashMap::new();
    let mut delays = Vec::new();
    for ((a, b, l, ft), (nw, cens, nc, hit)) in items.iter().zip(&res) {
        let _ = writeln!(tsv, "{a}\t{b}\t{l}\t{ft}\t{nw}\t{}\t{nc}\t{}\t{}", *cens as u8, hit.as_ref().map_or("-".into(), |h| h.0.to_string()), hit.as_ref().map_or("-", |h| h.1.as_str()));
        if *nw == usize::MAX {
            n_err += 1;
            continue;
        }
        if *cens {
            n_cens += 1;
            continue;
        }
        n_ok += 1;
        let e = by_a.entry(a.as_str()).or_default();
        e.0 += 1;
        if let Some((d, _)) = hit {
            e.1 += 1;
            delays.push(*d as f64);
            for (k, (w, _)) in wins.iter().enumerate() {
                cnt[k] += (*d <= *w) as usize;
            }
        }
    }
    std::fs::write(format!("{ODIR}/follow.tsv"), &tsv).unwrap();
    let a_multi = by_a.values().filter(|x| x.0 >= 2).count();
    let a_pos1 = by_a.values().filter(|x| x.1 >= 1).count();
    let a_pos2 = by_a.values().filter(|x| x.1 >= 2).count();
    let qd = |p: f64| intel::stats::quantile(&delays, p).map_or("n/a".into(), |x| format!("{x:.0} s"));
    let mut r = String::new();
    let _ = writeln!(r, "# On-chain first: SOL funding A -> fresh B, then follow B (PAST real data, Alchemy RPC)\n");
    let _ = writeln!(r, "Start = System Transfer >= 0.05 SOL to a wallet with pre-balance 0, taken from full blocks (`getBlock`), not from Pump.fun. Pump.fun is used only at the end: B's txs after funding are matched to the CREATE index (mint-authority PDA) and confirmed by decoding the CreateEvent (creator = B).\n");
    let _ = writeln!(r, "Distinct funded wallets B: {} (followed {n_ok}, censored {n_cens} = more than {max_pages}x1000 txs after funding, RPC error {n_err}). Funders A: {} ({a_multi} funded >= 2 B). RPC calls {}, errors {}, {:.0} s.\n", items.len(), by_a.len(), CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
    let _ = writeln!(r, "| B created a Pump.fun coin | B |\n|---|---|");
    for (k, (_, name)) in wins.iter().enumerate() {
        let _ = writeln!(r, "| {name} after funding | {} |", ci(cnt[k], n_ok));
    }
    let _ = writeln!(r, "\nDelay funding -> CREATE p10 / p50 / p90: {} / {} / {} (n {}).\n", qd(0.1), qd(0.5), qd(0.9), delays.len());
    let _ = writeln!(r, "Funders A with >= 1 creator B: {a_pos1}; with >= 2 creator B: {a_pos2}.");
    std::fs::write("reports/intel/onchain/fund_follow.md", &r).unwrap();
    println!("{r}");
}

// ============ expand: suspicious funding A → B, then EVERY recipient of A (new or old) → coins → rug analysis ============

/// decoded CREATE in `t` whose creator is `who`: (mint, bonding curve)
fn create_of(t: &TxView, pr: &Programs, who: &str) -> Option<(String, String)> {
    if !t.success {
        return None;
    }
    intel::decode::decode(t, pr).creates.iter().find(|c| b58_encode(&c.creator) == who).map(|c| (b58_encode(&c.mint), b58_encode(&c.bonding_curve)))
}

fn expand(min_sol: f64, max_sol: f64, max_pages: usize, max_recips: usize) {
    let (u, pr, idx) = (url(), programs(), load_index());
    let t0 = Instant::now();
    let txt = std::fs::read_to_string(format!("{ODIR}/fundings.tsv")).expect("run `cdata blocks` first");
    let min_l = (min_sol * 1e9) as u64;
    let max_l_cap = (max_sol * 1e9) as u64;
    let mut by_a: HashMap<String, Vec<(i64, u64)>> = HashMap::new();
    for l in txt.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 6 {
            let lam: u64 = f[2].parse().unwrap_or(0);
            if lam >= min_l && lam <= max_l_cap {
                by_a.entry(f[0].to_string()).or_default().push((f[5].parse().unwrap_or(0), lam));
            }
        }
    }
    let mut list: Vec<(String, Vec<(i64, u64)>)> = by_a.into_iter().collect();
    // largest suspicious funding first, so partial results cover the most suspicious A
    list.sort_by_key(|(_, fs)| std::cmp::Reverse(fs.iter().map(|x| x.1).max().unwrap_or(0)));
    println!("suspicious fundings {min_sol}..{max_sol} SOL to fresh wallets: funders A {}", list.len());
    // v2 (clean run): own partial file; resume = skip A whose last row is a final clean status (DQ9);
    // `incomplete` A are retried. The old expand_partial.tsv (no error tracking) is kept untouched.
    let part = format!("{ODIR}/expand2_partial.tsv");
    let mut done: HashMap<String, String> = HashMap::new();
    for l in std::fs::read_to_string(&part).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() >= 13 {
            done.insert(f[0].to_string(), f[12].to_string());
        }
    }
    let n_all = list.len();
    let n_retry = done.values().filter(|s| s.as_str() == "incomplete").count();
    list.retain(|(a, _)| !done.get(a).is_some_and(|s| s != "incomplete"));
    println!("resume: already final {}, incomplete to retry {n_retry}, to do now {}", n_all - list.len(), list.len());
    let sink = Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&part).unwrap());
    let work_one =|(a, fs): &(String, Vec<(i64, u64)>)| -> Vec<String> {
        let tmin = fs.iter().map(|x| x.0).min().unwrap() - 48 * H;
        let tmax = fs.iter().map(|x| x.0).max().unwrap() + 48 * H;
        let max_l = fs.iter().map(|x| x.1).max().unwrap();
        let mut win: Vec<Sig> = Vec::new();
        let (mut before, mut reached) = (None::<String>, false);
        for _ in 0..max_pages {
            let Some(p) = sigs(&u, a, before.as_deref(), 1000) else { return vec![format!("{a}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t{max_l}\trpc_error")] };
            let full = p.len() == 1000;
            before = p.last().map(|s| s.sig.clone());
            let last_bt = p.last().map_or(0, |s| s.bt);
            win.extend(p.into_iter().filter(|s| !s.failed && s.bt >= tmin && s.bt <= tmax));
            if !full || last_bt < tmin {
                reached = true;
                break;
            }
        }
        if !reached || win.len() > 300 {
            return vec![format!("{a}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t{max_l}\tbusy")];
        }
        // every SOL transfer A → R in the window (fresh or old R)
        let mut recips: Vec<(String, i64, u64, bool)> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for s in win.iter().rev() {
            let Some(t) = tx(&u, &s.sig) else { continue };
            if !t.success {
                continue;
            }
            let d = intel::decode::decode(&t, &pr);
            for x in d.transfers.iter().filter(|x| x.kind == intel::decode::XferKind::Transfer && x.lamports >= MIN_FUND) {
                let (from, to) = (b58_encode(&x.from), b58_encode(&x.to));
                if from != *a || to == *a || !seen.insert(to.clone()) {
                    continue;
                }
                let fresh = t.keys.iter().position(|k| *k == x.to).is_some_and(|i| t.pre.get(i) == Some(&0));
                recips.push((to, s.bt, x.lamports, fresh));
            }
        }
        let mut rows = Vec::new();
        for (r, rt, lam, fresh) in recips.iter().take(max_recips) {
            let mut all: Vec<Sig> = Vec::new();
            let mut before: Option<String> = None;
            for _ in 0..2 {
                let Some(p) = sigs(&u, r, before.as_deref(), 1000) else { break };
                let full = p.len() == 1000;
                before = p.last().map(|s| s.sig.clone());
                let past = p.last().is_some_and(|s| s.bt <= *rt);
                all.extend(p);
                if !full || past {
                    break;
                }
            }
            let mut cands: Vec<&Sig> = all.iter().filter(|s| !s.failed && s.bt >= *rt && s.bt <= rt + 48 * H && idx.contains_key(&s.sig)).collect();
            cands.sort_by_key(|s| s.bt);
            let mut hit = "0\t-\t-\t-\t-\t-".to_string();
            for c in cands.iter().take(3) {
                if let Some(t) = tx(&u, &c.sig) {
                    if let Some((m, bc)) = create_of(&t, &pr, r) {
                        hit = format!("1\t{}\t{m}\t{bc}\t{}\t{}", c.bt - rt, c.sig, c.bt);
                        break;
                    }
                }
            }
            rows.push(format!("{a}\t{r}\t{}\t{lam}\t{rt}\t{hit}\t{max_l}\tok", *fresh as u8));
        }
        if rows.is_empty() {
            rows.push(format!("{a}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t{max_l}\tno_recips"));
        }
        rows
    };
    let work = |x: &(String, Vec<(i64, u64)>)| -> Vec<String> {
        let rows = work_one(x);
        // DQ2: any unrecovered request for this A → INCOMPLETE, never ok / NONE (col 14 = failed requests)
        let fails = item_fails();
        rows.into_iter().map(|r| {
            let mut f: Vec<String> = r.split('\t').map(String::from).collect();
            if fails > 0 {
                f[12] = "incomplete".into();
            }
            f.push(fails.to_string());
            f.join("\t")
        }).collect()
    };
    let res = par_map(&list, |x| {
        let r = work(x);
        use std::io::Write as _;
        let mut w = sink.lock().unwrap();
        for l in &r {
            let _ = w.write_all(format!("{l}\n").as_bytes());
        }
        let _ = w.flush();
        r
    }, "expand");
    drop(res);
    // final file = last written block of rows per A (rows of one A are written together under the lock)
    let (blocks, dups) = last_blocks(&std::fs::read_to_string(&part).unwrap_or_default());
    let mut out = String::new();
    let mut st: HashMap<String, usize> = HashMap::new();
    for (_, rows) in &blocks {
        *st.entry(rows[0].split('\t').nth(12).unwrap_or("?").to_string()).or_default() += 1;
        for r in rows {
            out.push_str(r);
            out.push('\n');
        }
    }
    std::fs::write(format!("{ODIR}/expand2.tsv"), &out).unwrap();
    let mut sv: Vec<_> = st.into_iter().collect();
    sv.sort();
    println!("expand done: A total {} status {:?}; duplicate (A,R) rows {dups}; this run: calls {} retried {} unrecovered {} txfail {}, final gap {} ms, {:.0}s", blocks.len(), sv, CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), UNREC.load(Ordering::Relaxed), TXFAIL.load(Ordering::Relaxed), GAP_US.load(Ordering::Relaxed) / 1000, t0.elapsed().as_secs_f64());
}

/// rows grouped per A (col 0), keeping only the last contiguous block of each A; also counts duplicate (A, R) rows
/// inside the kept blocks (DQ5, must be 0)
fn last_blocks(txt: &str) -> (Vec<(String, Vec<String>)>, usize) {
    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    let mut prev = String::new();
    for l in txt.lines().filter(|l| !l.is_empty()) {
        let a = l.split('\t').next().unwrap_or("").to_string();
        if a != prev {
            if !map.contains_key(&a) {
                order.push(a.clone());
            }
            map.insert(a.clone(), Vec::new());
            prev = a.clone();
        }
        map.get_mut(&a).unwrap().push(l.to_string());
    }
    let mut dups = 0;
    let out: Vec<(String, Vec<String>)> = order.into_iter().map(|a| {
        let rows = map.remove(&a).unwrap();
        let mut seen = HashSet::new();
        for r in &rows {
            let rr = r.split('\t').nth(1).unwrap_or("-");
            if rr != "-" && !seen.insert(rr.to_string()) {
                dups += 1;
            }
        }
        (a, rows)
    }).collect();
    (out, dups)
}

/// per coin created by a recipient: trades on the bonding curve in the first 48 h → rug-like or not
/// paged signatures of `addr` inside [t0, t1], oldest first; None = RPC failure (item → INCOMPLETE)
fn sigs_window(u: &str, addr: &str, t0: i64, t1: i64, max_pages: usize) -> Option<(Vec<Sig>, bool)> {
    let mut all: Vec<Sig> = Vec::new();
    let mut before: Option<String> = None;
    let mut complete = false;
    for _ in 0..max_pages {
        let p = sigs(u, addr, before.as_deref(), 1000)?;
        let full = p.len() == 1000;
        before = p.last().map(|s| s.sig.clone());
        let past = p.last().is_some_and(|s| s.bt < t0);
        all.extend(p);
        if !full || past {
            complete = true;
            break;
        }
    }
    let mut s: Vec<Sig> = all.into_iter().filter(|x| !x.failed && x.bt >= t0 && x.bt <= t1).collect();
    s.sort_by_key(|x| x.bt);
    Some((s, complete))
}

/// first 100 + evenly spaced rest + last, if more than max_tx
fn thin(s: &[Sig], max_tx: usize) -> Vec<&Sig> {
    if s.len() <= max_tx || max_tx < 120 {
        return s.iter().collect();
    }
    let mut v: Vec<&Sig> = s[..100].iter().collect();
    let k = max_tx - 101;
    let step = (s.len() - 101) as f64 / k as f64;
    v.extend((0..k).map(|i| &s[100 + (i as f64 * step) as usize]));
    v.push(s.last().unwrap());
    v
}

/// 09 §5.3 coin outcome labels: entry delay d > 0, multiples from the entry price, curve + PumpSwap after graduation
/// (pool from the migrate tx; DQ11 continuity check), split labels (DEV_SELF_DUMP vs RUG_LIKE), one primary label.
/// Input: expand-format rows (col 5 = 1, 7 mint, 8 curve, 1 creator, 10 create time). Output ODIR/<tag>.tsv + report.
/// owner 30 Nov: coins seen live have only mint + create sig → 1 getTransaction each gives bonding curve, dev and
/// block time, written in the 13-column layout `coins2` reads (f0 funder, f1 dev, f5 "1", f7 mint, f8 curve, f10 time).
fn fromsig(input: String, output: String) {
    let pr = programs();
    let txt = std::fs::read_to_string(&input).expect("input file");
    let list: Vec<(String, String, String)> = txt.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        (f.len() >= 3 && f[2].len() > 40).then(|| (f[0].to_string(), f[1].to_string(), f[2].to_string()))
    }).collect();
    println!("fromsig: {} create sigs", list.len());
    let res = par_map(&list, |(funder, mint, sig)| {
        let t = tx("", sig)?;
        let bt = t.block_time?;
        let d = intel::decode::decode(&t, &pr);
        let c = d.creates.iter().find(|c| b58_encode(&c.mint) == *mint)?;
        let dev = b58_encode(&c.user);
        Some(format!("{funder}\t{dev}\t-\t-\ttrue\t1\t-\t{mint}\t{}\t{dev}\t{bt}\t-\t-", b58_encode(&c.bonding_curve)))
    }, "fromsig");
    let ok: Vec<String> = res.into_iter().flatten().collect();
    println!("fromsig: {} resolved", ok.len());
    std::fs::write(&output, ok.join("\n") + "\n").unwrap();
}

fn coins2(max_tx: usize, input: String, tag: String) {
    let (u, pr) = (url(), programs());
    let t0 = Instant::now();
    let txt = std::fs::read_to_string(&input).expect("input file");
    let mut seen = HashSet::new();
    let list: Vec<(String, String, String, i64, String)> = txt.lines().map(|l| l.split('\t').map(String::from).collect::<Vec<_>>()).filter(|f| f.len() >= 13 && f[5] == "1" && seen.insert(f[7].clone())).map(|f| (f[7].clone(), f[8].clone(), f[1].clone(), f[10].parse().unwrap_or(0), f[0].clone())).collect();
    println!("coins2: {} coins from {input}", list.len());
    const DS: [i64; 5] = [1, 3, 5, 10, 30];
    const D_MAIN: usize = 1; // index of d = 3 s
    let now = now_s();
    // owner 30 Nov "intip": tag starting with "peek" = window create..now (coin younger than 48 h), NOT a final label,
    // never used for training (label_ok stays for the 48 h run)
    let peek = tag.starts_with("peek");
    let res = par_map(&list, |(mint, bc, dev, ct, funder)| {
        let head = format!("{mint}\t{funder}\t{dev}\t{ct}");
        if ct + 48 * H > now && !peek {
            return format!("{head}\tCENSORED\twindow open");
        }
        let t_end = if peek { now.min(ct + 48 * H) } else { ct + 48 * H };
        let Some((cs, c_complete)) = sigs_window(&u, bc, *ct, t_end, 10) else { return format!("{head}\tUNKNOWN\tcurve sigs failed") };
        // (t, price lamports/base unit, liquidity SOL, user is dev, is_buy, base amount, venue amm)
        let mut pts: Vec<(i64, f64, f64, bool, bool, u64, bool)> = Vec::new();
        let mut pool: Option<String> = None;
        let mut t_grad: Option<i64> = None;
        for x in thin(&cs, max_tx) {
            let Some(t) = tx(&u, &x.sig) else { continue };
            let d = intel::decode::decode(&t, &pr);
            if let Some(m) = d.migrations.iter().find(|m| b58_encode(&m.mint) == *mint) {
                t_grad.get_or_insert(x.bt);
                pool = pool.or(m.pool.map(|p| b58_encode(&p)));
            }
            for tr in d.trades.iter().filter(|tr| tr.venue == intel::decode::Venue::Curve && tr.mint.map(|m| b58_encode(&m)).as_deref() == Some(mint) && tr.price_den > 0) {
                pts.push((x.bt, tr.price_num as f64 / tr.price_den as f64, tr.liq_lamports as f64 / 1e9, b58_encode(&tr.user) == *dev, tr.is_buy, tr.base_amount, false));
            }
        }
        let n_curve = cs.len();
        // PumpSwap after graduation
        let mut n_pool = 0usize;
        let mut cont = "-".to_string();
        let mut censored_amm = false;
        if let Some(tg) = t_grad {
            match &pool {
                None => censored_amm = true,
                Some(p) => match sigs_window(&u, p, tg, t_end, 10) {
                    None => censored_amm = true,
                    Some((ps, _)) => {
                        n_pool = ps.len();
                        let last_curve = pts.iter().rev().find(|p| !p.6).map(|p| p.1);
                        let mut first_pool: Option<f64> = None;
                        for x in thin(&ps, max_tx) {
                            let Some(t) = tx(&u, &x.sig) else { continue };
                            for tr in intel::decode::decode(&t, &pr).trades.iter().filter(|tr| tr.venue == intel::decode::Venue::Amm && tr.mint.map(|m| b58_encode(&m)).as_deref() == Some(mint) && tr.price_den > 0) {
                                let pr_ = tr.price_num as f64 / tr.price_den as f64;
                                first_pool.get_or_insert(pr_);
                                pts.push((x.bt, pr_, tr.liq_lamports as f64 / 1e9, b58_encode(&tr.user) == *dev, tr.is_buy, tr.base_amount, true));
                            }
                        }
                        // DQ11: last curve price vs first pool price within 5 %
                        match (last_curve, first_pool) {
                            (Some(a), Some(b)) if a > 0.0 => {
                                let gap = (b / a - 1.0).abs();
                                cont = format!("{gap:.3}");
                                if gap > 0.05 {
                                    censored_amm = true;
                                }
                            }
                            _ => censored_amm = true,
                        }
                    }
                },
            }
        }
        if item_fails() > 0 {
            return format!("{head}\tUNKNOWN\t{} failed requests", item_fails());
        }
        pts.sort_by_key(|a| a.0);
        // multiples after the graduation are only used when the pool price is continuous (DQ11)
        let use_pts: Vec<&(i64, f64, f64, bool, bool, u64, bool)> = pts.iter().filter(|p| !(p.6 && censored_amm)).collect();
        if use_pts.is_empty() {
            return format!("{head}\tQUIET\tno trades\t{n_curve}\t{n_pool}");
        }
        let n_trades = n_curve + n_pool;
        let others = use_pts.iter().filter(|p| !p.3).count();
        let dev_buy: u64 = use_pts.iter().filter(|p| p.3 && p.4).map(|p| p.5).sum();
        let dev_sell: u64 = use_pts.iter().filter(|p| p.3 && !p.4).map(|p| p.5).sum();
        let t_dev_sell = use_pts.iter().find(|p| p.3 && !p.4).map(|p| p.0 - ct);
        let max_liq = use_pts.iter().map(|p| p.2).fold(0.0, f64::max);
        let fin = use_pts.last().unwrap();
        // per entry delay: entry = first trade at or after ct + d; peak / final from entry price
        let mut px = Vec::new();
        for d in DS {
            match use_pts.iter().position(|p| p.0 >= ct + d) {
                None => px.push((f64::NAN, f64::NAN, 0i64)),
                Some(i) => {
                    let e = use_pts[i].1;
                    let (mut pk, mut tpk) = (e, use_pts[i].0);
                    for p in &use_pts[i..] {
                        if p.1 > pk {
                            pk = p.1;
                            tpk = p.0;
                        }
                    }
                    px.push((pk / e, fin.1 / e, tpk - ct));
                }
            }
        }
        let (peak_x, fin_x, t_peak) = px[D_MAIN];
        // fast crash within 5 min after the peak
        let i_pk = use_pts.iter().position(|p| p.0 - ct == t_peak).unwrap_or(0);
        let pk_p = use_pts[i_pk].1;
        let crash = use_pts[i_pk..].iter().filter(|p| p.0 <= use_pts[i_pk].0 + 300).map(|p| 1.0 - p.1 / pk_p).fold(0.0, f64::max);
        let drained = max_liq > 0.0 && fin.2 < 0.1 * max_liq;
        let trades_1h = cs.iter().filter(|s| s.bt <= ct + H).count();
        let graduated = t_grad.is_some();
        let label = if peak_x.is_nan() {
            "QUIET"
        } else if n_trades <= 30 && dev_buy > 0 && dev_sell as f64 >= 0.5 * dev_buy as f64 {
            "DEV_SELF_DUMP"
        } else if others > 0 && (drained || crash >= 0.9) {
            "RUG_LIKE"
        } else if peak_x >= 10.0 {
            "WINNER"
        } else if graduated {
            "GRADUATED"
        } else if peak_x >= 2.0 {
            "HEALTHY"
        } else if peak_x < 1.5 && fin_x < 0.5 {
            "DECLINE"
        } else if trades_1h < 30 {
            "QUIET"
        } else {
            "NO_LABEL"
        };
        // K7 (30 Nov): the label written is the unified L3 label (label.rs, 2 h horizon, liquidity-aware, same as
        // live and ftrace); the old v2 rule above stays only as the extra column label_v2 for comparison
        let lp = label_params();
        let mut acc = intel::label::Acc::default();
        for p in use_pts.iter().filter(|p| p.0 <= ct + 7200) {
            acc.push((p.0 - ct) as f64, p.1, p.2, p.3, p.4, &lp);
        }
        let grad_2h = t_grad.is_some_and(|g| g <= ct + 7200);
        let o = acc.finish(grad_2h, (now_s() - ct) as f64, 7200.0, &lp);
        let label_v2 = label;
        let label = o.label.map_or("OPEN", |l| l.name());
        let l3 = format!("\t{label_v2}\t{}\t7200\t{}\t{}", intel::label::LABEL_VERSION, o.is_mature as u8, o.peak_x.map_or("-".into(), |v| format!("{v:.2}")));
        let pxs: Vec<String> = px.iter().map(|p| if p.0.is_nan() { "-".into() } else { format!("{:.2}", p.0) }).collect();
        format!("{head}\t{label}\tok\t{n_curve}\t{n_pool}\t{}\t{}\t{peak_x:.2}\t{fin_x:.2}\t{t_peak}\t{crash:.3}\t{}\t{max_liq:.1}\t{:.1}\t{others}\t{}\t{}\t{}\t{}\t{}\t{}\t{cont}\t{}{l3}", c_complete as u8, graduated as u8, drained as u8, fin.2, dev_buy, dev_sell, t_dev_sell.map_or("-".into(), |t| t.to_string()), pxs.join(","), (n_curve > max_tx || n_pool > max_tx) as u8, censored_amm as u8, trades_1h)
    }, "coins2");
    let mut out = String::from("mint\tfunder\tdev\tcreate_t\tlabel\tnote\tcurve_sigs\tpool_sigs\tcurve_complete\tgraduated\tpeak_x_d3\tfinal_x_d3\tt_peak_s\tcrash5m\tdrained\tmax_liq\tfinal_liq\tother_trades\tdev_buy_base\tdev_sell_base\tt_dev_sell_s\tpeak_x_d1_3_5_10_30\tthinned\tamm_censored\tdq11_gap\tsigs_1h\tlabel_v2\tlabel_version\thorizon_s\tis_mature\tliquid_peak_x\n");
    for r in &res {
        out.push_str(r);
        out.push('\n');
    }
    std::fs::write(format!("{ODIR}/{tag}.tsv"), &out).unwrap();
    let mut lab: HashMap<String, usize> = HashMap::new();
    for r in &res {
        *lab.entry(r.split('\t').nth(4).unwrap_or("?").to_string()).or_default() += 1;
    }
    let mut lv: Vec<_> = lab.into_iter().collect();
    lv.sort();
    let mut rp = String::new();
    let _ = writeln!(rp, "# Coin outcome labels v2 (09 §5.3) — `cdata coins2`, input `{input}`\n");
    if peek {
        let _ = writeln!(rp, "**PEEK — NOT FINAL.** Window = create .. run time ({now}), coins younger than 48 h. Not used for training.\n");
    }
    let _ = writeln!(rp, "Entry = first trade at or after create + d (main d = 3 s; also 1 / 5 / 10 / 30 s). Multiples from the entry price. After graduation the PumpSwap pool (from the migrate tx) is followed when the last curve price and the first pool price agree within 5 % (DQ11), else post-graduation multiples are CENSORED. Labels in order UNKNOWN → DEV_SELF_DUMP → RUG_LIKE → WINNER → GRADUATED → HEALTHY → DECLINE → QUIET; NO_LABEL = none of the rules matched (reported, not forced).\n");
    let n = res.len();
    for (k, v) in &lv {
        let _ = writeln!(rp, "- {k}: {}", ci(*v, n));
    }
    let _ = writeln!(rp, "\n| mint | funder | label | peak × (d 1/3/5/10/30 s) | final × | dev buy→sell (base) | first dev sell (s) | graduated | DQ11 gap | curve / pool sigs |\n|---|---|---|---|---|---|---|---|---|---|");
    for r in &res {
        let f: Vec<&str> = r.split('\t').collect();
        if f.len() >= 25 {
            let _ = writeln!(rp, "| `{}` | `{}` | {} | {} | {} | {} → {} | {} | {} | {} | {} / {} |", &f[0][..8], &f[1][..8], f[4], f[21], f[11], f[18], f[19], f[20], f[9], f[24], f[6], f[7]);
        } else {
            let _ = writeln!(rp, "| `{}` | `{}` | {} | {} | | | | | | |", &f[0][..8.min(f[0].len())], &f[1][..8.min(f[1].len())], f.get(4).unwrap_or(&"?"), f.get(5).unwrap_or(&""));
        }
    }
    let _ = writeln!(rp, "\nData quality: requests {}, retried {}, unrecovered {}, getTransaction holes {}; {:.0} s.", CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), UNREC.load(Ordering::Relaxed), TXFAIL.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
    std::fs::write(format!("reports/intel/onchain/{tag}.md"), &rp).unwrap();
    println!("{rp}");
}

fn coins(max_tx: usize, input: String) {
    let (u, pr) = (url(), programs());
    let t0 = Instant::now();
    let txt = std::fs::read_to_string(&input).expect("run `cdata expand` first");
    let rows: Vec<Vec<String>> = txt.lines().map(|l| l.split('\t').map(String::from).collect()).filter(|f: &Vec<String>| f.len() >= 13).collect();
    let mut seen = HashSet::new();
    let list: Vec<(String, String, String, i64)> = rows.iter().filter(|f| f[5] == "1" && seen.insert(f[7].clone())).map(|f| (f[7].clone(), f[8].clone(), f[1].clone(), f[10].parse().unwrap_or(0))).collect();
    println!("coins to analyze {}", list.len());
    let res = par_map(&list, |(mint, bc, dev, ct)| {
        // bonding-curve history, oldest first, first 48 h
        let mut all: Vec<Sig> = Vec::new();
        let mut before: Option<String> = None;
        for _ in 0..10 {
            let Some(p) = sigs(&u, bc, before.as_deref(), 1000) else { break };
            let full = p.len() == 1000;
            before = p.last().map(|s| s.sig.clone());
            all.extend(p);
            if !full {
                break;
            }
        }
        let mut s: Vec<&Sig> = all.iter().filter(|x| !x.failed && x.bt >= *ct && x.bt <= ct + 48 * H).collect();
        s.sort_by_key(|x| x.bt);
        let n_all = s.len();
        // evenly spaced subset if too many, always keeping the first 100 and the last
        let pick: Vec<&Sig> = if n_all <= max_tx { s.clone() } else {
            let mut v: Vec<&Sig> = s[..100].to_vec();
            let step = (n_all - 100) as f64 / (max_tx - 100) as f64;
            v.extend((0..max_tx - 100).map(|i| s[100 + (i as f64 * step) as usize]));
            v
        };
        let mut pts: Vec<(i64, f64, f64)> = Vec::new(); // (t, price, liq SOL)
        let (mut dev_buy, mut dev_sell, mut graduated, mut t_dev_sell) = (0u64, 0u64, false, None::<i64>);
        for x in &pick {
            let Some(t) = tx(&u, &x.sig) else { continue };
            let d = intel::decode::decode(&t, &pr);
            graduated |= !d.migrations.is_empty();
            for tr in d.trades.iter().filter(|tr| tr.mint.map(|m| b58_encode(&m)) == Some(mint.clone()) && tr.price_den > 0) {
                pts.push((x.bt, tr.price_num as f64 / tr.price_den as f64, tr.liq_lamports as f64 / 1e9));
                if b58_encode(&tr.user) == *dev {
                    if tr.is_buy {
                        dev_buy += tr.quote_amount;
                    } else {
                        dev_sell += tr.quote_amount;
                        t_dev_sell.get_or_insert(x.bt - ct);
                    }
                }
            }
        }
        if pts.is_empty() {
            return format!("{mint}\t{dev}\t{ct}\t{n_all}\t0\t-\t-\t-\t-\t-\t-\t-\t{}\tNO_TRADES\t-\t-\t-", graduated as u8);
        }
        let p0 = pts[0].1;
        let (mut peak, mut t_peak) = (p0, 0);
        for p in &pts {
            if p.1 > peak {
                peak = p.1;
                t_peak = p.0 - ct;
            }
        }
        let fin = pts.last().unwrap();
        let ms: Vec<(u64, f64)> = pts.iter().map(|p| (p.0 as u64 * 1000, p.1)).collect();
        let (drop5, _) = intel::outcome::max_fast_drop(&ms, 300_000);
        let max_liq = pts.iter().map(|p| p.2).fold(0.0, f64::max);
        let drained = max_liq >= 1.0 && fin.2 < 0.1 * max_liq;
        // rug label v2 (outcome.rs): drained OR ≥ 90 % fast crash within 5 min; slow fall = DECLINE
        let label = if graduated { "GRADUATED" } else if drained || drop5 >= 0.9 { "RUG_LIKE" } else if fin.1 < 0.3 * peak { "DECLINE" } else if peak >= 2.0 * p0 { "HEALTHY" } else { "QUIET" };
        format!("{mint}\t{dev}\t{ct}\t{n_all}\t{}\t{:.2}\t{t_peak}\t{:.2}\t{:.2}\t{:.3}\t{:.3}\t{}\t{}\t{label}\t{:.1}\t{:.1}\t{:.1}", pts.len(), peak / p0, fin.1 / p0, drop5, dev_buy as f64 / 1e9, dev_sell as f64 / 1e9, t_dev_sell.map_or("-".into(), |t| t.to_string()), graduated as u8, p0 * 1e6, peak * 1e6, fin.1 * 1e6)
    }, "coins");
    let mut out = String::new();
    for r in &res {
        out.push_str(r);
        out.push('\n');
    }
    std::fs::write(format!("{ODIR}/coins.tsv"), &out).unwrap();
    println!("coins done: calls {} errs {}, {:.0}s", CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
    report_expand(&rows, &res);
}

fn report_expand(rows: &[Vec<String>], coins: &[String]) {
    let mut r = String::new();
    let _ = writeln!(r, "# Suspicious funding → all recipients of the funder → coins → rug analysis (PAST real data, 7 days)\n");
    let _ = writeln!(r, "Start: sampled full blocks over the last 7 days (`getBlock`); a funding is suspicious when A sends ≥ the threshold to a wallet with pre-balance 0. For each such A: every SOL transfer from A (≥ 0.05 SOL, new or old wallet) within ±48 h; for each recipient R: Pump.fun CREATE by R within 48 h after the transfer (CREATE index = mint-authority PDA, creator confirmed by decoding). Then the coin's bonding-curve trades in its first 48 h.\n");
    let mut st: HashMap<&str, usize> = HashMap::new();
    let mut a_seen = HashSet::new();
    for f in rows {
        if a_seen.insert(f[0].as_str()) {
            *st.entry(f[12].as_str()).or_default() += 1;
        }
    }
    let ok: Vec<&Vec<String>> = rows.iter().filter(|f| f[12] == "ok").collect();
    let (nf, nf_c) = (ok.iter().filter(|f| f[2] == "1").count(), ok.iter().filter(|f| f[2] == "1" && f[5] == "1").count());
    let (no, no_c) = (ok.iter().filter(|f| f[2] == "0").count(), ok.iter().filter(|f| f[2] == "0" && f[5] == "1").count());
    let mut per_a: HashMap<&str, usize> = HashMap::new();
    for f in &ok {
        *per_a.entry(f[0].as_str()).or_default() += (f[5] == "1") as usize;
    }
    let _ = writeln!(r, "Funders A: {} — status {:?}. Recipients followed: {}.\n", a_seen.len(), st, ok.len());
    let _ = writeln!(r, "| recipient of A | n | created a coin ≤ 48 h |\n|---|---|---|\n| new wallet | {nf} | {} |\n| old wallet | {no} | {} |\n", ci(nf_c, nf), ci(no_c, no));
    let _ = writeln!(r, "Funders A with ≥ 1 creator recipient: {}; with ≥ 2: {}.\n", per_a.values().filter(|&&k| k >= 1).count(), per_a.values().filter(|&&k| k >= 2).count());
    // by size of A's largest suspicious funding
    let _ = writeln!(r, "| A's largest funding to a fresh wallet | A (ok) | A with ≥ 1 creator recipient |\n|---|---|---|");
    for (lo, hi, name) in [(0.0, 3.0, "< 3 SOL"), (3.0, 6.0, "3–6 SOL"), (6.0, 20.0, "6–20 SOL"), (20.0, 1e12, "≥ 20 SOL")] {
        let mut aa: HashMap<&str, bool> = HashMap::new();
        for f in &ok {
            let s = f[11].parse::<f64>().unwrap_or(0.0) / 1e9;
            if s >= lo && s < hi {
                *aa.entry(f[0].as_str()).or_default() |= f[5] == "1";
            }
        }
        let _ = writeln!(r, "| {name} | {} | {} |", aa.len(), ci(aa.values().filter(|&&x| x).count(), aa.len()));
    }
    let dl: Vec<f64> = ok.iter().filter_map(|f| f[6].parse().ok()).collect();
    let q = |p: f64| intel::stats::quantile(&dl, p).map_or("n/a".into(), |x| format!("{:.0} min", x / 60.0));
    let _ = writeln!(r, "\nDelay transfer → CREATE p10 / p50 / p90: {} / {} / {} (n {}).\n", q(0.1), q(0.5), q(0.9), dl.len());
    let _ = writeln!(r, "## Coins (first 48 h on the bonding curve)\n\nLabel rule = rug label v2 (outcome.rs): RUG_LIKE = drained (liquidity < 10 % of its max) or a ≥ 90 % fall within 5 min; DECLINE = final < 0.3× peak (slow); HEALTHY = peak ≥ 2× first trade; GRADUATED = migrated.\n");
    let mut lab: HashMap<String, usize> = HashMap::new();
    for c in coins {
        *lab.entry(c.split('\t').nth(13).unwrap_or("").to_string()).or_default() += 1;
    }
    let n = coins.len();
    let mut labs: Vec<_> = lab.into_iter().collect();
    labs.sort();
    for (k, v) in &labs {
        let _ = writeln!(r, "- {k}: {}", ci(*v, n));
    }
    let _ = writeln!(r, "\n| mint | trades (48 h) | MC first (SOL) | MC peak (SOL) | peak × | time to peak (min) | final × | 5-min drop | dev buy SOL | dev sell SOL | first dev sell (min) | label |\n|---|---|---|---|---|---|---|---|---|---|---|---|");
    for c in coins {
        let f: Vec<&str> = c.split('\t').collect();
        if f.len() >= 14 {
            let m = |x: &str| x.parse::<f64>().map_or("-".into(), |v| format!("{:.0}", v / 60.0));
            let _ = writeln!(r, "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |", f[0], f[3], f[14], f[15], f[5], m(f[6]), f[7], f[8], f[9], f[10], m(f[11]), f[13]);
        }
    }
    // pattern summary
    let cs: Vec<Vec<&str>> = coins.iter().map(|c| c.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 17 && f[13] != "NO_TRADES").collect();
    let px: Vec<f64> = cs.iter().filter_map(|f| f[5].parse().ok()).collect();
    let _ = writeln!(r, "\n## Pattern\n\n| peak × from first trade | coins |\n|---|---|");
    let mut lo = 0.0;
    for (hi, name) in [(2.0, "< 2×"), (5.0, "2–5×"), (10.0, "5–10×"), (100.0, "10–100×"), (f64::MAX, "≥ 100×")] {
        let _ = writeln!(r, "| {name} | {} |", ci(px.iter().filter(|&&v| v >= lo && v < hi).count(), px.len()));
        lo = hi;
    }
    let mc: Vec<f64> = cs.iter().filter_map(|f| f[15].parse().ok()).collect();
    let tp: Vec<f64> = cs.iter().filter_map(|f| f[6].parse::<f64>().ok()).map(|x| x / 60.0).collect();
    let ds: Vec<f64> = cs.iter().filter_map(|f| f[11].parse::<f64>().ok()).map(|x| x / 60.0).collect();
    let qq = |v: &[f64], p: f64| intel::stats::quantile(v, p).map_or("n/a".into(), |x| format!("{x:.1}"));
    let _ = writeln!(r, "\nPeak MC (SOL) p50 / p90 / max: {} / {} / {}. Time to peak (min) p50 / p90: {} / {}. Dev first sell (min) p50 / p90: {} / {} (dev sold in {} of {} coins).\n", qq(&mc, 0.5), qq(&mc, 0.9), qq(&mc, 1.0), qq(&tp, 0.5), qq(&tp, 0.9), qq(&ds, 0.5), qq(&ds, 0.9), ds.len(), cs.len());
    let _ = writeln!(r, "Data quality: RPC calls {}, retried (429/busy) {}, getTransaction still failed after all retries {} (data holes, counted not hidden). MC = price × 1e9 token supply, in SOL (bonding curve only; trading after graduation on the AMM is not included). Busy coins: first 100 trades + evenly spaced rest (max per coin), so a short spike can be missed.\n", CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), TXFAIL.load(Ordering::Relaxed));
    std::fs::write("reports/intel/onchain/expand_coins.md", &r).unwrap();
    println!("{r}");
}

/// how real creators were funded: amounts, delay to CREATE, wallet age, repeated funders
fn sreport() {
    let txt = std::fs::read_to_string(format!("{DIR}/creators.tsv")).expect("run `cdata sample` first");
    let rows: Vec<Vec<&str>> = txt.lines().map(|l| l.split('\t').collect()).collect();
    let ok: Vec<&Vec<&str>> = rows.iter().filter(|f| f.len() >= 18 && f[12] == "X").collect();
    let n = ok.len();
    let mut r = String::new();
    let _ = writeln!(r, "# How real Pump.fun creators were funded (PAST real data, Alchemy RPC)\n");
    let _ = writeln!(r, "Sampled CREATEs spread over the window: {} rows, {} decoded with creator history (TXFAIL/NOCREATE: {}).\n", rows.len(), n, rows.len() - n);
    let sol = |s: &str| s.parse::<f64>().unwrap_or(0.0) / 1e9;
    let bucket = |r: &mut String, title: &str, vals: &[f64], edges: &[(f64, &str)]| {
        let _ = writeln!(r, "| {title} | creators |\n|---|---|");
        let mut lo = f64::MIN;
        for (hi, name) in edges {
            let k = vals.iter().filter(|&&v| v >= lo && v < *hi).count();
            let _ = writeln!(r, "| {name} | {} |", ci(k, vals.len()));
            lo = *hi;
        }
        let q = |p: f64| intel::stats::quantile(vals, p).map_or("n/a".into(), |x| format!("{x:.3}"));
        let _ = writeln!(r, "\np10 / p50 / p90 = {} / {} / {} (n {})\n", q(0.1), q(0.5), q(0.9), vals.len());
    };
    let sol_edges = [(0.1, "< 0.1 SOL"), (0.5, "0.1–0.5"), (1.0, "0.5–1"), (3.0, "1–3"), (6.0, "3–6"), (20.0, "6–20"), (f64::MAX, "≥ 20")];
    let last: Vec<&&Vec<&str>> = ok.iter().filter(|f| f[14] != "-").collect();
    bucket(&mut r, "last SOL received before CREATE (≥ 0.01 SOL, newest 10 txs)", &last.iter().map(|f| sol(f[15])).collect::<Vec<_>>(), &sol_edges);
    let delays: Vec<f64> = last.iter().map(|f| (f[1].parse::<f64>().unwrap_or(0.0) - f[16].parse::<f64>().unwrap_or(0.0)) / 60.0).collect();
    bucket(&mut r, "delay last SOL received → CREATE (minutes)", &delays, &[(1.0, "< 1 min"), (10.0, "1–10 min"), (60.0, "10–60 min"), (1440.0, "1–24 h"), (f64::MAX, "> 24 h")]);
    let _ = writeln!(r, "Creators with no incoming SOL in their newest 10 txs before CREATE: {}.\n", ci(n - last.len(), n));
    let _ = writeln!(r, "That last transfer was the wallet's FIRST funding (fresh wallet): {}.\n", ci(last.iter().filter(|f| f[17] == "1").count(), last.len()));
    bucket(&mut r, "creator SOL balance right before CREATE", &ok.iter().map(|f| sol(f[13])).collect::<Vec<_>>(), &sol_edges);
    let fund: Vec<&&Vec<&str>> = ok.iter().filter(|f| f[8] != "NOFUNDER").collect();
    bucket(&mut r, "first-ever funding of the creator wallet", &fund.iter().map(|f| sol(f[11])).collect::<Vec<_>>(), &sol_edges);
    bucket(&mut r, "creator txs before CREATE (wallet age in txs)", &ok.iter().map(|f| f[4].parse::<f64>().unwrap_or(0.0)).collect::<Vec<_>>(), &[(3.0, "0–2 (brand new)"), (11.0, "3–10"), (101.0, "11–100"), (1001.0, "101–1000"), (f64::MAX, "> 1000")]);
    let _ = writeln!(r, "Serial creators (created another coin before this one, in the 7-day index): {}.\n", ci(ok.iter().filter(|f| f[6] != "0").count(), n));
    // repeated funders: one A behind several sampled creators
    let mut by: HashMap<&str, usize> = HashMap::new();
    for f in &last {
        *by.entry(f[14]).or_default() += 1;
    }
    let mut rep: Vec<(&str, usize)> = by.into_iter().filter(|x| x.1 >= 2).collect();
    rep.sort_by_key(|x| std::cmp::Reverse(x.1));
    let _ = writeln!(r, "## Same sender behind several creators (last SOL before CREATE)\n\nSenders with ≥ 2 sampled creators: {} (covering {} creators).\n", rep.len(), rep.iter().map(|x| x.1).sum::<usize>());
    for (a, k) in rep.iter().take(15) {
        let _ = writeln!(r, "- `{a}` → {k} creators");
    }
    std::fs::write("reports/intel/creators/creator_funding.md", &r).unwrap();
    println!("{r}");
}

/// full history of given funders A: every SOL transfer A → R (any time), did R create a coin after it
/// (any time inside the CREATE index), rows in expand.tsv format → `cdata coins 400 <file>`
fn deep(addrs: Vec<String>, max_pages: usize, max_tx: usize, max_recips: usize) {
    let (u, pr, idx) = (url(), programs(), load_index());
    let t0 = Instant::now();
    let idx_min = idx.values().copied().min().unwrap_or(0);
    let out_path = format!("{ODIR}/deep.tsv");
    let _ = std::fs::write(&out_path, "");
    let sink = Mutex::new(std::fs::OpenOptions::new().append(true).open(&out_path).unwrap());
    for a in &addrs {
        // all signatures of A (newest first), up to max_pages × 1000
        let mut all: Vec<Sig> = Vec::new();
        let mut before: Option<String> = None;
        let mut complete = false;
        for _ in 0..max_pages {
            let Some(p) = sigs(&u, a, before.as_deref(), 1000) else { break };
            let full = p.len() == 1000;
            before = p.last().map(|s| s.sig.clone());
            all.extend(p);
            if !full {
                complete = true;
                break;
            }
        }
        let ok_sigs: Vec<Sig> = all.iter().filter(|s| !s.failed).take(max_tx).cloned().collect();
        let span_d = all.first().zip(all.last()).map_or(0.0, |(n, o)| (n.bt - o.bt) as f64 / 86400.0);
        println!("A {a}: txs {} (history complete {complete}, span {span_d:.1} days), reading {}", all.len(), ok_sigs.len());
        // every tx of A → SOL transfers from A
        let found: Vec<Vec<(String, i64, u64, bool)>> = par_map(&ok_sigs, |s| {
            let Some(t) = tx(&u, &s.sig) else { return vec![] };
            if !t.success {
                return vec![];
            }
            let d = intel::decode::decode(&t, &pr);
            d.transfers.iter().filter(|x| x.kind == intel::decode::XferKind::Transfer && x.lamports >= MIN_FUND && b58_encode(&x.from) == *a && x.to != x.from).map(|x| {
                let fresh = t.keys.iter().position(|k| *k == x.to).is_some_and(|i| t.pre.get(i) == Some(&0));
                (b58_encode(&x.to), s.bt, x.lamports, fresh)
            }).collect()
        }, "deep-tx");
        let mut first: HashMap<String, (i64, u64, bool, usize)> = HashMap::new(); // R → first transfer + count
        for (r, bt, l, fr) in found.into_iter().flatten() {
            let e = first.entry(r).or_insert((bt, l, fr, 0));
            if bt < e.0 {
                *e = (bt, l, fr, e.3);
            }
            e.3 += 1;
        }
        let mut recips: Vec<(String, (i64, u64, bool, usize))> = first.into_iter().collect();
        recips.sort_by_key(|x| x.1 .0);
        let n_rec = recips.len();
        recips.truncate(max_recips);
        println!("A {a}: distinct recipients {n_rec}, checking {}", recips.len());
        let rows = par_map(&recips, |(r, (rt, lam, fresh, _))| {
            let bs = sigs(&u, r, None, 1000).unwrap_or_default();
            let mut cands: Vec<&Sig> = bs.iter().filter(|s| !s.failed && s.bt >= *rt && idx.contains_key(&s.sig)).collect();
            cands.sort_by_key(|s| s.bt);
            let mut hit = "0\t-\t-\t-\t-\t-".to_string();
            for c in cands.iter().take(3) {
                if let Some(t) = tx(&u, &c.sig) {
                    if let Some((m, bc)) = create_of(&t, &pr, r) {
                        hit = format!("1\t{}\t{m}\t{bc}\t{}\t{}", c.bt - rt, c.sig, c.bt);
                        break;
                    }
                }
            }
            // a transfer older than the index start cannot be judged for coins created before the index: flagged
            let st = if *rt < idx_min { "ok_pre_index" } else { "ok" };
            format!("{a}\t{r}\t{}\t{lam}\t{rt}\t{hit}\t{lam}\t{st}", *fresh as u8)
        }, "deep-recip");
        let mut w = sink.lock().unwrap();
        use std::io::Write as _;
        for l in &rows {
            let _ = w.write_all(format!("{l}\n").as_bytes());
        }
        let nc = rows.iter().filter(|l| l.split('\t').nth(5) == Some("1")).count();
        println!("A {a}: recipients that created a coin {nc}/{}", rows.len());
    }
    println!("deep done: tx failed after retries {}, calls {} errs {}, {:.0}s", TXFAIL.load(Ordering::Relaxed), CALLS.load(Ordering::Relaxed), ERRS.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
}
