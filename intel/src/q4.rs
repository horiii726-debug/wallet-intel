//! Q4 (04 §7): wallet characteristics and patterns, descriptive, before any model.
//! Coin-unit feature cards (burner, main wallet, relay, coin/launch, family, collector, buyer
//! network), analysed GOOD vs BAD vs base with quantiles, quintile tables, single-feature AUC with
//! day-bootstrap CI, PSI, direction per day, redundancy and a truncation test.

use std::collections::{HashMap, HashSet};

use crate::bt;
use crate::evidence::Ev;
use crate::features::Pipeline;
use crate::graph::{backtrace, Index, TraceParams};
use crate::reputation::Verdict;
use crate::stats::{self, wilson, Z95};
use crate::trade::SnapCache;
use crate::types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsOf {
    /// data up to and including the CREATE record
    Create,
    /// data up to the entry decision (CREATE + entry delay)
    Entry,
    /// uses data after the decision: descriptive only, never a predictor
    After,
    /// computed from the as-of family snapshot (covered by the pipeline truncation test)
    Snapshot,
}

#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub id: &'static str,
    pub role: &'static str,
    pub name: &'static str,
    pub def: &'static str,
    pub as_of: AsOf,
    pub why: &'static str,
}

/// Feature cards, written before looking at outcomes (04 §7.1 item 1). Order = simplicity order.
pub const CARDS: &[Card] = &[
    Card { id: "B1", role: "burner", name: "burner_age_s", def: "CREATE time − creator first seen", as_of: AsOf::Create, why: "burners are fresh" },
    Card { id: "B2", role: "burner", name: "burner_prior_tx", def: "records touching the creator before CREATE", as_of: AsOf::Create, why: "burners have few transactions" },
    Card { id: "B3", role: "burner", name: "fund_to_create_lag_s", def: "CREATE − first material funding", as_of: AsOf::Create, why: "lead time (H6)" },
    Card { id: "B4", role: "burner", name: "balance_before_funding_sol", def: "SOL received before the first material funding", as_of: AsOf::Create, why: "fresh wallets start at 0" },
    Card { id: "B5", role: "burner", name: "dev_buy_sol", def: "creator buys within 2 s of CREATE (SOL)", as_of: AsOf::Entry, why: "skin in the game (H1)" },
    Card { id: "B6", role: "burner", name: "dev_capital_sol", def: "balance before CREATE + SOL sent to this coin's buyers in the 10 min before", as_of: AsOf::After, why: "H1 owner hypothesis (buyer identity is known only after CREATE)" },
    Card { id: "B7", role: "burner", name: "creator_prior_coins", def: "launches by the creator before", as_of: AsOf::Create, why: "burners usually create once" },
    Card { id: "M1", role: "main", name: "main_age_s", def: "CREATE − main wallet first seen (capture-limited)", as_of: AsOf::Create, why: "induk is long-lived" },
    Card { id: "M2", role: "main", name: "main_fresh_funded_per_day", def: "fresh fundings by main / days seen", as_of: AsOf::Create, why: "induk funds fresh wallets repeatedly" },
    Card { id: "M3", role: "main", name: "main_downstream_create_share", def: "share of main's closed fresh fundings whose recipient created within H", as_of: AsOf::Create, why: "conversion of the induk" },
    Card { id: "M4", role: "main", name: "main_fund_median_sol", def: "median fresh-funding amount", as_of: AsOf::Create, why: "capital per burner" },
    Card { id: "M5", role: "main", name: "main_fund_cv", def: "coefficient of variation of funding amounts", as_of: AsOf::Create, why: "scripted families fund uniform amounts" },
    Card { id: "M6", role: "main", name: "main_round_share", def: "share of fundings that are multiples of 0.1 SOL", as_of: AsOf::Create, why: "manual vs scripted" },
    Card { id: "M7", role: "main", name: "main_gap_median_s", def: "median time between fresh fundings", as_of: AsOf::Create, why: "operating rhythm" },
    Card { id: "M8", role: "main", name: "main_burstiness", def: "(σ − μ)/(σ + μ) of gaps", as_of: AsOf::Create, why: "bursty campaigns" },
    Card { id: "M9", role: "main", name: "main_hour_entropy", def: "entropy of UTC hours of fundings (bits)", as_of: AsOf::Create, why: "bots run all day" },
    Card { id: "M10", role: "main", name: "main_nonordinary_in_share", def: "share of main's incoming SOL from non-ORDINARY classes (CEX etc.)", as_of: AsOf::Create, why: "where the SOL comes from" },
    Card { id: "M11", role: "main", name: "main_active_days", def: "distinct days with outgoing transfers", as_of: AsOf::Create, why: "persistence (H7)" },
    Card { id: "M12", role: "main", name: "main_net_out_sol", def: "SOL out − SOL in before CREATE", as_of: AsOf::Create, why: "spent vs recovered" },
    Card { id: "R1", role: "relay", name: "hops_main_to_burner", def: "transfers on the funding path", as_of: AsOf::Create, why: "peel chains hide the induk" },
    Card { id: "R2", role: "relay", name: "relay_hold_median_s", def: "median time a relay holds SOL", as_of: AsOf::Create, why: "automation speed" },
    Card { id: "R3", role: "relay", name: "relay_peel_ratio", def: "median out/in amount per hop", as_of: AsOf::Create, why: "peel pattern" },
    Card { id: "R4", role: "relay", name: "relay_fanout", def: "median distinct recipients per relay", as_of: AsOf::Create, why: "single-use relays" },
    Card { id: "K1", role: "coin", name: "buys_in_create_slot", def: "non-creator buys in the CREATE slot", as_of: AsOf::Entry, why: "bundle sign" },
    Card { id: "K2", role: "coin", name: "buys_before_entry", def: "non-creator buys before our entry delay", as_of: AsOf::Entry, why: "snipers / bundle" },
    Card { id: "K3", role: "coin", name: "unique_buyers_before_entry", def: "distinct buyers before entry", as_of: AsOf::Entry, why: "early demand" },
    Card { id: "K4", role: "coin", name: "hour_utc", def: "UTC hour of CREATE", as_of: AsOf::Create, why: "time of day" },
    Card { id: "K5", role: "coin", name: "unique_buyers_60s", def: "distinct buyers in 60 s", as_of: AsOf::After, why: "descriptive demand" },
    Card { id: "K6", role: "coin", name: "buy_sell_ratio_60s", def: "buys / (sells + 1) in 60 s", as_of: AsOf::After, why: "descriptive pressure" },
    Card { id: "K7", role: "coin", name: "top3_buyer_share_60s", def: "share of buy SOL by the top 3 buyers in 60 s", as_of: AsOf::After, why: "concentration" },
    Card { id: "F1", role: "family", name: "family_size", def: "members in the as-of family", as_of: AsOf::Snapshot, why: "scale" },
    Card { id: "F2", role: "family", name: "family_closed_launches", def: "closed launches of the family", as_of: AsOf::Snapshot, why: "history depth" },
    Card { id: "F3", role: "family", name: "family_good_lb", def: "Wilson LB of the family good rate", as_of: AsOf::Snapshot, why: "reputation (Q2)" },
    Card { id: "F4", role: "family", name: "family_rug_lb", def: "Wilson LB of the family rug rate", as_of: AsOf::Snapshot, why: "reputation (Q2)" },
    Card { id: "F5", role: "family", name: "family_return_share", def: "share of past family launches with a return flow (H3)", as_of: AsOf::Snapshot, why: "ownership pattern" },
    Card { id: "F6", role: "family", name: "family_sell_p10_s", def: "p10 of the family's first material dev sell", as_of: AsOf::Snapshot, why: "exit budget" },
    Card { id: "C1", role: "collector", name: "collector_burners", def: "distinct past family burners that paid a collector", as_of: AsOf::Snapshot, why: "induk pengumpul" },
    Card { id: "N1", role: "buyer_network", name: "buyer_network_size", def: "wallets buying early in ≥ 2 past family coins", as_of: AsOf::Snapshot, why: "family buyer network (E10)" },
    Card { id: "N2", role: "buyer_network", name: "buyer_network_early_share", def: "share of this coin's buys before entry by the buyer network", as_of: AsOf::Entry, why: "network support" },
];

