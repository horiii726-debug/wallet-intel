//! duckload — moves the live capture's FILTERED hourly files into DuckDB, then deletes them (owner 30 Nov:
//! everything kept goes into DuckDB, nothing unused stays on the PC disk). Uses the prebuilt CLI
//! tools/duckdb/duckdb.exe (no new Rust dependency, no C++ build on the owner's old PC).
//! Run from wallet_intel/:  duckload [interval_min=10] [once]
//! Only CLOSED hours (hour < current hour) are loaded; a file whose load fails is kept and logged.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TABLES: [&str; 21] = ["alg4_hits", "slot_times", "xfer_index", "sim_trades", "ml_scores", "launches", "funding_pos", "transfers_neg", "trades", "migrations", "family_links", "coin_outcome", "watch_hits", "funding_pos_v2", "transfers_neg_v2", "scores", "funder_queue", "transfers_sample", "creator_profiles_stage", "known_watch", "early_trades"];
const HOUR: u64 = 3_600_000;

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn log(line: &str) {
    use std::io::Write;
    let line = format!("{} {line}", now_ms());
    println!("{line}");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("reports/intel/live/duckload_log.txt") {
        let _ = writeln!(f, "{line}");
    }
}

/// S1.6 / K19: natural key per table = `intel::clean::natural_key` (one definition for load, dq and goals). Rows
/// repeated by a gRPC `from_slot` replay are dropped at load: within the file (first receipt kept) and against the table.
pub fn key(table: &str) -> Option<&'static [&'static str]> {
    intel::clean::natural_key(table)
}

fn q(c: &str) -> String {
    format!("\"{c}\"")
}

fn duck_count(duck: &Path, db: &Path, sql: &str) -> Option<u64> {
    let o = Command::new(duck).args(["-no-agent", "-noheader", "-csv"]).arg(db).arg("-c").arg(sql).output().ok()?;
    String::from_utf8_lossy(&o.stdout).trim().parse().ok()
}

/// C6 per file: (rows in file, rows loaded, duplicates dropped); bad rows were already quarantined by the caller
fn load_one(duck: &Path, db: &Path, table: &str, file: &Path, head: &[String]) -> Result<(u64, u64), String> {
    let p = file.to_string_lossy().replace('\\', "/").replace('\'', "''");
    let src = format!("read_csv('{p}', delim='\\t', header=true, all_varchar=true, quote='', escape='', null_padding=true)");
    // new columns in a newer capture build are added to the table (VARCHAR, older rows NULL)
    let add: String = head.iter().map(|c| format!("ALTER TABLE {table} ADD COLUMN IF NOT EXISTS {} VARCHAR;", q(c))).collect();
    let body = match key(table) {
        Some(k) => {
            let part = k.iter().map(|c| q(c)).collect::<Vec<_>>().join(", ");
            let on = k.iter().map(|c| format!("t.{0} IS NOT DISTINCT FROM s.{0}", q(c))).collect::<Vec<_>>().join(" AND ");
            let ord = if head.iter().any(|c| c == "recv_ms") { "TRY_CAST(recv_ms AS BIGINT)" } else { "1" };
            format!("INSERT INTO {table} BY NAME SELECT * EXCLUDE (rn__) FROM (SELECT *, row_number() OVER (PARTITION BY {part} ORDER BY {ord}) rn__ FROM {src}) s WHERE rn__ = 1 AND NOT EXISTS (SELECT 1 FROM {table} t WHERE {on});")
        }
        None => format!("INSERT INTO {table} BY NAME SELECT * FROM {src};"),
    };
    // T2 fix (1 Dec): a failed count (database locked by a reader) used to read as 0 rows and inflated "loaded";
    // now it is a transient error and the file is retried next pass
    let exists = duck_count(duck, db, &format!("SELECT count(*) FROM duckdb_tables() WHERE table_name='{table}'")).ok_or(format!("{LOCKED}: table check"))?;
    let before = if exists == 1 { duck_count(duck, db, &format!("SELECT count(*) FROM {table}")).ok_or(format!("{LOCKED}: count before"))? } else { 0 };
    let sql = format!("CREATE TABLE IF NOT EXISTS {table} AS SELECT * FROM {src} LIMIT 0; {add} {body}");
    let out = Command::new(duck).arg("-no-agent").arg(db).arg("-c").arg(&sql).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).chars().take(300).collect());
    }
    let after = duck_count(duck, db, &format!("SELECT count(*) FROM {table}")).ok_or("count after load failed")?;
    let rows = std::fs::read_to_string(file).map(|t| t.lines().skip(1).filter(|l| !l.is_empty()).count() as u64).unwrap_or(0);
    Ok((rows, after.saturating_sub(before)))
}

