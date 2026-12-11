//! TxView → compact rows: launches (CREATE), trades (curve + PumpSwap), migrations, SOL transfers.
//! Layout sources (vendor/): pump.json, pump_amm.json (Anchor IDLs), system-interface
//! instruction.rs (bincode: u32 LE variant, String = u64 LE length), SPL Token instruction.rs
//! (CloseAccount = 9; accounts: closed, destination, owner).

use std::collections::{HashMap, HashSet};

use crate::codec::{self, anchor_disc};
use crate::idl::{Idl, Val};
use crate::txview::{RawIx, TxView};

pub const PARSER_VERSION: u32 = 1;

pub struct Programs {
    pub pump: Idl,
    pub amm: Idl,
    pub pump_id: [u8; 32],
    pub amm_id: [u8; 32],
    pub system_id: [u8; 32],
    pub token_ids: Vec<[u8; 32]>,
    pub wsol: [u8; 32],
    /// Anchor self-CPI event tag = sha256("anchor:event")[..8]
    pub event_tag: [u8; 8],
    /// IDL account names that are wallets (everything else in a Pump instruction is a program account)
    pub wallet_names: HashSet<&'static str>,
}

fn fixed(idls: &[&Idl], name: &str) -> Result<[u8; 32], String> {
    for i in idls {
        if let Some(a) = i.fixed.get(name) {
            return codec::key32(a).ok_or_else(|| format!("bad address for {name}"));
        }
    }
    Err(format!("{name} address not found in IDLs"))
}