pub const NOT_AVAILABLE: &[&str] = &["name/symbol length and reuse (CreateEvent name/symbol are not carried into World yet)", "collector lag after sells and next-hop class (needs per-collector forward trace)"];

pub struct Ctx {
    pub d_ms: Ms,
    pub trace: TraceParams,
    pub min_fund: u64,
    pub h_ms: Ms,
}

fn med(v: &[f64]) -> f64 {
    stats::median(v).unwrap_or(f64::NAN)
}

/// Direct features (world + index only), in CARDS order for every non-Snapshot card; NaN = n/a.
pub fn direct(w: &World, ix: &Index, li: usize, c: &Ctx) -> HashMap<&'static str, f64> {
    let l = &w.launches[li];
    let cr = l.creator as usize;
    let mut f: HashMap<&'static str, f64> = HashMap::new();
    f.insert("B1", (l.t.saturating_sub(ix.first_seen_t[cr])) as f64 / 1000.0);
    f.insert("B2", ix.prior_acts(l.creator, l.ord) as f64);
    let first = ix.inc[cr].iter().map(|&e| &w.transfers[e as usize]).find(|x| x.ord < l.ord && x.lamports >= c.min_fund);
    f.insert("B3", first.map_or(f64::NAN, |x| (l.t - x.t) as f64 / 1000.0));
    f.insert("B4", first.map_or(f64::NAN, |fx| ix.inc[cr].iter().map(|&e| &w.transfers[e as usize]).filter(|x| x.ord < fx.ord).map(|x| x.lamports as f64).sum::<f64>() / 1e9));
    let trs: Vec<&Trade> = ix.trades_by_launch[li].iter().map(|&i| &w.trades[i as usize]).collect();
    f.insert("B5", trs.iter().filter(|t| t.trader == l.creator && t.is_buy && t.t <= l.t + 2 * SEC).map(|t| t.quote_sol).sum());
    let mut bal: f64 = 0.0;
    for &e in &ix.inc[cr] {
        let x = &w.transfers[e as usize];
        if x.ord < l.ord {
            bal += x.lamports as f64;
        }
    }
    let buyers: HashSet<W> = trs.iter().map(|t| t.trader).filter(|&t| t != l.creator).collect();
    let mut sent = 0.0;
    for &e in &ix.out[cr] {
        let x = &w.transfers[e as usize];
        if x.ord < l.ord {
            bal -= x.lamports as f64;
            if l.t - x.t <= 10 * MIN && buyers.contains(&x.to) {
                sent += x.lamports as f64;
            }
        }
    }
    f.insert("B6", (bal.max(0.0) + sent) / 1e9);
    f.insert("B7", ix.launches_by_creator[cr].iter().filter(|&&k| w.launches[k as usize].ord < l.ord).count() as f64);
    // main wallet = upstream wallet with the most prior fresh fundings (ties: fewer hops)
    let tr = backtrace(w, ix, l.creator, l.ord, l.t, &c.trace);
    let fresh = |u: W| -> Vec<&Transfer> {
        ix.out[u as usize].iter().map(|&e| &w.transfers[e as usize]).filter(|x| x.ord < l.ord && x.lamports >= c.min_fund && ix.first_seen_t[x.to as usize] == x.t).collect()
    };
    let best = tr.ups.iter().map(|u| (fresh(u.wallet).len(), std::cmp::Reverse(u.hops), u)).max_by_key(|x| (x.0, x.1));
    let nan_main = ["M1", "M2", "M3", "M4", "M5", "M6", "M7", "M8", "M9", "M10", "M11", "M12", "R1", "R2", "R3", "R4"];
    match best {
        None => {
            for k in nan_main {
                f.insert(k, f64::NAN);
            }
        }
        Some((_, _, up)) => {
            let m = up.wallet;
            let fl = fresh(m);
            let age = l.t.saturating_sub(ix.first_seen_t[m as usize]);
            f.insert("M1", age as f64 / 1000.0);
            f.insert("M2", fl.len() as f64 / (age as f64 / DAY as f64).max(1.0));
            let closed: Vec<&&Transfer> = fl.iter().filter(|x| x.t + c.h_ms <= l.t).collect();
            let conv = closed.iter().filter(|x| ix.launches_by_creator[x.to as usize].iter().any(|&k| { let lk = &w.launches[k as usize]; lk.ord > x.ord && lk.t <= x.t + c.h_ms })).count();
            f.insert("M3", if closed.is_empty() { f64::NAN } else { conv as f64 / closed.len() as f64 });
            let am: Vec<f64> = fl.iter().map(|x| x.lamports as f64 / 1e9).collect();
            f.insert("M4", med(&am));
            let mean = am.iter().sum::<f64>() / am.len().max(1) as f64;
            let sd = (am.iter().map(|a| (a - mean).powi(2)).sum::<f64>() / am.len().max(1) as f64).sqrt();
            f.insert("M5", if am.len() < 2 || mean == 0.0 { f64::NAN } else { sd / mean });
            f.insert("M6", if am.is_empty() { f64::NAN } else { am.iter().filter(|a| { let r = (*a * 10.0).fract(); !(0.01..=0.99).contains(&r) }).count() as f64 / am.len() as f64 });
            let gaps: Vec<f64> = fl.windows(2).map(|p| (p[1].t - p[0].t) as f64 / 1000.0).collect();
            f.insert("M7", med(&gaps));
            let gm = gaps.iter().sum::<f64>() / gaps.len().max(1) as f64;
            let gs = (gaps.iter().map(|g| (g - gm).powi(2)).sum::<f64>() / gaps.len().max(1) as f64).sqrt();
            f.insert("M8", if gaps.len() < 2 || gs + gm == 0.0 { f64::NAN } else { (gs - gm) / (gs + gm) });
            let mut hist = [0f64; 24];
            for x in &fl {
                hist[((x.t % DAY) / HOUR) as usize] += 1.0;
            }
            let tot: f64 = hist.iter().sum();
            f.insert("M9", if tot == 0.0 { f64::NAN } else { -hist.iter().filter(|&&h| h > 0.0).map(|h| (h / tot) * (h / tot).log2()).sum::<f64>() });
            let (mut tin, mut tno) = (0.0, 0.0);
            for &e in &ix.inc[m as usize] {
                let x = &w.transfers[e as usize];
                if x.ord < l.ord {
                    tin += x.lamports as f64;
                    if w.class[x.from as usize] != Class::Ordinary {
                        tno += x.lamports as f64;
                    }
                }
            }
            f.insert("M10", if tin == 0.0 { f64::NAN } else { tno / tin });
            let outs: Vec<&Transfer> = ix.out[m as usize].iter().map(|&e| &w.transfers[e as usize]).filter(|x| x.ord < l.ord).collect();
            let days: HashSet<u64> = outs.iter().map(|x| x.t / DAY).collect();
            f.insert("M11", days.len() as f64);
            f.insert("M12", (outs.iter().map(|x| x.lamports as f64).sum::<f64>() - tin) / 1e9);
            f.insert("R1", up.hops as f64);
            let (mut hold, mut peel, mut fan) = (vec![], vec![], vec![]);
            for p in up.path.windows(2) {
                let (a, b) = (&w.transfers[p[0] as usize], &w.transfers[p[1] as usize]);
                hold.push((b.t - a.t) as f64 / 1000.0);
                peel.push(b.lamports as f64 / a.lamports.max(1) as f64);
                let x = a.to as usize;
                let rec: HashSet<W> = ix.out[x].iter().map(|&e| &w.transfers[e as usize]).filter(|t| t.ord < l.ord).map(|t| t.to).collect();
                fan.push(rec.len() as f64);
            }
            f.insert("R2", med(&hold));
            f.insert("R3", med(&peel));
            f.insert("R4", med(&fan));
        }
    }
    let te = l.t + c.d_ms;
    let early: Vec<&&Trade> = trs.iter().filter(|t| t.is_buy && t.trader != l.creator && t.t <= te).collect();
    f.insert("K1", early.iter().filter(|t| t.slot == l.slot).count() as f64);
    f.insert("K2", early.len() as f64);
    f.insert("K3", early.iter().map(|t| t.trader).collect::<HashSet<W>>().len() as f64);
    f.insert("K4", ((l.t % DAY) / HOUR) as f64);
    let m60: Vec<&&Trade> = trs.iter().filter(|t| t.trader != l.creator && t.t <= l.t + 60 * SEC).collect();
    f.insert("K5", m60.iter().filter(|t| t.is_buy).map(|t| t.trader).collect::<HashSet<W>>().len() as f64);
    let (nb, ns) = (m60.iter().filter(|t| t.is_buy).count() as f64, m60.iter().filter(|t| !t.is_buy).count() as f64);
    f.insert("K6", nb / (ns + 1.0));
    let mut by: HashMap<W, f64> = HashMap::new();
    for t in m60.iter().filter(|t| t.is_buy) {
        *by.entry(t.trader).or_default() += t.quote_sol;
    }
    let mut v: Vec<f64> = by.values().copied().collect();
    v.sort_by(|a, b| b.total_cmp(a));
    let tot: f64 = v.iter().sum();
    f.insert("K7", if tot == 0.0 { f64::NAN } else { v.iter().take(3).sum::<f64>() / tot });
    f
}