/// C6 (file 11): every closed staging file is checked row by row (columns vs header, addresses, numbers, time) BEFORE
/// it is loaded. Bad rows -> quarantine (never deleted, never loaded). A file that fails to load -> moved to
/// data/intel/quarantine/c6_load/files/ and reported, never retried forever. Reconcile: rows in = loaded +
/// duplicates dropped + quarantined, written to reports/intel/clean/c6_load_<date>.md.
fn pass(duck: &Path, db: &Path, staging: &Path) {
    use intel::clean::{check_row, reason, Quarantine, Recon};
    let now = now_ms();
    let cur = now / HOUR;
    let (mut ok, mut bad, mut bytes, mut retry) = (0, 0, 0u64, 0u64);
    let mut rc = Recon::new("c6_load");
    let mut qu = Quarantine::new("c6_load", now);
    let tmp_dir = PathBuf::from("data/intel/live/staging_clean_tmp");
    let _ = std::fs::create_dir_all(&tmp_dir);
    for t in TABLES {
        let dir = staging.join(t);
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<(u64, PathBuf)> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter_map(|p| Some((intel::clean::file_hour(&p)?, p))).collect();
        files.sort();
        for (h, f) in files {
            if h >= cur {
                continue; // still being written
            }
            let len = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
            let txt = std::fs::read_to_string(&f).unwrap_or_default();
            let mut lines = txt.lines();
            let head_line = lines.next().unwrap_or("").to_string();
            let head: Vec<String> = head_line.split('\t').map(|s| s.trim().to_string()).collect();
            let hs: Vec<&str> = head.iter().map(String::as_str).collect();
            let src = f.to_string_lossy().to_string();
            let body: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
            let n_in = body.len() as u64;
            rc.rows_in += n_in;
            // header vs schema: names unique and non-empty, natural key columns present
            let mut names = hs.clone();
            names.sort_unstable();
            names.dedup();
            let key_ok = key(t).is_none_or(|k| k.iter().all(|c| hs.contains(c)));
            if names.len() != hs.len() || hs.iter().any(|c| c.is_empty()) || !key_ok {
                for l in &body {
                    qu.put(reason::HEADER_NOT_SCHEMA, &src, l);
                }
                rc.quarantine(reason::HEADER_NOT_SCHEMA, n_in);
                quarantine_file(&f, now);
                rc.fails.push(format!("{src}: header is not the table schema ({head_line})"));
                bad += 1;
                continue;
            }
            let mut good = String::with_capacity(txt.len());
            good.push_str(&head_line);
            good.push('\n');
            let mut n_good = 0u64;
            for l in &body {
                match check_row(&hs, l) {
                    Ok(()) => {
                        good.push_str(l);
                        good.push('\n');
                        n_good += 1;
                    }
                    Err(why) => {
                        qu.put(why, &src, l);
                        rc.quarantine(why, 1);
                    }
                }
            }
            let tmp = tmp_dir.join(format!("{t}_{}", f.file_name().unwrap().to_string_lossy()));
            if std::fs::write(&tmp, &good).is_err() {
                rc.rows_in -= n_in; // not consumed this pass (kept in staging)
                continue;
            }
            match load_one(duck, db, t, &tmp, &head) {
                Ok((rows, loaded)) => {
                    rc.out += loaded;
                    rc.drop(reason::DUPLICATE_KEY, rows.saturating_sub(loaded));
                    if rows != n_good {
                        rc.fails.push(format!("{src}: {n_good} good rows written, {rows} read back"));
                    }
                    let _ = std::fs::remove_file(&tmp);
                    let _ = std::fs::remove_file(&f);
                    ok += 1;
                    bytes += len;
                }
                Err(e) if is_transient(&e) => {
                    // T2 fix (1 Dec): the database was open in another process (a report, a query). The rows are fine:
                    // keep the file in staging and retry next pass (5 files of hour 498901 were quarantined this way)
                    let _ = std::fs::remove_file(&tmp);
                    rc.rows_in -= n_in;
                    retry += 1;
                    log(&format!("LOCKED {t} {} (kept in staging, retried next pass): {e}", f.display()));
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp);
                    for l in &body {
                        qu.put(reason::LOAD_FAILED, &src, l);
                    }
                    // the rows checked good are quarantined with the file; the bad ones are already counted
                    rc.quarantine(reason::LOAD_FAILED, n_good);
                    quarantine_file(&f, now);
                    rc.fails.push(format!("{src}: LOAD FAILED, file moved to quarantine: {e}"));
                    bad += 1;
                    log(&format!("LOAD FAILED {t} {} (file moved to data/intel/quarantine/c6_load/files): {e}", f.display()));
                }
            }
        }
    }
    let _ = qu.flush();
    if retry > 0 {
        rc.notes.push(format!("{retry} file(s) kept in staging: database locked by another process, retried next pass"));
    }
    if rc.rows_in > 0 || !rc.fails.is_empty() {
        let _ = rc.write(now);
    }
    let db_mb = std::fs::metadata(db).map(|m| m.len()).unwrap_or(0) as f64 / 1e6;
    log(&format!(
        "pass: files loaded+deleted {ok} ({:.1} MB tsv), failed {bad}; rows in {} = loaded {} + duplicates {} + quarantined {} ({}); duckdb {db_mb:.1} MB",
        bytes as f64 / 1e6,
        rc.rows_in,
        rc.out,
        rc.n_dropped(),
        rc.n_quarantined(),
        if rc.pass() { "PASS" } else { "FAIL" }
    ));
}

