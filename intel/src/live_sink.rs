//! Live filter + detection sink (owner flow 30 Nov). Same code path for live and for training rows.
//!
//!  [1] FILTER (never enters the scoring machine, only counted): non-plain transfers (swaps / program flow, F1),
//!      busy senders (exchange-like: >= `live_busy_out_per_h` transfers out in the last hour), amount outside
//!      `live_min_sol`..`live_max_sol`.
//!  [2] candidate A → B (0.4–20 SOL): B fresh (pre balance 0) or not.
//!  [3] funder record AS-OF the transfer: A and its funders up to `max_hops` (from the 1 h RAM buffer), each with
//!      its gRPC-built record (creators funded, coins moon / rug / quiet / down, dev first-sell seconds).
//!  [4] score (rule until an ML model passes the tests) → `scores` row for every candidate whose family has a record;
//!      candidates with an unknown funder are only counted (input for the RPC estimate).
//!  Positives (`funding_pos_v2`): transfers into a CREATE's wallet before the create (with the `cand` flag, so the
//!  filter's loss of creator fundings is measurable). Negatives (`transfers_neg_v2`): hash sample of candidates.
//!  Linked coins are followed live (gRPC filter s3) → `coin_outcome`; their result feeds the family records.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::codec::{b58_encode, key32};
use crate::config::Config;
use crate::decode::{Decoded, TradeRow, XferKind, XferRow};
use crate::f1::{classify, facts_from_tx, F1Cfg, XferFacts, F1};
use crate::txview::TxView;

use crate::types::{FEAT_SLOT_S, SLOTS_PER_DAY, SLOT_S};

#[derive(Clone, Debug)]
pub struct SinkCfg {
    pub window_slots: u64,
    pub neg_per_mille: u64,
    pub tol_lamports: u64,
    pub watch_slots: u64,
    pub watch_max: usize,
}

impl SinkCfg {
    pub fn from_config(c: &Config) -> Result<SinkCfg, String> {
        let g = |k: &str| c.get_f64(k).ok_or_else(|| format!("config param {k} missing"));
        Ok(SinkCfg {
            window_slots: (g("live_window_s")? / FEAT_SLOT_S).round() as u64,
            neg_per_mille: g("live_neg_per_mille")? as u64,
            tol_lamports: (g("split_identical_tol_sol")? * 1e9).round() as u64,
            watch_slots: (g("live_watch_s")? / SLOT_S).round() as u64,
            watch_max: g("live_watch_max")? as usize,
        })
    }
}

/// family / outcome / score parameters (config)
#[derive(Clone, Debug)]
pub struct FamCfg {
    pub max_hops: usize,
    pub entry_slots: u64,
    pub moon_x: f64,
    pub good_min_moons: u32,
    pub min_lamports: u64,
    pub max_lamports: u64,
    pub rep_ttl_slots: u64,
    pub busy_out_per_h: usize,
    pub busy_in_per_h: usize,
    pub active_recipient_out: usize,
    pub airdrop_fanout: usize,
    pub watch_min_closed: u32,
    pub moon_lb_min: f64,
    pub bad_rate_max: f64,
    pub skip_min_closed: u32,
    pub rug_last_x: f64,
    pub quiet_max_trades: u32,
    pub down_last_x: f64,
    pub f1: F1Cfg,
    /// unified outcome label (label.rs, K7)
    pub lp: crate::label::LabelParams,
    /// S4 hub rule (K5/K10): >= hub_min_recips unique recipients in 24 h with creator conversion < hub_conv_max
    pub hub_min_recips: usize,
    pub hub_conv_max: f64,
    /// owner 11 Dec: false = the noise rules only flag (no transfer is thrown away; Jito tips excepted)
    pub drop_noise: bool,
    /// paper-trading simulation (owner 30 Nov; NO real buy): track coins whose creator was funded with
    /// p_create >= sim_p_track; BUY if p >= sim_p_min and the creator / family is not bad
    pub sim_p_track: f64,
    pub sim_p_min: f64,
    pub sim_tp_x: f64,
    pub sim_sl_x: f64,
    pub sim_cost: f64,
    pub sim_bad_rug: f64,
}

impl FamCfg {
    pub fn from_config(c: &Config) -> Result<FamCfg, String> {
        let g = |k: &str| c.get_f64(k).ok_or_else(|| format!("config param {k} missing"));
        Ok(FamCfg {
            max_hops: g("max_hops")? as usize,
            entry_slots: (g("live_entry_delay_s")? / SLOT_S).round() as u64,
            moon_x: g("live_moon_x")?,
            good_min_moons: g("live_good_min_moons")? as u32,
            min_lamports: (g("live_min_sol")? * 1e9).round() as u64,
            max_lamports: (g("live_max_sol")? * 1e9).round() as u64,
            rep_ttl_slots: (g("live_rep_ttl_s")? / SLOT_S).round() as u64,
            busy_out_per_h: g("live_busy_out_per_h")? as usize,
            busy_in_per_h: g("live_busy_in_per_h")? as usize,
            active_recipient_out: g("live_active_recipient_out")? as usize,
            airdrop_fanout: g("live_airdrop_fanout")? as usize,
            watch_min_closed: g("live_watch_min_closed")? as u32,
            moon_lb_min: g("live_moon_lb_min")?,
            bad_rate_max: g("live_bad_rate_max")?,
            skip_min_closed: g("live_skip_min_closed")? as u32,
            rug_last_x: g("live_rug_last_x")?,
            quiet_max_trades: g("live_quiet_max_trades")? as u32,
            down_last_x: g("live_down_last_x")?,
            f1: F1Cfg::from_config(c)?,
            lp: crate::label::LabelParams::from_config(c).ok_or("label config missing")?,
            hub_min_recips: g("live_hub_min_recips")? as usize,
            hub_conv_max: g("live_hub_conv_max")?,
            drop_noise: g("live_drop_noise")? > 0.5,
            sim_p_track: g("sim_p_track")?,
            sim_p_min: g("sim_p_min")?,
            sim_tp_x: g("sim_tp_x")?,
            sim_sl_x: g("sim_sl_x")?,
            sim_cost: g("sim_cost")?,
            sim_bad_rug: g("sim_bad_rug")?,
        })
    }
}

/// gRPC-built record of one address (funder or ancestor)
#[derive(Clone, Debug, Default)]
pub struct Rep {
    pub creators: u32,
    pub moons: u32,
    pub finals: u32,
    pub rugs: u32,
    pub quiet: u32,
    pub down: u32,
    /// dev first-sell seconds of the family's coins (capped list, for the median)
    pub dev_sell_s: Vec<f32>,
    pub last_slot: u64,
}

#[derive(Clone)]
struct Held {
    slot: u64,
    /// dq 30 Nov: sig / tx index / receive time, so a funding dropped by a noise rule still has a full key and time
    sig: [u8; 64],
    tx_index: u64,
    recv_ms: u64,
    from: [u8; 32],
    lamports: u64,
    /// feature row, only for candidates (RAM saving on the old PC); others "-"
    row: Option<String>,
    /// filter verdict at transfer time: "keep" or the noise rule that dropped it
    rule: &'static str,
}

#[derive(Clone, Debug)]
struct Coin {
    create_sig: String,
    create_slot: u64,
    dev: [u8; 32],
    family: Vec<[u8; 32]>,
    entry: Option<f64>,
    peak: f64,
    last: f64,
    n_trades: u32,
    dev_sold_s: Option<f64>,
    moon: bool,
    expire: u64,
    /// K7: unified label accumulator; K8: next fixed checkpoint index (CHECKPOINTS)
    acc: crate::label::Acc,
    graduated: bool,
    next_cp: usize,
}

/// one simulated (paper) position; decided at the coin's birth from data known BEFORE it
#[derive(Clone, Debug)]
struct Sim {
    create_slot: u64,
    creator: [u8; 32],
    p: f64,
    decision: &'static str,
    why: String,
    pos: crate::sim::Pos,
    acc: crate::label::Acc,
    expire: u64,
    /// creator's own fastest first sell (history) and our planned exit second (sell BEFORE the creator)
    creator_sell_s: Option<f64>,
}

pub use crate::sim::early_exit_s;

pub fn sim_rules(fc: &FamCfg) -> crate::sim::Rules {
    crate::sim::Rules { entry_delay_s: fc.lp.entry_delay_s, liq_floor_sol: fc.lp.liq_floor_sol, tp_x: fc.sim_tp_x, sl_x: fc.sim_sl_x, cost: fc.sim_cost }
}

/// K25: decision thresholds of the shared `intel::sim::decide` (live and backtest)
pub fn sim_decide_cfg(fc: &FamCfg) -> crate::sim::DecideCfg {
    crate::sim::DecideCfg { p_min: fc.sim_p_min, bad_rug: fc.sim_bad_rug, entry_delay_s: fc.lp.entry_delay_s }
}

/// K8 (30 Nov): every followed coin gets outcome rows at these ages (s after create), not only when it touches 2x
const CHECKPOINTS: [(f64, &str); 4] = [(60.0, "CP60"), (300.0, "CP300"), (1800.0, "CP1800"), (3600.0, "CP3600")];

/// 12 Dec (owner, later the same day): ON again as Algorithm 1 path B so the 79 % of creates made by repeat
/// creators are not missed. Prediction only: rows go to `known_watch`, never to the RAM buy list (tested 12 Dec:
/// precision 91 % at p >= 0.5, but our fast trade on those coins averages about 0 %).
pub const KNOWN_WATCH_ON: bool = true;

/// header of the v2 feature row (feat_row + context columns); T3 (1 Dec): + the 14 netfeat columns (= netfeat::NAMES)
pub const FEAT_HEADER: &str = "sig\tslot\ttx_index\trecv_ms\tfrom\tto\tlamports\tkind\ttop_level\tsender_signed\tprogram_flow\tb_fresh\tn_fresh_in_tx\tn_same_in_tx\ta_pre\ta_post\tb_pre\tb_post\tn_signers\tn_top_ix\tfan_out\tcu_price\tcu_limit\tjito_tip\tnonce\tround_01\tround_001\ta_funded_age_s\ta_out_10m\ta_out_1h\ta_fresh_out_1h\ta_secs_since_prev\tfam_hops\tfam_creators\tfam_moons\tfam_finals\tfam_rugs\tfam_quiet\tfam_down\tfam_dev_sell_med_s\tbest_moon_hop\tb_creates_before\tb_moons_before\tnet_funder_creators_before\tnet_funder_coins_before\tnet_funder_closed_coins\tnet_funder_rug_share\tnet_funder_med_first_sell_s\tnet_funder_serial_max\tnet_recip_launches_before\tnet_recip_serial_24h\tnet_recip_rug_share\tnet_recip_closed_coins\tnet_funder_own_launches\tnet_funder_creators_24h\tnet_funder_last_create_h\tnet_funder_none";

