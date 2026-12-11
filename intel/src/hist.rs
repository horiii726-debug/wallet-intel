//! Historical mode (05): H1 replay-depth probe, H2 source choice, H3 resumable backfill (pass A
//! full S1, pass B targeted S2 by hop level), H5 tier selection, H6 confirmation rule, §7 owner
//! report. Source-agnostic: the Yellowstone client implements `ReplaySource` (needs the gRPC crates).

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::capture::{Engine, SourceErr, SourceMsg, TxSource};
use crate::codec::b58_encode;
use crate::decode::Programs;
use crate::store::Store;

pub trait ReplaySource {
    /// subscribe from `from_slot`, optionally with an account filter (S2 targeted pass)
    fn open(&mut self, from_slot: u64, accounts: Option<&[String]>) -> Result<(), String>;
    fn next(&mut self) -> Result<Option<SourceMsg>, SourceErr>;
    fn current_slot(&mut self) -> Result<u64, String>;
}

// ---------------- H1 ----------------

#[derive(Clone, Debug)]
pub struct Probe {
    pub depth_slots: u64,
    pub accepted: bool,
    pub error: Option<String>,
    pub first_slot: Option<u64>,
    pub continuous: bool,
    pub msgs: u64,
}

/// One probe: open at `current − depth`, read up to `max_msgs`; continuity = block-meta parent chain
/// without gaps.
pub fn probe_one<S: ReplaySource>(src: &mut S, current: u64, depth: u64, max_msgs: u64) -> Probe {
    let from = current.saturating_sub(depth);
    if let Err(e) = src.open(from, None) {
        return Probe { depth_slots: depth, accepted: false, error: Some(e), first_slot: None, continuous: false, msgs: 0 };
    }
    let (mut first, mut last_block, mut gaps, mut n) = (None, None::<u64>, 0u64, 0u64);
    while n < max_msgs {
        match src.next() {
            Ok(Some(SourceMsg::Tx(t))) => {
                first.get_or_insert(t.slot);
                n += 1;
            }
            Ok(Some(SourceMsg::BlockMeta { slot, parent_slot, .. })) => {
                first.get_or_insert(slot);
                if let Some(l) = last_block {
                    if parent_slot > l {
                        gaps += 1;
                    }
                }
                last_block = Some(slot);
                n += 1;
            }
            Ok(None) => break,
            Err(SourceErr::Disconnected(e)) | Err(SourceErr::Fatal(e)) => {
                return Probe { depth_slots: depth, accepted: true, error: Some(e), first_slot: first, continuous: false, msgs: n };
            }
        }
    }
    // accepted only if the stream really started near the requested slot (within 1% of the depth)
    let started_near = first.is_some_and(|f| f <= from + depth / 100 + 10);
    Probe { depth_slots: depth, accepted: started_near, error: if started_near { None } else { Some(format!("first slot {:?} far from requested {from}", first)) }, first_slot: first, continuous: gaps == 0 && n > 0, msgs: n }
}

/// Probe the ladder of depths, stop at the first failure, then binary-search the edge to `tol_slots`.
pub fn probe_depth<S: ReplaySource>(src: &mut S, current: u64, ladder: &[u64], max_msgs: u64, tol_slots: u64) -> (Vec<Probe>, u64) {
    let mut rows = Vec::new();
    let mut ok = 0u64;
    let mut bad = None;
    for &d in ladder {
        let p = probe_one(src, current, d, max_msgs);
        let good = p.accepted && p.continuous;
        rows.push(p);
        if good {
            ok = d;
        } else {
            bad = Some(d);
            break;
        }
    }
    if let Some(mut hi) = bad {
        let mut lo = ok;
        while hi - lo > tol_slots {
            let mid = lo + (hi - lo) / 2;
            let p = probe_one(src, current, mid, max_msgs);
            let good = p.accepted && p.continuous;
            rows.push(p);
            if good {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        ok = lo;
    }
    (rows, ok)
}

// ---------------- H2 ----------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceChoice {
    GrpcFull,
    GrpcShorter,
    GrpcPartialPlusMemo,
}

pub fn choose_source(d_grpc_days: f64, d_target_days: f64) -> SourceChoice {
    if d_grpc_days >= d_target_days {
        SourceChoice::GrpcFull
    } else if d_grpc_days >= 7.0 {
        SourceChoice::GrpcShorter
    } else {
        SourceChoice::GrpcPartialPlusMemo
    }
}

// ---------------- H3 ----------------

pub fn read_checkpoint(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn write_checkpoint(path: &Path, slot: u64) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, slot.to_string())?;
    fs::rename(tmp, path)
}

/// Adapts a ReplaySource to the capture engine for one chunk [from, to] with a fixed filter.
struct Chunk<'s, S: ReplaySource> {
    src: &'s mut S,
    to: u64,
    accounts: Option<Vec<String>>,
    done: bool,
}

