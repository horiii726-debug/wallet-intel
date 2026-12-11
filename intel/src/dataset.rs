//! ML dataset builder shared by `mltrain`, `mlrise`, `simbt` and `dq` (cleaner C5, K17, file 11 — 30 Nov 2026).
//!
//! Funding episode (rule [`EPISODE_RULE`]): the transfers INTO one recipient that are at most [`EPISODE_GAP_MS`] apart
//! form ONE episode = ONE example (a burst of transfers to one wallet is one decision, not several examples).
//! - an episode with any positive transfer is positive; its example is the last positive transfer (the one closest
//!   to the CREATE); its negative-sampled transfers are dropped (`SAME_EPISODE`), so an episode is never both;
//! - a funding stored once per coin (one funding before several creates) is assigned to the FIRST create; the later
//!   coins are that creator's history, not new examples (`DUPLICATE_KEY`);
//! - negatives: hash sample of all candidates; dropped when the recipient created within the label horizon
//!   (`NEG_RECIPIENT_CREATED`), when the horizon is still open (`CENSORED`) or when the same transfer is also stored
//!   as a positive (`BOTH_POS_AND_NEG`);
//! - a row without time goes to quarantine (`NO_TIME`), a non-finite feature too (`NON_FINITE`).
//!
//! Every row in is accounted for: in = examples + dropped + quarantined ([`crate::clean::Recon`]).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::clean::{reason, Quarantine, Recon};
use crate::pcreate::FEATS;

pub const EPISODE_RULE: &str = "EP1: same recipient, consecutive transfers <= 600 s apart";
pub const EPISODE_GAP_MS: u64 = 600_000;

/// one candidate row (positive or negative) before episode grouping
#[derive(Clone, Debug)]
pub struct Item {
    pub to: String,
    pub t: u64,
    pub pos: bool,
}

/// episode id per item (items of one recipient, sorted by time, split where the gap > EPISODE_GAP_MS)
pub fn episode_ids(items: &[Item]) -> Vec<usize> {
    let mut ord: Vec<usize> = (0..items.len()).collect();
    ord.sort_by(|&a, &b| items[a].to.cmp(&items[b].to).then(items[a].t.cmp(&items[b].t)).then(a.cmp(&b)));
    let mut id = vec![0; items.len()];
    let mut cur = 0usize;
    for (k, &i) in ord.iter().enumerate() {
        if k > 0 {
            let p = ord[k - 1];
            if items[p].to != items[i].to || items[i].t.saturating_sub(items[p].t) > EPISODE_GAP_MS {
                cur += 1;
            }
        }
        id[i] = cur;
    }
    id
}

/// the representative item of every episode: the last positive item if the episode has one, else the last item
pub fn representatives(items: &[Item], ids: &[usize]) -> Vec<usize> {
    let mut best: BTreeMap<usize, usize> = BTreeMap::new();
    for (i, it) in items.iter().enumerate() {
        let e = best.entry(ids[i]).or_insert(i);
        let b = &items[*e];
        let better = (it.pos && !b.pos) || (it.pos == b.pos && (it.t, i) > (b.t, *e));
        if better {
            *e = i;
        }
    }
    best.into_values().collect()
}

/// one training example
#[derive(Clone, Debug)]
pub struct Ex {
    pub t: u64,
    pub funder: String,
    pub to: String,
    pub sig: String,
    pub mint: String,
    pub y: f64,
    pub w: f64,
    pub x: Vec<f64>,
    /// positives: receive time of the create this funding preceded (the first one)
    pub create_t: Option<u64>,
    /// transfer amount (SOL)
    pub sol: f64,
}

/// The live sink keeps transfers for this long and stores a funding as positive only when the create comes within it
/// (live_window_s = 3600). A sampled negative whose recipient created LATER than this is a late positive (owner
/// 11 Dec: no 60 minute limit on "will it create"), weighted like the sample it came from.
pub const POS_LOOKBACK_MS: u64 = 3_600_000;

/// owner 12 Dec: the live window can change (1 h -> 6 h). Every capture run appends "start_ms<TAB>window_ms" here;
/// a funding at time t was held for the window of the run active at t. No file / before the first run: 1 h.
pub const WINDOW_HISTORY: &str = "data/intel/live/window_history.tsv";