pub const JITO_TIPS: [&str; 8] = [
    "96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5",
    "HFqU5x63VTqvQss8hp11i4wVV8bD44PvwucfZ2bU7gRe",
    "Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY",
    "ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1zt6iGPaS49",
    "DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh",
    "ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt",
    "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL",
    "3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT",
];

/// tx-level extras from the gRPC tx: compute-unit price / limit, Jito tip lamports, durable nonce
pub fn tx_extras(tx: &TxView, d: &Decoded) -> (Option<u64>, Option<u32>, u64, bool) {
    let cb = key32("ComputeBudget111111111111111111111111111111");
    let (mut price, mut limit) = (None, None);
    for ix in &tx.top {
        if tx.keys.get(ix.program_idx as usize).copied() == cb {
            match ix.data.first() {
                Some(2) if ix.data.len() >= 5 => limit = Some(u32::from_le_bytes(ix.data[1..5].try_into().unwrap())),
                Some(3) if ix.data.len() >= 9 => price = Some(u64::from_le_bytes(ix.data[1..9].try_into().unwrap())),
                _ => {}
            }
        }
    }
    let tips: Vec<[u8; 32]> = JITO_TIPS.iter().filter_map(|s| key32(s)).collect();
    let tip: u64 = d.transfers.iter().filter(|x| tips.contains(&x.to)).map(|x| x.lamports).sum();
    let nonce = tx.top.first().is_some_and(|ix| tx.keys.get(ix.program_idx as usize).is_some_and(|p| *p == [0u8; 32]) && ix.data.get(..4) == Some(&[4, 0, 0, 0]));
    (price, limit, tip, nonce)
}

fn bal(tx: &TxView, k: &[u8; 32], post: bool) -> String {
    tx.keys.iter().position(|y| y == k).and_then(|i| if post { tx.post.get(i) } else { tx.pre.get(i) }).map_or("-".into(), |v| v.to_string())
}

/// tx-level part of the feature row (same function for positives, negatives, scores)
pub fn feat_row(tx: &TxView, d: &Decoded, x: &XferRow, f: &XferFacts) -> String {
    let fan_out = d.transfers.iter().filter(|y| y.from == x.from).count();
    let o = |b: Option<bool>| b.map_or("-".into(), |v| (v as u8).to_string());
    let (price, limit, tip, nonce) = tx_extras(tx, d);
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{fan_out}\t{}\t{}\t{tip}\t{}\t{}\t{}",
        b58_encode(&tx.sig),
        tx.slot,
        tx.tx_index,
        tx.recv_ms,
        b58_encode(&x.from),
        b58_encode(&x.to),
        x.lamports,
        x.kind,
        o(f.top_level),
        o(f.sender_signed),
        o(f.program_flow),
        f.b_fresh as u8,
        f.n_fresh_in_tx,
        f.n_same_in_tx,
        bal(tx, &x.from, false),
        bal(tx, &x.from, true),
        bal(tx, &x.to, false),
        bal(tx, &x.to, true),
        tx.n_signers,
        tx.top.len(),
        price.map_or("-".into(), |v| v.to_string()),
        limit.map_or("-".into(), |v| v.to_string()),
        nonce as u8,
        x.lamports.is_multiple_of(100_000_000) as u8,
        x.lamports.is_multiple_of(10_000_000) as u8
    )
}

/// family stats over a chain of addresses (A first)
#[derive(Default, Debug, Clone)]
pub struct FamStats {
    pub hops: usize,
    pub creators: u32,
    pub moons: u32,
    pub finals: u32,
    pub rugs: u32,
    pub quiet: u32,
    pub down: u32,
    pub dev_sell_med: Option<f32>,
    pub best_moon_hop: Option<usize>,
}

#[derive(Default)]
pub struct LiveSink {
    pub cfg: Option<SinkCfg>,
    pub fam_cfg: Option<FamCfg>,
    by_to: HashMap<[u8; 32], VecDeque<Held>>,
    /// sender → slots (+ fresh flag) of its plain transfers out (rhythm, busy detection)
    by_from: HashMap<[u8; 32], VecDeque<(u64, bool)>>,
    order: VecDeque<(u64, [u8; 32], [u8; 32])>,
    pub rep: HashMap<[u8; 32], Rep>,
    /// creating wallet → (creates seen, moons, last slot)
    pub creator_rep: HashMap<[u8; 32], (u32, u32, u64)>,
    coins: HashMap<[u8; 32], Coin>,
    unknown_funders: HashMap<[u8; 32], u64>,
    pub watch: std::collections::BTreeMap<String, u64>,
    pub watch_dirty: bool,
    // counters
    pub n_seen: u64,
    pub n_drop_rule: HashMap<&'static str, u64>,
    pub n_cand: u64,
    pub n_cand_fresh: u64,
    pub n_scored: u64,
    pub n_watch_rows: u64,
    pub n_skip: u64,
    pub n_unknown_new: u64,
    pub n_pos_rows: u64,
    pub n_neg_rows: u64,
    pub n_creates: u64,
    pub n_creates_linked: u64,
    /// G3 at birth (S2): creates whose payer had an earlier launch (own) / whose funding linked a family, either
    pub n_prof_own: u64,
    pub n_prof_fam: u64,
    pub n_prof_any: u64,
    /// S4: senders ftrace found BUSY (>= 500 transfers in its pages) and 24 h unique recipients per sender (cap 256)
    pub hub_busy: HashSet<[u8; 32]>,
    out24: HashMap<[u8; 32], (u64, HashSet<[u8; 32]>)>,
    pub n_hub_cut: u64,
    /// owner 30 Nov: EVERY candidate gets p_create from the CURRENT model (known funder or not); reloaded when CURRENT changes
    pub model: Option<crate::pcreate::Model>,
    /// known-creator model (intel::kfeat) and each wallet's create history; empty model = bucket table
    pub known_logit: Option<(crate::kfeat::Scorer, u64)>,
    pub dev_hist: HashMap<String, crate::kfeat::DevHist>,
    model_checked_ms: u64,
    /// T2 (1 Dec): known-creator watch table (intel::known, written by knowneval only after its held-out gates pass)
    pub known: Option<crate::known::Table>,
    pub known_checked_ms: u64,
    pub n_known_rows: u64,
    /// T3 (1 Dec): local funding network (intel::netfeat), loaded from DuckDB at start, updated by every create,
    /// creator funding and closed coin; feeds the 14 net_* feature columns
    pub net: crate::netfeat::NetIndex,
    /// T5 (1 Dec): creates of the last few slots (mint -> (create slot, fee payer)) for the early-trades table
    pub recent_creates: HashMap<[u8; 32], (u64, [u8; 32])>,
    pub n_early_rows: u64,
    pub n_follow_known: u64,
    pub n_ml_scored: u64,
    feat_ix: Vec<(String, usize)>,
    /// simulation state: best p_create per recipient (72 h), open simulated coins, creator outcome record
    ml_by_to: HashMap<[u8; 32], (f64, u64)>,
    sims: HashMap<[u8; 32], Sim>,
    pub creator_out: HashMap<[u8; 32], (u32, u32)>,
    /// owner 30 Nov: each creator's OWN fastest observed dev first sell (s after create) and how many were seen
    pub creator_sell: HashMap<[u8; 32], (f64, u32)>,
    pub n_sim: HashMap<&'static str, u64>,
    pub n_moons: u64,
    pub n_jito_tx: u64,
    pub n_nonce_tx: u64,
    pub n_watch_full: u64,
    pub n_held_max: usize,
    n_tx: u64,
    pub first_slot: u64,
    /// creator fundings (positives) by the filter verdict they had → "wrongly removed" per rule
    pub n_pos_by_rule: HashMap<&'static str, u64>,
    pub n_verdict: HashMap<&'static str, u64>,
    ftrace_off: usize,
    pub n_ftrace_in: u64,
    /// ftrace history: own counts per address, descendants' summed counts, child → parent (trace-up)
    own: HashMap<[u8; 32], [u32; 6]>,
    desc: HashMap<[u8; 32], [u32; 6]>,
    parent_of: HashMap<[u8; 32], [u8; 32]>,
    tips: Vec<[u8; 32]>,
}

impl LiveSink {
    /// latest funding INTO `w` strictly before `slot_lim` (deque is in slot order → scan from the back)
    fn funder_of(&self, w: &[u8; 32], slot_lim: u64) -> Option<&Held> {
        self.by_to.get(w)?.iter().rev().find(|h| h.slot < slot_lim)
    }

    fn is_busy(&self, a: &[u8; 32], fc: &FamCfg) -> bool {
        self.by_from.get(a).is_some_and(|v| v.len() >= fc.busy_out_per_h)
    }

    /// S4 hub (K5, K10): busy now, or found BUSY by ftrace, or >= hub_min_recips unique recipients in 24 h of which
    /// fewer than hub_conv_max became creators. A hub never passes reputation (30 Nov: Cc3bpP 101 recipients /
    /// 3 created and GJRs4 76 / 1 made 46 % of all WATCH rows, 0 of 115 WATCH recipients created). A funder with
    /// many recipients that mostly create (a deployer's main wallet) is NOT a hub.
    pub fn is_hub(&self, a: &[u8; 32], fc: &FamCfg) -> bool {
        if self.is_busy(a, fc) || self.hub_busy.contains(a) {
            return true;
        }
        let Some((_, s)) = self.out24.get(a) else { return false };
        if s.len() < fc.hub_min_recips {
            return false;
        }
        let conv = s.iter().filter(|r| self.creator_rep.get(*r).is_some_and(|e| e.0 > 0)).count() as f64 / s.len() as f64;
        conv < fc.hub_conv_max
    }

    fn note_out(&mut self, from: [u8; 32], to: [u8; 32], slot: u64) {
        let e = self.out24.entry(from).or_insert_with(|| (slot, HashSet::new()));
        if slot.saturating_sub(e.0) > SLOTS_PER_DAY {
            *e = (slot, HashSet::new()); // new 24 h window
        }
        if e.1.len() < 256 {
            e.1.insert(to);
        }
    }

