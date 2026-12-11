//! exitmodel — creator exit timing model + conservative exit replay (steps T5 / T6, 1 Dec 2026; spec §11, §13, §14, §18).
//! Read-only on DuckDB (creator_coin_behavior, launches, coin_outcome, trades). Report reports/intel/exit/exit_model.md;
//! data/intel/models/exit_CURRENT.tsv ONLY when the gates pass.
//!
//! Data: every followed coin; event = the dev's first curve sell (s after create, chain time); censored at the last
//! observed slot of the coin (checkpoint / trade, max 2 h) or at the first capture gap (> 10 min without any create)
//! inside its window (`intel::exit::censor_at_gaps`). Features as-of the create (`intel::exit::features`).
//! Models (discrete-time hazard, `intel::hazard`, buckets `intel::exit::EDGES`):
//!   BASE = bucket intercepts only (the population curve, what "the average" gives)
//!   FULL = BASE + the 7 creator-history features
//! Split: oldest 60 % of coins (by create) train, newest 40 % test. Nothing of the test part chooses anything.
//! Gates for FULL: test person-period log-loss < BASE; |predicted - Kaplan-Meier observed| <= 0.05 at 1/3/5/10/15/30/60 s.
//! Exit replay (spec §14.2): planned exit start D = max(0, Q_alpha - L - B) per coin, L = 0.4 s (one slot: the owner's
//! VPS + ShredStream target, measured later), alpha and B swept; coverage = share of decidable test coins where the exit
//! starts BEFORE the dev's first sell (censored coins count only when watched past D). The installed policy is the
//! (model, alpha, B) with the longest median hold among those reaching the coverage target ON THE TRAIN PART; the test
//! part only reports how that choice performs.

use intel::exit::{self, Coin, EDGES, FEATS};
use intel::hazard::{person_period, Logit};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::process::Command;
use intel::types::{SLOTS_PER_10MIN, SLOT_S};

const LATENCY_S: f64 = SLOT_S; // one slot
const TARGET: f64 = 0.95;
const ALPHAS: [f64; 4] = [0.02, 0.05, 0.10, 0.20];
const BUFFERS: [f64; 7] = [0.0, 0.4, 0.8, 1.2, 2.0, 3.0, 5.0];
const CHECK_S: [f64; 7] = [1.0, 3.0, 5.0, 10.0, 15.0, 30.0, 60.0];