fn window_runs() -> &'static Vec<(u64, u64)> {
    static R: std::sync::OnceLock<Vec<(u64, u64)>> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        let mut v: Vec<(u64, u64)> = std::fs::read_to_string(WINDOW_HISTORY)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_once('\t').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))))
            .collect();
        v.sort_unstable();
        v
    })
}

/// how long the live sink held a transfer received at `t_ms` (so a create within it is already a stored positive)
pub fn pos_lookback_at(runs: &[(u64, u64)], t_ms: u64) -> u64 {
    runs.iter().rev().find(|r| r.0 <= t_ms).map_or(POS_LOOKBACK_MS, |r| r.1)
}
pub const LATE_POSITIVE: &str = "LATE_POSITIVE";

pub struct Dataset {
    pub rows: Vec<Ex>,
    pub recon: Recon,
    pub hash: u64,
}

/// raw row as exported: column name -> value
pub type Raw = HashMap<String, String>;

/// builds the p_create dataset from exported positive rows (funding_pos_v2 keep, with `create_t` = time of the
/// create it preceded) and negative rows (transfers_neg_v2 with flags `created_within_h`, `also_pos`).
/// `now` / `h_ms` decide censoring; `wneg` is the case-control weight of a negative.
/// `gaps_ms`: capture gaps (first, last receive ms around a silence, `capture_gaps_ms`). A negative whose horizon
/// overlaps a gap is censored (`CENSORED_GAP`, T2 fix 1 Dec): a create inside the gap was never seen, so "did not
/// create" is not known (spec §12.3: a negative requires complete monitoring for the full horizon).
pub fn build_pcreate(pos: &[Raw], neg: &[Raw], now: u64, h_ms: u64, wneg: f64, gaps_ms: &[(u64, u64)], qu: &mut Quarantine) -> Dataset {
    let mut rc = Recon::new("c5_dataset");
    rc.rows_in = (pos.len() + neg.len()) as u64;
    let g = |r: &Raw, k: &str| r.get(k).cloned().unwrap_or_default();
    let tkey = |r: &Raw| format!("{}|{}|{}|{}", g(r, "sig"), g(r, "from"), g(r, "to"), g(r, "lamports"));
    let line = |r: &Raw| {
        let mut v: Vec<_> = r.iter().map(|(k, v)| format!("{k}={v}")).collect();
        v.sort();
        v.join(" ")
    };
    // positives: one per transfer, assigned to the first create
    let mut first: HashMap<String, (u64, usize)> = HashMap::new();
    for (i, r) in pos.iter().enumerate() {
        if g(r, "recv_ms").parse::<u64>().is_err() {
            qu.put(reason::NO_TIME, "funding_pos_v2", &line(r));
            rc.quarantine(reason::NO_TIME, 1);
            continue;
        }
        let ct = g(r, "create_t").parse::<u64>().unwrap_or(u64::MAX);
        let e = first.entry(tkey(r)).or_insert((ct, i));
        if (ct, i) < *e {
            *e = (ct, i);
        }
    }
    let kept_pos: HashSet<usize> = first.values().map(|v| v.1).collect();
    let n_pos_timed = pos.iter().filter(|r| g(r, "recv_ms").parse::<u64>().is_ok()).count();
    rc.drop(reason::DUPLICATE_KEY, (n_pos_timed - kept_pos.len()) as u64);
    let pos_keys: HashSet<String> = pos.iter().map(|r| format!("{}|{}", g(r, "sig"), g(r, "to"))).collect();
    // (row, label, weight, create time, mint of that create)
    let mut cand: Vec<(&Raw, bool, f64, Option<u64>, Option<String>)> = Vec::new();
    let mut ord_pos: Vec<usize> = kept_pos.into_iter().collect();
    ord_pos.sort_unstable();
    for i in ord_pos {
        // a positive is "created within the horizon H after the funding"; a later create is not a positive at H
        let (t, ct) = (g(&pos[i], "recv_ms").parse::<u64>().unwrap_or(0), g(&pos[i], "create_t").parse::<u64>().ok());
        if ct.is_some_and(|c| c > t.saturating_add(h_ms)) {
            rc.drop("CREATE_AFTER_H", 1);
            continue;
        }
        cand.push((&pos[i], true, 1.0, ct, pos[i].get("mint").cloned()));
    }
    let mut n_late = 0u64;
    let mut seen_neg: HashSet<String> = HashSet::new();
    for r in neg {
        let Ok(t) = g(r, "recv_ms").parse::<u64>() else {
            qu.put(reason::NO_TIME, "transfers_neg_v2", &line(r));
            rc.quarantine(reason::NO_TIME, 1);
            continue;
        };
        if !seen_neg.insert(tkey(r)) {
            rc.drop(reason::DUPLICATE_KEY, 1);
        } else if pos_keys.contains(&format!("{}|{}", g(r, "sig"), g(r, "to"))) || g(r, "also_pos") == "1" {
            rc.drop(reason::BOTH_POS_AND_NEG, 1);
        } else if let Some(c) = g(r, "created_at").parse::<u64>().ok().filter(|&c| c > t && c <= t.saturating_add(h_ms)) {
            if c - t <= pos_lookback_at(window_runs(), t).min(h_ms) {
                // created inside the live window: that funding is already a stored positive
                rc.drop(reason::NEG_RECIPIENT_CREATED, 1);
            } else {
                // created later than the live window but within H: a positive the window could not store
                n_late += 1;
                cand.push((r, true, wneg, Some(c), r.get("created_mint").cloned()));
            }
        } else if g(r, "created_within_h") == "1" {
            rc.drop(reason::NEG_RECIPIENT_CREATED, 1);
        } else if h_ms != u64::MAX && t + h_ms > now {
            // owner 11 Dec: h_ms = u64::MAX = no time limit: "did B create at any time up to the end of the data";
            // no horizon censoring and no capture-gap censoring in that mode
            rc.drop(reason::CENSORED, 1);
        } else if h_ms != u64::MAX && gaps_ms.iter().any(|&(a, b)| a < t + h_ms && b > t) {
            rc.drop(CENSORED_GAP, 1);
        } else {
            cand.push((r, false, wneg, None, None));
        }
    }
    rc.notes.push(format!("{LATE_POSITIVE}: {n_late} sampled transfers whose recipient created after {} min but within H", POS_LOOKBACK_MS / 60_000));
    // features; non-finite -> quarantine
    let mut items = Vec::new();
    let mut exs = Vec::new();
    for (r, y, w, create_t, mint) in cand {
        let x = crate::pcreate::feats(&|k: &str| r.get(k).cloned());
        if x.iter().any(|v| !v.is_finite()) {
            qu.put(reason::NON_FINITE, if y { "funding_pos_v2" } else { "transfers_neg_v2" }, &line(r));
            rc.quarantine(reason::NON_FINITE, 1);
            continue;
        }
        let t = g(r, "recv_ms").parse().unwrap_or(0);
        items.push(Item { to: g(r, "to"), t, pos: y });
        let sol = g(r, "lamports").parse::<f64>().map_or(0.0, |l| l / 1e9);
        exs.push(Ex { t, funder: g(r, "from"), to: g(r, "to"), sig: g(r, "sig"), mint: mint.filter(|m| !m.is_empty()).unwrap_or_else(|| "-".into()), y: y as u8 as f64, w, x, create_t, sol });
    }
    let ids = episode_ids(&items);
    let reps = representatives(&items, &ids);
    // never both: an episode is positive iff its representative is positive
    let mut ep_pos: HashMap<usize, bool> = HashMap::new();
    for (i, it) in items.iter().enumerate() {
        *ep_pos.entry(ids[i]).or_default() |= it.pos;
    }
    for &i in &reps {
        if ep_pos[&ids[i]] != items[i].pos {
            rc.fails.push(format!("episode {} positive but its example is negative", ids[i]));
        }
    }
    rc.drop(reason::SAME_EPISODE, (items.len() - reps.len()) as u64);
    let mut rows: Vec<Ex> = reps.into_iter().map(|i| exs[i].clone()).collect();
    rows.sort_by(|a, b| a.t.cmp(&b.t).then(a.sig.cmp(&b.sig)).then(a.to.cmp(&b.to)));
    rc.out = rows.len() as u64;
    // class counts per day + dataset hash (a rerun on the same data must give the same hash)
    let mut per_day: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut h = String::new();
    for e in &rows {
        let d = per_day.entry(crate::clean::date(e.t)).or_default();
        if e.y > 0.5 {
            d.0 += 1;
        } else {
            d.1 += 1;
        }
        h.push_str(&format!("{}|{}|{}|{};", e.sig, e.to, e.y, e.x.iter().map(|v| format!("{v:.9}")).collect::<Vec<_>>().join(",")));
    }
    let hash = crate::clean::fnv64(&h);
    rc.notes.push(format!("episode rule: {EPISODE_RULE}; examples {} ({} positive episodes, {} negative)", rows.len(), rows.iter().filter(|e| e.y > 0.5).count(), rows.iter().filter(|e| e.y < 0.5).count()));
    for (d, (p, n)) in per_day {
        rc.notes.push(format!("day {d}: positive {p}, negative {n}"));
    }
    rc.notes.push(format!("dataset hash {hash:016x}"));
    for f in FEATS {
        if ["sig", "from", "to", "mint", "funder", "creator"].contains(&f) {
            rc.fails.push(format!("identifier used as a feature: {f}"));
        }
    }
    Dataset { rows, recon: rc, hash }
}