impl<S: ReplaySource> TxSource for Chunk<'_, S> {
    fn connect(&mut self, from_slot: Option<u64>) -> Result<(), String> {
        let from = from_slot.ok_or("historical chunk needs from_slot")?;
        self.src.open(from, self.accounts.as_deref())
    }
    fn next(&mut self) -> Result<Option<SourceMsg>, SourceErr> {
        if self.done {
            return Ok(None);
        }
        match self.src.next()? {
            Some(SourceMsg::Tx(t)) if t.slot > self.to => {
                self.done = true;
                Ok(None)
            }
            Some(SourceMsg::BlockMeta { slot, .. }) if slot > self.to => {
                self.done = true;
                Ok(None)
            }
            other => Ok(other),
        }
    }
    fn supports_from_slot(&self) -> bool {
        true
    }
}

#[derive(Clone, Debug, Default)]
pub struct BackfillStats {
    pub chunks_done: usize,
    pub txs: u64,
    pub duplicates: u64,
    pub late: u64,
    pub reconnects: u64,
    pub gaps: Vec<(u64, u64)>,
    pub resumed_from: Option<u64>,
}

/// Resumable backfill of [from, to] in chunks of `chunk_slots`. The checkpoint holds the last fully
/// written slot and is advanced only after a chunk is flushed. `max_msgs` simulates a kill (tests).
pub fn backfill<S: ReplaySource>(src: &mut S, pr: &Programs, store: &Store, ckpt: &Path, from: u64, to: u64, chunk_slots: u64, accounts: Option<&[String]>, max_msgs: u64) -> io::Result<BackfillStats> {
    let mut st = BackfillStats { resumed_from: read_checkpoint(ckpt), ..Default::default() };
    let mut start = st.resumed_from.map_or(from, |c| c + 1).max(from);
    let mut budget = max_msgs;
    while start <= to {
        let end = (start + chunk_slots - 1).min(to);
        let mut chunk = Chunk { src: &mut *src, to: end, accounts: accounts.map(|a| a.to_vec()), done: false };
        chunk.connect(Some(start)).map_err(io::Error::other)?;
        let mut eng = Engine::new(Reconnected(chunk), pr, store);
        eng.run(budget, &mut |_| {})?;
        let used = eng.metrics.msgs;
        st.txs += eng.metrics.txs;
        st.duplicates += eng.metrics.duplicates;
        st.late += eng.metrics.late;
        st.reconnects += eng.metrics.reconnects;
        st.gaps.extend(eng.gaps.gaps.iter().copied());
        if used >= budget {
            return Ok(st); // killed mid-chunk: checkpoint not advanced
        }
        budget -= used;
        write_checkpoint(ckpt, end)?;
        st.chunks_done += 1;
        start = end + 1;
    }
    Ok(st)
}

/// wrapper so `Engine::run`'s initial connect(None) is a no-op (the chunk is already open)
struct Reconnected<T: TxSource>(T);

impl<T: TxSource> TxSource for Reconnected<T> {
    fn connect(&mut self, from_slot: Option<u64>) -> Result<(), String> {
        match from_slot {
            None => Ok(()),
            s => self.0.connect(s),
        }
    }
    fn next(&mut self) -> Result<Option<SourceMsg>, SourceErr> {
        self.0.next()
    }
    fn supports_from_slot(&self) -> bool {
        true
    }
}

/// Pass B-targeted level expansion: next filter = senders of SOL into the current level (from the
/// staging transfers written so far), minus wallets already traced. Returns new accounts.
pub fn next_level(store: &Store, current: &HashSet<String>, seen: &HashSet<String>) -> io::Result<Vec<String>> {
    let mut out: HashSet<String> = HashSet::new();
    for hour in store.hours("staging", "transfers") {
        for line in store.read_rows("staging", "transfers", hour)? {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() > 8 && current.contains(f[8]) && !seen.contains(f[7]) {
                out.insert(f[7].to_string());
            }
        }
    }
    let mut v: Vec<String> = out.into_iter().collect();
    v.sort();
    Ok(v)
}

pub fn creators_in_store(store: &Store) -> io::Result<Vec<String>> {
    let mut s: HashSet<String> = HashSet::new();
    for hour in store.hours("staging", "launches") {
        for line in store.read_rows("staging", "launches", hour)? {
            if let Some(c) = line.split('\t').nth(10) {
                s.insert(c.to_string());
            }
        }
    }
    let mut v: Vec<String> = s.into_iter().collect();
    v.sort();
    Ok(v)
}

/// Historical-mode retention: raw deleted as soon as the hour reconciles (no 48 h wait).
pub fn hist_retention(store: &Store, now_ms: u64) -> io::Result<usize> {
    let pol = crate::store::Policy { raw_keep_ms: 0, compact_keep_ms: u64::MAX / 4, candidate_keep_ms: u64::MAX / 4 };
    Ok(crate::store::run_retention(store, now_ms, &pol, &HashSet::new())?.len())
}

// ---------------- H5 / H6 / §7 ----------------

pub fn tier(usable_days: f64) -> char {
    if usable_days < 1.0 {
        'A'
    } else if usable_days < 4.0 {
        'B'
    } else if usable_days < 10.0 {
        'C'
    } else {
        'D'
    }
}

