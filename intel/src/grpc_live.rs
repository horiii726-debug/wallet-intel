//! Yellowstone gRPC source (geyser.Geyser/Subscribe) over the std h2c client, and the Jito
//! ShredStream proxy decoder (shredstream.ShredstreamProxy/SubscribeEntries).
//! Field numbers from vendor/geyser.proto, vendor/solana-storage.proto, vendor/shredstream.proto.

use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::capture::{SourceErr, SourceMsg, TxSource};
use crate::h2::{close_on, pb_bytes, pb_fields, pb_packed, pb_uint, send_on, PbVal, H2};
use crate::txview::{CIx, IIx, TxView};

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// SubscribeRequest: named transaction filters (account_include), blocks_meta, commitment, from_slot
pub fn subscribe_request(filters: &[(&str, Vec<String>)], commitment: u64, from_slot: Option<u64>) -> Vec<u8> {
    subscribe_request_ex(filters, &[], false, commitment, from_slot)
}

/// as `subscribe_request`, plus account_exclude per filter name (field 4) and optionally failed = false (field 2).
/// failed = Some(true) would mean ONLY failed txs (found on real data, 28 Nov); false = successful only.
pub fn subscribe_request_ex(filters: &[(&str, Vec<String>)], exclude: &[(String, Vec<String>)], failed_false: bool, commitment: u64, from_slot: Option<u64>) -> Vec<u8> {
    let mut req = Vec::new();
    for (name, accounts) in filters {
        let mut f = Vec::new();
        pb_uint(1, 0, &mut f); // vote = false
        if failed_false {
            pb_uint(2, 0, &mut f);
        }
        for a in accounts {
            pb_bytes(3, a.as_bytes(), &mut f);
        }
        for (n, ex) in exclude {
            if n == name {
                for a in ex {
                    pb_bytes(4, a.as_bytes(), &mut f);
                }
            }
        }
        let mut entry = Vec::new();
        pb_bytes(1, name.as_bytes(), &mut entry);
        pb_bytes(2, &f, &mut entry);
        pb_bytes(3, &entry, &mut req);
    }
    let mut bm = Vec::new();
    pb_bytes(1, b"bm", &mut bm);
    pb_bytes(2, &[], &mut bm);
    pb_bytes(5, &bm, &mut req);
    pb_uint(6, commitment, &mut req);
    if let Some(s) = from_slot {
        pb_uint(11, s, &mut req);
    }
    req
}

fn b<'a>(v: &PbVal<'a>) -> &'a [u8] {
    match v {
        PbVal::B(x) => x,
        _ => &[],
    }
}
fn u(v: &PbVal) -> u64 {
    match v {
        PbVal::V(x) => *x,
        _ => 0,
    }
}

fn parse_ix(m: &[u8]) -> Option<(u8, Vec<u8>, Vec<u8>, Option<u32>)> {
    let (mut pi, mut acc, mut data, mut sh) = (0u8, vec![], vec![], None);
    for (f, v) in pb_fields(m)? {
        match f {
            1 => pi = u(&v) as u8,
            2 => acc = b(&v).to_vec(),
            3 => data = b(&v).to_vec(),
            4 => sh = Some(u(&v) as u32),
            _ => {}
        }
    }
    Some((pi, acc, data, sh))
}