const LOCKED: &str = "database locked";

/// a load error that says nothing about the rows: the database file was open in another process
fn is_transient(e: &str) -> bool {
    e.starts_with(LOCKED) || e.contains("being used by another process") || e.contains("Could not set lock") || e.contains("Conflicting lock")
}

/// never delete: a file that cannot be loaded is moved (same name, date folder) to the C6 quarantine
fn quarantine_file(f: &Path, now: u64) {
    let dir = Path::new("data/intel/quarantine/c6_load/files").join(intel::clean::date(now));
    let _ = std::fs::create_dir_all(&dir);
    let table = f.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let to = dir.join(format!("{table}__{}", f.file_name().unwrap().to_string_lossy()));
    if std::fs::rename(f, &to).is_err() {
        let _ = std::fs::copy(f, &to).and_then(|_| std::fs::remove_file(f));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let every: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let once = args.get(2).map(String::as_str) == Some("once");
    let duck = PathBuf::from("tools/duckdb/duckdb.exe");
    let db = PathBuf::from("data/intel/live/intel.duckdb");
    let staging = PathBuf::from("data/intel/live/staging");
    assert!(duck.exists(), "tools/duckdb/duckdb.exe missing");
    if args.get(1).map(String::as_str) == Some("dedupe") {
        dedupe(&duck, &db);
        return;
    }
    loop {
        pass(&duck, &db, &staging);
        if once {
            break;
        }
        std::thread::sleep(Duration::from_secs(every * 60));
    }
}

/// one-time S1.6 clean-up of rows loaded before the keyed load existed: per table keep the FIRST receipt of each
/// key (smallest recv_ms), counts before / after logged. Run only after a backup copy of the database exists.
fn dedupe(duck: &Path, db: &Path) {
    for t in TABLES {
        let Some(k) = key(t) else { continue };
        let part = k.iter().map(|c| q(c)).collect::<Vec<_>>().join(", ");
        let cnt = |sql: &str| Command::new(duck).args(["-no-agent", "-noheader", "-csv"]).arg(db).arg("-c").arg(sql).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let before = cnt(&format!("SELECT count(*) FROM {t}"));
        if before.is_empty() {
            continue;
        }
        let has_recv = cnt(&format!("SELECT count(*) FROM duckdb_columns() WHERE table_name='{t}' AND column_name='recv_ms'")) == "1";
        let ord = if has_recv { "TRY_CAST(recv_ms AS BIGINT)" } else { "1" };
        let sql = format!("CREATE OR REPLACE TABLE {t} AS SELECT * EXCLUDE (rn__) FROM (SELECT *, row_number() OVER (PARTITION BY {part} ORDER BY {ord}) rn__ FROM {t}) WHERE rn__ = 1;");
        let ok = Command::new(duck).arg("-no-agent").arg(db).arg("-c").arg(&sql).output().is_ok_and(|o| o.status.success());
        let after = cnt(&format!("SELECT count(*) FROM {t}"));
        log(&format!("dedupe {t}: rows {before} -> {after} (ok {ok}) key ({part})"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn lock_errors_are_retried_row_errors_are_not() {
        // the exact error of the 1 Dec quarantine (c6_load_latest.md)
        assert!(super::is_transient("IO Error: Cannot open file \"C:\\x\\intel.duckdb\": The process cannot access the file because it is being used by another process."));
        assert!(super::is_transient("database locked: count before"));
        assert!(!super::is_transient("Conversion Error: Could not convert string 'x' to INT64"));
        assert!(!super::is_transient("Binder Error: column \"mint\" not found"));
    }
}