pub const CENSORED_GAP: &str = "CENSORED_GAP";
/// a silence longer than this between two creates means the capture was down (creates arrive every few seconds)
pub const CAPTURE_GAP_MS: u64 = 600_000;

/// capture gaps from the receive times of all creates (one rule with `intel::known::gaps`)
pub fn capture_gaps_ms(mut create_ms: Vec<u64>) -> Vec<(u64, u64)> {
    create_ms.sort_unstable();
    crate::known::gaps(&create_ms, CAPTURE_GAP_MS)
}

/// reads a TSV with header into rows (column name -> value)
pub fn read_tsv(text: &str) -> Vec<Raw> {
    let mut l = text.lines();
    let head: Vec<String> = l.next().unwrap_or("").split('\t').map(String::from).collect();
    l.filter(|s| !s.is_empty()).map(|s| head.iter().cloned().zip(s.split('\t').map(String::from)).collect()).collect()
}

/// exports the live tables and builds the p_create dataset (mltrain and dq call this: one rule)
pub fn pcreate_from_duckdb(now: u64, h_ms: u64, wneg: f64) -> Result<Dataset, String> {
    Ok(pcreate_raws()?.build(now, h_ms, wneg))
}

/// the exported rows (positives, negatives with the recipient's first later create, capture gaps); built once and
/// labelled at any horizon with `build` (autotune tries several horizons on one export)
pub struct Raws {
    pub pos: Vec<Raw>,
    pub neg: Vec<Raw>,
    pub gaps: Vec<(u64, u64)>,
}