/// SubscribeUpdateTransaction (field 4 of SubscribeUpdate) → TxView
pub fn parse_tx_update(m: &[u8], recv_ms: u64) -> Option<TxView> {
    let mut slot = 0;
    let mut info: &[u8] = &[];
    for (f, v) in pb_fields(m)? {
        match f {
            1 => info = b(&v),
            2 => slot = u(&v),
            _ => {}
        }
    }
    let (mut sig, mut txm, mut meta, mut index): (&[u8], &[u8], &[u8], u64) = (&[], &[], &[], 0);
    for (f, v) in pb_fields(info)? {
        match f {
            1 => sig = b(&v),
            3 => txm = b(&v),
            4 => meta = b(&v),
            5 => index = u(&v),
            _ => {}
        }
    }
    let mut msg: &[u8] = &[];
    for (f, v) in pb_fields(txm)? {
        if f == 2 {
            msg = b(&v);
        }
    }
    let (mut keys, mut top, mut n_signers) = (Vec::<[u8; 32]>::new(), Vec::new(), 0usize);
    for (f, v) in pb_fields(msg)? {
        match f {
            1 => {
                for (hf, hv) in pb_fields(b(&v))? {
                    if hf == 1 {
                        n_signers = u(&hv) as usize;
                    }
                }
            }
            2 => keys.push(b(&v).try_into().ok()?),
            4 => {
                let (pi, acc, data, _) = parse_ix(b(&v))?;
                top.push(CIx { program_idx: pi, accounts: acc, data });
            }
            _ => {}
        }
    }
    let (mut success, mut fee, mut pre, mut post, mut inner, mut logs) = (true, 0, vec![], vec![], vec![], vec![]);
    let (mut lw, mut lr): (Vec<[u8; 32]>, Vec<[u8; 32]>) = (vec![], vec![]);
    for (f, v) in pb_fields(meta)? {
        match f {
            // TransactionError { bytes err = 1 }: present but empty for successful txs
            1 => success = pb_fields(b(&v)).is_some_and(|f| f.iter().all(|(k, x)| *k != 1 || b(x).is_empty())),
            2 => fee = u(&v),
            3 => pre.extend(pb_packed(&v)),
            4 => post.extend(pb_packed(&v)),
            5 => {
                let (mut idx, mut list) = (0u32, Vec::new());
                for (gf, gv) in pb_fields(b(&v))? {
                    match gf {
                        1 => idx = u(&gv) as u32,
                        2 => {
                            let (pi, acc, data, sh) = parse_ix(b(&gv))?;
                            list.push(IIx { program_idx: pi, accounts: acc, data, stack_height: sh });
                        }
                        _ => {}
                    }
                }
                inner.push((idx, list));
            }
            6 => logs.push(String::from_utf8_lossy(b(&v)).into_owned()),
            12 => lw.push(b(&v).try_into().ok()?),
            13 => lr.push(b(&v).try_into().ok()?),
            _ => {}
        }
    }
    keys.extend(lw);
    keys.extend(lr);
    Some(TxView { sig: sig.try_into().ok()?, slot, tx_index: index, block_time: None, recv_ms, success, fee, keys, n_signers, top, inner, logs, pre, post })
}

pub fn parse_block_meta(m: &[u8]) -> Option<SourceMsg> {
    let (mut slot, mut parent, mut bt, mut cnt) = (0, 0, None, 0);
    for (f, v) in pb_fields(m)? {
        match f {
            1 => slot = u(&v),
            4 => {
                for (tf, tv) in pb_fields(b(&v))? {
                    if tf == 1 {
                        bt = Some(u(&tv) as i64);
                    }
                }
            }
            6 => parent = u(&v),
            8 => cnt = u(&v),
            _ => {}
        }
    }
    Some(SourceMsg::BlockMeta { slot, parent_slot: parent, block_time: bt, executed_tx_count: cnt })
}

pub enum Update {
    Msg(SourceMsg),
    Ping,
    Other,
}

pub fn parse_update(m: &[u8], recv_ms: u64) -> Option<Update> {
    for (f, v) in pb_fields(m)? {
        match f {
            4 => return parse_tx_update(b(&v), recv_ms).map(|t| Update::Msg(SourceMsg::Tx(Box::new(t)))),
            7 => return parse_block_meta(b(&v)).map(Update::Msg),
            6 => return Some(Update::Ping),
            _ => {}
        }
    }
    Some(Update::Other)
}

/// 30 Nov (K14): the socket is read by its own thread. Before, receive and processing shared one thread, so a slow
/// processing step stopped the reads, server pings went unanswered and the provider ended the stream (12:47 stop,
/// lag 229 s). The reader answers pings at once and hands messages over a bounded queue (back-pressure, no drops).
pub struct Reader {
    rx: std::sync::mpsc::Receiver<(u64, Result<Vec<u8>, String>)>,
    w: Arc<Mutex<TcpStream>>,
    stop: Arc<AtomicBool>,
    /// messages waiting in the queue (receive ahead of processing)
    pub depth: Arc<AtomicUsize>,
    pub max_depth: Arc<AtomicUsize>,
    pub bytes: Arc<AtomicU64>,
    pub pings: Arc<AtomicU64>,
    /// current SubscribeRequest (without from_slot), re-sent with every ping answer
    req: Arc<Mutex<Vec<u8>>>,
}

pub const READER_QUEUE: usize = 200_000;

