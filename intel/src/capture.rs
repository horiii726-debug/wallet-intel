//! Capture engine (SOP Step 1), source-agnostic. The Yellowstone client implements `TxSource`
//! (needs the gRPC crates: owner yes, D7). Here: dedupe by signature, order by (slot, tx_index),
//! slot-continuity via block-meta parent chain, reconnect with backoff and `from_slot` resume,
//! compaction into staging rows, raw ≤ 48 h, counts for the G3 reconcile, pilot metrics.

use std::collections::{BTreeMap, HashMap};
use std::io;

use crate::codec::b58_encode;
use crate::decode::{decode, Programs, Venue};
use crate::store::Store;
use crate::txview::TxView;
use crate::types::HOUR;

pub enum SourceMsg {
    Tx(Box<TxView>),
    /// Yellowstone SubscribeUpdateBlockMeta (slot, parent_slot, block_time, executed_transaction_count)
    BlockMeta { slot: u64, parent_slot: u64, block_time: Option<i64>, executed_tx_count: u64 },
}

pub enum SourceErr {
    Disconnected(String),
    Fatal(String),
}

pub trait TxSource {
    fn connect(&mut self, from_slot: Option<u64>) -> Result<(), String>;
    fn next(&mut self) -> Result<Option<SourceMsg>, SourceErr>;
    /// provider replay support (`from_slot` in SubscribeRequest); unknown until measured
    fn supports_from_slot(&self) -> bool;
    /// 30 Nov: live watch list (bonding curves of linked creates) — the source follows their trades on the same
    /// stream (re-sent SubscribeRequest). Default: not supported, ignored.
    fn set_watch(&mut self, _accounts: &[String]) {}
}

#[derive(Clone, Debug, Default)]
pub struct GapTracker {
    pub last_block: Option<u64>,
    /// inclusive slot ranges whose blocks were never received
    pub gaps: Vec<(u64, u64)>,
    pub out_of_order: u64,
}

