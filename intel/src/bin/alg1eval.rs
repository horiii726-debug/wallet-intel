//! alg1eval — how many creators does Algorithm 1 (the live funding filter, `live_sink.rs` noise rules) catch?
//! Step T1 of the 1 Dec plan (spec §4.3, §17 "recall of known creators under each Algorithm 1 filter configuration").
//! Read-only, 0 RPC, 0 gRPC: DuckDB tables `launches`, `funding_pos_v2`, `transfers_sample`.
//!
//! Universe: every CREATE (one row per mint, dev = fee payer) whose slot lies inside the window in which the live sink
//! wrote creator fundings (min..max `create_slot` of `funding_pos_v2`). A create is
//!   - "known creator" when the same fee payer created an earlier coin anywhere in `launches` (warm-up before the window),
//!   - "funding visible" when the sink stored at least one plain SOL transfer into a create wallet in the 1 h RAM window,
//!   - "clean" when one of those transfers passed every noise rule (`keep`).
//!
//! Shadow sweep (spec §4.3): what a different minimum would keep. Upper bound: a transfer dropped as `below_min` was
//! never checked by the later rules (cheapest rule first), so it may still fail one of them. Candidate volume comes
//! from the 0.5 % hash sample `transfers_sample` of every plain transfer (count / 0.005 / hours of that sample).
//! Output: reports/intel/alg1/recall.md

use std::fmt::Write as _;
use std::process::Command;

const SETUP: &str = "
CREATE TEMP TABLE w AS SELECT min(TRY_CAST(create_slot AS BIGINT)) s0, max(TRY_CAST(create_slot AS BIGINT)) s1 FROM funding_pos_v2;
CREATE TEMP TABLE la AS SELECT mint, any_value(fee_payer) dev, min(TRY_CAST(slot AS BIGINT)) s FROM launches WHERE mint IS NOT NULL GROUP BY mint;
CREATE TEMP TABLE u AS SELECT la.*, (SELECT max(p.s) FROM la p WHERE p.dev = la.dev AND p.s < la.s) prev_s
  FROM la, w WHERE la.s BETWEEN w.s0 AND w.s1;
CREATE TEMP TABLE f AS SELECT mint, TRY_CAST(lamports AS DOUBLE) / 1e9 sol, filter_rule r,
  (TRY_CAST(create_slot AS BIGINT) - TRY_CAST(slot AS BIGINT)) * 0.214 delay_s FROM funding_pos_v2 WHERE mint IN (SELECT mint FROM u);
CREATE TEMP TABLE pm AS SELECT mint, bool_or(r = 'keep') k FROM f GROUP BY mint;
CREATE TEMP TABLE ts AS SELECT TRY_CAST(lamports AS DOUBLE) / 1e9 sol, rule r, TRY_CAST(slot AS BIGINT) s FROM transfers_sample;
CREATE TEMP TABLE tsh AS SELECT (max(s) - min(s)) * 0.214 / 3600.0 h FROM ts;
";