/// Split (in days, relative to the window start after warm-up): (train+walk-forward days, valid days, holdout days)
pub fn tier_split(t: char, usable_days: u64) -> Option<(u64, u64, u64)> {
    match t {
        'C' => Some((usable_days.saturating_sub(2), 0, 2)),
        'D' => {
            let hold = 3;
            let valid = 1;
            Some((usable_days.saturating_sub(hold + valid), valid, hold))
        }
        _ => None,
    }
}

/// H6: live within ±20% relative on precision and candidates/day, and Q3 not losing at costs ×2
pub fn confirm(hist_prec: f64, hist_cpd: f64, live_prec: f64, live_cpd: f64, live_pnl_x2: f64) -> bool {
    let within = |a: f64, b: f64| b > 0.0 && ((a - b) / b).abs() <= 0.2;
    within(live_prec, hist_prec) && within(live_cpd, hist_cpd) && live_pnl_x2 >= 0.0
}

pub struct OwnerReport<'a> {
    pub days_back: String,
    pub window: String,
    pub tier: char,
    pub checks_passed: usize,
    pub problems: &'a str,
    pub data: String,
    pub gaps: usize,
    pub q1: String,
    pub q2: String,
    pub q3: String,
    pub q4: String,
    pub options: [&'a str; 2],
}

pub fn owner_report(r: &OwnerReport) -> String {
    format!(
        "Mode: historical (gRPC back {} days, {}), tier {}\nSystem: {} of 12 checks passed; problems: {}\nData: {}; gaps: {}\nQ1 who creates coins: {}\nQ2 families GOOD/BAD: {}\nQ3 trading (simulated, latency not measured yet): {}\nQ4 strongest pattern: {}\nStatus: PRELIMINARY — confirm with live data\nOptions: 1) {} 2) {}\n",
        r.days_back, r.window, r.tier, r.checks_passed, r.problems, r.data, r.gaps, r.q1, r.q2, r.q3, r.q4, r.options[0], r.options[1]
    )
}

// ---------------- test / offline source ----------------

/// In-memory replay source: messages ordered by slot, an optional replay edge (older `from_slot`
/// is rejected like a provider with limited history), and account filtering.
pub struct MemReplay {
    pub msgs: Vec<SourceMsg>,
    pub edge_slot: u64,
    pub head_slot: u64,
    pos: usize,
    filter: Option<HashSet<[u8; 32]>>,
    pub opens: Vec<(u64, Option<usize>)>,
}

impl MemReplay {
    pub fn new(msgs: Vec<SourceMsg>, edge_slot: u64) -> Self {
        let head = msgs.iter().map(|m| match m {
            SourceMsg::Tx(t) => t.slot,
            SourceMsg::BlockMeta { slot, .. } => *slot,
        }).max().unwrap_or(0);
        MemReplay { msgs, edge_slot, head_slot: head, pos: 0, filter: None, opens: vec![] }
    }
}

fn slot_of(m: &SourceMsg) -> u64 {
    match m {
        SourceMsg::Tx(t) => t.slot,
        SourceMsg::BlockMeta { slot, .. } => *slot,
    }
}

fn clone_msg(m: &SourceMsg) -> SourceMsg {
    match m {
        SourceMsg::Tx(t) => SourceMsg::Tx(t.clone()),
        SourceMsg::BlockMeta { slot, parent_slot, block_time, executed_tx_count } => SourceMsg::BlockMeta { slot: *slot, parent_slot: *parent_slot, block_time: *block_time, executed_tx_count: *executed_tx_count },
    }
}

impl ReplaySource for MemReplay {
    fn open(&mut self, from_slot: u64, accounts: Option<&[String]>) -> Result<(), String> {
        self.opens.push((from_slot, accounts.map(|a| a.len())));
        if from_slot < self.edge_slot {
            return Err(format!("from_slot {from_slot} is older than the replay window"));
        }
        self.pos = self.msgs.partition_point(|m| slot_of(m) < from_slot);
        self.filter = accounts.map(|a| a.iter().filter_map(|s| crate::codec::key32(s)).collect());
        Ok(())
    }
    fn next(&mut self) -> Result<Option<SourceMsg>, SourceErr> {
        while self.pos < self.msgs.len() {
            let m = &self.msgs[self.pos];
            self.pos += 1;
            if let (Some(f), SourceMsg::Tx(t)) = (&self.filter, m) {
                if !t.keys.iter().any(|k| f.contains(k)) {
                    continue;
                }
            }
            return Ok(Some(clone_msg(m)));
        }
        Ok(None)
    }
    fn current_slot(&mut self) -> Result<u64, String> {
        Ok(self.head_slot)
    }
}

pub fn ckpt_path(dir: &Path, stream: &str) -> PathBuf {
    dir.join(format!("checkpoint_{stream}.txt"))
}

pub fn key_b58(k: &[u8; 32]) -> String {
    b58_encode(k)
}
