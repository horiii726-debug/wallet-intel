//! F1 noise filter (10_ONCHAIN_DETECTION_MISSION.md §3 F1). One pure function, used on stored history AND on the
//! live stream (same code, only the source of `XferFacts` changes). Every threshold comes from `config/intel.toml`.
//!
//! Verdicts:
//!   Drop(rule)          the transfer is noise for detection (not a funding to score)
//!   NoTrail(class)      kept as a funding event, but the sender has no usable funder trail (BUSY / CEX):
//!                       F2–F4 are not run on the sender; the event is scored on transfer pattern only
//!   Keep                a funding to score with F2–F5
//! A fact that is unknown (`None`) never triggers its rule; the report counts such rows as "not measurable".

use crate::config::Config;
use crate::decode::{Decoded, XferKind, XferRow};
use crate::txview::TxView;

#[derive(Clone, Debug)]
pub struct F1Cfg {
    pub min_fund_lamports: u64,
    pub busy_prior_min: usize,
    pub bot_refill_prior_min: usize,
    pub split_fresh_min: usize,
    pub split_big_lamports: u64,
}

impl F1Cfg {
    /// all values from config/intel.toml; a missing parameter is an error (no silent default)
    pub fn from_config(c: &Config) -> Result<F1Cfg, String> {
        let g = |k: &str| c.get_f64(k).ok_or_else(|| format!("config param {k} missing"));
        Ok(F1Cfg {
            min_fund_lamports: (g("min_fund_sol")? * 1e9).round() as u64,
            busy_prior_min: g("busy_prior_min")? as usize,
            bot_refill_prior_min: g("bot_refill_prior_min")? as usize,
            split_fresh_min: g("split_fresh_min")? as usize,
            split_big_lamports: (g("split_big_sol")? * 1e9).round() as u64,
        })
    }
}