/// Snapshot features (family as-of the hour before CREATE) + N2.
pub fn snapshot_feats(w: &World, pl: &Pipeline, cache: &mut SnapCache, li: usize, ret_first: &HashMap<W, Ms>, coll_first: &HashMap<W, Ms>, d_ms: Ms) -> HashMap<&'static str, f64> {
    let l = &w.launches[li];
    let mut f: HashMap<&'static str, f64> = HashMap::new();
    let fam = pl.lrows[li].match_wallet.and_then(|m| cache.family_of(m, l.t));
    let Some(fam) = fam else {
        for k in ["F1", "F2", "F3", "F4", "F5", "F6", "C1", "N1", "N2"] {
            f.insert(k, f64::NAN);
        }
        return f;
    };
    f.insert("F1", fam.members.len() as f64);
    f.insert("F2", fam.n_closed as f64);
    f.insert("F3", fam.good_lb);
    f.insert("F4", fam.rug_lb);
    let past: Vec<usize> = fam.launches.iter().map(|&k| k as usize).filter(|&k| w.launches[k].t < l.t).collect();
    let ret = past.iter().filter(|&&k| ret_first.get(&w.launches[k].creator).is_some_and(|&t| t < l.t)).count();
    f.insert("F5", if past.is_empty() { f64::NAN } else { ret as f64 / past.len() as f64 });
    f.insert("F6", fam.exit_budget_ms.map_or(f64::NAN, |b| b / 1000.0));
    f.insert("C1", past.iter().filter(|&&k| coll_first.get(&w.launches[k].creator).is_some_and(|&t| t < l.t)).count() as f64);
    let mut cnt: HashMap<W, usize> = HashMap::new();
    for &k in &past {
        let lk = &w.launches[k];
        let s: HashSet<W> = pl.ix.trades_by_launch[k].iter().map(|&i| &w.trades[i as usize]).filter(|t| t.is_buy && t.trader != lk.creator && t.t <= lk.t + d_ms && t.t < l.t).map(|t| t.trader).collect();
        for b in s {
            *cnt.entry(b).or_default() += 1;
        }
    }
    let net: HashSet<W> = cnt.into_iter().filter(|x| x.1 >= 2).map(|x| x.0).collect();
    f.insert("N1", net.len() as f64);
    let early: Vec<&Trade> = pl.ix.trades_by_launch[li].iter().map(|&i| &w.trades[i as usize]).filter(|t| t.is_buy && t.trader != l.creator && t.t <= l.t + d_ms).collect();
    f.insert("N2", if early.is_empty() { f64::NAN } else { early.iter().filter(|t| net.contains(&t.trader)).count() as f64 / early.len() as f64 });
    f
}

