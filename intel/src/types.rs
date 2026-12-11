//! Core records. `ord` is the total order key (real data: slot, tx_index, ix_index packed);
//! `t` is a millisecond clock used for durations.

pub type W = u32;
pub type Ms = u64;

pub const LAMPORTS_PER_SOL: u64 = 1_000_000_000;
pub const SEC: Ms = 1_000;
pub const MIN: Ms = 60 * SEC;
pub const HOUR: Ms = 60 * MIN;
pub const DAY: Ms = 24 * HOUR;

/// V3 §7 wallet classes (subset used here). Only `Ordinary` wallets are graph nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Ordinary,
    CexHot,
    CexDeposit,
    BotService,
    MevTip,
    SpamDuster,
    PlatformCreator,
    Pda,
    Program,
    TokenAccount,
    Unclassified,
}

impl Class {
    pub fn parse(s: &str) -> Option<Class> {
        Some(match s {
            "ORDINARY" => Class::Ordinary,
            "CEX_HOT" => Class::CexHot,
            "CEX_DEPOSIT" => Class::CexDeposit,
            "BOT_SERVICE" => Class::BotService,
            "MEV_TIP" => Class::MevTip,
            "SPAM_DUSTER" => Class::SpamDuster,
            "PLATFORM_CREATOR" => Class::PlatformCreator,
            "PDA" => Class::Pda,
            "PROGRAM" => Class::Program,
            "TOKEN_ACCOUNT" => Class::TokenAccount,
            "UNCLASSIFIED" => Class::Unclassified,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Transfer {
    pub ord: u64,
    pub t: Ms,
    pub slot: u64,
    pub sig: u64,
    pub from: W,
    pub to: W,
    pub lamports: u64,
}

#[derive(Clone, Debug)]
pub struct Launch {
    pub ord: u64,
    pub t: Ms,
    pub slot: u64,
    pub sig: u64,
    pub mint: u32,
    pub creator: W,
}

#[derive(Clone, Debug)]
pub struct Trade {
    pub ord: u64,
    pub t: Ms,
    pub slot: u64,
    pub sig: u64,
    pub mint: u32,
    pub trader: W,
    pub is_buy: bool,
    pub tokens: f64,
    /// price after the trade (SOL per token unit)
    pub price: f64,
    /// SOL liquidity in the pool after the trade
    pub liq_sol: f64,
    /// virtual quote reserve in SOL after the trade (curve: virtual_sol_reserves; AMM: quote reserve).
    /// Used for slippage at our size: buy x → avg = spot·(1 + x/v), sell value V → avg = spot/(1 + V/v).
    pub v_quote_sol: f64,
    /// SOL paid (buy) or received (sell) in this trade (TradeEvent sol_amount / AMM quote amount)
    pub quote_sol: f64,
}

#[derive(Clone, Debug, Default)]
pub struct World {
    pub n_wallets: usize,
    pub class: Vec<Class>,
    pub transfers: Vec<Transfer>,
    pub launches: Vec<Launch>,
    pub trades: Vec<Trade>,
    /// end of observation (capture end)
    pub t_end: Ms,
}

impl World {
    /// Physically delete every record after `cutoff` (truncation test, SOP A6).
    pub fn truncate(&self, cutoff: Ms) -> World {
        World {
            n_wallets: self.n_wallets,
            class: self.class.clone(),
            transfers: self.transfers.iter().filter(|x| x.t <= cutoff).cloned().collect(),
            launches: self.launches.iter().filter(|x| x.t <= cutoff).cloned().collect(),
            trades: self.trades.iter().filter(|x| x.t <= cutoff).cloned().collect(),
            t_end: self.t_end.min(cutoff),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.class.len() != self.n_wallets {
            return Err("class length != n_wallets".into());
        }
        let n = self.n_wallets as W;
        let mut prev = (0u64, 0u64, false);
        for x in &self.transfers {
            if x.from >= n || x.to >= n {
                return Err(format!("transfer {} wallet out of range", x.ord));
            }
            if prev.2 && (x.ord <= prev.0 || x.t < prev.1) {
                return Err(format!("transfers not ordered at ord {}", x.ord));
            }
            prev = (x.ord, x.t, true);
        }
        prev = (0, 0, false);
        let mut mints = std::collections::HashSet::new();
        for x in &self.launches {
            if x.creator >= n || !mints.insert(x.mint) {
                return Err(format!("launch {} invalid", x.ord));
            }
            if prev.2 && (x.ord <= prev.0 || x.t < prev.1) {
                return Err(format!("launches not ordered at ord {}", x.ord));
            }
            prev = (x.ord, x.t, true);
        }
        prev = (0, 0, false);
        for x in &self.trades {
            if x.trader >= n {
                return Err(format!("trade {} trader out of range", x.ord));
            }
            if prev.2 && (x.ord <= prev.0 || x.t < prev.1) {
                return Err(format!("trades not ordered at ord {}", x.ord));
            }
            prev = (x.ord, x.t, true);
        }
        Ok(())
    }
}

/// Real wall-clock length of one slot, in seconds. Solana cut slots from 400 ms to 200 ms in stages during 2026
/// (last step 9 Oct 2026). Measured on this project's own capture of 28-30 Nov (receive time vs slot): 214 ms.
/// Use it for every conversion between slots and real time (horizons, delays, latency, windows in hours).
pub const SLOT_S: f64 = 0.214;
pub const SLOTS_PER_10MIN: u64 = (600.0 / SLOT_S) as u64;
pub const SLOTS_PER_DAY: u64 = (86_400.0 / SLOT_S) as u64;
/// NOT wall time. The stored funding rows carry "funder age" and "time since previous transfer" as slots x 0.4, and
/// their window counts use a fixed number of slots. The installed models were trained on exactly those values, so the
/// live features must keep this unit; changing it needs a new capture and retraining.
pub const FEAT_SLOT_S: f64 = 0.4;