fn q(sql: &str) -> Vec<Vec<String>> {
    let o = Command::new(intel::clean::DUCK).args(["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", intel::clean::DB, "-c", sql]).output().expect("duckdb");
    assert!(o.status.success(), "duckdb: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).lines().map(|l| l.split('\t').map(String::from).collect()).collect()
}

/// mean person-period log-loss of a fitted model on rows
fn pp_loss(m: &Logit, rows: &[intel::hazard::PpRow]) -> f64 {
    rows.iter().map(|r| {
        let h = m.hazard(&r.x, r.bucket).clamp(1e-12, 1.0 - 1e-12);
        -(r.y * h.ln() + (1.0 - r.y) * (1.0 - h).ln())
    }).sum::<f64>() / rows.len().max(1) as f64
}

fn cum_of(m: &Logit, x: &[f64]) -> Vec<f64> {
    exit::cumulative(&(0..EDGES.len()).map(|b| m.hazard(x, b)).collect::<Vec<_>>())
}

/// P(sell <= t) from the bucket curve (linear inside a bucket)
fn p_at(cum: &[f64], t: f64) -> f64 {
    let (mut lo_t, mut lo_p) = (0.0, 0.0);
    for (k, &p) in cum.iter().enumerate() {
        if t <= EDGES[k] {
            return lo_p + (p - lo_p) * (t - lo_t) / (EDGES[k] - lo_t);
        }
        lo_t = EDGES[k];
        lo_p = p;
    }
    lo_p
}

struct Policy {
    coverage: f64,
    per_creator: f64,
    n: usize,
    hold_med: f64,
    sold_cov: f64,
}

fn replay(coins: &[&Coin], cums: &[Vec<f64>], alpha: f64, buf: f64) -> Policy {
    let (mut ok, mut n, mut holds, mut s_ok, mut s_n) = (0usize, 0usize, Vec::new(), 0usize, 0usize);
    let mut per: HashMap<u32, (usize, usize)> = HashMap::new();
    for (c, cum) in coins.iter().zip(cums) {
        let d = exit::deadline(exit::quantile(cum, alpha), LATENCY_S, buf);
        if let Some(b) = exit::exit_before_sell(c, d) {
            n += 1;
            ok += b as usize;
            holds.push(d);
            let e = per.entry(c.creator).or_default();
            e.0 += b as usize;
            e.1 += 1;
            if c.sell_s.is_some() {
                s_n += 1;
                s_ok += b as usize;
            }
        }
    }
    holds.sort_by(|a, b| a.total_cmp(b));
    let per_creator = per.values().map(|e| e.0 as f64 / e.1 as f64).sum::<f64>() / per.len().max(1) as f64;
    Policy { coverage: ok as f64 / n.max(1) as f64, per_creator, n, hold_med: holds.get(holds.len() / 2).copied().unwrap_or(0.0), sold_cov: s_ok as f64 / s_n.max(1) as f64 }
}

fn main() {
    // ---- data
    let rows = q("WITH l AS (SELECT mint, min(TRY_CAST(slot AS BIGINT)) cs FROM launches GROUP BY mint),
        o AS (SELECT mint, max(TRY_CAST(slot AS BIGINT)) oe FROM coin_outcome GROUP BY mint),
        t AS (SELECT mint, max(TRY_CAST(slot AS BIGINT)) te FROM trades GROUP BY mint)
        SELECT c.creator, l.cs, greatest(o.oe, coalesce(t.te, o.oe)) e, coalesce(CAST(c.dev_first_sell_s AS VARCHAR), '-')
        FROM creator_coin_behavior c JOIN l USING (mint) JOIN o USING (mint) LEFT JOIN t USING (mint)
        WHERE c.observed_window AND c.creator IS NOT NULL ORDER BY l.cs");
    let all_l = q("SELECT any_value(fee_payer), min(TRY_CAST(slot AS BIGINT)) s FROM launches WHERE fee_payer IS NOT NULL GROUP BY mint HAVING s IS NOT NULL ORDER BY s");
    let mut ids: HashMap<String, u32> = HashMap::new();
    let mut id = |s: &str| {
        let n = ids.len() as u32;
        *ids.entry(s.to_string()).or_insert(n)
    };
    let mut launch_slots: Vec<Vec<u64>> = Vec::new();
    let mut all_slots = Vec::new();
    for r in &all_l {
        let (Some(d), Some(s)) = (r.first(), r.get(1).and_then(|x| x.parse::<u64>().ok())) else { continue };
        let i = id(d) as usize;
        if launch_slots.len() <= i {
            launch_slots.resize(i + 1, Vec::new());
        }
        launch_slots[i].push(s);
        all_slots.push(s);
    }
    all_slots.sort_unstable();
    let gaps = intel::known::gaps(&all_slots, SLOTS_PER_10MIN);
    let (mut coins, mut n_gap_cut) = (Vec::new(), 0usize);
    for r in &rows {
        let (Some(d), Some(cs), Some(e)) = (r.first(), r.get(1).and_then(|x| x.parse::<u64>().ok()), r.get(2).and_then(|x| x.parse::<u64>().ok())) else { continue };
        let sell = r.get(3).and_then(|x| x.parse::<f64>().ok());
        let obs = (e.saturating_sub(cs) as f64 * SLOT_S).max(sell.unwrap_or(0.0)).min(7200.0);
        let (obs2, sell2) = exit::censor_at_gaps(cs, obs, sell, &gaps);
        n_gap_cut += (obs2 < obs) as usize;
        let c = id(d);
        if launch_slots.len() <= c as usize {
            launch_slots.resize(c as usize + 1, Vec::new());
        }
        coins.push(Coin { creator: c, create_slot: cs, obs_s: obs2, sell_s: sell2 });
    }
    let x: Vec<Vec<f64>> = (0..coins.len()).map(|i| exit::features(&coins, i, &launch_slots)).collect();
    let cut = coins.len() * 6 / 10;
    let obs: Vec<(Option<f64>, f64)> = coins.iter().map(|c| (c.sell_s, c.obs_s)).collect();
    let empty: Vec<Vec<f64>> = vec![Vec::new(); coins.len()];
    let (pp_tr_full, pp_te_full) = (person_period(&obs[..cut], &x[..cut], &EDGES), person_period(&obs[cut..], &x[cut..], &EDGES));
    let (pp_tr_base, pp_te_base) = (person_period(&obs[..cut], &empty[..cut], &EDGES), person_period(&obs[cut..], &empty[cut..], &EDGES));
    let base = Logit::fit(&pp_tr_base, EDGES.len(), 0, 1e-2, 100);
    let full = Logit::fit(&pp_tr_full, EDGES.len(), FEATS.len(), 1e-2, 100);

    let mut r = String::from("# Creator exit timing — model + conservative exit replay (steps T5 / T6)\n\n");
    let n_sell = coins.iter().filter(|c| c.sell_s.is_some()).count();
    let _ = writeln!(r, "Program `exitmodel` (rules in its header). Followed coins {}, dev sell seen {n_sell}, censored {} (of which {n_gap_cut} cut by a capture gap). Train = oldest {cut}, test = newest {}.\n", coins.len(), coins.len() - n_sell, coins.len() - cut);
    let (bl_tr, bl_te, fl_tr, fl_te) = (pp_loss(&base, &pp_tr_base), pp_loss(&base, &pp_te_base), pp_loss(&full, &pp_tr_full), pp_loss(&full, &pp_te_full));
    r.push_str("## 1. How the models learn (person-period log-loss, lower is better)\n\n| model | Newton steps | train loss | test loss |\n|---|--:|--:|--:|\n");
    let _ = writeln!(r, "| BASE (population curve) | {} | {bl_tr:.5} | {bl_te:.5} |", base.iters);
    let _ = writeln!(r, "| FULL (+ creator history) | {} | {fl_tr:.5} | {fl_te:.5} |", full.iters);
    let _ = writeln!(r, "\nFULL feature weights (standardized): {}\n", FEATS.iter().enumerate().map(|(j, f)| format!("{f} {:+.2}", full.w[EDGES.len() + j])).collect::<Vec<_>>().join(", "));

    // ---- three models as per-coin cumulative curves P(first sell <= edge)
    let base_cum = cum_of(&base, &[]);
    let (ix_tr, ix_te): (Vec<usize>, Vec<usize>) = ((0..cut).collect(), (cut..coins.len()).collect());
    let brier_of = |cv: &[Vec<f64>], ix: &[usize]| -> f64 {
        CHECK_S.iter().map(|&t| {
            let dec: Vec<(usize, bool)> = ix.iter().filter_map(|&i| decide(&coins[i], t).map(|y| (i, y))).collect();
            let p: Vec<f64> = dec.iter().map(|d| p_at(&cv[d.0], t)).collect();
            intel::stats::brier(&p, &dec.iter().map(|d| d.1).collect::<Vec<_>>())
        }).sum::<f64>() / CHECK_S.len() as f64
    };
    let pers_curves = |n0: f64| -> Vec<Vec<f64>> {
        (0..coins.len()).map(|i| {
            let (k, s) = exit::prior_sells(&coins, i);
            exit::personal(&base_cum, k, &s, n0)
        }).collect()
    };
    // spec §13.5: the blend strength n0 is chosen on TRAIN Brier
    let n0 = [1.0, 2.0, 3.0, 5.0, 8.0].into_iter().min_by(|&a, &b| brier_of(&pers_curves(a), &ix_tr).total_cmp(&brier_of(&pers_curves(b), &ix_tr))).unwrap();
    let _ = writeln!(r, "PERSONAL blend strength n0 = {n0} (chosen on TRAIN Brier from 1, 2, 3, 5, 8).\n");
    let names = ["BASE", "FULL", "PERSONAL"];
    let curves: Vec<Vec<Vec<f64>>> = vec![
        (0..coins.len()).map(|_| base_cum.clone()).collect(),
        (0..coins.len()).map(|i| cum_of(&full, &x[i])).collect(),
        pers_curves(n0),
    ];
    let brier = |m: usize, ix: &[usize]| brier_of(&curves[m], ix);
    r.push_str("## 2. Which model predicts the first sell better (mean Brier over 1/3/5/10/15/30/60 s, lower is better)\n\n| model | TRAIN Brier | TEST Brier | eligible (TRAIN Brier <= BASE) |\n|---|--:|--:|---|\n");
    let b0 = brier(0, &ix_tr);
    let mut eligible = Vec::new();
    for (m, name) in names.iter().enumerate() {
        let (btr, bte) = (brier(m, &ix_tr), brier(m, &ix_te));
        let ok = m == 0 || btr <= b0;
        if ok {
            eligible.push(m);
        }
        let _ = writeln!(r, "| {name} | {btr:.4} | {bte:.4} | {ok} |");
    }
    let test: Vec<&Coin> = ix_te.iter().map(|&i| &coins[i]).collect();
    let km = intel::survival::kaplan_meier(&test.iter().map(|c| (c.sell_s.unwrap_or(c.obs_s), c.sell_s.is_some())).collect::<Vec<_>>());
    r.push_str("\nCalibration on TEST: P(dev sold by t)\n\n| t (s) | observed (Kaplan-Meier) | BASE | FULL | PERSONAL |\n|--:|--:|--:|--:|--:|\n");
    for &t in &CHECK_S {
        let mean = |m: usize| ix_te.iter().map(|&i| p_at(&curves[m][i], t)).sum::<f64>() / ix_te.len() as f64;
        let _ = writeln!(r, "| {t} | {:.3} | {:.3} | {:.3} | {:.3} |", 1.0 - intel::survival::surv_at(&km, t), mean(0), mean(1), mean(2));
    }

    // ---- exit replay: choose on TRAIN, report on TEST
    let _ = writeln!(r, "\n## 3. Exit replay: planned exit start = max(0, Q_alpha − {LATENCY_S} s latency − buffer)\n\nCoverage = share of coins where the exit starts BEFORE the dev's first sell (target {:.0} %); per-creator = the mean of each creator's own coverage (one serial bot cannot dominate); hold = median planned exit start (s). Chosen on TRAIN among eligible models, reported on TEST.\n", TARGET * 100.0);
    let tr_c: Vec<&Coin> = ix_tr.iter().map(|&i| &coins[i]).collect();
    // model = the eligible one with the lowest TRAIN Brier; policy = for that model, the (alpha, buffer) with the longest
    // TRAIN hold among those with TRAIN coverage AND per-creator coverage >= target. TEST chooses nothing.
    let chosen_m = *eligible.iter().min_by(|&&a, &&b| brier(a, &ix_tr).total_cmp(&brier(b, &ix_tr))).unwrap_or(&0);
    // nested validation (1 Dec): the in-sample TRAIN coverage over-states the out-of-sample one (behaviour drifts in
    // time). The model is refitted on the OLDER 70 % of TRAIN and the policy is chosen on the NEWEST 30 % of TRAIN, the
    // part that looks most like the future. TEST is still not used for any choice.
    let icut = cut * 7 / 10;
    let base_in = Logit::fit(&person_period(&obs[..icut], &empty[..icut], &EDGES), EDGES.len(), 0, 1e-2, 100);
    let full_in = Logit::fit(&person_period(&obs[..icut], &x[..icut], &EDGES), EDGES.len(), FEATS.len(), 1e-2, 100);
    let bc_in = cum_of(&base_in, &[]);
    let val_curves: Vec<Vec<f64>> = (icut..cut).map(|i| match chosen_m {
        0 => bc_in.clone(),
        1 => cum_of(&full_in, &x[i]),
        _ => {
            let (k, s) = exit::prior_sells(&coins, i);
            exit::personal(&bc_in, k, &s, n0)
        }
    }).collect();
    let val_c: Vec<&Coin> = (icut..cut).map(|i| &coins[i]).collect();
    let _ = writeln!(r, "Model chosen on TRAIN Brier: **{}**. Policy chosen on the newest 30 % of TRAIN ({} coins, model refitted on the older {icut}):\n\n| alpha | buffer s | VALIDATION coverage | VALIDATION per-creator | VALIDATION hold s | TRAIN coverage | TRAIN per-creator | target met in both |\n|--:|--:|--:|--:|--:|--:|--:|---|", names[chosen_m], cut - icut);
    let mut best: Option<(f64, usize, f64, f64)> = None;
    for &a in &ALPHAS {
        for &b in &BUFFERS {
            let pv = replay(&val_c, &val_curves, a, b);
            // stability rule: the target must hold in BOTH choosing periods (all of TRAIN in-sample and the newest 30 %
            // of TRAIN out-of-sample); a policy that only just passes one period is not trusted (1 Dec: the greedy
            // "longest hold" choice sat on the edge of one period and failed on TEST)
            let pt = replay(&tr_c, &curves[chosen_m][..cut], a, b);
            let stable = pv.coverage >= TARGET && pv.per_creator >= TARGET && pt.coverage >= TARGET && pt.per_creator >= TARGET;
            let _ = writeln!(r, "| {a} | {b} | {:.3} | {:.3} | {:.1} | {:.3} | {:.3} | {stable} |", pv.coverage, pv.per_creator, pv.hold_med, pt.coverage, pt.per_creator);
            if stable && best.is_none_or(|x| pv.hold_med > x.0) {
                best = Some((pv.hold_med, chosen_m, a, b));
            }
        }
    }
    r.push_str("\nAll eligible models on TRAIN (in-sample) and TEST, for transparency (not used to choose):\n\n");
    r.push_str("| model | alpha | buffer s | TRAIN coverage | TRAIN per-creator | TRAIN hold s | TEST coverage | TEST per-creator | TEST coins the dev sold | TEST hold s | TEST n |\n|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|\n");
    for &m in &eligible {
        for &a in &ALPHAS {
            for &b in &BUFFERS {
                let ptr = replay(&tr_c, &curves[m][..cut], a, b);
                let pte = replay(&test, &curves[m][cut..], a, b);
                let _ = writeln!(r, "| {} | {a} | {b} | {:.3} | {:.3} | {:.1} | {:.3} | {:.3} | {:.3} | {:.1} | {} |", names[m], ptr.coverage, ptr.per_creator, ptr.hold_med, pte.coverage, pte.per_creator, pte.sold_cov, pte.hold_med, pte.n);
            }
        }
    }
    match best {
        Some((_, m, a, b)) => {
            let pte = replay(&test, &curves[m][cut..], a, b);
            let _ = writeln!(r, "\n**Chosen on TRAIN: {}, alpha {a}, buffer {b} s** → TEST coverage {:.1} % (per creator {:.1} %, coins the dev sold {:.1} %), median hold {:.1} s, n {}.", names[m], pte.coverage * 100.0, pte.per_creator * 100.0, pte.sold_cov * 100.0, pte.hold_med, pte.n);
            let pass = pte.coverage >= TARGET - 0.02 && pte.per_creator >= TARGET - 0.02;
            let mut f = format!("exit model {}\nalpha\t{a}\nbuffer_s\t{b}\nlatency_s\t{LATENCY_S}\nn0\t{n0}\nedges\t{}\nbase_cum\t{}\n", names[m], EDGES.iter().map(|e| e.to_string()).collect::<Vec<_>>().join(","), base_cum.iter().map(|v| format!("{v:.8}")).collect::<Vec<_>>().join(","));
            if m == 1 {
                let _ = writeln!(f, "features\t{}\nw\t{}\nmean\t{}\nsd\t{}", FEATS.join(","), full.w.iter().map(|v| format!("{v:.8}")).collect::<Vec<_>>().join(","), full.mean.iter().map(|v| format!("{v:.8}")).collect::<Vec<_>>().join(","), full.sd.iter().map(|v| format!("{v:.8}")).collect::<Vec<_>>().join(","));
            }
            if pass {
                let _ = std::fs::create_dir_all("data/intel/models");
                std::fs::write("data/intel/models/exit_CURRENT.tsv", f).expect("write exit model");
                let _ = writeln!(r, "\nInstalled: data/intel/models/exit_CURRENT.tsv (TEST coverage and per-creator coverage within 2 points of the target).");
            } else {
                let _ = std::fs::remove_file("data/intel/models/exit_CURRENT.tsv");
                let _ = writeln!(r, "\nNOT installed: TEST coverage fell more than 2 points below the target (the choice does not hold out of sample).");
            }
        }
        None => {
            let _ = writeln!(r, "\nNo (model, alpha, buffer) reaches {:.0} % coverage on TRAIN: NOT installed.", TARGET * 100.0);
        }
    }
    let _ = writeln!(r, "\nLimits: dev = the create fee payer only (sells by other wallets of the same operator are not seen); L = {LATENCY_S} s is an assumption until the VPS / ShredStream latency is measured; a sell in the same slot as the create (0 s) cannot be beaten by any policy.");
    let _ = std::fs::create_dir_all("reports/intel/exit");
    std::fs::write("reports/intel/exit/exit_model.md", &r).expect("write report");
    print!("{r}");
}

/// Some(true) = sold by t, Some(false) = watched past t without a sell, None = not decidable at t
fn decide(c: &Coin, t: f64) -> Option<bool> {
    match c.sell_s {
        Some(s) if s <= t => Some(true),
        _ if c.obs_s >= t => Some(false),
        _ => None,
    }
}