    /// ancestors of `start` (not including it): its funder, the funder's funder … ≤ max_hops; stops at a cycle
    /// or at a busy (exchange-like) address, which is not part of a family
    fn trace_up(&self, start: [u8; 32], slot_lim: u64, fc: &FamCfg) -> Vec<[u8; 32]> {
        let (mut out, mut cur, mut lim) = (Vec::new(), start, slot_lim);
        for _ in 0..fc.max_hops {
            let Some(h) = self.funder_of(&cur, lim) else { break };
            if h.from == start || out.contains(&h.from) || self.is_hub(&h.from, fc) {
                break;
            }
            out.push(h.from);
            cur = h.from;
            lim = h.slot + 1;
        }
        out
    }

    fn fam_stats(&self, chain: &[[u8; 32]], fc: &FamCfg) -> FamStats {
        let mut s = FamStats { hops: chain.len(), ..Default::default() };
        let mut sells: Vec<f32> = Vec::new();
        for (i, a) in chain.iter().enumerate() {
            let Some(r) = self.rep.get(a) else { continue };
            s.creators += r.creators;
            s.moons += r.moons;
            s.finals += r.finals;
            s.rugs += r.rugs;
            s.quiet += r.quiet;
            s.down += r.down;
            sells.extend(&r.dev_sell_s);
            if r.moons >= fc.good_min_moons && s.best_moon_hop.is_none() {
                s.best_moon_hop = Some(i);
            }
        }
        if !sells.is_empty() {
            sells.sort_by(|a, b| a.partial_cmp(b).unwrap());
            s.dev_sell_med = Some(sells[sells.len() / 2]);
        }
        s
    }

    fn ctx_cols(&self, x: &XferRow, slot: u64, recv_ms: u64, fs: &FamStats) -> String {
        format!("{}\t{}", self.ctx_cols_base(x, slot, fs), self.net_cols(&b58_encode(&x.from), &b58_encode(&x.to), recv_ms))
    }

    /// T3: the 14 netfeat columns of funder -> recipient at recv_ms (the same function the training data uses)
    fn net_cols(&self, from: &str, to: &str, recv_ms: u64) -> String {
        self.net.feats(from, to, recv_ms).iter().map(|v| format!("{v}")).collect::<Vec<_>>().join("\t")
    }

    fn ctx_cols_base(&self, x: &XferRow, slot: u64, fs: &FamStats) -> String {
        let outs = self.by_from.get(&x.from);
        let o10 = outs.map_or(0, |v| v.iter().filter(|(s, _)| *s + 1500 > slot).count());
        let o1h = outs.map_or(0, |v| v.len());
        let ofr = outs.map_or(0, |v| v.iter().filter(|(_, f)| *f).count());
        let prev = outs.and_then(|v| v.back()).map_or("-".into(), |(s, _)| format!("{:.1}", (slot - s) as f64 * FEAT_SLOT_S));
        let age = self.funder_of(&x.from, slot).map_or("-".into(), |h| format!("{:.1}", (slot - h.slot) as f64 * FEAT_SLOT_S));
        let (bc, bm) = self.creator_rep.get(&x.to).map_or((0, 0), |r| (r.0, r.1));
        format!(
            "{age}\t{o10}\t{o1h}\t{ofr}\t{prev}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{bc}\t{bm}",
            fs.hops,
            fs.creators,
            fs.moons,
            fs.finals,
            fs.rugs,
            fs.quiet,
            fs.down,
            fs.dev_sell_med.map_or("-".into(), |v| format!("{v:.1}")),
            fs.best_moon_hop.map_or("-".into(), |v| v.to_string())
        )
    }

    /// read NEW rows of data/intel/ftrace/funder_history.tsv (fast history investigation) into the records.
    /// Columns: funder status n_sigs txs_read recipients creators coins finals moons rugs quiet down moon_lb
    /// dev_sell_med_s verdict calls secs. Only OK / PARTIAL rows; BUSY funders get a busy marker (no family).
    pub fn ingest_ftrace(&mut self, slot: u64) {
        let path = "data/intel/ftrace/funder_history.tsv";
        let Ok(txt) = std::fs::read_to_string(path) else { return };
        if txt.len() <= self.ftrace_off {
            return;
        }
        let new = &txt[self.ftrace_off..];
        let Some(end) = new.rfind('\n') else { return };
        for l in new[..=end].lines() {
            let f: Vec<&str> = l.split('\t').collect();
            // K3 states (30 Nov) + old OK; RECHECK = counts recomputed after OPEN coins closed (K4)
            if f.len() >= 2 && matches!(f[1], "BUSY" | "BUSY_LIMITED") {
                if let Some(a) = key32(f[0]) {
                    self.hub_busy.insert(a); // S4: ftrace saw >= 500 transfers in its pages
                }
                continue;
            }
            if f.len() < 15 || !matches!(f[1], "OK" | "PARTIAL" | "COMPLETE" | "NO_RELEVANT_HISTORY_FOUND" | "RECHECK") {
                continue;
            }
            let Some(a) = key32(f[0]) else { continue };
            let n = |i: usize| f[i].parse::<u32>().unwrap_or(0);
            // own counts (creators, finals, moons, rugs, quiet, down) of this address from its history
            let own = [n(5), n(7), n(8), n(9), n(10), n(11)];
            let repeat = self.own.insert(a, own).is_some();
            if let Some(p) = f.get(17).and_then(|p| key32(p)) {
                if p != a {
                    self.parent_of.insert(a, p);
                }
            }
            if let Ok(s) = f[13].parse::<f32>() {
                let r = self.rep.entry(a).or_default();
                if r.dev_sell_s.len() < 50 {
                    r.dev_sell_s.push(s);
                }
            }
            self.refresh_rep(a, slot);
            if repeat {
                // re-trace / recheck of a known funder: no second propagation to its ancestors (no double count;
                // the ancestor sums are rebuilt honestly in S4)
                self.n_ftrace_in += 1;
                continue;
            }
            // family = sum up the chain: this address's own + descendants' counts go to every KNOWN ancestor once
            let d = self.desc.get(&a).copied().unwrap_or_default();
            let total: [u32; 6] = std::array::from_fn(|i| own[i] + d[i]);
            let (mut cur, mut hops) = (a, 0);
            while let Some(&p) = self.parent_of.get(&cur) {
                // S4: no ancestor credit through a hub (K5)
                if p == a || hops >= self.fam_cfg.as_ref().map_or(5, |f| f.max_hops) || self.hub_busy.contains(&p) || self.hub_busy.contains(&cur) {
                    break;
                }
                let e = self.desc.entry(p).or_default();
                for i in 0..6 {
                    e[i] += total[i];
                }
                self.refresh_rep(p, slot);
                cur = p;
                hops += 1;
            }
            self.n_ftrace_in += 1;
        }
        self.ftrace_off += end + 1;
    }

    /// record of `a` = max(what the stream saw, own history + descendants' history)
    fn refresh_rep(&mut self, a: [u8; 32], slot: u64) {
        let o = self.own.get(&a).copied().unwrap_or_default();
        let d = self.desc.get(&a).copied().unwrap_or_default();
        let t: [u32; 6] = std::array::from_fn(|i| o[i] + d[i]);
        let r = self.rep.entry(a).or_default();
        r.creators = r.creators.max(t[0]);
        r.finals = r.finals.max(t[1]);
        r.moons = r.moons.max(t[2]);
        r.rugs = r.rugs.max(t[3]);
        r.quiet = r.quiet.max(t[4]);
        r.down = r.down.max(t[5]);
        r.last_slot = r.last_slot.max(slot);
    }