pub fn return_maps(pl: &Pipeline) -> (HashMap<W, Ms>, HashMap<W, Ms>) {
    let mut ret: HashMap<W, Ms> = HashMap::new();
    for e in pl.fb.edges.iter().filter(|e| e.ev == Ev::E5) {
        let x = ret.entry(e.b).or_insert(e.t);
        *x = (*x).min(e.t);
    }
    let mut coll: HashMap<W, Ms> = HashMap::new();
    for &(t, _, b) in &pl.fb.collector_hits {
        let x = coll.entry(b).or_insert(t);
        *x = (*x).min(t);
        let y = ret.entry(b).or_insert(t);
        *y = (*y).min(t);
    }
    (ret, coll)
}

#[derive(Clone, Debug)]
pub struct CardResult {
    pub card: Card,
    pub n: [usize; 3],
    pub q: [[f64; 5]; 3],
    pub quint_good: Vec<(f64, f64, usize, usize)>,
    pub quint_rug: Vec<(f64, f64, usize, usize)>,
    pub auc_good: Option<f64>,
    pub auc_good_ci: (f64, f64),
    pub auc_rug: Option<f64>,
    pub psi: f64,
    pub dir_days: (usize, usize),
    pub trunc: Option<(usize, usize)>,
    pub redundant_with: Option<&'static str>,
    pub kept: bool,
    pub reason: String,
}