impl Reader {
    pub fn spawn(mut h: H2, req: Vec<u8>) -> Reader {
        let (tx, rx) = std::sync::mpsc::sync_channel(READER_QUEUE);
        let w = h.w.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let depth = Arc::new(AtomicUsize::new(0));
        let max_depth = Arc::new(AtomicUsize::new(0));
        let bytes = Arc::new(AtomicU64::new(0));
        let pings = Arc::new(AtomicU64::new(0));
        let req = Arc::new(Mutex::new(req));
        let (st, de, md, by, pi, rq, wr) = (stop.clone(), depth.clone(), max_depth.clone(), bytes.clone(), pings.clone(), req.clone(), w.clone());
        std::thread::spawn(move || loop {
            if st.load(Ordering::Relaxed) {
                break; // H2 dropped here = polite close
            }
            let r = h.next_message();
            by.store(h.bytes_in, Ordering::Relaxed);
            let item = match r {
                Ok(Some(m)) => {
                    if is_ping(&m) {
                        let mut ping = Vec::new();
                        pb_uint(1, 1, &mut ping);
                        let mut msg = rq.lock().map(|g| g.clone()).unwrap_or_default();
                        pb_bytes(9, &ping, &mut msg);
                        let _ = send_on(&wr, &msg);
                        pi.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    Ok(m)
                }
                Ok(None) => Err(format!("server ended stream [{}]", h.last_headers)),
                Err(e) => Err(e.to_string()),
            };
            let end = item.is_err();
            let d = de.fetch_add(1, Ordering::Relaxed) + 1;
            md.fetch_max(d, Ordering::Relaxed);
            if tx.send((now_ms(), item)).is_err() || end {
                break;
            }
        });
        Reader { rx, w, stop, depth, max_depth, bytes, pings, req }
    }

    /// re-subscribe on the open stream (watch list change); later pings re-send the same request
    pub fn resubscribe(&self, req: Vec<u8>) {
        let _ = send_on(&self.w, &req);
        if let Ok(mut g) = self.req.lock() {
            *g = req;
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // close politely now (frees the single provider slot before a reconnect); the blocked read fails and the
        // thread ends; dropping `rx` makes a blocked send fail, so it never hangs on a full queue
        self.stop.store(true, Ordering::Relaxed);
        close_on(&self.w);
    }
}

fn is_ping(m: &[u8]) -> bool {
    pb_fields(m).is_some_and(|fs| fs.iter().any(|(f, _)| *f == 6))
}

pub struct GrpcSource {
    pub addr: String,
    pub headers: Vec<(String, String)>,
    pub filters: Vec<(String, Vec<String>)>,
    /// account_exclude per filter name
    pub exclude: Vec<(String, Vec<String>)>,
    pub failed_false: bool,
    /// newest block time seen in a block meta (unix s), to measure stream lag
    pub last_block_time: Option<i64>,
    /// K29: receive time (reader thread) of the last block meta: provider lag = this - block time
    pub last_meta_recv_ms: u64,
    pub last_slot: u64,
    pub commitment: u64,
    pub h2: Option<H2>,
    pub decode_errors: u64,
    pub deadline_ms: u64,
    pub msgs_seen: u64,
    pub pings: u64,
    /// threaded reader (capture)
    pub rd: Option<Reader>,
    /// bytes / pings of readers of earlier connections
    pub bytes_before: u64,
    /// G9 (30 Nov): connect time and proactive reconnects (stream lag above LAG_RECONNECT_S)
    pub connected_ms: u64,
    pub lag_reconnects: u64,
}

/// 30 Nov evidence (capture 13-18): a long-lived stream slows down until it stalls (lag 90-731 s, then 30 s of
/// silence), while a fresh connection with from_slot replays the backlog within seconds and without gaps. So a
/// stream whose lag is above this more than 120 s after connecting (replay catch-up time) is closed politely and resumed from the last slot.
pub const LAG_RECONNECT_S: i64 = 30;

impl GrpcSource {
    pub fn new(addr: String, filters: Vec<(String, Vec<String>)>, minutes: u64) -> GrpcSource {
        GrpcSource { addr, headers: vec![], filters, exclude: vec![], failed_false: false, last_block_time: None, last_meta_recv_ms: 0, last_slot: 0, commitment: 1, h2: None, decode_errors: 0, deadline_ms: now_ms() + minutes * 60_000, msgs_seen: 0, pings: 0, rd: None, bytes_before: 0, connected_ms: 0, lag_reconnects: 0 }
    }
    fn req(&self, from_slot: Option<u64>) -> Vec<u8> {
        let f: Vec<(&str, Vec<String>)> = self.filters.iter().map(|(n, a)| (n.as_str(), a.clone())).collect();
        subscribe_request_ex(&f, &self.exclude, self.failed_false, self.commitment, from_slot)
    }
    pub fn bytes_in(&self) -> u64 {
        self.bytes_before + self.rd.as_ref().map_or(0, |r| r.bytes.load(Ordering::Relaxed)) + self.h2.as_ref().map_or(0, |h| h.bytes_in)
    }
    /// (queue depth now, max depth since connect, pings answered in total)
    pub fn queue(&self) -> (usize, usize, u64) {
        let (d, m, p) = self.rd.as_ref().map_or((0, 0, 0), |r| (r.depth.load(Ordering::Relaxed), r.max_depth.load(Ordering::Relaxed), r.pings.load(Ordering::Relaxed)));
        (d, m, self.pings + p)
    }
    fn retire_reader(&mut self) {
        if let Some(r) = self.rd.take() {
            self.bytes_before += r.bytes.load(Ordering::Relaxed);
            self.pings += r.pings.load(Ordering::Relaxed);
        }
    }
}

impl TxSource for GrpcSource {
    fn connect(&mut self, from_slot: Option<u64>) -> Result<(), String> {
        self.retire_reader();
        let req = self.req(from_slot);
        let h = H2::connect(&self.addr, "/geyser.Geyser/Subscribe", &self.headers, &req, false).map_err(|e| e.to_string())?;
        self.rd = Some(Reader::spawn(h, self.req(None)));
        self.connected_ms = now_ms();
        Ok(())
    }
    fn next(&mut self) -> Result<Option<SourceMsg>, SourceErr> {
        loop {
            // graceful stop (30 Nov): create data/intel/live/STOP instead of killing the process
            if now_ms() >= self.deadline_ms || (self.msgs_seen.is_multiple_of(500) && std::path::Path::new("data/intel/live/STOP").exists()) {
                self.retire_reader();
                return Ok(None);
            }
            if self.connected_ms == u64::MAX / 2 {
                self.retire_reader();
                return Err(SourceErr::Disconnected(format!("lag > {LAG_RECONNECT_S} s: proactive reconnect")));
            }
            let rd = self.rd.as_mut().ok_or(SourceErr::Disconnected("not connected".into()))?;
            let (recv_ms, item) = match rd.rx.recv_timeout(std::time::Duration::from_secs(5)) {
                Ok(x) => x,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    self.msgs_seen = self.msgs_seen.div_ceil(500) * 500; // lets the STOP check run while quiet
                    continue;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    self.retire_reader();
                    return Err(SourceErr::Disconnected("reader thread ended".into()));
                }
            };
            rd.depth.fetch_sub(1, Ordering::Relaxed);
            let m = match item {
                Ok(m) => m,
                Err(e) => {
                    self.retire_reader();
                    return Err(SourceErr::Disconnected(e));
                }
            };
            self.msgs_seen += 1;
            match parse_update(&m, recv_ms) {
                Some(Update::Msg(x)) => {
                    match &x {
                        SourceMsg::BlockMeta { slot, block_time, .. } => {
                            if block_time.is_some() {
                                self.last_block_time = *block_time;
                                self.last_meta_recv_ms = recv_ms;
                            }
                            self.last_slot = self.last_slot.max(*slot);
                            let lag = block_time.map_or(0, |b| (recv_ms / 1000) as i64 - b);
                            if lag > LAG_RECONNECT_S && recv_ms.saturating_sub(self.connected_ms) > 120_000 {
                                // deliver this message first; the reconnect happens on the next call
                                self.lag_reconnects += 1;
                                self.connected_ms = u64::MAX / 2; // marker: reconnect now
                            }
                        }
                        SourceMsg::Tx(t) => self.last_slot = self.last_slot.max(t.slot),
                    }
                    return Ok(Some(x));
                }
                Some(_) => continue,
                None => {
                    self.decode_errors += 1;
                    continue;
                }
            }
        }
    }
    fn supports_from_slot(&self) -> bool {
        true
    }
    /// filter "s3" = trades of the watched bonding curves; re-sent on the open stream (no reconnect)
    fn set_watch(&mut self, accounts: &[String]) {
        self.filters.retain(|(n, _)| n != "s3");
        if !accounts.is_empty() {
            self.filters.push(("s3".to_string(), accounts.to_vec()));
        }
        let req = self.req(None);
        if let Some(r) = self.rd.as_ref() {
            r.resubscribe(req);
        } else if let Some(h) = self.h2.as_mut() {
            let _ = h.send_msg(&req);
        }
    }
}

// ---------- ShredStream entries (bincode Vec<solana Entry>) ----------

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}

