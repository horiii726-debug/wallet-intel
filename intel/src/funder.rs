//! 06 FUNDER TRACE (owner decision D9): gRPC funding trigger → funder history check (RPC) →
//! deep analysis only for funders that first-funded ≥ `min_creators` Pump.fun creators.
//! Core rule: a funder that never first-funded a creator → verdict NONE → SKIP, cached, no more calls.
//! As-of: a check for a trigger at slot `s` only uses transactions with slot < s.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use crate::codec::b58_encode;
use crate::decode::{decode, Programs};
use crate::txview::TxView;

#[derive(Clone, Debug)]
pub struct SigInfo {
    pub sig: String,
    pub slot: u64,
    pub block_time: Option<i64>,
    pub failed: bool,
}

/// History provider (public RPC in production, an in-memory mock in tests). Newest first.
pub trait History {
    fn sigs(&mut self, addr: &str, limit: usize) -> Vec<SigInfo>;
    fn tx(&mut self, sig: &str) -> Option<TxView>;
    fn calls(&self) -> u64;
}

#[derive(Clone, Copy, Debug)]
pub struct Cfg {
    pub min_fund_lamports: u64,
    /// newest transactions of the funder read per check (06 default 1,000; capped for public RPC)
    pub max_tx: usize,
    pub max_recipients: usize,
    pub min_creators: usize,
    pub infra_max_per_day: f64,
    pub relay_window_slots: u64,
    pub max_hops_up: u32,
    /// oldest transactions of a recipient scanned for a CREATE
    pub x_scan_tx: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verdict {
    None,
    Weak,
    Infra,
    CreatorFunder,
}

#[derive(Clone, Debug)]
pub struct Creation {
    pub x: String,
    pub mint: String,
    pub fund_slot: u64,
    pub create_slot: u64,
    pub fund_lamports: u64,
    pub create_sig: String,
    /// creator's own txs (oldest first) already fetched: reused by the deep analysis
    pub x_txs: Vec<(u64, Option<i64>, TxView)>,
}

#[derive(Clone, Debug)]
pub struct Quick {
    pub funder: String,
    pub verdict: Verdict,
    pub creations: Vec<Creation>,
    pub first_funded: Vec<(String, u64, u64)>,
    pub txs_read: usize,
    pub recipients_checked: usize,
    pub calls: u64,
    pub ms: u128,
    pub via_relay: Option<String>,
    pub oldest: Option<SigInfo>,
}

/// first-fundings in one tx: System transfers whose recipient had pre-balance 0 and post > 0
pub fn first_fundings(tx: &TxView, pr: &Programs) -> Vec<(String, String, u64)> {
    if !tx.success {
        return vec![];
    }
    let d = decode(tx, pr);
    d.transfers
        .iter()
        .filter_map(|x| {
            let i = tx.keys.iter().position(|k| *k == x.to)?;
            (tx.pre.get(i) == Some(&0) && tx.post.get(i).is_some_and(|&p| p > 0)).then(|| (b58_encode(&x.from), b58_encode(&x.to), x.lamports))
        })
        .collect()
}

/// mints created in `tx` where `who` is the creator in the decoded CreateEvent (not just the fee payer)
pub fn creates_by(tx: &TxView, pr: &Programs, who: &str) -> Vec<String> {
    if !tx.success {
        return vec![];
    }
    decode(tx, pr).creates.iter().filter(|c| b58_encode(&c.creator) == who).map(|c| b58_encode(&c.mint)).collect()
}

/// F2 quick check of funder `a` for a trigger at slot `s`.
pub fn quick_check<H: History>(h: &mut H, pr: &Programs, a: &str, s: u64, trigger_lamports: u64, cfg: &Cfg, hops: u32) -> Quick {
    let (c0, t0) = (h.calls(), Instant::now());
    let mut q = Quick { funder: a.to_string(), verdict: Verdict::None, creations: vec![], first_funded: vec![], txs_read: 0, recipients_checked: 0, calls: 0, ms: 0, via_relay: None, oldest: None };
    let sigs: Vec<SigInfo> = h.sigs(a, cfg.max_tx).into_iter().filter(|x| x.slot < s).collect();
    q.oldest = sigs.last().cloned();
    let mut seen_x: HashSet<String> = HashSet::new();
    let newest_t = sigs.first().and_then(|x| x.block_time);
    'outer: for si in sigs.iter().filter(|x| !x.failed) {
        let Some(tx) = h.tx(&si.sig) else { continue };
        q.txs_read += 1;
        for (from, to, lam) in first_fundings(&tx, pr) {
            if from != a || lam < cfg.min_fund_lamports || !seen_x.insert(to.clone()) {
                continue;
            }
            q.first_funded.push((to.clone(), si.slot, lam));
            // INFRA: first-fundings per day over the span read so far
            if q.first_funded.len() >= 20 {
                if let (Some(n), Some(o)) = (newest_t, si.block_time) {
                    let days = ((n - o) as f64 / 86_400.0).max(1.0 / 24.0);
                    if q.first_funded.len() as f64 / days > cfg.infra_max_per_day {
                        q.verdict = Verdict::Infra;
                        break 'outer;
                    }
                }
            }
            if q.recipients_checked >= cfg.max_recipients {
                continue;
            }
            q.recipients_checked += 1;
            let xs: Vec<SigInfo> = h.sigs(&to, 50).into_iter().filter(|x| x.slot < s && !x.failed).collect();
            let mut xtx = Vec::new();
            for xi in xs.iter().rev().take(cfg.x_scan_tx) {
                let Some(t) = h.tx(&xi.sig) else { continue };
                let made = creates_by(&t, pr, &to);
                xtx.push((xi.slot, xi.block_time, t));
                if let Some(m) = made.first() {
                    q.creations.push(Creation { x: to.clone(), mint: m.clone(), fund_slot: si.slot, create_slot: xi.slot, fund_lamports: lam, create_sig: xi.sig.clone(), x_txs: std::mem::take(&mut xtx) });
                    break;
                }
            }
            if q.creations.len() >= cfg.min_creators {
                break 'outer;
            }
        }
        if q.txs_read >= cfg.max_tx {
            break;
        }
    }
    if q.verdict != Verdict::Infra {
        q.verdict = match q.creations.len() {
            0 => Verdict::None,
            n if n < cfg.min_creators => Verdict::Weak,
            _ => Verdict::CreatorFunder,
        };
    }
    // relay blind spot: a young funder that forwards ≥ 80% of its own first funding → check 1 hop up
    if matches!(q.verdict, Verdict::None | Verdict::Weak) && hops < cfg.max_hops_up {
        if let Some(old) = q.oldest.clone() {
            if s.saturating_sub(old.slot) <= cfg.relay_window_slots {
                if let Some(tx) = h.tx(&old.sig) {
                    if let Some((f, _, l)) = first_fundings(&tx, pr).into_iter().find(|(_, to, _)| to == a) {
                        if trigger_lamports as f64 >= 0.8 * l as f64 && f != a {
                            let up = quick_check(h, pr, &f, s, l, cfg, hops + 1);
                            if up.verdict == Verdict::CreatorFunder {
                                q.verdict = Verdict::CreatorFunder;
                                q.creations = up.creations;
                                q.via_relay = Some(f);
                            }
                        }
                    }
                }
            }
        }
    }
    q.calls = h.calls() - c0;
    q.ms = t0.elapsed().as_millis();
    q
}

/// F1 cache + F2 dispatcher. A cached NONE/INFRA verdict costs zero calls.
#[derive(Default)]
pub struct Tracer {
    pub cache: HashMap<String, Verdict>,
    pub hits: u64,
    pub misses: u64,
    pub checks: Vec<Quick>,
}

impl Tracer {
    pub fn process<H: History>(&mut self, h: &mut H, pr: &Programs, a: &str, s: u64, lamports: u64, cfg: &Cfg) -> Verdict {
        if let Some(v) = self.cache.get(a) {
            self.hits += 1;
            return *v;
        }
        self.misses += 1;
        let q = quick_check(h, pr, a, s, lamports, cfg, 0);
        let v = q.verdict;
        self.cache.insert(a.to_string(), v);
        self.checks.push(q);
        v
    }
}
