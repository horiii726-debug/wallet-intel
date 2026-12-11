//! predstore — every ML guess into DuckDB table `ml_predictions` (owner 1 Dec: "store the ML guesses in DuckDB"),
//! together with its outcome when known, so prediction -> evaluation -> update is one query.
//! Sources (each re-run replaces only its own model rows, so no duplicates):
//!   p_create   data/intel/models/test_ranking.tsv (CURRENT model on its held-out test rows; written by mltrain)
//!   devqual    data/intel/ml/devqual_scores.tsv (TRAIN-only dev quality model, every followed coin, split train/test)
//!   known      the known-creator watch table (known_CURRENT.tsv) on every create: P(this wallet creates again
//!              within the horizon), outcome from the next create (censored at the end and in capture gaps)
//! Live predictions keep flowing into their own tables (ml_scores, known_watch) through duckload.
//! Columns: model, key, entity, slot_or_ms, p, split, verdict, label ('1' / '0' / '-' unknown), written_ms.

use std::fmt::Write as _;
use std::process::Command;

fn duck(args: &[&str]) -> Result<String, String> {
    // the loader opens the file every 10 min; a lock is transient, so retry a few times
    for i in 0..20 {
        let o = Command::new(intel::clean::DUCK).args(args).output().map_err(|e| e.to_string())?;
        if o.status.success() {
            return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
        }
        let e = String::from_utf8_lossy(&o.stderr).into_owned();
        if !(e.contains("being used by another process") || e.contains("lock")) || i == 19 {
            return Err(e.chars().take(400).collect());
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
    unreachable!()
}

fn main() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let dir = "data/intel/ml";
    let _ = std::fs::create_dir_all(dir);
    let mut files: Vec<(&str, String)> = Vec::new();

    // p_create held-out guesses
    if let Ok(t) = std::fs::read_to_string("data/intel/models/test_ranking.tsv") {
        let model = std::fs::read_to_string("data/intel/models/CURRENT").unwrap_or_default().trim().rsplit(['/', '\\']).next().unwrap_or("p_create").to_string();
        let mut s = String::new();
        for l in t.lines().skip(1) {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() >= 6 {
                let _ = writeln!(s, "{model}\t{}|{}\t{}\t{}\t{}\ttest\t-\t{}\t{now}", f[4], f[5], f[4], f[5], f[1], f[2]);
            }
        }
        files.push(("p_create", s));
    }
    // devqual guesses
    if let Ok(t) = std::fs::read_to_string("data/intel/ml/devqual_scores.tsv") {
        let mut s = String::new();
        for l in t.lines().skip(1) {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() >= 8 {
                let _ = writeln!(s, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{now}", f[7], f[0], f[1], f[2], f[3], f[4], f[5], f[6]);
            }
        }
        files.push(("devqual", s));
    }
    // known-creator watch on every create (same labelling as knowneval)
    if let Some(tab) = intel::known::Table::load_current() {
        let out = duck(&["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", intel::clean::DB, "-c",
            "SELECT any_value(fee_payer), min(TRY_CAST(slot AS BIGINT)) s, mint FROM launches WHERE mint IS NOT NULL AND fee_payer IS NOT NULL GROUP BY mint HAVING s IS NOT NULL ORDER BY s"]).expect("launches");
        let rows: Vec<Vec<&str>> = out.lines().map(|l| l.split('\t').collect()).filter(|r: &Vec<&str>| r.len() >= 3).collect();
        let mut ids = std::collections::HashMap::new();
        let ev: Vec<(u32, u64)> = rows.iter().map(|r| {
            let n = ids.len() as u32;
            (*ids.entry(r[0]).or_insert(n), r[1].parse().unwrap_or(0))
        }).collect();
        let slots: Vec<u64> = ev.iter().map(|e| e.1).collect();
        let g = intel::known::gaps(&slots, intel::types::SLOTS_PER_10MIN);
        let lab = intel::known::label(&ev, (tab.horizon_s as f64 / intel::types::SLOT_S) as u64, *slots.last().unwrap_or(&0), &g);
        let mut s = String::new();
        for (r, (k, y)) in rows.iter().zip(lab) {
            let _ = writeln!(s, "known_CURRENT\t{}\t{}\t{}\t{:.6}\tfit\tk={k}\t{}\t{now}", r[2], r[0], r[1], tab.p(k), y.map_or("-".to_string(), |b| (b as u8).to_string()));
        }
        files.push(("known_CURRENT", s));
    }

    let mut sql = String::from("CREATE TABLE IF NOT EXISTS ml_predictions (model VARCHAR, \"key\" VARCHAR, entity VARCHAR, slot_or_ms VARCHAR, p DOUBLE, split VARCHAR, verdict VARCHAR, label VARCHAR, written_ms BIGINT);");
    let mut summary = String::new();
    for (name, body) in &files {
        let path = format!("{dir}/_pred_{name}.tsv");
        std::fs::write(&path, format!("model\tkey\tentity\tslot_or_ms\tp\tsplit\tverdict\tlabel\twritten_ms\n{body}")).expect("write staging");
        // replace this source's rows (one key per model: no duplicates)
        let src = format!("(SELECT DISTINCT ON (model, \"key\") * FROM read_csv('{path}', delim='\\t', header=true, all_varchar=true, quote=''))");
        let _ = write!(sql, " DELETE FROM ml_predictions WHERE model IN (SELECT DISTINCT model FROM {src}); INSERT INTO ml_predictions SELECT model, \"key\", entity, slot_or_ms, TRY_CAST(p AS DOUBLE), split, verdict, label, TRY_CAST(written_ms AS BIGINT) FROM {src};");
        let _ = writeln!(summary, "{name}: {} rows", body.lines().count());
    }
    duck(&["-no-agent", intel::clean::DB, "-c", &sql]).expect("write ml_predictions");
    for (name, _) in &files {
        let _ = std::fs::remove_file(format!("{dir}/_pred_{name}.tsv"));
    }
    let check = duck(&["-no-agent", "-readonly", "-markdown", intel::clean::DB, "-c",
        "SELECT model, split, count(*) n, count(*) FILTER (WHERE label IN ('0','1')) with_outcome, round(avg(p), 4) mean_p, round(avg(TRY_CAST(label AS INT)), 4) actual_rate, count(*) - count(DISTINCT \"key\") duplicates FROM ml_predictions GROUP BY 1, 2 ORDER BY 1, 2"]).unwrap_or_default();
    print!("{summary}\n{check}");
}