impl Rd<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.p..self.p + n)?;
        self.p += n;
        Some(s)
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    /// Solana compact-u16 (short_vec length)
    fn short(&mut self) -> Option<usize> {
        let mut v = 0usize;
        for i in 0..3 {
            let x = self.u8()? as usize;
            v |= (x & 0x7f) << (7 * i);
            if x < 0x80 {
                return Some(v);
            }
        }
        None
    }
}

/// A transaction seen in a shred entry: signature, static keys, top-level instructions.
pub struct ShredTx {
    pub sig: [u8; 64],
    pub keys: Vec<[u8; 32]>,
    pub ixs: Vec<(u8, Vec<u8>, Vec<u8>)>,
    /// number of signatures = the first `n_signers` keys signed (fee payer first)
    pub n_signers: usize,
}

fn parse_versioned_tx(r: &mut Rd) -> Option<ShredTx> {
    let ns = r.short()?;
    let mut sig = [0u8; 64];
    for i in 0..ns {
        let s = r.take(64)?;
        if i == 0 {
            sig.copy_from_slice(s);
        }
    }
    let first = r.u8()?;
    let v0 = first & 0x80 != 0;
    if v0 {
        r.u8()?; // header.num_required_signatures
    }
    r.take(2)?; // rest of header
    let nk = r.short()?;
    let mut keys = Vec::with_capacity(nk);
    for _ in 0..nk {
        keys.push(r.take(32)?.try_into().ok()?);
    }
    r.take(32)?; // recent blockhash
    let ni = r.short()?;
    let mut ixs = Vec::with_capacity(ni);
    for _ in 0..ni {
        let pi = r.u8()?;
        let na = r.short()?;
        let acc = r.take(na)?.to_vec();
        let nd = r.short()?;
        let data = r.take(nd)?.to_vec();
        ixs.push((pi, acc, data));
    }
    if v0 {
        let nl = r.short()?;
        for _ in 0..nl {
            r.take(32)?;
            let w = r.short()?;
            r.take(w)?;
            let ro = r.short()?;
            r.take(ro)?;
        }
    }
    Some(ShredTx { sig, keys, ixs, n_signers: ns })
}