impl Programs {
    pub fn load(pump_json: &str, amm_json: &str) -> Result<Programs, String> {
        let pump = Idl::parse(pump_json)?;
        let amm = Idl::parse(amm_json)?;
        let ids = [&pump, &amm];
        Ok(Programs {
            pump_id: codec::key32(&pump.address).ok_or("pump address")?,
            amm_id: codec::key32(&amm.address).ok_or("amm address")?,
            system_id: fixed(&ids, "system_program")?,
            token_ids: vec![fixed(&ids, "token_program")?, fixed(&ids, "token_2022_program")?],
            wsol: fixed(&ids, "wsol_mint")?,
            event_tag: anchor_disc("anchor", "event"),
            wallet_names: ["user", "creator", "coin_creator", "payer"].into_iter().collect(),
            pump,
            amm,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XferKind {
    Transfer,
    CreateAccount,
    CreateAccountWithSeed,
    TransferWithSeed,
    WithdrawNonce,
    CreateAccountAllowPrefund,
    /// SPL Token CloseAccount: lamports from the pre/post balance of the closed account
    CloseAccount,
}

#[derive(Clone, Debug)]
pub struct XferRow {
    pub from: [u8; 32],
    pub to: [u8; 32],
    pub lamports: u64,
    pub kind: XferKind,
    pub top: u32,
    pub inner: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct CreateRow {
    pub mint: [u8; 32],
    pub bonding_curve: [u8; 32],
    pub user: [u8; 32],
    pub creator: [u8; 32],
    pub variant: String,
    pub is_mayhem: Option<bool>,
    pub quote_mint: Option<[u8; 32]>,
    pub non_sol_quote: bool,
    pub token_total_supply: Option<u64>,
    pub virtual_sol: Option<u64>,
    pub virtual_token: Option<u64>,
    pub real_token: Option<u64>,
    pub top: u32,
    pub inner: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Venue {
    Curve,
    Amm,
}

#[derive(Clone, Debug)]
pub struct TradeRow {
    pub venue: Venue,
    pub mint: Option<[u8; 32]>,
    pub pool: Option<[u8; 32]>,
    pub user: [u8; 32],
    pub is_buy: bool,
    /// lamports (curve: sol_amount; AMM: quote amount)
    pub quote_amount: u64,
    pub base_amount: u64,
    /// price numerator/denominator in base units: quote reserve / base reserve after the trade
    pub price_num: u128,
    pub price_den: u128,
    /// SOL liquidity after the trade (curve: real_sol_reserves; AMM: quote reserve) in lamports
    pub liq_lamports: u64,
    pub top: u32,
    pub inner: Option<u32>,
    pub truncated: bool,
}

#[derive(Clone, Debug)]
pub struct MigrationRow {
    pub mint: [u8; 32],
    pub pool: Option<[u8; 32]>,
    pub event: String,
}

#[derive(Clone, Debug, Default)]
pub struct Decoded {
    pub creates: Vec<CreateRow>,
    pub trades: Vec<TradeRow>,
    pub migrations: Vec<MigrationRow>,
    pub transfers: Vec<XferRow>,
    /// accounts used by Pump/PumpSwap in a non-wallet role (V3 class PDA / PROGRAM)
    pub program_accounts: Vec<[u8; 32]>,
    pub pump_events_seen: usize,
    pub pump_events_undecoded: usize,
}

fn u64_le(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// bincode System instruction → transfer (None for non-moving variants)
pub fn system_transfer(ix: &RawIx) -> Option<(XferKind, [u8; 32], [u8; 32], u64)> {
    let d = &ix.data;
    let tag = u32::from_le_bytes(d.get(0..4)?.try_into().ok()?);
    let a = |i: usize| ix.accounts.get(i).copied();
    match tag {
        0 => Some((XferKind::CreateAccount, a(0)?, a(1)?, u64_le(d, 4)?)),
        2 => Some((XferKind::Transfer, a(0)?, a(1)?, u64_le(d, 4)?)),
        3 => {
            // base(32) seed(u64 len + bytes) lamports space owner
            let seed_len = u64_le(d, 36)? as usize;
            Some((XferKind::CreateAccountWithSeed, a(0)?, a(1)?, u64_le(d, 44 + seed_len)?))
        }
        5 => Some((XferKind::WithdrawNonce, a(0)?, a(1)?, u64_le(d, 4)?)),
        11 => Some((XferKind::TransferWithSeed, a(0)?, a(2)?, u64_le(d, 4)?)),
        13 => Some((XferKind::CreateAccountAllowPrefund, a(1)?, a(0)?, u64_le(d, 4)?)),
        _ => None,
    }
}

fn key_of(v: &Val, f: &str) -> Option<[u8; 32]> {
    v.field(f).and_then(|x| x.key())
}

fn u64_of(v: &Val, f: &str) -> Option<u64> {
    v.field(f).and_then(|x| x.u64())
}

pub fn decode(tx: &TxView, pr: &Programs) -> Decoded {
    let mut out = Decoded::default();
    let ixs = tx.flatten();
    let mut prog_acc: HashSet<[u8; 32]> = HashSet::new();
    // last non-event Pump/AMM instruction seen (for event context)
    let mut ctx: Option<(bool, String, HashMap<String, [u8; 32]>)> = None;
    // context of every Pump / AMM instruction in execution order (for "Program data:" log events, which carry
    // no instruction of their own: matched by the log's invoke stack)
    let mut ix_ctx: Vec<Option<(bool, String, HashMap<String, [u8; 32]>)>> = Vec::new();
    if tx.success {
        for ix in &ixs {
            let is_pump = ix.program == pr.pump_id;
            let is_amm = ix.program == pr.amm_id;
            if ix.program == pr.system_id {
                if let Some((kind, from, to, lam)) = system_transfer(ix) {
                    if lam > 0 && from != to {
                        out.transfers.push(XferRow { from, to, lamports: lam, kind, top: ix.top, inner: ix.inner });
                    }
                }
                continue;
            }
            if pr.token_ids.contains(&ix.program) && ix.data.first() == Some(&9) {
                if let (Some(&ci), Some(&di)) = (ix.acc_idx.first(), ix.acc_idx.get(1)) {
                    let (pre, post) = (tx.pre.get(ci as usize).copied(), tx.post.get(ci as usize).copied());
                    if let (Some(pre), Some(post), Some(c), Some(dst)) = (pre, post, tx.key(ci), tx.key(di)) {
                        if pre > post {
                            out.transfers.push(XferRow { from: c, to: dst, lamports: pre - post, kind: XferKind::CloseAccount, top: ix.top, inner: ix.inner });
                        }
                    }
                }
                continue;
            }
            if !(is_pump || is_amm) {
                continue;
            }
            let idl = if is_pump { &pr.pump } else { &pr.amm };
            let named_ctx = idl.ix_by_data(&ix.data).filter(|_| !ix.data.starts_with(&pr.event_tag)).map(|def| {
                let named: HashMap<String, [u8; 32]> = def.accounts.iter().zip(&ix.accounts).map(|(n, k)| (n.clone(), *k)).collect();
                (is_pump, def.name.clone(), named)
            });
            ix_ctx.push(named_ctx);
            if ix.data.starts_with(&pr.event_tag) {
                out.pump_events_seen += 1;
                let disc = &ix.data[8..ix.data.len().min(16)];
                let Some(ev) = idl.event_by_disc(disc) else {
                    out.pump_events_undecoded += 1;
                    continue;
                };
                let Ok((v, trunc)) = idl.decode_struct(&ev.name, &ix.data[16..]) else {
                    out.pump_events_undecoded += 1;
                    continue;
                };
                handle_event(&mut out, is_pump, &ev.name, &v, trunc, ctx.as_ref(), ix, pr);
                continue;
            }
            if let Some(def) = idl.ix_by_data(&ix.data) {
                let mut named = HashMap::new();
                for (n, k) in def.accounts.iter().zip(&ix.accounts) {
                    named.insert(n.clone(), *k);
                    if !pr.wallet_names.contains(n.as_str()) {
                        prog_acc.insert(*k);
                    }
                }
                ctx = Some((is_pump, def.name.clone(), named));
            }
        }
    }
    // fallback: "Program data:" log events only when no self-CPI events were present
    if tx.success && out.pump_events_seen == 0 {
        let (pump_s, amm_s) = (codec::b58_encode(&pr.pump_id), codec::b58_encode(&pr.amm_id));
        // invoke stack: Some(index into ix_ctx) for Pump/AMM frames, None for other programs
        let mut stack: Vec<Option<usize>> = Vec::new();
        let mut next_ix = 0usize;
        let mut cur_ctx: Option<&(bool, String, HashMap<String, [u8; 32]>)> = None;
        for l in &tx.logs {
            if let Some(rest) = l.strip_prefix("Program ") {
                let mut w = rest.split_whitespace();
                if let (Some(p), Some(verb)) = (w.next(), w.next()) {
                    if verb == "invoke" {
                        if p == pump_s || p == amm_s {
                            stack.push(Some(next_ix));
                            next_ix += 1;
                        } else {
                            stack.push(None);
                        }
                    } else if verb == "success" || verb == "failed" || verb == "failed:" {
                        stack.pop();
                    }
                }
                cur_ctx = stack.last().copied().flatten().and_then(|i| ix_ctx.get(i)).and_then(|c| c.as_ref());
            }
            if let Some(b64) = l.strip_prefix("Program data: ") {
                let Some(bytes) = codec::b64_decode(b64.trim()) else { continue };
                if bytes.len() < 8 {
                    continue;
                }
                for (is_pump, idl) in [(true, &pr.pump), (false, &pr.amm)] {
                    if let Some(ev) = idl.event_by_disc(&bytes[..8]) {
                        out.pump_events_seen += 1;
                        match idl.decode_struct(&ev.name, &bytes[8..]) {
                            Ok((v, trunc)) => {
                                let dummy = RawIx { program: [0; 32], accounts: vec![], acc_idx: vec![], data: vec![], top: u32::MAX, inner: None, stack_height: None };
                                handle_event(&mut out, is_pump, &ev.name, &v, trunc, cur_ctx, &dummy, pr);
                            }
                            Err(_) => out.pump_events_undecoded += 1,
                        }
                        break;
                    }
                }
            }
        }
    }
    let mut pa: Vec<[u8; 32]> = prog_acc.into_iter().collect();
    pa.sort_unstable();
    out.program_accounts = pa;
    out
}

fn handle_event(out: &mut Decoded, is_pump: bool, name: &str, v: &Val, trunc: bool, ctx: Option<&(bool, String, HashMap<String, [u8; 32]>)>, ix: &RawIx, pr: &Programs) {
    let ctx_named = ctx.filter(|c| c.0 == is_pump);
    match (is_pump, name) {
        (true, "CreateEvent") => {
            let (Some(mint), Some(bc), Some(user), Some(creator)) = (key_of(v, "mint"), key_of(v, "bonding_curve"), key_of(v, "user"), key_of(v, "creator")) else {
                out.pump_events_undecoded += 1;
                return;
            };
            let quote = key_of(v, "quote_mint");
            out.creates.push(CreateRow {
                mint,
                bonding_curve: bc,
                user,
                creator,
                variant: ctx_named.map_or("unknown".into(), |c| c.1.clone()),
                is_mayhem: v.field("is_mayhem_mode").and_then(|x| x.bool()),
                quote_mint: quote,
                non_sol_quote: quote.is_some_and(|q| q != pr.wsol && q != [0; 32]),
                token_total_supply: u64_of(v, "token_total_supply"),
                virtual_sol: u64_of(v, "virtual_sol_reserves"),
                virtual_token: u64_of(v, "virtual_token_reserves"),
                real_token: u64_of(v, "real_token_reserves"),
                top: ix.top,
                inner: ix.inner,
            });
        }
        (true, "TradeEvent") => {
            let (Some(mint), Some(user), Some(vs), Some(vt)) = (key_of(v, "mint"), key_of(v, "user"), u64_of(v, "virtual_sol_reserves"), u64_of(v, "virtual_token_reserves")) else {
                out.pump_events_undecoded += 1;
                return;
            };
            out.trades.push(TradeRow {
                venue: Venue::Curve,
                mint: Some(mint),
                pool: None,
                user,
                is_buy: v.field("is_buy").and_then(|x| x.bool()).unwrap_or(false),
                quote_amount: u64_of(v, "sol_amount").unwrap_or(0),
                base_amount: u64_of(v, "token_amount").unwrap_or(0),
                price_num: vs as u128,
                price_den: vt as u128,
                liq_lamports: u64_of(v, "real_sol_reserves").unwrap_or(0),
                top: ix.top,
                inner: ix.inner,
                truncated: trunc,
            });
        }
        (true, "CompletePumpAmmMigrationEvent") | (true, "CompleteEvent") => {
            if let Some(mint) = key_of(v, "mint") {
                out.migrations.push(MigrationRow { mint, pool: key_of(v, "pool"), event: name.to_string() });
            }
        }
        (false, "BuyEvent") | (false, "SellEvent") => {
            let buy = name == "BuyEvent";
            let (Some(user), Some(br), Some(qr)) = (key_of(v, "user"), u64_of(v, "pool_base_token_reserves"), u64_of(v, "pool_quote_token_reserves")) else {
                out.pump_events_undecoded += 1;
                return;
            };
            let (base, quote) = if buy {
                (u64_of(v, "base_amount_out").unwrap_or(0), u64_of(v, "quote_amount_in").unwrap_or(0))
            } else {
                (u64_of(v, "base_amount_in").unwrap_or(0), u64_of(v, "quote_amount_out").unwrap_or(0))
            };
            // [U] whether event reserves are pre- or post-trade is not stated in the IDL; this
            // assumes pre-trade and applies the trade. Must be confirmed by a golden test on real data.
            let (b_after, q_after) = if buy { (br.saturating_sub(base), qr.saturating_add(quote)) } else { (br.saturating_add(base), qr.saturating_sub(quote)) };
            let mint = ctx_named.and_then(|c| c.2.get("base_mint").copied());
            out.trades.push(TradeRow {
                venue: Venue::Amm,
                mint,
                pool: key_of(v, "pool"),
                user,
                is_buy: buy,
                quote_amount: quote,
                base_amount: base,
                price_num: q_after as u128,
                price_den: b_after as u128,
                liq_lamports: q_after,
                top: ix.top,
                inner: ix.inner,
                truncated: trunc,
            });
        }
        (false, "CreatePoolEvent") => {
            if let Some(m) = key_of(v, "base_mint") {
                out.migrations.push(MigrationRow { mint: m, pool: key_of(v, "pool"), event: name.to_string() });
            }
        }
        _ => {}
    }
}

/// Market cap and FDV in lamports from bonding-curve reserves (fields verified in the IDL).
/// price per base unit = virtual_sol / virtual_token; FDV = price × total supply;
/// market cap = price × (total supply − tokens still in the curve). Decimals cancel out.
pub fn curve_caps(virtual_sol: u64, virtual_token: u64, total_supply: u64, real_token: u64) -> Option<(f64, f64)> {
    if virtual_token == 0 {
        return None;
    }
    let price = virtual_sol as f64 / virtual_token as f64;
    let fdv = price * total_supply as f64;
    let mcap = price * total_supply.saturating_sub(real_token) as f64;
    Some((mcap, fdv))
}

/// L7 cross-check: decoded SOL moves vs balance deltas, for accounts not touched by Pump/PumpSwap
/// or token programs. Returns (accounts checked, mismatches).
pub fn balance_check(tx: &TxView, d: &Decoded, pr: &Programs) -> (usize, usize) {
    if !tx.success || tx.pre.len() != tx.keys.len() || tx.post.len() != tx.keys.len() {
        return (0, 0);
    }
    let mut skip: HashSet<[u8; 32]> = d.program_accounts.iter().copied().collect();
    for ix in tx.flatten() {
        if ix.program == pr.pump_id || ix.program == pr.amm_id || pr.token_ids.contains(&ix.program) {
            skip.extend(ix.accounts.iter().copied());
        }
    }
    let mut net: HashMap<[u8; 32], i128> = HashMap::new();
    for x in &d.transfers {
        *net.entry(x.from).or_default() -= x.lamports as i128;
        *net.entry(x.to).or_default() += x.lamports as i128;
    }
    let (mut n, mut bad) = (0, 0);
    for (i, k) in tx.keys.iter().enumerate() {
        if skip.contains(k) {
            continue;
        }
        let mut delta = tx.post[i] as i128 - tx.pre[i] as i128;
        if i == 0 {
            delta += tx.fee as i128; // fee payer
        }
        let got = net.get(k).copied().unwrap_or(0);
        if delta != 0 || got != 0 {
            n += 1;
            if delta != got {
                bad += 1;
            }
        }
    }
    (n, bad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::idl::{set_field, tests::vendor};
    use crate::txview::{CIx, IIx};

    fn programs() -> Programs {
        Programs::load(&vendor("pump.json"), &vendor("pump_amm.json")).unwrap()
    }

    fn k(n: u8) -> [u8; 32] {
        [n; 32]
    }

    /// Fixture: user (key 1) pays, Pump create (top 0) with a self-CPI CreateEvent and a System
    /// CreateAccount (inner); then Pump buy (top 1) with a System transfer and a TradeEvent.
    fn fixture(pr: &Programs, success: bool) -> TxView {
        let pump = &pr.pump;
        let mut keys = vec![k(1), k(2), k(3), pr.pump_id, pr.system_id];
        let event_auth = k(9);
        keys.push(event_auth);
        let mut ce = pump.default_struct("CreateEvent").unwrap();
        set_field(&mut ce, "mint", Val::K(k(2)));
        set_field(&mut ce, "bonding_curve", Val::K(k(3)));
        set_field(&mut ce, "user", Val::K(k(1)));
        set_field(&mut ce, "creator", Val::K(k(1)));
        set_field(&mut ce, "quote_mint", Val::K(pr.wsol));
        set_field(&mut ce, "token_total_supply", Val::U(1_000));
        let mut ev = pr.event_tag.to_vec();
        ev.extend(&pump.events.iter().find(|e| e.name == "CreateEvent").unwrap().disc);
        ev.extend(pump.encode_struct("CreateEvent", &ce).unwrap());
        let mut te = pump.default_struct("TradeEvent").unwrap();
        set_field(&mut te, "mint", Val::K(k(2)));
        set_field(&mut te, "user", Val::K(k(1)));
        set_field(&mut te, "is_buy", Val::B(true));
        set_field(&mut te, "sol_amount", Val::U(5_000));
        set_field(&mut te, "virtual_sol_reserves", Val::U(30));
        set_field(&mut te, "virtual_token_reserves", Val::U(10));
        set_field(&mut te, "real_sol_reserves", Val::U(7_000));
        let mut ev2 = pr.event_tag.to_vec();
        ev2.extend(&pump.events.iter().find(|e| e.name == "TradeEvent").unwrap().disc);
        ev2.extend(pump.encode_struct("TradeEvent", &te).unwrap());
        let create_disc = pump.ixs.iter().find(|i| i.name == "create").unwrap().disc.clone();
        let buy_disc = pump.ixs.iter().find(|i| i.name == "buy").unwrap().disc.clone();
        let mut ca = 0u32.to_le_bytes().to_vec(); // CreateAccount
        ca.extend(1_500u64.to_le_bytes());
        ca.extend(82u64.to_le_bytes());
        ca.extend([0u8; 32]);
        let mut tr = 2u32.to_le_bytes().to_vec(); // Transfer
        tr.extend(5_000u64.to_le_bytes());
        keys.push(k(7)); // index 6: a fresh wallet paid by user via top-level transfer
        let mut tr2 = 2u32.to_le_bytes().to_vec();
        tr2.extend(1_000_000u64.to_le_bytes());
        TxView {
            sig: [5; 64],
            slot: 100,
            tx_index: 3,
            block_time: Some(1),
            recv_ms: 10,
            success,
            fee: 5_000,
            n_signers: 1,
            top: vec![
                // create: mint=k2, mint_authority..metadata=k3, user=k1
                CIx { program_idx: 3, accounts: vec![1, 2, 2, 2, 2, 2, 2, 0], data: create_disc },
                // buy: global, fee_recipient=k3, mint=k2, bonding_curve.., user=k1
                CIx { program_idx: 3, accounts: vec![2, 2, 1, 2, 2, 2, 0], data: buy_disc },
                CIx { program_idx: 4, accounts: vec![0, 6], data: tr2 },
            ],
            inner: vec![
                (0, vec![IIx { program_idx: 4, accounts: vec![0, 2], data: ca, stack_height: Some(2) }, IIx { program_idx: 3, accounts: vec![5], data: ev, stack_height: Some(2) }]),
                (1, vec![IIx { program_idx: 4, accounts: vec![0, 2], data: tr, stack_height: Some(2) }, IIx { program_idx: 3, accounts: vec![5], data: ev2, stack_height: Some(2) }]),
            ],
            keys,
            logs: vec![],
            pre: vec![10_000_000, 0, 0, 0, 1, 1, 0],
            post: vec![10_000_000 - 5_000 - 1_500 - 5_000 - 1_000_000, 0, 6_500, 0, 1, 1, 1_000_000],
        }
    }

    #[test]
    fn golden_fixture_from_idl_layouts() {
        let pr = programs();
        let tx = fixture(&pr, true);
        let d = decode(&tx, &pr);
        assert_eq!(d.creates.len(), 1);
        assert_eq!(d.creates[0].variant, "create");
        assert_eq!(d.creates[0].mint, k(2));
        assert!(!d.creates[0].non_sol_quote);
        assert_eq!(d.trades.len(), 1);
        assert_eq!((d.trades[0].price_num, d.trades[0].price_den), (30, 10));
        assert_eq!(d.trades[0].liq_lamports, 7_000);
        assert_eq!(d.transfers.len(), 3);
        assert_eq!(d.transfers[0].kind, XferKind::CreateAccount);
        assert_eq!(d.transfers[0].inner, Some(0));
        assert_eq!(d.pump_events_undecoded, 0);
        // the bonding curve (non-wallet IDL name) is a program account, the user is not
        assert!(d.program_accounts.contains(&k(3)));
        assert!(!d.program_accounts.contains(&k(1)));
        // L7: the plain wallet (key 6) reconciles with balances
        let (n, bad) = balance_check(&tx, &d, &pr);
        assert!(n >= 1);
        assert_eq!(bad, 0);
        // raw layer round trip
        assert_eq!(TxView::from_bytes(&tx.to_bytes()).unwrap(), tx);
    }

    #[test]
    fn failed_transaction_yields_nothing() {
        let pr = programs();
        let d = decode(&fixture(&pr, false), &pr);
        assert!(d.creates.is_empty() && d.trades.is_empty() && d.transfers.is_empty());
    }

    #[test]
    fn system_variants() {
        let mk = |data: Vec<u8>, n: usize| RawIx { program: [0; 32], accounts: (0..n as u8).map(|i| [i + 1; 32]).collect(), acc_idx: vec![], data, top: 0, inner: None, stack_height: None };
        let mut seed = 3u32.to_le_bytes().to_vec();
        seed.extend([9u8; 32]);
        seed.extend(4u64.to_le_bytes());
        seed.extend(b"abcd");
        seed.extend(777u64.to_le_bytes());
        let r = system_transfer(&mk(seed, 3)).unwrap();
        assert_eq!((r.0, r.3), (XferKind::CreateAccountWithSeed, 777));
        let mut tws = 11u32.to_le_bytes().to_vec();
        tws.extend(55u64.to_le_bytes());
        let r = system_transfer(&mk(tws, 3)).unwrap();
        assert_eq!((r.1, r.2, r.3), ([1; 32], [3; 32], 55));
        let mut pf = 13u32.to_le_bytes().to_vec();
        pf.extend(9u64.to_le_bytes());
        let r = system_transfer(&mk(pf, 2)).unwrap();
        assert_eq!((r.1, r.2), ([2; 32], [1; 32])); // funding is account 1
        assert!(system_transfer(&mk(1u32.to_le_bytes().to_vec(), 1)).is_none()); // Assign
    }

    #[test]
    fn caps_formula() {
        let (mcap, fdv) = curve_caps(30, 10, 1_000, 400).unwrap();
        assert_eq!(fdv, 3_000.0);
        assert_eq!(mcap, 1_800.0);
    }
}