/// what is known about one SOL transfer A → B at the time it happens (as-of: nothing from after it)
#[derive(Clone, Debug, Default)]
pub struct XferFacts {
    pub lamports: u64,
    /// sender's signatures before this transfer (None = unknown); `a_prior_capped` = the count hit its page cap
    pub a_prior_txs: Option<usize>,
    pub a_prior_capped: bool,
    pub a_is_cex: bool,
    pub b_fresh: bool,
    pub b_prior_txs: Option<usize>,
    /// `b_prior_txs` is only a LOWER bound (the list it was counted from was cut); a rule needing more is unknown
    pub b_prior_is_min: bool,
    /// fresh wallets the sender funded in the same tx, and recipients with the same amount (± tolerance)
    pub n_fresh_in_tx: usize,
    pub n_same_in_tx: usize,
    /// direct top-level System transfer (not inside a CPI); sender signed the tx; tx also runs a non-system
    /// program (swap / program flow). None = not recorded for this row.
    pub top_level: Option<bool>,
    pub sender_signed: Option<bool>,
    pub program_flow: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum F1 {
    Drop(&'static str),
    NoTrail(&'static str),
    Keep,
}

/// rule order = cheapest and most certain first
pub fn classify(f: &XferFacts, c: &F1Cfg) -> F1 {
    if f.lamports < c.min_fund_lamports {
        return F1::Drop("small");
    }
    if f.n_same_in_tx >= c.split_fresh_min && f.n_fresh_in_tx >= c.split_fresh_min {
        return F1::Drop("infra_split_fresh");
    }
    if f.lamports >= c.split_big_lamports && f.n_same_in_tx >= 2 {
        return F1::Drop("infra_split_big");
    }
    if f.top_level == Some(false) || f.sender_signed == Some(false) || f.program_flow == Some(true) {
        return F1::Drop("program_flow");
    }
    if f.b_prior_txs.is_some_and(|n| n >= c.bot_refill_prior_min) {  // a lower bound >= t is still >= t
        return F1::Drop("bot_refill");
    }
    if f.a_is_cex {
        return F1::NoTrail("FUNDER_CEX");
    }
    if f.a_prior_capped || f.a_prior_txs.is_some_and(|n| n >= c.busy_prior_min) {
        return F1::NoTrail("FUNDER_BUSY");
    }
    F1::Keep
}

/// System Program id (all zero bytes) and the always-harmless helper programs (compute budget, memo v1/v2)
fn is_plain_program(p: &[u8; 32]) -> bool {
    const PLAIN: [&str; 4] = ["11111111111111111111111111111111", "ComputeBudget111111111111111111111111111111", "Memo1UhkJRfHyvLMcVucJwxXeuD728EqVDDwQDxFMNo", "MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr"];
    PLAIN.iter().any(|s| crate::codec::key32(s).is_some_and(|k| k == *p))
}

/// the three tx-level facts of F1 for transfer `x` of a decoded tx (collectors write them; live computes them the same way)
pub fn tx_flags(tx: &TxView, x: &XferRow) -> (bool, bool, bool) {
    let top_level = x.inner.is_none() && x.kind == XferKind::Transfer;
    let sender_signed = tx.keys.iter().position(|k| *k == x.from).is_some_and(|i| i < tx.n_signers);
    let program_flow = tx.top.iter().any(|ix| tx.keys.get(ix.program_idx as usize).is_none_or(|p| !is_plain_program(p)));
    (top_level, sender_signed, program_flow)
}

/// convenience for collectors: facts that come from the tx alone (prior-tx counts are filled by the caller)
pub fn facts_from_tx(tx: &TxView, d: &Decoded, x: &XferRow, tol_lamports: u64) -> XferFacts {
    let fresh = |k: &[u8; 32]| tx.keys.iter().position(|y| y == k).is_some_and(|i| tx.pre.get(i) == Some(&0));
    let from_a: Vec<&XferRow> = d.transfers.iter().filter(|y| y.from == x.from && y.kind == XferKind::Transfer).collect();
    let (top_level, sender_signed, program_flow) = tx_flags(tx, x);
    XferFacts {
        lamports: x.lamports,
        b_fresh: fresh(&x.to),
        n_fresh_in_tx: from_a.iter().filter(|y| fresh(&y.to)).count(),
        n_same_in_tx: from_a.iter().filter(|y| y.lamports.abs_diff(x.lamports) <= tol_lamports).count(),
        top_level: Some(top_level),
        sender_signed: Some(sender_signed),
        program_flow: Some(program_flow),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> F1Cfg {
        F1Cfg { min_fund_lamports: 400_000_000, busy_prior_min: 1000, bot_refill_prior_min: 20, split_fresh_min: 5, split_big_lamports: 100_000_000_000 }
    }
    fn base() -> XferFacts {
        XferFacts { lamports: 1_000_000_000, a_prior_txs: Some(10), b_fresh: true, b_prior_txs: Some(0), n_fresh_in_tx: 1, n_same_in_tx: 1, ..Default::default() }
    }

    #[test]
    fn rules_fire_in_order() {
        let c = cfg();
        assert_eq!(classify(&base(), &c), F1::Keep);
        assert_eq!(classify(&XferFacts { lamports: 399_999_999, ..base() }, &c), F1::Drop("small"));
        assert_eq!(classify(&XferFacts { n_fresh_in_tx: 6, n_same_in_tx: 6, ..base() }, &c), F1::Drop("infra_split_fresh"));
        assert_eq!(classify(&XferFacts { lamports: 200_000_000_000, n_same_in_tx: 2, ..base() }, &c), F1::Drop("infra_split_big"));
        assert_eq!(classify(&XferFacts { top_level: Some(false), ..base() }, &c), F1::Drop("program_flow"));
        assert_eq!(classify(&XferFacts { program_flow: Some(true), ..base() }, &c), F1::Drop("program_flow"));
        assert_eq!(classify(&XferFacts { b_prior_txs: Some(25), ..base() }, &c), F1::Drop("bot_refill"));
        assert_eq!(classify(&XferFacts { a_is_cex: true, ..base() }, &c), F1::NoTrail("FUNDER_CEX"));
        assert_eq!(classify(&XferFacts { a_prior_capped: true, ..base() }, &c), F1::NoTrail("FUNDER_BUSY"));
        assert_eq!(classify(&XferFacts { a_prior_txs: Some(1000), ..base() }, &c), F1::NoTrail("FUNDER_BUSY"));
    }

    #[test]
    fn unknown_facts_never_fire() {
        let c = cfg();
        let f = XferFacts { a_prior_txs: None, b_prior_txs: None, top_level: None, sender_signed: None, program_flow: None, ..base() };
        assert_eq!(classify(&f, &c), F1::Keep);
    }
}

#[cfg(test)]
mod tests_bound {
    use super::*;
    #[test]
    fn lower_bound_below_threshold_does_not_fire() {
        let c = F1Cfg { min_fund_lamports: 0, busy_prior_min: 1000, bot_refill_prior_min: 50, split_fresh_min: 5, split_big_lamports: u64::MAX };
        let f = XferFacts { lamports: 1, b_prior_txs: Some(30), b_prior_is_min: true, ..Default::default() };
        assert_eq!(classify(&f, &c), F1::Keep);
        let g = XferFacts { b_prior_txs: Some(60), ..f };
        assert_eq!(classify(&g, &c), F1::Drop("bot_refill"));
    }
}