/// (heading, explanation, query) — each runs after SETUP in its own read-only DuckDB process
const SECTIONS: &[(&str, &str, &str)] = &[
    (
        "1. Creates caught, by path",
        "known creator = the fee payer created an earlier coin; clean = a funding passed every noise rule.",
        "SELECT CASE WHEN prev_s IS NOT NULL THEN 'known creator (created before)' ELSE 'first create seen' END path,
           count(*) creates, count(pm.mint) funding_visible, round(100.0 * count(pm.mint) / count(*), 1) pct_visible,
           count(*) FILTER (WHERE pm.k) clean, round(100.0 * count(*) FILTER (WHERE pm.k) / count(*), 1) pct_clean
         FROM u LEFT JOIN pm USING (mint) GROUP BY ROLLUP (1) ORDER BY 1 NULLS LAST",
    ),
    (
        "2. Upper bound if a known-creator path is added",
        "today = clean funding only; + known = clean funding OR the fee payer created before (a watch list of past creators).",
        "SELECT count(*) creates,
           count(*) FILTER (WHERE pm.k) today, round(100.0 * count(*) FILTER (WHERE pm.k) / count(*), 1) pct_today,
           count(*) FILTER (WHERE pm.k OR prev_s IS NOT NULL) with_known_path,
           round(100.0 * count(*) FILTER (WHERE pm.k OR prev_s IS NOT NULL) / count(*), 1) pct_with_known_path
         FROM u LEFT JOIN pm USING (mint)",
    ),
    (
        "3. Which rule removed the creator fundings (first-create path only)",
        "per create: the rules its visible fundings got (a create can count under several rules).",
        "SELECT f.r rule, count(DISTINCT f.mint) creates, round(100.0 * count(DISTINCT f.mint) / (SELECT count(*) FROM u WHERE prev_s IS NULL), 1) pct_of_first_creates,
           count(*) fundings, round(median(f.sol), 3) median_sol
         FROM f JOIN u USING (mint) WHERE u.prev_s IS NULL GROUP BY 1 ORDER BY 2 DESC",
    ),
    (
        "4. Shadow sweep of the minimum (first-create path; upper bound, see header)",
        "recall = first creates with a funding >= min that was `keep` or `below_min`; volume = sampled plain transfers with the same test, per hour.",
        "WITH m(min_sol) AS (VALUES (0.01), (0.02), (0.05), (0.1), (0.2), (0.4)),
           fc AS (SELECT count(*) n FROM u WHERE prev_s IS NULL)
         SELECT m.min_sol,
           (SELECT count(DISTINCT f.mint) FROM f JOIN u USING (mint) WHERE u.prev_s IS NULL AND f.r IN ('keep', 'below_min') AND f.sol >= m.min_sol) creates_kept,
           round(100.0 * (SELECT count(DISTINCT f.mint) FROM f JOIN u USING (mint) WHERE u.prev_s IS NULL AND f.r IN ('keep', 'below_min') AND f.sol >= m.min_sol) / fc.n, 1) recall_pct,
           round((SELECT count(*) FROM ts WHERE r IN ('keep', 'below_min') AND sol >= m.min_sol) / 0.005 / (SELECT h FROM tsh)) candidates_per_h,
           round(100.0 * (SELECT count(DISTINCT f.mint) FROM f JOIN u USING (mint) WHERE u.prev_s IS NULL AND f.r IN ('keep', 'below_min') AND f.sol >= m.min_sol)
             / ((SELECT count(*) FROM ts WHERE r IN ('keep', 'below_min') AND sol >= m.min_sol) / 0.005 / (SELECT h FROM tsh)
                * (SELECT (s1 - s0) * 0.214 / 3600.0 FROM w)), 3) creates_per_100_candidates
         FROM m, fc ORDER BY 1",
    ),
    (
        "5. Funding -> create delay of the visible fundings (10-min buckets)",
        "the RAM window is 1 h; a flat distribution up to the edge means older fundings are cut off.",
        "SELECT (floor(delay_s / 600) * 10)::INT || '-' || (floor(delay_s / 600) * 10 + 10)::INT || ' min' bucket, count(*) fundings,
           round(100.0 * count(*) / sum(count(*)) OVER (), 1) pct
         FROM f WHERE delay_s >= 0 GROUP BY floor(delay_s / 600) ORDER BY floor(delay_s / 600)",
    ),
    (
        "6. Known creators: time since the same wallet's previous create",
        "how long a watch list must remember a past creator to see its next create.",
        "SELECT count(*) known_creates,
           round(median((s - prev_s) * 0.214 / 60.0), 1) median_min,
           round(100.0 * count(*) FILTER (WHERE (s - prev_s) * 0.214 <= 3600) / count(*), 1) pct_le_1h,
           round(100.0 * count(*) FILTER (WHERE (s - prev_s) * 0.214 <= 6 * 3600) / count(*), 1) pct_le_6h,
           round(100.0 * count(*) FILTER (WHERE (s - prev_s) * 0.214 <= 24 * 3600) / count(*), 1) pct_le_24h,
           round(100.0 * count(*) FILTER (WHERE (s - prev_s) * 0.214 <= 72 * 3600) / count(*), 1) pct_le_72h
         FROM u WHERE prev_s IS NOT NULL",
    ),
    (
        "7. Watch-list size",
        "distinct past creators a known-creator path would have to watch (all creates in `launches` up to the window end).",
        "SELECT count(DISTINCT dev) creators_ever, (SELECT count(DISTINCT dev) FROM u) creators_in_window,
           (SELECT count(DISTINCT dev) FROM u WHERE prev_s IS NOT NULL) repeat_creators_in_window,
           round((SELECT (s1 - s0) * 0.214 / 3600.0 FROM w), 1) window_h
         FROM la, w WHERE la.s <= w.s1",
    ),
];

fn duck(sql: &str) -> Result<String, String> {
    let o = Command::new(intel::clean::DUCK)
        .args(["-no-agent", "-readonly", "-markdown", intel::clean::DB, "-c", SETUP, "-c", sql])
        .output()
        .map_err(|e| format!("duckdb: {e}"))?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn main() {
    let mut r = String::from("# Algorithm 1 — creators caught by the live funding filter (step T1, read-only)\n\n");
    r.push_str("Program `alg1eval` (see its header for the rules). Data: DuckDB `launches`, `funding_pos_v2`, `transfers_sample`.\n");
    r.push_str("Times are chain time (slot × 0.214 s), not receive time.\n\n");
    let mut failed = false;
    for (h, why, q) in SECTIONS {
        let _ = write!(r, "## {h}\n\n{why}\n\n");
        match duck(q) {
            Ok(t) => r.push_str(&t),
            Err(e) => {
                failed = true;
                let _ = writeln!(r, "FAILED: {}", e.trim());
            }
        }
        r.push('\n');
    }
    let _ = std::fs::create_dir_all("reports/intel/alg1");
    std::fs::write("reports/intel/alg1/recall.md", &r).expect("write report");
    print!("{r}");
    if failed {
        std::process::exit(1);
    }
}
