//! cprofile — creator BEHAVIOUR after launch, from data we already have (owner 1 Dec, point 3). No RPC, no gRPC.
//! Per coin (coins whose curve trades we stored; observed_window = followed for its whole 2 h window, the only coins whose
//! behaviour counts - for the others only the create trades were stored):
//!   liquid ATH x (real SOL >= 1, from the first trade >= 3 s), seconds to ATH, dev first sell s, number of dev sells,
//!   dev sold % (tokens sold / tokens the dev bought), sell style (ONE_SHOT / STAGED / NO_SELL), drained (rug),
//!   seconds to drain, outcome class (label file), launches of this creator in the 24 h before
//! Per creator (fee payer of the create, all launches we saw):
//!   launches, max launches per 24 h, followed coins, class mix, rug share, median dev first sell, median sold %,
//!   staged share, median ATH, consistency (share of coins in the creator's majority class)
//! Not available without new data: token / SOL transfers after launch and their destinations (needs xfer_index from
//! the gRPC capture or an RPC / Zerion trace) -> columns marked "na".
//! Output: DuckDB tables creator_coin_behavior, creator_profile_v2 (+ TSV copies in data/intel/profiles/).

use std::process::Command;

fn main() {
    let (Some(la), Some(tr), Some(co)) = (intel::clean::src("launches"), intel::clean::src("trades"), intel::clean::src("coin_outcome")) else {
        eprintln!("cprofile: launches / trades / coin_outcome not available");
        std::process::exit(1);
    };
    let _ = std::fs::create_dir_all("data/intel/profiles");
    let lab = "read_csv('data/intel/labels/coin_labels_L3.tsv', delim='\\t', header=true, all_varchar=true, nullstr='-', sample_size=-1)";
    let sql = format!(
        "CREATE OR REPLACE TEMP TABLE l AS SELECT mint, any_value(fee_payer) dev, min(TRY_CAST(recv_ms AS BIGINT)) t_ms, min(TRY_CAST(slot AS BIGINT)) cs FROM {la} GROUP BY mint;
         CREATE OR REPLACE TEMP TABLE t AS SELECT x.mint, TRY_CAST(x.slot AS BIGINT) s, TRY_CAST(x.tx_index AS BIGINT) i, x.\"user\" u, (x.is_buy IN ('true','1')) buy,
            TRY_CAST(x.base_amount AS DOUBLE) base, TRY_CAST(x.price_num AS DOUBLE) / NULLIF(TRY_CAST(x.price_den AS DOUBLE), 0) px, TRY_CAST(x.liq_lamports AS DOUBLE) / 1e9 liq,
            (TRY_CAST(x.slot AS BIGINT) - l.cs) * 0.214 age, l.dev
            FROM {tr} x JOIN l USING (mint) WHERE (TRY_CAST(x.slot AS BIGINT) - l.cs) * 0.214 BETWEEN 0 AND 7200;
         CREATE OR REPLACE TEMP TABLE e AS SELECT mint, arg_min(px, s * 10000 + i) entry FROM t WHERE age >= 3 AND px > 0 GROUP BY mint;
         CREATE OR REPLACE TEMP TABLE c AS
           SELECT t.mint, any_value(t.dev) creator,
             max(t.px) FILTER (WHERE t.liq >= 1 AND t.age >= 3) / any_value(e.entry) liq_ath_x,
             arg_max(t.age, t.px) FILTER (WHERE t.liq >= 1 AND t.age >= 3) s_to_ath,
             min(t.age) FILTER (WHERE t.u = t.dev AND NOT t.buy) dev_first_sell_s,
             count(*) FILTER (WHERE t.u = t.dev AND NOT t.buy) n_dev_sells,
             least(1.0, sum(t.base) FILTER (WHERE t.u = t.dev AND NOT t.buy) / NULLIF(sum(t.base) FILTER (WHERE t.u = t.dev AND t.buy), 0)) dev_sold_frac,
             max(t.liq) max_liq, arg_max(t.liq, t.s * 10000 + t.i) last_liq,
             count(*) n_trades
           FROM t LEFT JOIN e USING (mint) GROUP BY t.mint;
         CREATE OR REPLACE TABLE creator_coin_behavior AS
           SELECT c.*, CASE WHEN n_dev_sells = 0 THEN 'NO_SELL' WHEN n_dev_sells = 1 AND dev_sold_frac >= 0.9 THEN 'ONE_SHOT' WHEN n_dev_sells = 1 THEN 'PARTIAL_ONCE' ELSE 'STAGED' END sell_style,
             (max_liq > 0 AND last_liq < 0.1 * max_liq) drained,
             (SELECT min(t2.age) FROM t t2 WHERE t2.mint = c.mint AND t2.liq < 0.1 * c.max_liq AND t2.age > coalesce(c.dev_first_sell_s, 0)) s_to_drain,
             coalesce(lb.class_L3, 'unlabelled') class, l.t_ms create_ms,
             (SELECT count(*) FROM l l2 WHERE l2.dev = c.creator AND l2.t_ms < l.t_ms AND l2.t_ms >= l.t_ms - 86400000) launches_24h_before,
             'na' transfers_after_launch,
             (c.mint IN (SELECT mint FROM {co})) observed_window
           FROM c JOIN l USING (mint) LEFT JOIN {lab} lb USING (mint);
         CREATE OR REPLACE TABLE creator_profile_v2 AS
           WITH a AS (SELECT dev creator, count(*) launches, min(t_ms) first_ms, max(t_ms) last_ms FROM l GROUP BY dev),
           d AS (SELECT l1.dev creator, max(n) max_launches_24h FROM (SELECT l1.dev, l1.t_ms, (SELECT count(*) FROM l l2 WHERE l2.dev = l1.dev AND l2.t_ms BETWEEN l1.t_ms - 86400000 AND l1.t_ms) n FROM l l1) l1 GROUP BY l1.dev),
           b AS (SELECT creator, count(*) followed, sum((class='rug')::INT) rug, sum((class='moon')::INT) moon, sum((class='quiet')::INT) quiet, sum((class='down')::INT) down, sum((class='flat')::INT) flat,
                 median(dev_first_sell_s) med_first_sell_s, median(dev_sold_frac) med_sold_frac, avg((sell_style='STAGED')::INT) staged_share,
                 median(liq_ath_x) med_liq_ath_x, max(liq_ath_x) max_liq_ath_x, avg(drained::INT) drained_share, mode(class) majority_class FROM creator_coin_behavior WHERE observed_window GROUP BY creator),
           k AS (SELECT b.creator, avg((c.class = b.majority_class)::INT) consistency FROM creator_coin_behavior c JOIN b USING (creator) WHERE c.observed_window GROUP BY b.creator)
           SELECT a.*, d.max_launches_24h, coalesce(b.followed, 0) followed, b.rug, b.moon, b.quiet, b.down, b.flat, b.med_first_sell_s, b.med_sold_frac, b.staged_share, b.med_liq_ath_x, b.max_liq_ath_x, b.drained_share, b.majority_class, k.consistency
           FROM a JOIN d USING (creator) LEFT JOIN b USING (creator) LEFT JOIN k USING (creator);
         COPY creator_coin_behavior TO 'data/intel/profiles/creator_coin_behavior.tsv' (DELIMITER '\\t', HEADER true);
         COPY creator_profile_v2 TO 'data/intel/profiles/creator_profile_v2.tsv' (DELIMITER '\\t', HEADER true);"
    );
    let o = Command::new(intel::clean::DUCK).args(["-no-agent", intel::clean::DB, "-c", &sql]).output().expect("duckdb");
    if !o.status.success() {
        eprintln!("cprofile failed: {}", String::from_utf8_lossy(&o.stderr));
        std::process::exit(1);
    }
    let rep = Command::new(intel::clean::DUCK)
        .args([
            "-no-agent",
            "-readonly",
            intel::clean::DB,
            "-c",
            "SELECT count(*) coins, sum(drained::INT) drained, round(median(dev_first_sell_s),1) med_first_sell_s, round(median(dev_sold_frac),2) med_sold, sum((sell_style='ONE_SHOT')::INT) one_shot, sum((sell_style='STAGED')::INT) staged, sum((sell_style='NO_SELL')::INT) no_sell FROM creator_coin_behavior WHERE observed_window",
            "-c",
            "SELECT count(*) creators, sum((launches >= 2)::INT) repeat_creators, sum((max_launches_24h >= 3)::INT) serial_3_per_24h, sum((followed > 0)::INT) with_behavior, round(median(consistency) FILTER (WHERE followed >= 2), 2) med_consistency FROM creator_profile_v2",
        ])
        .output()
        .expect("duckdb");
    println!("{}", String::from_utf8_lossy(&rep.stdout));
}
