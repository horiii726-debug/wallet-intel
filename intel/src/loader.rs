//! Staging rows → `World` for the analysis pipeline, with wallet interning and V3-style classes.
//! Order key: ord = slot << 34 | tx_index << 18 | instruction position (top 8 bits, inner+1 10 bits).
//! Clock `t`: receive time, made non-decreasing along `ord` (block_time has 1 s resolution).

use std::collections::HashMap;
use std::io;

use crate::store::Store;
use crate::types::*;

#[derive(Default)]
pub struct Interner {
    pub ids: HashMap<String, W>,
    pub names: Vec<String>,
}

impl Interner {
    pub fn id(&mut self, s: &str) -> W {
        if let Some(&i) = self.ids.get(s) {
            return i;
        }
        let i = self.names.len() as W;
        self.ids.insert(s.to_string(), i);
        self.names.push(s.to_string());
        i
    }
}

pub struct Loaded {
    pub world: World,
    pub wallets: Interner,
    pub sigs: Vec<String>,
    pub mints: Interner,
    /// launch extras aligned with world.launches: (user, fee_payer, mayhem, non_sol_quote, variant)
    pub launch_meta: Vec<(W, W, Option<bool>, bool, String)>,
    pub rejects: Vec<String>,
    /// records seen twice (e.g. a resumed backfill chunk), removed by order key
    pub duplicates_removed: usize,
}

pub fn ord_key(slot: u64, tx_index: u64, top: u32, inner: Option<u32>) -> Option<u64> {
    if slot >= 1 << 30 || tx_index >= 1 << 16 || top >= 1 << 8 || inner.is_some_and(|i| i + 1 >= 1 << 10) {
        return None;
    }
    let pos = (top as u64) << 10 | inner.map_or(0, |i| i as u64 + 1);
    Some(slot << 34 | tx_index << 18 | pos)
}

struct Row<'a>(Vec<&'a str>);

impl Row<'_> {
    fn u(&self, i: usize) -> Option<u64> {
        self.0.get(i)?.parse().ok()
    }
    fn inner(&self, i: usize) -> Option<Option<u32>> {
        let s = self.0.get(i)?;
        if *s == "-" {
            Some(None)
        } else {
            s.parse().ok().map(Some)
        }
    }
    fn s(&self, i: usize) -> &str {
        self.0.get(i).copied().unwrap_or("")
    }
}