pub struct CoinRow {
    pub li: usize,
    pub day: u64,
    pub train: bool,
    pub group: usize, // 0 GOOD family, 1 BAD family, 2 base (all others)
    pub good: bool,
    pub rug: bool,
    pub f: HashMap<&'static str, f64>,
}

pub fn group_of(v: Verdict, qualified: bool) -> usize {
    match (qualified, v) {
        (true, Verdict::Good) => 0,
        (true, Verdict::Bad) => 1,
        _ => 2,
    }
}

/// Analyse every card on `rows` (non-holdout coins). `trunc` holds truncation results by card id.
pub fn analyse(rows: &[CoinRow], trunc: &HashMap<&'static str, (usize, usize)>, seed: u64, n_boot: usize) -> Vec<CardResult> {
    let mut out: Vec<CardResult> = Vec::new();
    let mut kept_vals: Vec<(&'static str, Vec<f64>, Vec<usize>)> = Vec::new();
    for card in CARDS {
        let ok: Vec<&CoinRow> = rows.iter().filter(|r| r.f.get(card.id).is_some_and(|v| v.is_finite())).collect();
        let val = |r: &CoinRow| r.f[card.id];
        let mut n = [0usize; 3];
        let mut q = [[f64::NAN; 5]; 3];
        for g in 0..3 {
            let v: Vec<f64> = ok.iter().filter(|r| r.group == g).map(|r| val(r)).collect();
            n[g] = v.len();
            for (j, p) in [0.1, 0.25, 0.5, 0.75, 0.9].iter().enumerate() {
                q[g][j] = stats::quantile(&v, *p).unwrap_or(f64::NAN);
            }
        }
        let x: Vec<f64> = ok.iter().map(|r| val(r)).collect();
        let yg: Vec<bool> = ok.iter().map(|r| r.good).collect();
        let yr: Vec<bool> = ok.iter().map(|r| r.rug).collect();
        let days: Vec<u64> = ok.iter().map(|r| r.day).collect();
        let auc_good = stats::auc(&x, &yg);
        let auc_good_ci = bt::day_bootstrap(&days, &|sel: &[usize]| stats::auc(&sel.iter().map(|&i| x[i]).collect::<Vec<_>>(), &sel.iter().map(|&i| yg[i]).collect::<Vec<_>>()).unwrap_or(f64::NAN), n_boot, seed);
        let auc_rug = stats::auc(&x, &yr);
        let tr: Vec<f64> = ok.iter().filter(|r| r.train).map(|r| val(r)).collect();
        let va: Vec<f64> = ok.iter().filter(|r| !r.train).map(|r| val(r)).collect();
        let psi = bt::psi(&tr, &va);
        let overall = auc_good.map_or(0.0, |a| a - 0.5).signum();
        let mut ud: Vec<u64> = days.clone();
        ud.sort_unstable();
        ud.dedup();
        let mut same = 0;
        for d in &ud {
            let idx: Vec<usize> = (0..x.len()).filter(|&i| days[i] == *d).collect();
            if let Some(a) = stats::auc(&idx.iter().map(|&i| x[i]).collect::<Vec<_>>(), &idx.iter().map(|&i| yg[i]).collect::<Vec<_>>()) {
                if (a - 0.5).signum() == overall && overall != 0.0 {
                    same += 1;
                }
            }
        }
        let ids: Vec<usize> = ok.iter().map(|r| r.li).collect();
        let mut redundant_with = None;
        for (kid, kv, kl) in &kept_vals {
            let pos: HashMap<usize, usize> = kl.iter().enumerate().map(|(i, &l)| (l, i)).collect();
            let (mut a, mut b) = (vec![], vec![]);
            for (i, l) in ids.iter().enumerate() {
                if let Some(&j) = pos.get(l) {
                    a.push(x[i]);
                    b.push(kv[j]);
                }
            }
            if stats::spearman(&a, &b).is_some_and(|r| r.abs() > 0.9) {
                redundant_with = Some(*kid);
                break;
            }
        }
        let tr_res = trunc.get(card.id).copied();
        let sig = auc_good_ci.0 > 0.5 || auc_good_ci.1 < 0.5;
        let (kept, reason) = if card.as_of == AsOf::After {
            (false, "descriptive: uses data after the decision".to_string())
        } else if ok.len() < 100 {
            (false, format!("too few ({} coins)", ok.len()))
        } else if tr_res.is_some_and(|(_, bad)| bad > 0) {
            (false, "truncation test failed".into())
        } else if !sig {
            (false, "good-rate AUC CI includes 0.5".into())
        } else if psi.is_finite() && psi > 0.25 {
            (false, format!("unstable (PSI {psi:.2})"))
        } else if same * 2 <= ud.len() {
            (false, format!("direction holds on {same}/{} days only", ud.len()))
        } else if let Some(r) = redundant_with {
            (false, format!("redundant with {r} (|ρ| > 0.9)"))
        } else {
            (true, "all card rules pass".into())
        };
        if kept {
            kept_vals.push((card.id, x.clone(), ids.clone()));
        }
        out.push(CardResult { card: *card, n, q, quint_good: bt::quintiles(&x, &yg), quint_rug: bt::quintiles(&x, &yr), auc_good, auc_good_ci, auc_rug, psi, dir_days: (same, ud.len()), trunc: tr_res, redundant_with, kept, reason });
    }
    out
}

pub fn fmt_ci(k: usize, n: usize) -> String {
    let (lo, hi) = wilson(k as f64, n as f64, Z95);
    format!("{k}/{n} [{lo:.2},{hi:.2}]")
}