impl Raws {
    pub fn build(&self, now: u64, h_ms: u64, wneg: f64) -> Dataset {
        let mut qu = Quarantine::new("c5_dataset", now);
        let obs = crate::clean::obs_end_ms().map_or(now, |e| e.min(now)); // censor at the end of what we observed
        let mut ds = build_pcreate(&self.pos, &self.neg, obs, h_ms, wneg, &self.gaps, &mut qu);
        ds.recon.notes.push(format!("horizon {} min; capture gaps > {} min: {} ({:.0} min)", h_ms / 60_000, CAPTURE_GAP_MS / 60_000, self.gaps.len(), self.gaps.iter().map(|g| (g.1 - g.0) as f64 / 60_000.0).sum::<f64>()));
        let _ = qu.flush();
        let _ = ds.recon.write(now);
        ds
    }
}

pub fn pcreate_raws() -> Result<Raws, String> {
    let (Some(pos), Some(neg), Some(la)) = (crate::clean::src("funding_pos_v2"), crate::clean::src("transfers_neg_v2"), crate::clean::src("launches")) else {
        return Err("funding_pos_v2 / transfers_neg_v2 / launches not available yet".into());
    };
    // network columns are recomputed below with the one netfeat implementation (older stored rows do not carry them)
    let stored = || crate::live_sink::FEAT_HEADER.split('\t').filter(|c| !c.starts_with("net_"));
    let cols = stored().map(|c| format!("p.\"{c}\"")).collect::<Vec<_>>().join(",");
    let ncols = stored().map(|c| format!("n.\"{c}\"")).collect::<Vec<_>>().join(",");
    let _ = std::fs::create_dir_all("data/intel/models");
    let (tp, tn) = ("data/intel/models/_ds_pos.tsv", "data/intel/models/_ds_neg.tsv");
    let lsql = format!("(SELECT TRY_CAST(recv_ms AS BIGINT) t, sig, mint, fee_payer, \"user\", creator FROM {la})");
    let run = |sql: &str| -> Result<(), String> {
        let o = crate::clean::duck_output(&["-no-agent", "-readonly", crate::clean::DB, "-c", sql]).map_err(|e| e.to_string())?;
        if o.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&o.stderr).chars().take(400).collect())
        }
    };
    run(&format!("COPY (SELECT {cols}, p.mint, (SELECT min(l.t) FROM {lsql} l WHERE l.sig = p.create_sig) create_t FROM {pos} p WHERE p.filter_rule = 'keep') TO '{tp}' (DELIMITER '\\t', HEADER true);"))?;
    run(&format!(
        "COPY (WITH lw AS MATERIALIZED (SELECT t, mint, w FROM (SELECT t, mint, unnest([fee_payer, \"user\", creator]) w FROM {lsql}) WHERE w IS NOT NULL AND t IS NOT NULL)
         SELECT {ncols}, (SELECT min(lw.t) FROM lw WHERE lw.w = n.\"to\" AND lw.t > TRY_CAST(n.recv_ms AS BIGINT)) created_at,
           (SELECT arg_min(lw.mint, lw.t) FROM lw WHERE lw.w = n.\"to\" AND lw.t > TRY_CAST(n.recv_ms AS BIGINT)) created_mint,
           (EXISTS (SELECT 1 FROM {pos} p WHERE p.sig = n.sig AND p.\"to\" = n.\"to\"))::INT also_pos FROM {neg} n) TO '{tn}' (DELIMITER '\\t', HEADER true);"
    ))?;
    let o = crate::clean::duck_output(&["-no-agent", "-readonly", "-csv", "-noheader", crate::clean::DB, "-c", &format!("SELECT DISTINCT t FROM {lsql} WHERE t IS NOT NULL")])
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).chars().take(400).collect());
    }
    let gaps = capture_gaps_ms(String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.trim().parse().ok()).collect());
    let mut p = read_tsv(&std::fs::read_to_string(tp).unwrap_or_default());
    let mut n = read_tsv(&std::fs::read_to_string(tn).unwrap_or_default());
    let _ = std::fs::remove_file(tp);
    let _ = std::fs::remove_file(tn);
    // T3: local network features, as-of each row's own time (intel::netfeat, the same code the live sink runs)
    let net = crate::netfeat::NetIndex::from_duckdb()?;
    for r in p.iter_mut().chain(n.iter_mut()) {
        let (Some(f), Some(b), Some(t)) = (r.get("from").cloned(), r.get("to").cloned(), r.get("recv_ms").and_then(|x| x.parse::<u64>().ok())) else { continue };
        for (k, v) in crate::netfeat::NAMES.iter().zip(net.feats(&f, &b, t)) {
            r.insert(k.to_string(), format!("{v}"));
        }
    }
    Ok(Raws { pos: p, neg: n, gaps })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_follows_the_run_active_at_the_transfer() {
        let runs = [(1_000, 3_600_000), (5_000, 21_600_000)];
        assert_eq!(pos_lookback_at(&runs, 500), POS_LOOKBACK_MS); // before any recorded run: 1 h
        assert_eq!(pos_lookback_at(&runs, 4_999), 3_600_000);
        assert_eq!(pos_lookback_at(&runs, 5_000), 21_600_000);
        assert_eq!(pos_lookback_at(&[], 9_999), POS_LOOKBACK_MS);
    }

    fn raw(kv: &[(&str, &str)]) -> Raw {
        kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }
    const A: &str = "HhSfg8wwLJo3HtPph5AyTMB1vzShtX7Aziq195mZBRzS";
    const B: &str = "2msh3T1ypCHtnvVLpdCbCZCe7LAP4inJYMW6K1D5PSjU";
    const C: &str = "62GgqLbPrxsoAzwJnG5kYT7AP3shJXzzoFVKNUprLcP6";

    #[test]
    fn episodes_split_on_gap_and_recipient() {
        let it = |to: &str, t: u64, pos: bool| Item { to: to.into(), t, pos };
        let items = vec![it(B, 0, false), it(B, 300_000, true), it(B, 2_000_000, false), it(C, 100, false)];
        let ids = episode_ids(&items);
        assert_eq!(ids[0], ids[1]);
        assert_ne!(ids[1], ids[2]);
        assert_ne!(ids[0], ids[3]);
        let mut r = representatives(&items, &ids);
        r.sort_unstable();
        assert_eq!(r, vec![1, 2, 3]); // the positive represents its episode
    }

    #[test]
    fn k17_one_example_per_episode_never_both_and_reconciles() {
        let now = 10 * 86_400_000;
        let h = 3_600_000;
        // one funding stored for two coins (two create_sig) + a second transfer 60 s later in the same burst
        let p1 = raw(&[("sig", "s1"), ("from", A), ("to", B), ("lamports", "1000000000"), ("recv_ms", "1000"), ("mint", "m2"), ("create_t", "9000")]);
        let p1b = raw(&[("sig", "s1"), ("from", A), ("to", B), ("lamports", "1000000000"), ("recv_ms", "1000"), ("mint", "m1"), ("create_t", "5000")]);
        let p2 = raw(&[("sig", "s2"), ("from", A), ("to", B), ("lamports", "2000000000"), ("recv_ms", "61000"), ("mint", "m1"), ("create_t", "5000")]);
        let no_time = raw(&[("sig", "s9"), ("from", A), ("to", B), ("lamports", "1"), ("recv_ms", "-"), ("create_t", "5000")]);
        // negatives: same transfer as a positive; same burst as the positive; recipient created; censored; clean
        let n_both = raw(&[("sig", "s1"), ("from", A), ("to", B), ("lamports", "1000000000"), ("recv_ms", "1000")]);
        let n_burst = raw(&[("sig", "s3"), ("from", A), ("to", B), ("lamports", "5"), ("recv_ms", "30000")]);
        let n_created = raw(&[("sig", "s4"), ("from", A), ("to", C), ("lamports", "5"), ("recv_ms", "1000"), ("created_within_h", "1")]);
        let n_open = raw(&[("sig", "s5"), ("from", A), ("to", C), ("lamports", "5"), ("recv_ms", &(now - 10).to_string())]);
        let n_ok = raw(&[("sig", "s6"), ("from", C), ("to", A), ("lamports", "5"), ("recv_ms", "2000")]);
        let mut qu = Quarantine::new("test_c5", now);
        let pos = vec![p1, p1b, p2, no_time];
        let neg = vec![n_both, n_burst, n_created, n_open, n_ok];
        let ds = build_pcreate(&pos, &neg, now, h, 100.0, &[], &mut qu);
        assert!(ds.recon.pass(), "{}", ds.recon.report(0));
        assert_eq!(ds.rows.len(), 2, "{:?}", ds.rows.iter().map(|e| (&e.sig, e.y)).collect::<Vec<_>>());
        let pos_ex: Vec<&Ex> = ds.rows.iter().filter(|e| e.y > 0.5).collect();
        assert_eq!(pos_ex.len(), 1);
        assert_eq!(pos_ex[0].sig, "s2"); // last positive of the burst
        assert_eq!(ds.recon.quarantined.get(reason::NO_TIME), Some(&1));
        assert_eq!(ds.recon.dropped.get(reason::BOTH_POS_AND_NEG), Some(&1));
        assert_eq!(ds.recon.dropped.get(reason::NEG_RECIPIENT_CREATED), Some(&1));
        assert_eq!(ds.recon.dropped.get(reason::CENSORED), Some(&1));
        // rerun hash identical; truncation: dropping the later rows does not change the earlier example's features
        let ds2 = build_pcreate(&pos, &neg, now, h, 100.0, &[], &mut qu);
        assert_eq!(ds.hash, ds2.hash);
        let ds3 = build_pcreate(&pos[..2], &neg[4..], now, h, 100.0, &[], &mut qu);
        let a = ds.rows.iter().find(|e| e.sig == "s6").unwrap();
        let b = ds3.rows.iter().find(|e| e.sig == "s6").unwrap();
        assert_eq!(a.x, b.x);
    }

    #[test]
    fn no_time_limit_keeps_every_negative() {
        // h = u64::MAX: a fresh negative (horizon still open) and one inside a capture gap are both kept
        let neg = vec![raw(&[("sig", "n1"), ("from", "A"), ("to", "B"), ("lamports", "1"), ("recv_ms", "9000")]), raw(&[("sig", "n2"), ("from", "A"), ("to", "C"), ("lamports", "1"), ("recv_ms", "5000")])];
        let ds = build_pcreate(&[], &neg, 10_000, u64::MAX, 1.0, &[(4_000, 6_000)], &mut Quarantine::new("test_open", 10_000));
        assert_eq!(ds.rows.len(), 2);
        assert!(ds.rows.iter().all(|e| e.y < 0.5));
    }

    #[test]
    fn capture_gap_censors_negatives_not_positives() {
        let (now, h) = (10 * 86_400_000, 3_600_000);
        // capture down 5_000_000 .. 6_000_000 (ms); creates seen at 0, 1000, 5_000_000, 6_000_000, 9_000_000
        let g = capture_gaps_ms(vec![6_000_000, 0, 1000, 5_000_000, 9_000_000]);
        assert_eq!(g, vec![(1000, 5_000_000), (5_000_000, 6_000_000), (6_000_000, 9_000_000)]);
        let gap = [(5_000_000, 6_000_000)];
        let n_in_gap = raw(&[("sig", "a"), ("from", A), ("to", B), ("lamports", "5"), ("recv_ms", "4000000")]); // horizon 4.0-7.6 M overlaps
        let n_clear = raw(&[("sig", "b"), ("from", A), ("to", C), ("lamports", "5"), ("recv_ms", "7000000")]); // 7.0-10.6 M clear
        let p = raw(&[("sig", "c"), ("from", C), ("to", A), ("lamports", "5"), ("recv_ms", "4500000"), ("create_t", "4600000")]);
        let mut qu = Quarantine::new("test_c5", now);
        let ds = build_pcreate(&[p], &[n_in_gap, n_clear], now, h, 100.0, &gap, &mut qu);
        assert!(ds.recon.pass(), "{}", ds.recon.report(0));
        assert_eq!(ds.recon.dropped.get(CENSORED_GAP), Some(&1));
        let mut sigs: Vec<(&str, bool)> = ds.rows.iter().map(|e| (e.sig.as_str(), e.y > 0.5)).collect();
        sigs.sort();
        assert_eq!(sigs, vec![("b", false), ("c", true)]); // the positive inside a gap window stays (its create was seen)
    }

    #[test]
    fn late_create_is_a_positive_at_a_long_horizon() {
        let (now, day) = (30 * 86_400_000u64, 86_400_000u64);
        // recipient B created 3 days after the sampled transfer; C created 20 min after (stored positive covers it)
        let late = raw(&[("sig", "l"), ("from", A), ("to", B), ("lamports", "1500000000"), ("recv_ms", "1000"), ("created_at", &(1000 + 3 * day).to_string()), ("created_mint", "mL")]);
        let soon = raw(&[("sig", "s"), ("from", A), ("to", C), ("lamports", "5"), ("recv_ms", "1000"), ("created_at", "1201000")]);
        let none = raw(&[("sig", "n"), ("from", C), ("to", A), ("lamports", "5"), ("recv_ms", "2000")]);
        let mut qu = Quarantine::new("test_c5", now);
        // 7 day horizon: the 3 day create is a positive weighted like its sample; the 20 min one is left to the stored positive
        let ds = build_pcreate(&[], &[late.clone(), soon.clone(), none.clone()], now, 7 * day, 100.0, &[], &mut qu);
        assert!(ds.recon.pass(), "{}", ds.recon.report(0));
        let l = ds.rows.iter().find(|e| e.sig == "l").expect("late row");
        assert_eq!((l.y, l.w, l.create_t, l.mint.as_str(), l.sol), (1.0, 100.0, Some(1000 + 3 * day), "mL", 1.5));
        assert!(ds.rows.iter().all(|e| e.sig != "s"));
        assert_eq!(ds.rows.iter().find(|e| e.sig == "n").map(|e| e.y), Some(0.0));
        // 1 day horizon: the 3 day create is outside H, so that transfer is a negative at H
        let ds = build_pcreate(&[], &[late, soon, none], now, day, 100.0, &[], &mut qu);
        assert_eq!(ds.rows.iter().find(|e| e.sig == "l").map(|e| e.y), Some(0.0));
    }

    #[test]
    fn no_identifier_is_a_feature() {
        for f in FEATS {
            assert!(!["sig", "from", "to", "mint", "funder", "creator"].contains(&f));
        }
    }
}