/// curated list rows: address \t CLASS \t source (V3 §7: every address carries its source)
pub fn load(st: &Store, curated: &[(String, Class, String)], t_end: Ms) -> io::Result<Loaded> {
    let mut wallets = Interner::default();
    let mut mints = Interner::default();
    let mut sig_ix = Interner::default();
    let mut rejects = Vec::new();
    // (ord, recv_ms, kind, payload)
    enum P {
        Tr(W, W, u64),
        La(u32, W, W, W, Option<bool>, bool, String),
        Td(u32, W, bool, f64, f64, f64, f64, f64),
    }
    let mut recs: Vec<(u64, u64, u64, P)> = Vec::new();
    // events decoded from "Program data:" logs have no instruction position: give them a unique
    // position after all instructions of the tx (top 255, inner 900 + sequence)
    let mut log_seq: HashMap<String, u32> = HashMap::new();
    for table in ["transfers", "launches", "trades"] {
        for hour in st.hours("staging", table) {
            for line in st.read_rows("staging", table, hour)? {
                let r = Row(line.split('\t').collect());
                let (Some(slot), Some(txi), Some(mut top), Some(mut inner), Some(recv)) = (r.u(1), r.u(2), r.u(3).map(|x| x as u32), r.inner(4), r.u(6)) else {
                    rejects.push(format!("{table}\tbad_row\t{line}"));
                    continue;
                };
                if top == u32::MAX {
                    let k = log_seq.entry(r.s(0).to_string()).or_insert(0);
                    top = 255;
                    inner = Some(900 + *k);
                    *k += 1;
                }
                let Some(ord) = ord_key(slot, txi, top, inner) else {
                    rejects.push(format!("{table}\tord_overflow\t{line}"));
                    continue;
                };
                let sig = sig_ix.id(r.s(0)) as u64;
                let p = match table {
                    "transfers" => {
                        let (Some(l), a, b) = (r.u(9), r.s(7), r.s(8)) else {
                            rejects.push(format!("{table}\tbad_lamports\t{line}"));
                            continue;
                        };
                        P::Tr(wallets.id(a), wallets.id(b), l)
                    }
                    "launches" => {
                        let m = mints.id(r.s(7));
                        let mayhem = r.s(14).parse().ok();
                        P::La(m, wallets.id(r.s(10)), wallets.id(r.s(9)), wallets.id(r.s(11)), mayhem, r.s(16) == "true", r.s(13).to_string())
                    }
                    _ => {
                        if r.s(8) == "-" {
                            rejects.push(format!("{table}\tno_mint\t{line}"));
                            continue;
                        }
                        let (num, den, liq) = (r.s(14).parse::<f64>().unwrap_or(0.0), r.s(15).parse::<f64>().unwrap_or(0.0), r.u(16).unwrap_or(0));
                        if den <= 0.0 {
                            rejects.push(format!("{table}\tzero_reserve\t{line}"));
                            continue;
                        }
                        P::Td(mints.id(r.s(8)), wallets.id(r.s(10)), r.s(11) == "true", r.s(13).parse().unwrap_or(0.0), num / den, liq as f64 / LAMPORTS_PER_SOL as f64, if r.s(7) == "curve" { num / LAMPORTS_PER_SOL as f64 } else { liq as f64 / LAMPORTS_PER_SOL as f64 }, r.u(12).unwrap_or(0) as f64 / LAMPORTS_PER_SOL as f64)
                    }
                };
                recs.push((ord, recv, sig, p));
            }
        }
    }
    let kind = |p: &P| match p { P::Tr(..) => 0u8, P::La(..) => 1, P::Td(..) => 2 };
    recs.sort_by_key(|x| (x.0, kind(&x.3)));
    let before = recs.len();
    recs.dedup_by(|a, b| a.0 == b.0 && kind(&a.3) == kind(&b.3));
    let duplicates_removed = before - recs.len();
    let mut w = World { t_end, ..Default::default() };
    let mut launch_meta = Vec::new();
    let mut seen_mint = std::collections::HashSet::new();
    let mut t = 0u64;
    for (ord, recv, sig, p) in recs {
        t = t.max(recv);
        let slot = ord >> 34;
        match p {
            P::Tr(from, to, lamports) => w.transfers.push(Transfer { ord, t, slot, sig, from, to, lamports }),
            P::La(mint, creator, user, fee_payer, mayhem, nsq, variant) => {
                if !seen_mint.insert(mint) {
                    rejects.push(format!("launches\tduplicate_mint\t{mint}"));
                    continue;
                }
                w.launches.push(Launch { ord, t, slot, sig, mint, creator });
                launch_meta.push((user, fee_payer, mayhem, nsq, variant));
            }
            P::Td(mint, trader, is_buy, tokens, price, liq_sol, v_quote_sol, quote_sol) => w.trades.push(Trade { ord, t, slot, sig, mint, trader, is_buy, tokens, price, liq_sol, v_quote_sol, quote_sol }),
        }
    }
    let n = wallets.names.len();
    let mut class = vec![Class::Ordinary; n];
    for hour in st.hours("staging", "program_accounts") {
        for line in st.read_rows("staging", "program_accounts", hour)? {
            if let Some(a) = line.split('\t').nth(2) {
                if let Some(&i) = wallets.ids.get(a) {
                    class[i as usize] = Class::Pda;
                }
            }
        }
    }
    for (a, c, _src) in curated {
        if let Some(&i) = wallets.ids.get(a) {
            class[i as usize] = *c;
        }
    }
    w.n_wallets = n;
    w.class = class;
    Ok(Loaded { world: w, wallets, sigs: sig_ix.names, mints, launch_meta, rejects, duplicates_removed })
}

/// curated list file: `address<TAB>CLASS<TAB>source` per line, `#` comments
pub fn parse_curated(text: &str) -> Result<Vec<(String, Class, String)>, String> {
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 3 || f[2].trim().is_empty() {
            return Err(format!("line {}: need address, class, source", i + 1));
        }
        let c = Class::parse(f[1].trim()).ok_or_else(|| format!("line {}: unknown class {}", i + 1, f[1]))?;
        out.push((f[0].trim().to_string(), c, f[2].trim().to_string()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ord_key_orders() {
        let a = ord_key(100, 5, 0, None).unwrap();
        let b = ord_key(100, 5, 0, Some(0)).unwrap();
        let c = ord_key(100, 5, 1, None).unwrap();
        let d = ord_key(100, 6, 0, None).unwrap();
        let e = ord_key(101, 0, 0, None).unwrap();
        assert!(a < b && b < c && c < d && d < e);
        assert!(ord_key(1 << 30, 0, 0, None).is_none());
    }
    #[test]
    fn curated_needs_source() {
        assert!(parse_curated("abc\tCEX_HOT\t").is_err());
        let v = parse_curated("# c\nabc\tCEX_HOT\thttps://example.org/list").unwrap();
        assert_eq!(v[0].1, Class::CexHot);
    }
}
