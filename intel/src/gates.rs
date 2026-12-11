//! Data gates that the spec names (G1/G2 gaps, G3 reconcile, G8 prices, G10 independent re-fetch),
//! coverage-leak test (V3 §11.3 as described in SOP Step 3 item 5), RPC helper.
//! NETWORK-BRIEF §6 (exact G1–G12 text) is not available here: these are the stricter readings,
//! logged in SOP_ISSUES.

use std::collections::{HashMap, HashSet};
use std::process::Command;

use crate::decode::{decode, Programs};
use crate::json::{self, Json};
use crate::stats::{wilson, Z95};
use crate::store::Store;
use crate::txview::TxView;
use crate::types::*;

#[derive(Clone, Debug)]
pub struct GateResult {
    pub id: &'static str,
    pub pass: bool,
    pub detail: String,
}

/// G1/G2: no silent gaps — every gap in the log is either recovered or listed
pub fn g_gaps(st: &Store) -> GateResult {
    let gaps = st.read_log("gaps.tsv");
    let unrecovered = gaps.iter().filter(|l| l.ends_with("unrecovered")).count();
    GateResult { id: "G1/G2", pass: unrecovered == 0, detail: format!("{} gap ranges logged, {unrecovered} unrecovered", gaps.len()) }
}

/// G3: raw and compacted counts reconcile exactly for every hour
pub fn g3_reconcile(st: &Store) -> GateResult {
    let mut bad = Vec::new();
    let hours: HashSet<u64> = st.read_log("counts.tsv").iter().filter_map(|l| l.split('\t').nth(1)?.parse().ok()).collect();
    for &h in &hours {
        let (r, c) = st.counts(h);
        if r != c {
            bad.push(format!("hour {h}: raw {r} vs compacted {c}"));
        }
    }
    GateResult { id: "G3", pass: bad.is_empty(), detail: if bad.is_empty() { format!("{} hours reconcile", hours.len()) } else { bad.join("; ") } }
}

/// G8 (proxy): every price positive and finite; a price only counts with liquidity ≥ floor;
/// no consecutive liquid price jump above `max_jump`× within a coin.
pub fn g8_prices(w: &World, floor: f64, max_jump: f64) -> GateResult {
    let mut last: HashMap<u32, f64> = HashMap::new();
    let (mut bad, mut jumps, mut n) = (0usize, 0usize, 0usize);
    for t in &w.trades {
        n += 1;
        if !(t.price.is_finite() && t.price > 0.0 && t.liq_sol.is_finite() && t.liq_sol >= 0.0) {
            bad += 1;
            continue;
        }
        if t.liq_sol < floor {
            continue;
        }
        if let Some(&p) = last.get(&t.mint) {
            let r = (t.price / p).max(p / t.price);
            if r > max_jump {
                jumps += 1;
            }
        }
        last.insert(t.mint, t.price);
    }
    GateResult { id: "G8", pass: bad == 0 && jumps == 0, detail: format!("{n} trades, {bad} invalid prices, {jumps} liquid jumps > {max_jump}x") }
}

/// Undecodable share of Pump/PumpSwap events (pass ≤ 0.5%)
pub fn g_undecodable(seen: u64, undecoded: u64) -> GateResult {
    let share = if seen == 0 { 0.0 } else { undecoded as f64 / seen as f64 };
    GateResult { id: "undecodable", pass: share <= 0.005, detail: format!("{undecoded}/{seen} = {:.4}%", share * 100.0) }
}

/// G10: compare a captured tx with the independently fetched RPC copy (same decoder on both).
pub fn g10_compare(captured: &TxView, rpc: &TxView, pr: &Programs) -> Result<(), String> {
    if captured.sig != rpc.sig {
        return Err("signature".into());
    }
    if captured.slot != rpc.slot {
        return Err(format!("slot {} vs {}", captured.slot, rpc.slot));
    }
    if captured.success != rpc.success || captured.fee != rpc.fee {
        return Err("status/fee".into());
    }
    if captured.keys != rpc.keys {
        return Err("account keys".into());
    }
    let (a, b) = (decode(captured, pr), decode(rpc, pr));
    let tr = |d: &crate::decode::Decoded| d.transfers.iter().map(|x| (x.from, x.to, x.lamports, x.top, x.inner)).collect::<Vec<_>>();
    if tr(&a) != tr(&b) {
        return Err("transfers differ".into());
    }
    if a.creates.len() != b.creates.len() || a.trades.len() != b.trades.len() {
        return Err("events differ".into());
    }
    Ok(())
}

/// RPC getTransaction through the system `curl` (no new crate). The URL is never printed.
/// Returns the `result` object. Caller logs every call with its reason and counts credits.
pub fn rpc_get_transaction(url: &str, sig_b58: &str) -> Result<Json, String> {
    let body = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"getTransaction","params":["{sig_b58}",{{"encoding":"json","maxSupportedTransactionVersion":1,"commitment":"confirmed"}}]}}"#);
    let out = Command::new("curl").args(["-s", "-X", "POST", "-H", "Content-Type: application/json", "--data", &body, url]).output().map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err("curl failed".into());
    }
    let j = json::parse(&String::from_utf8_lossy(&out.stdout))?;
    if let Some(e) = j.get("error") {
        return Err(format!("rpc error {:?}", e.get("code")));
    }
    j.get("result").cloned().filter(|r| !r.is_null()).ok_or("null result".into())
}

/// Coverage leak: are launches near a capture gap more common for one outcome than another?
/// Pass when the near-gap shares of GOOD and RUG coins have overlapping Wilson intervals.
pub fn coverage_leak(launch_t: &[(Ms, bool, bool)], gap_times: &[(Ms, Ms)], margin: Ms) -> GateResult {
    let near = |t: Ms| gap_times.iter().any(|&(a, b)| t + margin >= a && t <= b + margin);
    let (mut gn, mut gk, mut rn, mut rk) = (0, 0, 0, 0);
    for &(t, good, rug) in launch_t {
        if good {
            gn += 1;
            gk += near(t) as usize;
        }
        if rug {
            rn += 1;
            rk += near(t) as usize;
        }
    }
    let (g_lo, g_hi) = wilson(gk as f64, gn as f64, Z95);
    let (r_lo, r_hi) = wilson(rk as f64, rn as f64, Z95);
    let overlap = g_lo <= r_hi && r_lo <= g_hi;
    GateResult { id: "coverage-leak", pass: overlap, detail: format!("near-gap share: good {gk}/{gn}, rug {rk}/{rn}; {} gaps", gap_times.len()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_leak_detects_bias() {
        let mut v = Vec::new();
        for i in 0..100 {
            v.push((i * 1000, true, false));
            v.push((i * 1000 + 500_000, false, true));
        }
        // gap overlaps only the early (good) coins
        assert!(!coverage_leak(&v, &[(0, 100_000)], 0).pass);
        assert!(coverage_leak(&v, &[], 0).pass);
    }
}