/// Entry message (slot = 1, entries = 2) → (slot, transactions); None on a parse failure
pub fn shred_debug(m: &[u8]) -> String {
    let mut entries: &[u8] = &[];
    let mut slot = 0;
    for (f, v) in pb_fields(m).unwrap_or_default() {
        match f {
            1 => slot = u(&v),
            2 => entries = b(&v),
            _ => {}
        }
    }
    let mut r = Rd { b: entries, p: 0 };
    let n = r.u64().unwrap_or(0);
    let mut out = format!("slot {slot} len {} n_entries {n}", entries.len());
    for e in 0..n.min(50) {
        let nh = r.u64();
        r.take(32);
        let nt = r.u64().unwrap_or(0);
        out.push_str(&format!(" | e{e}: nh {:?} nt {nt} at {}", nh, r.p));
        for k in 0..nt {
            let s = r.p;
            if parse_versioned_tx(&mut r).is_none() {
                out.push_str(&format!(" FAIL tx{k} at {s} bytes {:02x?}", &entries[s..(s + 48).min(entries.len())]));
                return out;
            }
        }
    }
    out
}

pub fn parse_shred_entry(m: &[u8]) -> Option<(u64, Vec<ShredTx>)> {
    let (mut slot, mut entries): (u64, &[u8]) = (0, &[]);
    for (f, v) in pb_fields(m)? {
        match f {
            1 => slot = u(&v),
            2 => entries = b(&v),
            _ => {}
        }
    }
    let mut r = Rd { b: entries, p: 0 };
    let n = r.u64()?;
    let mut txs = Vec::new();
    for _ in 0..n {
        r.u64()?; // num_hashes
        r.take(32)?; // hash
        let nt = r.u64()?;
        for _ in 0..nt {
            txs.push(parse_versioned_tx(&mut r)?);
        }
    }
    Some((slot, txs))
}