    /// restart seed from DuckDB rows (family_links / coin_outcome); kind "L" link, "MOON", "FINAL"
    pub fn seed(&mut self, kind: &str, slot: u64, wallet: Option<[u8; 32]>, family: &[[u8; 32]], peak_x: Option<f64>, last_x: Option<f64>, n_trades: u32, dev_sell: Option<f32>) {
        let Some(fc) = self.fam_cfg.clone() else { return };
        for a in family {
            let r = self.rep.entry(*a).or_default();
            r.last_slot = r.last_slot.max(slot);
            match kind {
                "L" => r.creators += 1,
                "MOON" => r.moons += 1,
                "FINAL" => {
                    r.finals += 1;
                    classify_final(r, peak_x, last_x, n_trades, &fc);
                    if let Some(s) = dev_sell {
                        if r.dev_sell_s.len() < 50 {
                            r.dev_sell_s.push(s);
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(w) = wallet {
            let e = self.creator_rep.entry(w).or_insert((0, 0, 0));
            e.2 = e.2.max(slot);
            match kind {
                // S2: own launches come from "C" rows (every create in launches); "L" (family link) no longer counts
                // here, it would double-count linked creates
                "C" => e.0 += 1,
                "MOON" => e.1 += 1,
                _ => {}
            }
        }
    }

    /// one `known_watch` row (store header "known_watch"): the dev just created its k-th coin; p_next = P(it creates
    /// again within horizon_s) from the installed table; None when no table is installed
    #[allow(clippy::too_many_arguments)]
    fn known_row(&mut self, sig: &[u8; 64], slot: u64, recv_ms: u64, mint: &[u8; 32], dev: &[u8; 32], k: u32, facts: [f64; crate::kfeat::NT]) -> Option<String> {
        let wallet = b58_encode(dev);
        let h = self.dev_hist.entry(wallet.clone()).or_default();
        h.push_tx(recv_ms, facts);
        // the model sees the whole stored history of the wallet; the table only knows k counted by this process
        let (k, p, horizon_s) = match &self.known_logit {
            Some((m, horizon_s)) => (h.k, m.p(&h.full()), *horizon_s),
            None => {
                let t = self.known.as_ref()?;
                (k, t.p(k), t.horizon_s)
            }
        };
        Some(format!("{}\t{slot}\t{recv_ms}\t{}\t{wallet}\t{k}\t{p:.6}\t{horizon_s}", b58_encode(sig), b58_encode(mint)))
    }

    /// creator outcome record (labelled coins, rugs) from data/intel/profiles/creator_profiles.tsv (profiles)
    pub fn load_profiles(&mut self) -> usize {
        let txt = std::fs::read_to_string("data/intel/profiles/creator_profiles.tsv").unwrap_or_default();
        for l in txt.lines().skip(1) {
            let f: Vec<&str> = l.split('\t').collect();
            if let (Some(c), Some(n), Some(r)) = (f.first().and_then(|x| key32(x)), f.get(7).and_then(|x| x.parse::<f64>().ok()), f.get(9).and_then(|x| x.parse::<f64>().ok())) {
                if n > 0.0 {
                    self.creator_out.insert(c, (n as u32, r as u32));
                }
                if let Some(ms) = f.get(19).and_then(|x| x.parse::<f64>().ok()) {
                    self.creator_sell.insert(c, (ms, f.get(20).and_then(|x| x.parse().ok()).unwrap_or(1)));
                }
            }
        }
        self.creator_out.len()
    }

    /// p_create of one candidate row (FEAT_HEADER + context columns); the CURRENT model is re-read every 10 min
    fn ml_score(&mut self, row: &str, now_ms: u64) -> Option<(f64, String)> {
        if now_ms.saturating_sub(self.model_checked_ms) > 600_000 {
            self.model_checked_ms = now_ms;
            let cur = std::fs::read_to_string("data/intel/models/CURRENT").unwrap_or_default();
            if self.model.as_ref().is_none_or(|m| m.file != cur.trim()) {
                self.model = crate::pcreate::Model::load_current();
            }
        }
        let m = self.model.as_ref()?;
        if self.feat_ix.is_empty() {
            // the candidate row = feat_row + ctx_cols = exactly the FEAT_HEADER columns
            self.feat_ix = FEAT_HEADER.split('\t').enumerate().map(|(i, c)| (c.to_string(), i)).collect();
        }
        let v: Vec<&str> = row.split('\t').collect();
        let ix = &self.feat_ix;
        let x = crate::pcreate::feats(&|k: &str| ix.iter().find(|c| c.0 == k).and_then(|c| v.get(c.1)).map(|s| s.to_string()));
        self.n_ml_scored += 1;
        Some((m.score(&x), m.file.rsplit(['/', '\\']).next().unwrap_or(&m.file).to_string()))
    }

    /// K8: outcome rows of every followed coin at the fixed ages of CHECKPOINTS (each emitted once)
    fn checkpoint_rows(&mut self, slot: u64, horizon_s: f64, lp: &crate::label::LabelParams) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        for (m, co) in self.coins.iter_mut() {
            while co.next_cp < CHECKPOINTS.len() && slot.saturating_sub(co.create_slot) as f64 * SLOT_S >= CHECKPOINTS[co.next_cp].0 {
                let name = CHECKPOINTS[co.next_cp].1;
                co.next_cp += 1;
                out.push(("coin_outcome", outcome_row(name, m, co, slot, horizon_s, lp)));
            }
        }
        out
    }

    /// one decoded tx → rows to write: (table, row)
    pub fn on_tx(&mut self, tx: &TxView, d: &Decoded, hold_transfers: bool) -> Vec<(&'static str, String)> {
        let (Some(c), Some(fc)) = (self.cfg.clone(), self.fam_cfg.clone()) else { return vec![] };
        let mut out = Vec::new();
        if self.first_slot == 0 {
            self.first_slot = tx.slot;
        }
        let before = self.watch.len();
        self.watch.retain(|_, exp| *exp > tx.slot);
        if self.watch.len() != before {
            self.watch_dirty = true;
        }
        // ---- creates: positives, family link, start following the coin
        for cr in &d.creates {
            self.n_creates += 1;
            let mut wallets: Vec<[u8; 32]> = tx.keys.iter().take(tx.n_signers).copied().collect();
            for w in [cr.user, cr.creator] {
                if !wallets.contains(&w) {
                    wallets.push(w);
                }
            }
            let payer = wallets[0];
            let ce = self.creator_rep.entry(payer).or_insert((0, 0, 0));
            let own_before = ce.0 > 0;
            ce.0 += 1;
            ce.2 = tx.slot;
            let k_now = ce.0;
            // T2 (1 Dec): Algorithm 1 path B, the known-creator watch: this wallet's next create, P from creates so far
            if self.known_checked_ms == 0 || tx.recv_ms.saturating_sub(self.known_checked_ms) > 600_000 {
                self.known_checked_ms = tx.recv_ms.max(1);
                self.known = crate::known::Table::load_current();
                self.known_logit = crate::kfeat::load_current();
            }
            let facts = crate::kfeat::tx_feats(cr.is_mayhem == Some(true), cr.non_sol_quote, tx.n_signers, cr.user != payer, cr.creator != payer, tx.tx_index);
            // 11 Dec (owner): the only way in is a transfer (Algorithm 1); the known-creator rows are switched off
            if KNOWN_WATCH_ON {
                if let Some(row) = self.known_row(&tx.sig, tx.slot, tx.recv_ms, &cr.mint, &payer, k_now, facts) {
                    self.n_known_rows += 1;
                    out.push(("known_watch", row));
                }
            }
            let mut linked: Option<[u8; 32]> = None;
            for w in &wallets {
                if let Some(v) = self.by_to.get(w) {
                    for h in v.iter().filter(|h| h.slot < tx.slot) {
                        // owner flow: only CLEAN fundings (passed every noise rule) start a family / a live watch;
                        // all fundings are still written as positives (with their rule) for the ML
                        if h.rule == "keep" {
                            linked.get_or_insert(*w);
                        }
                        self.n_pos_rows += 1;
                        *self.n_pos_by_rule.entry(h.rule).or_default() += 1;
                        let row = h.row.clone().unwrap_or_else(|| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}", b58_encode(&h.sig), h.slot, h.tx_index, h.recv_ms, b58_encode(&h.from), b58_encode(w), h.lamports));
                        out.push(("funding_pos_v2", format!("{}\t{}\t{}\t{}\t{}\t{row}", b58_encode(&tx.sig), tx.slot, b58_encode(&cr.mint), b58_encode(w), h.rule)));
                    }
                }
            }
            // T5: remember the create for the early-trades table (slot 0 .. EARLY_SLOTS)
            self.recent_creates.insert(cr.mint, (tx.slot, payer));
            // T3: the same events the offline index reads (launches: fee payer / creator / user; funding_pos_v2 rows)
            let mint_s = b58_encode(&cr.mint);
            for w in [payer, cr.creator, cr.user] {
                self.net.add_launch(&b58_encode(&w), tx.recv_ms, &mint_s);
            }
            for w in &wallets {
                if let Some(v) = self.by_to.get(w) {
                    for h in v.iter().filter(|h| h.slot < tx.slot) {
                        self.net.add_funding(&b58_encode(&h.from), &b58_encode(w), h.recv_ms, h.lamports as f64 / 1e9);
                    }
                }
            }
            // ---- paper-trading decision at birth (owner 30 Nov): only data known before this create is used
            let best = wallets.iter().filter_map(|w| self.ml_by_to.get(w).filter(|e| tx.slot.saturating_sub(e.1) <= 648_000).map(|e| e.0)).fold(f64::NAN, f64::max);
            if best.is_finite() && best >= fc.sim_p_track && !self.sims.contains_key(&cr.mint) {
                let (fin, rugs) = self.creator_out.get(&payer).copied().unwrap_or((0, 0));
                let fam_verdict = linked.and_then(|w| self.by_to.get(&w).and_then(|v| v.iter().rev().find(|h| h.slot < tx.slot && h.rule == "keep")).map(|h| h.from)).map(|f0| {
                    let mut ch = vec![f0];
                    ch.extend(self.trace_up(f0, tx.slot, &fc));
                    quality_verdict(&ch, &self.rep, &fc).0
                });
                // K25 (file 11): the ONE decision function shared with the backtest (intel::sim::decide)
                let cs = self.creator_sell.get(&payer).map(|x| x.0);
                let din = crate::sim::DecideIn { p: best, creator_finished: fin, creator_rugs: rugs, creator_min_sell_s: cs, family_verdict: fam_verdict };
                let (decision, exit_t, why) = crate::sim::decide(&din, &sim_decide_cfg(&fc));
                *self.n_sim.entry(decision).or_default() += 1;
                self.sims.insert(cr.mint, Sim { create_slot: tx.slot, creator: payer, p: best, decision, why, pos: crate::sim::Pos::new(exit_t), acc: Default::default(), expire: tx.slot + c.watch_slots, creator_sell_s: cs });
                if self.watch.len() < c.watch_max {
                    self.watch.insert(b58_encode(&cr.bonding_curve), tx.slot + c.watch_slots);
                    self.watch_dirty = true;
                }
            }
            self.n_prof_own += own_before as u64;
            self.n_prof_fam += linked.is_some() as u64;
            self.n_prof_any += (own_before || linked.is_some()) as u64;
            let Some(w0) = linked else {
                // T5 (1 Dec): a KNOWN creator's coin is followed too, even without a clean funding (88 % of coins were
                // never followed; their outcome is the label of the execution ML). No family link is written.
                if own_before && !self.coins.contains_key(&cr.mint) && self.watch.len() < c.watch_max {
                    self.watch.insert(b58_encode(&cr.bonding_curve), tx.slot + c.watch_slots);
                    self.watch_dirty = true;
                    self.n_follow_known += 1;
                    self.coins.insert(cr.mint, Coin { create_sig: b58_encode(&tx.sig), create_slot: tx.slot, dev: payer, family: vec![], entry: None, peak: 0.0, last: 0.0, n_trades: 0, dev_sold_s: None, moon: false, expire: tx.slot + c.watch_slots, acc: Default::default(), graduated: false, next_cp: 0 });
                }
                continue;
            };
            self.n_creates_linked += 1;
            if self.watch.len() < c.watch_max {
                self.watch.insert(b58_encode(&cr.bonding_curve), tx.slot + c.watch_slots);
                self.watch_dirty = true;
            } else {
                self.n_watch_full += 1;
            }
            let h0 = self.by_to.get(&w0).and_then(|v| v.iter().rev().find(|h| h.slot < tx.slot && h.rule == "keep")).cloned().unwrap();
            let mut fam = vec![h0.from];
            if self.is_hub(&h0.from, &fc) {
                fam.clear(); // funded straight from an exchange-like sender / hub: no family trail
            } else {
                fam.extend(self.trace_up(h0.from, h0.slot + 1, &fc));
            }
            let r0 = self.fam_stats(&fam, &fc);
            out.push((
                "family_links",
                format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    b58_encode(&tx.sig),
                    tx.slot,
                    b58_encode(&cr.mint),
                    b58_encode(&w0),
                    h0.lamports,
                    fam.len(),
                    fam.iter().map(|a| b58_encode(a)).collect::<Vec<_>>().join(","),
                    r0.creators,
                    r0.moons
                ),
            ));
            for a in &fam {
                let r = self.rep.entry(*a).or_default();
                r.creators += 1;
                r.last_slot = tx.slot;
            }
            self.coins.insert(cr.mint, Coin { create_sig: b58_encode(&tx.sig), create_slot: tx.slot, dev: w0, family: fam, entry: None, peak: 0.0, last: 0.0, n_trades: 0, dev_sold_s: None, moon: false, expire: tx.slot + c.watch_slots, acc: Default::default(), graduated: false, next_cp: 0 });
        }
        // ---- trades of followed coins → live outcome (and the paper positions)
        for t in &d.trades {
            let Some(m) = t.mint else { continue };
            // T5 (1 Dec): every trade in the first slots of every coin (block-0 / block-1 entry research: snipers,
            // bundles, our realistic entry price). Needs the full Pump trade stream (`live capture <min> detectfull`).
            if let Some(&(cs, dev)) = self.recent_creates.get(&m) {
                if tx.slot.saturating_sub(cs) <= EARLY_SLOTS {
                    self.n_early_rows += 1;
                    out.push(("early_trades", early_row(&m, cs, tx.slot, tx.tx_index, &tx.sig, t, t.user == dev)));
                }
            }
            if let Some(s) = self.sims.get_mut(&m) {
                if t.price_den > 0 {
                    let (ts, px, liq) = ((tx.slot.saturating_sub(s.create_slot)) as f64 * SLOT_S, t.price_num as f64 / t.price_den as f64, t.liq_lamports as f64 / 1e9);
                    s.acc.push(ts, px, liq, t.user == s.creator, t.is_buy, &fc.lp);
                    s.pos.step(ts, px, liq, t.user == s.creator && !t.is_buy, &sim_rules(&fc));
                }
            }
            let Some(co) = self.coins.get_mut(&m) else { continue };
            if t.price_den == 0 {
                continue;
            }
            let p = t.price_num as f64 / t.price_den as f64;
            co.n_trades += 1;
            if t.user == co.dev && !t.is_buy && co.dev_sold_s.is_none() {
                co.dev_sold_s = Some((tx.slot - co.create_slot) as f64 * SLOT_S);
            }
            if co.entry.is_none() && tx.slot >= co.create_slot + fc.entry_slots {
                co.entry = Some(p);
            }
            if co.entry.is_some() {
                co.peak = co.peak.max(p);
                co.last = p;
            }
            co.acc.push((tx.slot - co.create_slot) as f64 * SLOT_S, p, t.liq_lamports as f64 / 1e9, t.user == co.dev, t.is_buy, &fc.lp);
            if co.entry.is_some() {
                // K7: MOON only at a LIQUID peak (real SOL >= floor), not a nominal price on an empty curve
                if !co.moon && co.acc.peak_x().is_some_and(|x| x >= fc.moon_x) {
                    co.moon = true;
                    self.n_moons += 1;
                    for a in co.family.clone() {
                        let r = self.rep.entry(a).or_default();
                        r.moons += 1;
                        r.last_slot = tx.slot;
                    }
                    if let Some(ce) = self.creator_rep.get_mut(&co.dev) {
                        ce.1 += 1;
                    }
                    out.push(("coin_outcome", outcome_row("MOON", &m, co, tx.slot, c.watch_slots as f64 * SLOT_S, &fc.lp)));
                }
            }
        }
        for m in &d.migrations {
            if let Some(co) = self.coins.get_mut(&m.mint) {
                co.graduated = true;
            }
        }
        // K8: fixed checkpoints for every followed coin
        let horizon_s = c.watch_slots as f64 * SLOT_S;
        out.extend(self.checkpoint_rows(tx.slot, horizon_s, &fc.lp));
        let sim_done: Vec<[u8; 32]> = self.sims.iter().filter(|(_, s)| s.expire <= tx.slot).map(|(m, _)| *m).collect();
        for m in sim_done {
            let s = self.sims.remove(&m).unwrap();
            let o = s.acc.finish(false, c.watch_slots as f64 * SLOT_S, c.watch_slots as f64 * SLOT_S, &fc.lp);
            let cls = o.label.map_or("open", |l| l.class());
            let e = self.creator_out.entry(s.creator).or_insert((0, 0));
            e.0 += 1;
            e.1 += (cls == "rug") as u32;
            if let Some(ds) = o.dev_first_sell_s {
                let cs = self.creator_sell.entry(s.creator).or_insert((ds, 0));
                cs.0 = cs.0.min(ds);
                cs.1 += 1;
            }
            let (x, why, pnl) = s.pos.close(&sim_rules(&fc));
            let model = self.model.as_ref().map_or("-".to_string(), |m| m.file.rsplit(['/', '\\']).next().unwrap_or(&m.file).to_string());
            out.push(("sim_trades", format!("{}\t{}\t{}\t{:.6}\t{}\t{}\t{}\t{x:.4}\t{why}\t{pnl:.4}\t{}\t{model}\t{}\t{}\t{}\t{}", b58_encode(&m), b58_encode(&s.creator), s.create_slot, s.p, s.decision, s.why, s.pos.entry.map_or("-".into(), |e| format!("{e:.6e}")), o.label.map_or("-", |l| l.name()), s.creator_sell_s.map_or("-".into(), |v| format!("{v:.1}")), s.pos.exit_t.map_or("-".into(), |v| format!("{v:.1}")), o.dev_first_sell_s.map_or("-".into(), |v| format!("{v:.1}")), s.create_slot + s.pos.exit_at_s.map_or(c.watch_slots, |v| (v / SLOT_S).ceil() as u64))));
        }
        let done: Vec<[u8; 32]> = self.coins.iter().filter(|(_, co)| co.expire <= tx.slot).map(|(m, _)| *m).collect();
        for m in done {
            let co = self.coins.remove(&m).unwrap();
            // T3: closed coin outcome into the network index (offline: creator_coin_behavior of followed coins)
            let fin = co.acc.finish(co.graduated, horizon_s, horizon_s, &fc.lp);
            let class = fin.label.map_or("", |l| l.class());
            let bad = matches!(class, "rug" | "quiet" | "down") || fin.drained;
            self.net.add_behaviour(&b58_encode(&m), tx.recv_ms.saturating_sub(7_200_000), class == "rug", co.dev_sold_s, fin.peak_x.unwrap_or(0.0), bad);
            for a in &co.family {
                let r = self.rep.entry(*a).or_default();
                r.finals += 1;
                // K7: the unified label decides the class (moons were counted at the MOON event)
                match co.acc.finish(co.graduated, horizon_s, horizon_s, &fc.lp).label.map(|l| l.class()) {
                    Some("rug") => r.rugs += 1,
                    Some("quiet") => r.quiet += 1,
                    Some("down") => r.down += 1,
                    _ => {}
                }
                if let Some(s) = co.dev_sold_s {
                    if r.dev_sell_s.len() < 50 {
                        r.dev_sell_s.push(s as f32);
                    }
                }
            }
            out.push(("coin_outcome", outcome_row("FINAL", &m, &co, tx.slot, horizon_s, &fc.lp)));
        }
        self.recent_creates.retain(|_, v| tx.slot.saturating_sub(v.0) <= EARLY_SLOTS + 5);
        // ---- transfers: [1] filter, [2] candidate, [3] record as-of, [4] score
        let (_, _, tip, nonce) = tx_extras(tx, d);
        self.n_jito_tx += (tip > 0) as u64;
        self.n_nonce_tx += nonce as u64;
        for x in d.transfers.iter().filter(|x| hold_transfers && matches!(x.kind, XferKind::Transfer | XferKind::TransferWithSeed)) {
            self.n_seen += 1;
            let f = facts_from_tx(tx, d, x, c.tol_lamports);
            if self.tips.is_empty() {
                self.tips = JITO_TIPS.iter().filter_map(|s| key32(s)).collect();
            }
            // noise rules, cheapest first; each is counted (dropped) and kept on positives (wrongly removed)
            let fan_out = d.transfers.iter().filter(|y| y.from == x.from).count();
            let drop: Option<&'static str> = if self.tips.contains(&x.to) {
                Some("jito_tip")
            } else if x.lamports < fc.min_lamports {
                Some("below_min")
            } else if x.lamports > fc.max_lamports {
                Some("above_max")
            } else if self.is_busy(&x.from, &fc) {
                Some("busy_sender")
            } else if self.by_to.get(&x.to).is_some_and(|v| v.len() >= fc.busy_in_per_h) {
                Some("busy_recipient")
            } else if self.by_from.get(&x.to).is_some_and(|v| v.len() >= fc.active_recipient_out) {
                Some("active_recipient")
            } else if fan_out >= fc.airdrop_fanout {
                Some("airdrop_fanout")
            } else if self.by_to.get(&x.from).is_some_and(|v| v.iter().any(|h| h.from == x.to)) {
                Some("return_flow")
            } else {
                match classify(&f, &fc.f1) {
                    F1::Drop(r) => Some(r),
                    _ => None,
                }
            };
            // owner 11 Dec: no data is thrown away. The noise rules are still computed, counted and kept in
            // transfers_sample, but with live_drop_noise = 0 only Jito tips are dropped: every other transfer is a
            // candidate and ML-1 learns the noise from its features (sender / recipient counts, fan-out, flows)
            let rule = drop;
            let drop = if fc.drop_noise || rule == Some("jito_tip") { rule } else { None };
            // S5 (30 Nov): 0.5 % hash sample of EVERY plain transfer with the rule that decided it, so precision per
            // amount band / rule can be replayed (rejected transfers were never stored before)
            let hs = u64::from_le_bytes(tx.sig[8..16].try_into().unwrap()) ^ u64::from_le_bytes(x.to[8..16].try_into().unwrap());
            if hs % 1000 < 5 {
                out.push(("transfers_sample", format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", b58_encode(&tx.sig), tx.slot, tx.recv_ms, b58_encode(&x.from), b58_encode(&x.to), x.lamports, rule.unwrap_or("keep"), f.b_fresh as u8)));
            }
            // owner 30 Nov (RPC history off): local history index of every plain SOL transfer >= 0.01 SOL (not Jito tips)
            if x.lamports >= 10_000_000 && drop != Some("jito_tip") {
                out.push(("xfer_index", format!("{}\t{}\t{}\t{}\t{}\t{}", tx.slot, tx.tx_index, tx.recv_ms, b58_encode(&x.from), b58_encode(&x.to), x.lamports)));
            }
            let mut held_row = None;
            if let Some(r) = rule {
                *self.n_drop_rule.entry(r).or_default() += 1;
            }
            if drop.is_none() {
                self.n_cand += 1;
                self.n_cand_fresh += f.b_fresh as u64;
                // S4: a hub sender starts no family (chain empty -> verdict HUB, no reputation through it)
                let hub_sender = self.is_hub(&x.from, &fc);
                let mut chain = if hub_sender { vec![] } else { vec![x.from] };
                if !hub_sender {
                    chain.extend(self.trace_up(x.from, tx.slot, &fc));
                }
                self.n_hub_cut += hub_sender as u64;
                // continue above the 1 h RAM window with parents learned by ftrace (history), up to max_hops
                while !chain.is_empty() && chain.len() <= fc.max_hops {
                    let Some(&p) = self.parent_of.get(chain.last().unwrap()) else { break };
                    if chain.contains(&p) || self.is_hub(&p, &fc) {
                        break;
                    }
                    chain.push(p);
                }
                let fs = self.fam_stats(&chain, &fc);
                let row = format!("{}\t{}", feat_row(tx, d, x, &f), self.ctx_cols(x, tx.slot, tx.recv_ms, &fs));
                let p_ml = self.ml_score(&row, tx.recv_ms);
                if let Some((p, _)) = &p_ml {
                    let e = self.ml_by_to.entry(x.to).or_insert((0.0, tx.slot));
                    if *p >= e.0 || tx.slot.saturating_sub(e.1) > 648_000 {
                        *e = (*p, tx.slot);
                    }
                }
                if let Some((p, file)) = &p_ml {
                    // every score >= sim_p_track is stored; below it a 2 % hash sample (column sample_per_mille = 20)
                    let hs2 = u64::from_le_bytes(tx.sig[16..24].try_into().unwrap()) ^ u64::from_le_bytes(x.to[16..24].try_into().unwrap());
                    let spm = if *p >= fc.sim_p_track { 1000 } else { 20 };
                    if spm == 1000 || hs2 % 1000 < 20 {
                        out.push(("ml_scores", format!("{p:.6}\t{file}\t{}\t{}\t{}\t{}\t{}\t{}\t{spm}", b58_encode(&tx.sig), tx.recv_ms, b58_encode(&x.from), b58_encode(&x.to), x.lamports, (fs.creators > 0) as u8)));
                    }
                }
                let hsh = u64::from_le_bytes(tx.sig[..8].try_into().unwrap()) ^ u64::from_le_bytes(x.to[..8].try_into().unwrap());
                if hsh % 1000 < c.neg_per_mille {
                    self.n_neg_rows += 1;
                    out.push(("transfers_neg_v2", row.clone()));
                }
                if fs.creators > 0 {
                    // owner 30 Nov: only QUALITY families are stored. Judged per address of the chain (a coin credits
                    // every family member, so sums would count it several times); best address wins.
                    let (verdict, score) = quality_verdict(&chain, &self.rep, &fc);
                    self.n_scored += 1;
                    *self.n_verdict.entry(verdict).or_default() += 1;
                    if verdict == "WATCH" {
                        self.n_watch_rows += 1;
                        let exp_ms = tx.recv_ms + (fc.rep_ttl_slots as f64 * SLOT_S * 1000.0) as u64;
                        out.push(("scores", format!("{verdict}\t{score:.3}\t{}\t{exp_ms}\trule_q1\t{row}", chain.iter().map(|a| b58_encode(a)).collect::<Vec<_>>().join(","))));
                    } else if verdict == "SKIP" {
                        // S4: the SKIP list is stored too (G6 is measured on it)
                        self.n_skip += 1;
                        let exp_ms = tx.recv_ms + (fc.rep_ttl_slots as f64 * SLOT_S * 1000.0) as u64;
                        out.push(("scores", format!("{verdict}\t{score:.3}\t{}\t{exp_ms}\trule_q2\t{row}", chain.iter().map(|a| b58_encode(a)).collect::<Vec<_>>().join(","))));
                    }
                } else if let std::collections::hash_map::Entry::Vacant(e) = self.unknown_funders.entry(x.from) {
                    e.insert(tx.slot);
                    self.n_unknown_new += 1;
                    // owner 30 Nov (K11): EVERY unknown funder is queued (fresh or old recipient), with its p_create so
                    // ftrace traces the most likely creator fundings first
                    out.push(("funder_queue", format!("{}\t{}\t{}\t{}\t{:.6}", b58_encode(&x.from), tx.recv_ms, x.lamports, b58_encode(&x.to), p_ml.as_ref().map_or(0.0, |x| x.0))));
                }
                held_row = Some(row);
            }
            // every plain transfer is held (trace + positives); only candidates carry a feature row
            self.by_to.entry(x.to).or_default().push_back(Held { slot: tx.slot, sig: tx.sig, tx_index: tx.tx_index, recv_ms: tx.recv_ms, from: x.from, lamports: x.lamports, row: held_row, rule: drop.unwrap_or("keep") });
            self.by_from.entry(x.from).or_default().push_back((tx.slot, f.b_fresh));
            if drop != Some("jito_tip") && drop != Some("below_min") {
                self.note_out(x.from, x.to, tx.slot);
            }
            self.order.push_back((tx.slot, x.to, x.from));
        }
        // ---- expiry (1 h buffer), record TTL (48 h)
        let cut = tx.slot.saturating_sub(c.window_slots);
        if self.n_seen.is_multiple_of(200_000) {
            let now = tx.slot;
            self.out24.retain(|_, e| now.saturating_sub(e.0) <= SLOTS_PER_DAY); // 24 h hub windows
        }
        while self.order.front().is_some_and(|(s, _, _)| *s < cut) {
            let (_, to, from) = self.order.pop_front().unwrap();
            if let Some(v) = self.by_to.get_mut(&to) {
                v.pop_front();
                if v.is_empty() {
                    self.by_to.remove(&to);
                }
            }
            if let Some(v) = self.by_from.get_mut(&from) {
                v.pop_front();
                if v.is_empty() {
                    self.by_from.remove(&from);
                }
            }
        }
        self.n_held_max = self.n_held_max.max(self.order.len());
        self.n_tx += 1;
        if self.n_tx.is_multiple_of(5_000) {
            self.ingest_ftrace(tx.slot);
        }
        if self.n_tx.is_multiple_of(20_000) {
            let cut = tx.slot.saturating_sub(fc.rep_ttl_slots);
            self.rep.retain(|_, r| r.last_slot >= cut);
            self.creator_rep.retain(|_, r| r.2 >= cut);
            self.unknown_funders.retain(|_, s| *s >= cut);
        }
        out
    }

    /// owner 12 Dec: the capture restarts every 12 h and used to start with an EMPTY transfer memory, so every
    /// funding sent in the hour(s) before a restart was lost. At the end of a run the whole held window is written
    /// here (one line per transfer, oldest first) and the next run loads it before its first message.
    /// Line: slot, to, from, sig, tx_index, recv_ms, lamports, rule, sender-fresh flag, feature row (may hold tabs).
    pub fn save_window(&self, path: &str) -> std::io::Result<usize> {
        use std::io::Write as _;
        let tmp = format!("{path}.tmp");
        let mut w = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        let (mut at_to, mut at_from): (HashMap<[u8; 32], usize>, HashMap<[u8; 32], usize>) = (HashMap::new(), HashMap::new());
        let mut n = 0;
        for (slot, to, from) in &self.order {
            let i = at_to.entry(*to).or_default();
            let j = at_from.entry(*from).or_default();
            let (Some(h), Some(f)) = (self.by_to.get(to).and_then(|v| v.get(*i)), self.by_from.get(from).and_then(|v| v.get(*j))) else { continue };
            *i += 1;
            *j += 1;
            writeln!(w, "{slot}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", crate::codec::hex(to), crate::codec::hex(from), crate::codec::hex(&h.sig), h.tx_index, h.recv_ms, h.lamports, h.rule, u8::from(f.1), h.row.as_deref().unwrap_or("-"))?;
            n += 1;
        }
        w.flush()?;
        drop(w);
        std::fs::rename(&tmp, path)?;
        // the best ML-1 score per recipient (kept 38 h for the simulation link) goes with it
        let mut t = String::new();
        for (k, (p, s)) in &self.ml_by_to {
            t.push_str(&format!("{}\t{p}\t{s}\n", crate::codec::hex(k)));
        }
        std::fs::write(format!("{path}.ml"), t)?;
        Ok(n)
    }

    /// loads a window written by `save_window`; transfers received before `min_recv_ms` are skipped (too old for
    /// the window). Returns the number loaded. Expiry then works as for live transfers (by slot).
    pub fn load_window(&mut self, path: &str, min_recv_ms: u64) -> usize {
        let Ok(txt) = std::fs::read_to_string(path) else { return 0 };
        let mut rules: HashMap<String, &'static str> = HashMap::new();
        let mut n = 0;
        for l in txt.lines() {
            let f: Vec<&str> = l.splitn(10, '\t').collect();
            if f.len() < 10 {
                continue;
            }
            let k32 = |s: &str| crate::codec::unhex(s).and_then(|v| <[u8; 32]>::try_from(v).ok());
            let (Ok(slot), Some(to), Some(from), Some(sig), Ok(tx_index), Ok(recv_ms), Ok(lamports)) =
                (f[0].parse::<u64>(), k32(f[1]), k32(f[2]), crate::codec::unhex(f[3]).and_then(|v| <[u8; 64]>::try_from(v).ok()), f[4].parse::<u64>(), f[5].parse::<u64>(), f[6].parse::<u64>())
            else {
                continue;
            };
            if recv_ms < min_recv_ms {
                continue;
            }
            // a rule word is interned once (a handful of distinct words for the whole file)
            let rule: &'static str = match rules.get(f[7]) {
                Some(r) => r,
                None => {
                    let r: &'static str = Box::leak(f[7].to_string().into_boxed_str());
                    rules.insert(f[7].to_string(), r);
                    r
                }
            };
            let row = (f[9] != "-").then(|| f[9].to_string());
            self.by_to.entry(to).or_default().push_back(Held { slot, sig, tx_index, recv_ms, from, lamports, row, rule });
            self.by_from.entry(from).or_default().push_back((slot, f[8] == "1"));
            self.order.push_back((slot, to, from));
            n += 1;
        }
        for l in std::fs::read_to_string(format!("{path}.ml")).unwrap_or_default().lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if let (Some(k), Some(p), Some(s)) = (f.first().and_then(|x| crate::codec::unhex(x)).and_then(|v| <[u8; 32]>::try_from(v).ok()), f.get(1).and_then(|x| x.parse::<f64>().ok()), f.get(2).and_then(|x| x.parse::<u64>().ok())) {
                self.ml_by_to.entry(k).or_insert((p, s));
            }
        }
        n
    }

    pub fn report(&self) -> String {
        let mins =((self.order.back().map_or(0, |o| o.0)).saturating_sub(self.first_slot) as f64 * SLOT_S / 60.0).max(1e-9);
        let mut drops: Vec<_> = self.n_drop_rule.iter().collect();
        drops.sort();
        let mut pos: Vec<_> = self.n_pos_by_rule.iter().collect();
        pos.sort();
        format!(
            "sink: transfers seen {} | noise rule hits (dropped only if live_drop_noise=1) {drops:?} | creator fundings by verdict {pos:?} | candidates {} ({:.0}/min, fresh B {}) | scored {} verdicts {:?} (WATCH {} SKIP {}) | unknown funders new {} ({:.1}/min) | creates {} linked {} profiled at birth {} (own {} family {}) | hub-cut candidates {} hubs from ftrace {} | pos {} neg {} | coins live {} moons {} | rep addrs {} (from ftrace {}) | jito tx {} nonce tx {} | held {} (max {})",
            self.n_seen,
            self.n_cand,
            self.n_cand as f64 / mins,
            self.n_cand_fresh,
            self.n_scored,
            {
                let mut v: Vec<_> = self.n_verdict.iter().collect();
                v.sort();
                v
            },
            self.n_watch_rows,
            self.n_skip,
            self.n_unknown_new,
            self.n_unknown_new as f64 / mins,
            self.n_creates,
            self.n_creates_linked,
            self.n_prof_any,
            self.n_prof_own,
            self.n_prof_fam,
            self.n_hub_cut,
            self.hub_busy.len(),
            self.n_pos_rows,
            self.n_neg_rows,
            self.coins.len(),
            self.n_moons,
            self.rep.len(),
            self.n_ftrace_in,
            self.n_jito_tx,
            self.n_nonce_tx,
            self.order.len(),
            self.n_held_max
        )
    }
}

/// Wilson score lower bound (95 %) of k successes in n
pub fn wilson_lb(k: u32, n: u32) -> f64 {
    if n == 0 {
        return 0.0;
    }
    let (z, n_, p) = (1.96f64, n as f64, k.min(n) as f64 / n as f64);
    let d = 1.0 + z * z / n_;
    ((p + z * z / (2.0 * n_)) - z * ((p * (1.0 - p) + z * z / (4.0 * n_)) / n_).sqrt()) / d
}

/// quality verdict of a chain (A first): WATCH if some address has >= watch_min_closed finished coins, moon-rate
/// Wilson LB >= moon_lb_min and bad share (rug + down + quiet) <= bad_rate_max; SKIP if some address has enough
/// finished coins and 0 moons; NEW if no address has enough finished coins yet; WEAK otherwise. Score = best LB.
pub fn quality_verdict(chain: &[[u8; 32]], rep: &HashMap<[u8; 32], Rep>, fc: &FamCfg) -> (&'static str, f64) {
    let (mut best, mut any_closed, mut any_dead) = (0.0f64, false, false);
    let mut watch = false;
    for a in chain {
        let Some(r) = rep.get(a) else { continue };
        if r.finals < fc.watch_min_closed {
            continue;
        }
        any_closed = true;
        let lb = wilson_lb(r.moons, r.finals);
        let bad = (r.rugs + r.down + r.quiet) as f64 / r.finals as f64;
        best = best.max(lb);
        if lb >= fc.moon_lb_min && bad <= fc.bad_rate_max {
            watch = true;
        }
        if r.moons == 0 && r.finals >= fc.skip_min_closed {
            any_dead = true;
        }
    }
    let v = if watch {
        "WATCH"
    } else if any_dead {
        "SKIP"
    } else if !any_closed {
        "NEW"
    } else {
        "WEAK"
    };
    (v, best)
}

/// outcome class of a finished coin for the family record (config thresholds)
fn classify_final(r: &mut Rep, peak_x: Option<f64>, last_x: Option<f64>, n_trades: u32, fc: &FamCfg) {
    match (peak_x, last_x) {
        (Some(p), _) if p >= fc.moon_x => {} // counted as moon when it happened
        (_, Some(l)) if l <= fc.rug_last_x => r.rugs += 1,
        _ if n_trades <= fc.quiet_max_trades => r.quiet += 1,
        (_, Some(l)) if l < fc.down_last_x => r.down += 1,
        _ => {}
    }
}

/// coin_outcome row; K7/K8 columns at the end: label (at full horizon: OPEN before it closed), prov_label (as if it
/// closed now), label_version, liquid peak, max / last real SOL, is_mature
/// slots after the create whose trades go to `early_trades` (slot 0 = the create block)
pub const EARLY_SLOTS: u64 = 2;

/// one `early_trades` row (store header "early_trades")
fn early_row(mint: &[u8; 32], create_slot: u64, slot: u64, tx_index: u64, sig: &[u8; 64], t: &TradeRow, is_dev: bool) -> String {
    format!(
        "{}\t{create_slot}\t{slot}\t{tx_index}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        b58_encode(mint),
        b58_encode(sig),
        b58_encode(&t.user),
        is_dev as u8,
        t.is_buy as u8,
        t.quote_amount,
        t.base_amount,
        t.price_num,
        t.price_den,
        t.liq_lamports
    )
}

fn outcome_row(event: &str, mint: &[u8; 32], co: &Coin, slot: u64, horizon_s: f64, lp: &crate::label::LabelParams) -> String {
    let px = |v: f64| co.entry.filter(|e| *e > 0.0).map_or("-".into(), |e| format!("{:.3}", v / e));
    let age = slot.saturating_sub(co.create_slot) as f64 * SLOT_S;
    let full = co.acc.finish(co.graduated, age, horizon_s, lp);
    let prov = co.acc.finish(co.graduated, age, age, lp);
    let lab = |o: &crate::label::Obs| o.label.map_or("-", |l| l.name());
    format!(
        "{event}\t{}\t{}\t{}\t{slot}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{}",
        b58_encode(mint),
        co.create_sig,
        co.create_slot,
        b58_encode(&co.dev),
        co.entry.map_or("-".into(), |e| format!("{e:.6e}")),
        px(co.peak),
        px(co.last),
        co.n_trades,
        co.dev_sold_s.map_or("-".into(), |s| format!("{s:.1}")),
        co.family.iter().map(|a| b58_encode(a)).collect::<Vec<_>>().join(","),
        lab(&full),
        lab(&prov),
        crate::label::LABEL_VERSION,
        full.peak_x.map_or("-".into(), |v| format!("{v:.3}")),
        full.max_liq,
        full.last_liq,
        full.is_mature as u8
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfgs() -> (SinkCfg, FamCfg) {
        (
            SinkCfg { window_slots: 10_000, neg_per_mille: 0, tol_lamports: 0, watch_slots: 10, watch_max: 5 },
            FamCfg {
                max_hops: 5,
                entry_slots: 8,
                moon_x: 2.0,
                good_min_moons: 1,
                min_lamports: 400_000_000,
                max_lamports: 20_000_000_000,
                rep_ttl_slots: 1_000_000,
                busy_out_per_h: 3,
                busy_in_per_h: 100,
                active_recipient_out: 100,
                airdrop_fanout: 10,
                watch_min_closed: 3,
                moon_lb_min: 0.2,
                bad_rate_max: 0.5,
                skip_min_closed: 3,
                rug_last_x: 0.1,
                quiet_max_trades: 30,
                down_last_x: 0.5,
                hub_min_recips: 20,
                hub_conv_max: 0.2,
                drop_noise: true,
                sim_p_track: 0.05,
                sim_p_min: 0.3,
                sim_tp_x: 2.0,
                sim_sl_x: 0.5,
                sim_cost: 0.05,
                sim_bad_rug: 0.6,
                lp: crate::label::LabelParams { entry_delay_s: 3.0, moon_x: 2.0, rug_last_x: 0.1, down_last_x: 0.5, quiet_max_trades: 30, liq_floor_sol: 1.0, drained_frac: 0.1, crash_drop: 0.9, crash_window_s: 300.0 },
                f1: F1Cfg { min_fund_lamports: 0, busy_prior_min: 1000, bot_refill_prior_min: 1_000_000, split_fresh_min: 5, split_big_lamports: u64::MAX },
            },
        )
    }

    fn held(s: &mut LiveSink, to: u8, from: u8, slot: u64) {
        s.by_to.entry([to; 32]).or_default().push_back(Held { slot, sig: [0; 64], tx_index: 0, recv_ms: 0, from: [from; 32], lamports: 1, row: None, rule: "keep" });
    }

    #[test]
    fn held_window_survives_a_restart() {
        let mut s = LiveSink::default();
        for (i, (to, from, row)) in [(1u8, 2u8, Some("a\tb")), (1, 3, None), (4, 2, Some("c"))].into_iter().enumerate() {
            let slot = 100 + i as u64;
            s.by_to.entry([to; 32]).or_default().push_back(Held { slot, sig: [i as u8; 64], tx_index: i as u64, recv_ms: 1_000 * (i as u64 + 1), from: [from; 32], lamports: 7 + i as u64, row: row.map(String::from), rule: if i == 1 { "busy_sender" } else { "keep" } });
            s.by_from.entry([from; 32]).or_default().push_back((slot, i == 2));
            s.order.push_back((slot, [to; 32], [from; 32]));
        }
        s.ml_by_to.insert([4; 32], (0.25, 102));
        let path = std::env::temp_dir().join(format!("held_window_test_{}.tsv", std::process::id()));
        let p = path.to_str().unwrap();
        assert_eq!(s.save_window(p).unwrap(), 3);
        let mut t = LiveSink::default();
        assert_eq!(t.load_window(p, 0), 3);
        assert_eq!(t.order, s.order);
        let (a, b) = (&s.by_to[&[1; 32]], &t.by_to[&[1; 32]]);
        assert_eq!((b[0].row.as_deref(), b[1].rule, b[1].lamports, b[0].sig), (a[0].row.as_deref(), "busy_sender", 8, [0; 64]));
        assert_eq!(t.by_from[&[2; 32]], VecDeque::from(vec![(100, false), (102, true)]));
        assert_eq!(t.ml_by_to[&[4; 32]], (0.25, 102));
        // too old for the window: skipped
        let mut u = LiveSink::default();
        assert_eq!(u.load_window(p, 2_500), 1);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(format!("{p}.ml"));
    }

    #[test]
    fn trace_stops_at_cycle_and_max_hops() {
        let (c, f) = cfgs();
        let mut s = LiveSink { cfg: Some(c), fam_cfg: Some(f.clone()), ..Default::default() };
        // 1 <- 2 <- 3 <- 2 (cycle)
        held(&mut s, 1, 2, 10);
        held(&mut s, 2, 3, 9);
        held(&mut s, 3, 2, 8);
        assert_eq!(s.trace_up([1; 32], 100, &f), vec![[2; 32], [3; 32]]);
        // long chain 10 <- 11 <- ... <- 20 : capped at max_hops = 5
        for i in 10u8..20 {
            held(&mut s, i, i + 1, 50 - i as u64);
        }
        assert_eq!(s.trace_up([10; 32], 100, &f).len(), 5);
    }

    #[test]
    fn trace_is_as_of() {
        let (c, f) = cfgs();
        let mut s = LiveSink { cfg: Some(c), fam_cfg: Some(f.clone()), ..Default::default() };
        held(&mut s, 1, 2, 50); // funding AFTER the trigger slot 40 must not be used
        assert!(s.trace_up([1; 32], 40, &f).is_empty());
    }

    #[test]
    fn s4_hub_passes_no_reputation_replay_30nov() {
        // replay of the 30 Nov WATCH failure: a distributor with a WATCH-grade record funds many wallets that
        // almost never create (Cc3bpP: 101 recipients, 3 created)
        let (c, f) = cfgs();
        let mut s = LiveSink { cfg: Some(c), fam_cfg: Some(f.clone()), ..Default::default() };
        let hub = [50u8; 32];
        s.rep.insert(hub, Rep { creators: 9, moons: 3, finals: 3, ..Default::default() });
        assert_eq!(quality_verdict(&[hub], &s.rep, &f).0, "WATCH"); // the old outcome
        for i in 0..101u8 {
            s.note_out(hub, [i; 32], 1000);
        }
        for i in 0..3u8 {
            s.creator_rep.insert([i; 32], (1, 0, 1000));
        }
        assert!(s.is_hub(&hub, &f));
        held(&mut s, 200, 50, 10); // wallet 200 funded by the hub
        assert!(s.trace_up([200; 32], 100, &f).is_empty()); // chain stops at the hub: no WATCH through it
        // a deployer main wallet: 25 recipients, 20 created -> not a hub
        let m = [60u8; 32];
        for i in 100..125u8 {
            s.note_out(m, [i; 32], 1000);
            if i < 120 {
                s.creator_rep.insert([i; 32], (1, 0, 1000));
            }
        }
        assert!(!s.is_hub(&m, &f));
        // ftrace BUSY marks a hub even without live counts
        s.hub_busy.insert([70; 32]);
        assert!(s.is_hub(&[70; 32], &f));
    }

    #[test]
    fn busy_sender_ends_family() {
        let (c, f) = cfgs();
        let mut s = LiveSink { cfg: Some(c), fam_cfg: Some(f.clone()), ..Default::default() };
        held(&mut s, 1, 9, 10);
        s.by_from.insert([9; 32], VecDeque::from(vec![(1, false), (2, false), (3, false)]));
        assert!(s.trace_up([1; 32], 100, &f).is_empty());
    }

    #[test]
    fn quality_verdicts() {
        let (_, f) = cfgs();
        assert!((wilson_lb(2, 3) - 0.2077).abs() < 1e-3);
        let mut rep = HashMap::new();
        rep.insert([1; 32], Rep { creators: 3, moons: 3, finals: 3, ..Default::default() });
        rep.insert([2; 32], Rep { creators: 4, moons: 0, finals: 4, rugs: 4, ..Default::default() });
        rep.insert([3; 32], Rep { creators: 1, moons: 1, finals: 1, ..Default::default() });
        rep.insert([4; 32], Rep { creators: 3, moons: 2, finals: 3, rugs: 1, quiet: 1, ..Default::default() });
        assert_eq!(quality_verdict(&[[1; 32]], &rep, &f).0, "WATCH");
        assert_eq!(quality_verdict(&[[2; 32]], &rep, &f).0, "SKIP");
        assert_eq!(quality_verdict(&[[3; 32]], &rep, &f).0, "NEW"); // 1 of 1 is not enough
        assert_eq!(quality_verdict(&[[4; 32]], &rep, &f).0, "WEAK"); // bad share 2/3 > 0.5
        assert_eq!(quality_verdict(&[[2; 32], [1; 32]], &rep, &f).0, "WATCH"); // good ancestor wins
    }

    #[test]
    fn k8_checkpoints_once_each_in_order() {
        let (_, f) = cfgs();
        let mut s = LiveSink::default();
        let co = Coin { create_sig: "x".into(), create_slot: 1000, dev: [1; 32], family: vec![], entry: None, peak: 0.0, last: 0.0, n_trades: 0, dev_sold_s: None, moon: false, expire: 100_000, acc: Default::default(), graduated: false, next_cp: 0 };
        s.coins.insert([7; 32], co);
        assert!(s.checkpoint_rows(1100, 7200.0, &f.lp).is_empty()); // ~21 s
        let r = s.checkpoint_rows(1000 + 1600, 7200.0, &f.lp); // ~342 s: CP60 + CP300 at once, in order
        assert_eq!(r.iter().map(|x| x.1.split('\t').next().unwrap().to_string()).collect::<Vec<_>>(), vec!["CP60", "CP300"]);
        assert!(r[0].1.contains("\tOPEN\t")); // not mature before the horizon
        assert!(s.checkpoint_rows(1000 + 1600, 7200.0, &f.lp).is_empty()); // never twice
        assert_eq!(s.checkpoint_rows(1000 + (3600.0 / SLOT_S) as u64 + 1, 7200.0, &f.lp).len(), 2); // CP1800 + CP3600
    }

    #[test]
    fn outcome_row_matches_store_header() {
        let (_, f) = cfgs();
        let co = Coin { create_sig: "x".into(), create_slot: 1, dev: [1; 32], family: vec![[2; 32]], entry: None, peak: 0.0, last: 0.0, n_trades: 0, dev_sold_s: None, moon: false, expire: 9, acc: Default::default(), graduated: false, next_cp: 0 };
        let row = outcome_row("CP60", &[3; 32], &co, 200, 7200.0, &f.lp);
        assert_eq!(row.split('\t').count(), crate::store::header("coin_outcome").split('\t').count());
    }

    #[test]
    fn t3_net_columns_match_header_and_netfeat() {
        let head: Vec<&str> = FEAT_HEADER.split('\t').collect();
        assert_eq!(&head[head.len() - crate::netfeat::NAMES.len()..], &crate::netfeat::NAMES[..]);
        let mut s = LiveSink::default();
        s.net.add_launch("R", 10, "m");
        s.net.add_funding("F", "R", 5, 1.0);
        let cols = s.net_cols("F", "B", 100);
        assert_eq!(cols.split('\t').count(), crate::netfeat::NAMES.len());
        // the live row text parses back to exactly what the training path computes
        let back: Vec<f64> = cols.split('\t').map(|v| v.parse().unwrap()).collect();
        assert_eq!(back, s.net.feats("F", "B", 100));
    }

    #[test]
    fn early_row_matches_store_header() {
        let t = TradeRow { venue: crate::decode::Venue::Curve, mint: Some([2; 32]), pool: None, user: [3; 32], is_buy: true, quote_amount: 5, base_amount: 6, price_num: 7, price_den: 8, liq_lamports: 9, top: 0, inner: None, truncated: false };
        let row = early_row(&[2; 32], 100, 101, 4, &[1; 64], &t, true);
        assert_eq!(row.split('\t').count(), crate::store::header("early_trades").split('\t').count());
        assert!(row.contains("\t100\t101\t4\t"));
    }

    #[test]
    fn known_row_uses_the_logistic_model_on_the_wallet_history() {
        let mut s = LiveSink::default();
        let n = crate::kfeat::N + crate::kfeat::NT;
        let mut m = crate::kfeat::Logit { w: vec![0.0; n], mu: vec![0.0; n], sd: vec![1.0; n], b: 0.0 };
        m.w[0] = 1.0; // p = sigmoid(ln k)
        s.known_logit = Some((crate::kfeat::Scorer::Logit(m), 3600));
        s.dev_hist.entry(b58_encode(&[2; 32])).or_default().push(1_000);
        let row = s.known_row(&[1; 64], 5, 61_000, &[3; 32], &[2; 32], 1, [0.0; crate::kfeat::NT]).expect("row");
        let f: Vec<&str> = row.split('\t').collect();
        assert_eq!(f.len(), crate::store::header("known_watch").split('\t').count());
        assert_eq!(f[5], "2"); // k comes from the stored history, not from this process's counter
        assert_eq!(f[6], format!("{:.6}", 2.0 / 3.0));
    }

    #[test]
    fn known_row_matches_store_header() {
        let mut s = LiveSink::default();
        assert!(s.known_row(&[1; 64], 5, 6, &[2; 32], &[3; 32], 4, [0.0; crate::kfeat::NT]).is_none()); // no table installed -> no row
        s.known = Some(crate::known::Table { horizon_s: 3600, p: [0.3, 0.6, 0.72, 0.83, 0.94], n: [1; 5] });
        let row = s.known_row(&[1; 64], 5, 6, &[2; 32], &[3; 32], 4, [0.0; crate::kfeat::NT]).unwrap();
        assert_eq!(row.split('\t').count(), crate::store::header("known_watch").split('\t').count());
        assert!(row.contains("\t4\t0.720000\t3600")); // k = 4 -> bucket 3-4
    }

    #[test]
    fn exit_before_the_creator() {
        assert!((early_exit_s(15.0) - 10.0).abs() < 1e-9); // owner's example
        assert!((early_exit_s(6.0) - 3.0).abs() < 1e-9); // at least 3 s earlier
        assert!((early_exit_s(120.0) - 80.0).abs() < 1e-9);
    }

    #[test]
    fn final_classes() {
        let (_, f) = cfgs();
        let mut r = Rep::default();
        classify_final(&mut r, Some(1.2), Some(0.05), 100, &f);
        classify_final(&mut r, Some(1.0), Some(1.0), 5, &f);
        classify_final(&mut r, Some(1.1), Some(0.3), 100, &f);
        classify_final(&mut r, Some(3.0), Some(0.01), 100, &f);
        assert_eq!((r.rugs, r.quiet, r.down), (1, 1, 1));
    }
}