impl GapTracker {
    pub fn on_block_meta(&mut self, slot: u64, parent_slot: u64) {
        match self.last_block {
            Some(l) if slot <= l => self.out_of_order += 1,
            Some(l) => {
                if parent_slot > l {
                    self.gaps.push((l + 1, parent_slot));
                }
                self.last_block = Some(slot);
            }
            None => self.last_block = Some(slot),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Backoff {
    pub base_ms: u64,
    pub max_ms: u64,
    pub attempt: u32,
}

impl Backoff {
    pub fn next_delay(&mut self) -> u64 {
        let d = self.base_ms.saturating_mul(1u64 << self.attempt.min(20)).min(self.max_ms);
        self.attempt += 1;
        d
    }
    pub fn reset(&mut self) {
        self.attempt = 0;
    }
}

#[derive(Clone, Debug, Default)]
pub struct Metrics {
    pub msgs: u64,
    pub bytes: u64,
    pub txs: u64,
    pub duplicates: u64,
    pub late: u64,
    pub block_metas: u64,
    pub reconnects: u64,
    pub rows: HashMap<&'static str, u64>,
    pub undecoded_events: u64,
    pub pump_events: u64,
    pub first_recv_ms: Option<u64>,
    pub last_recv_ms: u64,
}

impl Metrics {
    pub fn report(&self) -> String {
        let secs = self.first_recv_ms.map_or(0.0, |f| (self.last_recv_ms.saturating_sub(f)) as f64 / 1000.0).max(1e-9);
        let mut rows: Vec<_> = self.rows.iter().collect();
        rows.sort();
        let per_day = |n: u64| n as f64 / secs * 86_400.0;
        let mut s = format!(
            "msgs {} ({:.1}/s of source time), bytes {} ({:.3} MB/s), txs {}, duplicates {}, late {}, block metas {}, reconnects {}, pump events {} (undecoded {} = {:.3}%)\n",
            self.msgs,
            self.msgs as f64 / secs,
            self.bytes,
            self.bytes as f64 / secs / 1e6,
            self.txs,
            self.duplicates,
            self.late,
            self.block_metas,
            self.reconnects,
            self.pump_events,
            self.undecoded_events,
            if self.pump_events == 0 { 0.0 } else { 100.0 * self.undecoded_events as f64 / self.pump_events as f64 }
        );
        for (k, v) in rows {
            s.push_str(&format!("rows {k}: {v} ({:.0}/day)\n", per_day(*v)));
        }
        s
    }
}

pub struct Engine<'a, S: TxSource> {
    pub src: S,
    pub pr: &'a Programs,
    pub store: &'a Store,
    seen: HashMap<[u8; 64], u64>,
    buf: BTreeMap<u64, Vec<TxView>>,
    pub gaps: GapTracker,
    pub metrics: Metrics,
    pub backoff: Backoff,
    pub last_flushed_slot: Option<u64>,
    /// slots that arrived without a block meta are flushed once this far behind the newest
    pub lag_slots: u64,
    newest_slot: u64,
    /// gaps that need an RPC fill (no from_slot replay)
    pub pending_fill: Vec<(u64, u64)>,
    pend_raw: BTreeMap<u64, Vec<TxView>>,
    pend_rows: BTreeMap<(u64, &'static str), Vec<String>>,
    pend_n: usize,
    /// transactions per batched write
    pub batch: usize,
    /// if non-empty, raw is kept only for txs touching these programs (disk); all txs are compacted
    pub raw_programs: Vec<[u8; 32]>,
    pend_hour_n: BTreeMap<u64, u64>,
    pub raw_dropped: u64,
    /// when `sink.cfg` is set (live filter, owner 30 Nov): transfers / program_accounts are NOT written to
    /// staging; only the sink's funding_pos + transfers_neg rows reach the disk
    pub sink: crate::live_sink::LiveSink,
}

fn opt(v: Option<u32>) -> String {
    v.map_or("-".into(), |x| x.to_string())
}

impl<'a, S: TxSource> Engine<'a, S> {
    pub fn new(src: S, pr: &'a Programs, store: &'a Store) -> Self {
        Engine {
            src,
            pr,
            store,
            seen: HashMap::new(),
            buf: BTreeMap::new(),
            gaps: GapTracker::default(),
            metrics: Metrics::default(),
            // 30 Nov: a freed provider slot takes ~20-40 s; 8 polite tries over ~4 min (was 5 tries in ~15 s)
            backoff: Backoff { base_ms: 2_000, max_ms: 60_000, attempt: 0 },
            last_flushed_slot: None,
            lag_slots: 64,
            newest_slot: 0,
            pending_fill: Vec::new(),
            pend_raw: BTreeMap::new(),
            pend_rows: BTreeMap::new(),
            pend_n: 0,
            batch: 2000,
            raw_programs: Vec::new(),
            pend_hour_n: BTreeMap::new(),
            raw_dropped: 0,
            sink: Default::default(),
        }
    }

    /// Run until the source ends (Ok(None)) or `max_msgs`. `sleep` is injected (tests use a no-op).
    pub fn run(&mut self, max_msgs: u64, sleep: &mut dyn FnMut(u64)) -> io::Result<()> {
        self.src.connect(None).map_err(io::Error::other)?;
        // 30 Nov fix: stop after this many disconnects in a row with no message in between (the provider is
        // refusing, e.g. connection slot taken); hammering it only keeps the slot blocked
        const MAX_EMPTY_RECONNECTS: u32 = 8;
        let mut empty_in_row = 0u32;
        while self.metrics.msgs < max_msgs {
            match self.src.next() {
                Ok(Some(m)) => {
                    self.metrics.msgs += 1;
                    empty_in_row = 0;
                    self.backoff.reset();
                    self.on_msg(m)?;
                }
                Ok(None) => break,
                Err(SourceErr::Fatal(e)) => {
                    self.flush_upto(u64::MAX)?;
                    self.write_pending()?;
                    return Err(io::Error::other(e));
                }
                Err(SourceErr::Disconnected(why)) => {
                    self.write_pending()?;
                    self.metrics.reconnects += 1;
                    self.store.log("reconnects.tsv", &format!("{}\t{why}", self.metrics.last_recv_ms))?;
                    empty_in_row += 1;
                    if empty_in_row >= MAX_EMPTY_RECONNECTS {
                        self.flush_upto(u64::MAX)?;
                        self.write_pending()?;
                        return Err(io::Error::other(format!("provider refused {empty_in_row} connects in a row, stopped: {why}")));
                    }
                    let resume = self.last_flushed_slot.map(|s| s + 1);
                    loop {
                        sleep(self.backoff.next_delay());
                        let from = if self.src.supports_from_slot() { resume } else { None };
                        if self.src.connect(from).is_ok() {
                            break;
                        }
                    }
                    if !self.src.supports_from_slot() {
                        if let Some(s) = resume {
                            // filled later by RPC (logged, credits counted) once the next slot is known
                            self.pending_fill.push((s, u64::MAX));
                        }
                    }
                }
            }
        }
        self.flush_upto(u64::MAX)?;
        self.write_pending()?;
        for g in &self.gaps.gaps {
            self.store.log("gaps.tsv", &format!("{}\t{}\tunrecovered", g.0, g.1))?;
        }
        Ok(())
    }

    fn on_msg(&mut self, m: SourceMsg) -> io::Result<()> {
        match m {
            SourceMsg::Tx(tx) => {
                self.metrics.bytes += tx.to_bytes().len() as u64;
                self.metrics.first_recv_ms.get_or_insert(tx.recv_ms);
                self.metrics.last_recv_ms = self.metrics.last_recv_ms.max(tx.recv_ms);
                if self.seen.contains_key(&tx.sig) {
                    self.metrics.duplicates += 1;
                    return Ok(());
                }
                for p in self.pending_fill.iter_mut().filter(|p| p.1 == u64::MAX) {
                    p.1 = tx.slot.saturating_sub(1);
                }
                self.seen.insert(tx.sig, tx.slot);
                if self.last_flushed_slot.is_some_and(|f| tx.slot <= f) {
                    // late arrival for an already flushed slot: kept (never silently dropped), counted
                    self.metrics.late += 1;
                    return self.compact(&tx);
                }
                self.newest_slot = self.newest_slot.max(tx.slot);
                self.buf.entry(tx.slot).or_default().push(*tx);
                // v2 fix: v1 used saturating_sub and flushed slot 0 before it was complete
                if let Some(behind) = self.newest_slot.checked_sub(self.lag_slots) {
                    self.flush_upto(behind)?;
                }
            }
            SourceMsg::BlockMeta { slot, parent_slot, block_time, .. } => {
                self.metrics.block_metas += 1;
                // K29 / K28: chain time of every slot (slot -> block time), so receive times can be checked and
                // replaced by chain time; one row per block meta (~2.5 / s)
                if let Some(bt) = block_time {
                    let now = crate::grpc_live::now_ms();
                    self.store.append_rows("staging", "slot_times", now / crate::types::HOUR, &[format!("{slot}\t{bt}\t{now}")])?;
                }
                self.gaps.on_block_meta(slot, parent_slot);
                self.flush_upto(slot)?;
            }
        }
        Ok(())
    }

    fn flush_upto(&mut self, slot: u64) -> io::Result<()> {
        let keys: Vec<u64> = self.buf.range(..=slot).map(|(k, _)| *k).collect();
        for s in keys {
            let mut txs = self.buf.remove(&s).unwrap_or_default();
            txs.sort_by_key(|t| t.tx_index);
            for tx in &txs {
                self.compact(tx)?;
            }
            self.last_flushed_slot = Some(self.last_flushed_slot.map_or(s, |f| f.max(s)));
        }
        // prune dedupe memory
        if let Some(f) = self.last_flushed_slot {
            self.seen.retain(|_, s| *s + 4 * self.lag_slots > f);
        }
        Ok(())
    }

    fn compact(&mut self, tx: &TxView) -> io::Result<()> {
        let hour = tx.recv_ms / HOUR;
        self.metrics.txs += 1;
        let d = decode(tx, self.pr);
        self.metrics.pump_events += d.pump_events_seen as u64;
        self.metrics.undecoded_events += d.pump_events_undecoded as u64;
        let sig = b58_encode(&tx.sig);
        let bt = tx.block_time.map_or("-".into(), |b| b.to_string());
        let common = |top: u32, inner: Option<u32>| format!("{sig}\t{}\t{}\t{top}\t{}\t{bt}\t{}", tx.slot, tx.tx_index, opt(inner), tx.recv_ms);
        let fee_payer = tx.keys.first().map(|k| b58_encode(k)).unwrap_or_default();
        let signers: Vec<String> = tx.keys.iter().take(tx.n_signers).map(|k| b58_encode(k)).collect();
        let launches: Vec<String> = d
            .creates
            .iter()
            .map(|c| {
                format!(
                    "{}\t{}\t{}\t{}\t{}\t{fee_payer}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    common(c.top, c.inner),
                    b58_encode(&c.mint),
                    b58_encode(&c.bonding_curve),
                    b58_encode(&c.user),
                    b58_encode(&c.creator),
                    signers.join(","),
                    c.variant,
                    c.is_mayhem.map_or("-".into(), |b| b.to_string()),
                    c.quote_mint.map_or("-".into(), |q| b58_encode(&q)),
                    c.non_sol_quote,
                    c.token_total_supply.map_or("-".into(), |x| x.to_string()),
                    crate::decode::PARSER_VERSION
                )
            })
            .collect();
        let trades: Vec<String> = d
            .trades
            .iter()
            .map(|t| {
                format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    common(t.top, t.inner),
                    if t.venue == Venue::Curve { "curve" } else { "amm" },
                    t.mint.map_or("-".into(), |m| b58_encode(&m)),
                    t.pool.map_or("-".into(), |m| b58_encode(&m)),
                    b58_encode(&t.user),
                    t.is_buy,
                    t.quote_amount,
                    t.base_amount,
                    t.price_num,
                    t.price_den,
                    t.liq_lamports,
                    t.truncated
                )
            })
            .collect();
        let transfers: Vec<String> = d.transfers.iter().map(|x| format!("{}\t{}\t{}\t{}\t{:?}", common(x.top, x.inner), b58_encode(&x.from), b58_encode(&x.to), x.lamports, x.kind)).collect();
        let migs: Vec<String> = d.migrations.iter().map(|m| format!("{}\t{}\t{}\t{}", common(0, None), b58_encode(&m.mint), m.pool.map_or("-".into(), |p| b58_encode(&p)), m.event)).collect();
        let pas: Vec<String> = d.program_accounts.iter().map(|a| format!("{sig}\t{}\t{}", tx.slot, b58_encode(a))).collect();
        let filtered = self.sink.cfg.is_some();
        for (t, rows) in [("launches", launches), ("trades", trades), ("transfers", transfers), ("migrations", migs), ("program_accounts", pas)] {
            *self.metrics.rows.entry(t).or_default() += rows.len() as u64;
            if filtered && (t == "transfers" || t == "program_accounts") {
                continue; // counted, never written (sink keeps what is used)
            }
            self.pend_rows.entry((hour, t)).or_default().extend(rows);
        }
        if filtered {
            // watch-only Pump trade txs (s3) do not feed the funding buffer / negatives
            let watch_only = d.creates.is_empty() && tx.keys.iter().any(|k| *k == self.pr.pump_id || *k == self.pr.amm_id);
            for (t, r) in self.sink.on_tx(tx, &d, !watch_only) {
                *self.metrics.rows.entry(t).or_default() += 1;
                self.pend_rows.entry((hour, t)).or_default().push(r);
            }
            if self.sink.watch_dirty {
                self.sink.watch_dirty = false;
                let list: Vec<String> = self.sink.watch.keys().cloned().collect();
                self.src.set_watch(&list);
            }
        }
        if self.raw_programs.is_empty() || tx.keys.iter().any(|k| self.raw_programs.contains(k)) {
            self.pend_raw.entry(hour).or_default().push(tx.clone());
        } else {
            self.raw_dropped += 1;
        }
        *self.pend_hour_n.entry(hour).or_default() += 1;
        self.pend_n += 1;
        if self.pend_n >= self.batch {
            self.write_pending()?;
        }
        Ok(())
    }

    /// Batched writes: raw first, then its count; staging rows, then the compacted count.
    /// A crash between the two counts leaves an unreconciled hour, which blocks raw retention.
    pub fn write_pending(&mut self) -> io::Result<()> {
        let raw = std::mem::take(&mut self.pend_raw);
        let rows = std::mem::take(&mut self.pend_rows);
        let hn = std::mem::take(&mut self.pend_hour_n);
        for (hour, txs) in &raw {
            self.store.append_raw_many(*hour, txs)?;
        }
        for (hour, n) in &hn {
            self.store.count("raw", *hour, *n)?;
        }
        for ((hour, t), r) in &rows {
            self.store.append_rows("staging", t, *hour, r)?;
        }
        for (hour, n) in &hn {
            self.store.count("compacted", *hour, *n)?;
        }
        if self.sink.cfg.is_some() {
            let _ = std::fs::write("reports/intel/live/sink_status.txt", format!("{} {}\n", self.metrics.last_recv_ms, self.sink.report()));
        }
        self.pend_n = 0;
        Ok(())
    }
}

/// In-memory source for tests and for replaying captured raw files.
pub struct VecSource {
    pub items: Vec<Result<SourceMsg, SourceErr>>,
    pub pos: usize,
    pub from_slot: bool,
    pub connects: Vec<Option<u64>>,
}

impl TxSource for VecSource {
    fn connect(&mut self, from_slot: Option<u64>) -> Result<(), String> {
        self.connects.push(from_slot);
        Ok(())
    }
    fn next(&mut self) -> Result<Option<SourceMsg>, SourceErr> {
        if self.pos >= self.items.len() {
            return Ok(None);
        }
        self.pos += 1;
        match std::mem::replace(&mut self.items[self.pos - 1], Err(SourceErr::Fatal("consumed".into()))) {
            Ok(m) => Ok(Some(m)),
            Err(e) => Err(e),
        }
    }
    fn supports_from_slot(&self) -> bool {
        self.from_slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::idl::tests::vendor;

    fn tx(sig: u8, slot: u64, idx: u64) -> TxView {
        TxView { sig: [sig; 64], slot, tx_index: idx, block_time: Some(1), recv_ms: 1000 + slot, success: true, fee: 0, keys: vec![[1; 32]], n_signers: 1, top: vec![], inner: vec![], logs: vec![], pre: vec![0], post: vec![0] }
    }

    #[test]
    fn dedupe_order_gaps_reconnect_reconcile() {
        let root = std::env::temp_dir().join(format!("intel_cap_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let st = Store::open(&root).unwrap();
        let pr = Programs::load(&vendor("pump.json"), &vendor("pump_amm.json")).unwrap();
        let items = vec![
            Ok(SourceMsg::Tx(Box::new(tx(2, 10, 5)))),
            Ok(SourceMsg::Tx(Box::new(tx(1, 10, 1)))),
            Ok(SourceMsg::Tx(Box::new(tx(1, 10, 1)))), // duplicate
            Ok(SourceMsg::BlockMeta { slot: 10, parent_slot: 9, block_time: None, executed_tx_count: 2 }),
            Err(SourceErr::Disconnected("test".into())),
            Ok(SourceMsg::Tx(Box::new(tx(3, 14, 0)))),
            Ok(SourceMsg::BlockMeta { slot: 14, parent_slot: 12, block_time: None, executed_tx_count: 1 }), // 11..12 missing
        ];
        let src = VecSource { items, pos: 0, from_slot: true, connects: vec![] };
        let mut e = Engine::new(src, &pr, &st);
        let mut slept = Vec::new();
        e.run(1000, &mut |ms| slept.push(ms)).unwrap();
        assert_eq!(e.metrics.duplicates, 1);
        assert_eq!(e.metrics.txs, 3);
        assert_eq!(e.gaps.gaps, vec![(11, 12)]);
        assert_eq!(e.src.connects, vec![None, Some(11)]); // resume from last flushed slot + 1
        assert_eq!(slept, vec![2_000]); // first polite backoff step (30 Nov: base 2 s)
        let hour = (1000 + 10) / HOUR;
        let raw = st.read_raw(hour).unwrap();
        assert_eq!(raw.iter().map(|t| t.tx_index).collect::<Vec<_>>(), vec![1, 5, 0]); // ordered within slot
        let (r, c) = st.counts(hour);
        assert_eq!((r, c), (3, 3)); // G3 reconcile
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn early_slots_and_late_arrivals_are_not_dropped() {
        // v1 bug: with newest slot < lag, slot 0 was flushed early and later slot-0 txs were dropped
        let root = std::env::temp_dir().join(format!("intel_cap2_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let st = Store::open(&root).unwrap();
        let pr = Programs::load(&vendor("pump.json"), &vendor("pump_amm.json")).unwrap();
        let items = vec![
            Ok(SourceMsg::Tx(Box::new(tx(1, 0, 0)))),
            Ok(SourceMsg::Tx(Box::new(tx(2, 1, 0)))),
            Ok(SourceMsg::Tx(Box::new(tx(3, 0, 1)))),
            Ok(SourceMsg::BlockMeta { slot: 1, parent_slot: 0, block_time: None, executed_tx_count: 1 }),
            Ok(SourceMsg::Tx(Box::new(tx(4, 0, 2)))), // late: slot 0 already flushed
        ];
        let src = VecSource { items, pos: 0, from_slot: true, connects: vec![] };
        let mut e = Engine::new(src, &pr, &st);
        e.run(1000, &mut |_| {}).unwrap();
        assert_eq!(e.metrics.txs, 4);
        assert_eq!(e.metrics.late, 1);
        assert_eq!(e.metrics.duplicates, 0);
        let _ = std::fs::remove_dir_all(&root);
    }
}
