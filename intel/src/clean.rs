//! Data cleaner shared by every stage (file 11 §3, 30 Nov 2026). Rules:
//! 1. fail closed: a stage only consumes what its cleaner passed;
//! 2. never delete: a bad row goes to `data/intel/quarantine/<stage>/<date>.tsv` with a reason code and its source;
//! 3. reconcile: rows in = out + dropped + quarantined, else the cleaner itself FAILS;
//! 4. one natural key per table (load, dq, goals use [`natural_key`]) and one data scope (table + staging, [`src_sql`]).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

/// natural key of every keyed DuckDB table (K19: the ONLY definition; duckload, dq and goals call this)
pub fn natural_key(table: &str) -> Option<&'static [&'static str]> {
    Some(match table {
        "launches" | "known_watch" => &["sig", "mint"],
        "funding_pos" | "funding_pos_v2" => &["create_sig", "sig", "tx_index", "from", "to", "lamports"],
        "transfers_neg" | "transfers_neg_v2" | "scores" | "watch_hits" | "transfers_sample" | "ml_scores" => &["sig", "from", "to", "lamports"],
        "trades" => &["sig", "top", "inner"],
        "early_trades" => &["sig", "mint", "user", "quote_amount", "base_amount"],
        "family_links" => &["create_sig", "wallet"],
        "coin_outcome" => &["event", "mint"],
        "sim_trades" => &["mint"],
        "slot_times" => &["slot"],
        "xfer_index" => &["slot", "tx_index", "from", "to", "lamports"],
        "funder_queue" => &["funder", "recipient", "lamports"],
        "ml_decision_log" => &["sig", "from", "to", "reason", "model", "shadow_model"],
        _ => return None,
    })
}

/// hour of a staging file `<hour>.tsv` or `<hour>_<n>.tsv` (K16: a second file of the same hour has a newer header)
pub fn file_hour(p: &Path) -> Option<u64> {
    if p.extension().is_none_or(|e| e != "tsv") {
        return None;
    }
    let stem = p.file_stem()?.to_str()?;
    stem.split('_').next()?.parse().ok()
}

/// DuckDB source of a table: loaded table + not-yet-loaded staging files (K19: ONE data scope for dq, goals, ML and
/// the reports). Staging rows are deduplicated by the natural key and a staging row whose key is already loaded is
/// left out (the keyed load would drop it too), so every consumer reads exactly what the database will hold.
/// `union_by_name` because hour files of different builds can have different columns.
pub fn src_sql(t: &str, has_table: bool, has_files: bool) -> Option<String> {
    let csv = format!("read_csv('data/intel/live/staging/{t}/*.tsv', delim='\\t', header=true, all_varchar=true, quote='', escape='', null_padding=true, union_by_name=true)");
    let stg = match natural_key(t) {
        Some(k) => {
            let part = k.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
            let anti = if has_table { format!(" AND NOT EXISTS (SELECT 1 FROM {t} x WHERE {})", k.iter().map(|c| format!("x.\"{c}\" IS NOT DISTINCT FROM s.\"{c}\"")).collect::<Vec<_>>().join(" AND ")) } else { String::new() };
            format!("SELECT * EXCLUDE (rn__) FROM (SELECT *, row_number() OVER (PARTITION BY {part}) rn__ FROM {csv}) s WHERE rn__ = 1{anti}")
        }
        None => format!("SELECT * FROM {csv}"),
    };
    match (has_table, has_files) {
        (true, true) => Some(format!("(SELECT * FROM {t} UNION ALL BY NAME {stg})")),
        (true, false) => Some(format!("(SELECT * FROM {t})")),
        (false, true) => Some(format!("({stg})")),
        _ => None,
    }
}

/// the keyed tables whose duplicates dq and goals count (K19: one list)
pub const KEYED_TABLES: [&str; 12] = ["launches", "funding_pos_v2", "transfers_neg_v2", "scores", "trades", "family_links", "coin_outcome", "funder_queue", "transfers_sample", "ml_scores", "sim_trades", "ml_decision_log"];

pub const DUCK: &str = "tools/duckdb/duckdb.exe";
pub const DB: &str = "data/intel/live/intel.duckdb";

/// run the DuckDB CLI; while another process (duckload, a writer job) holds the database lock, wait and retry for up
/// to 5 minutes instead of failing or, worse, reading as if a table did not exist (owner 11 Dec: clean data)
pub fn duck_output(args: &[&str]) -> std::io::Result<std::process::Output> {
    let mut tries = 0;
    loop {
        let o = std::process::Command::new(DUCK).args(args).output()?;
        if o.status.success() || tries >= 100 || !String::from_utf8_lossy(&o.stderr).contains("lock") {
            return Ok(o);
        }
        tries += 1;
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}

/// [`src_sql`] with the table / staging presence looked up (run from wallet_intel/)
pub fn src(t: &str) -> Option<String> {
    let has_table = crate::clean::duck_output(&["-no-agent", "-readonly", "-noheader", "-csv", DB, "-c", &format!("SELECT count(*) FROM duckdb_tables() WHERE table_name='{t}'")])
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "1");
    let has_files = std::fs::read_dir(format!("data/intel/live/staging/{t}")).is_ok_and(|d| d.flatten().any(|e| file_hour(&e.path()).is_some()));
    src_sql(t, has_table, has_files)
}

/// natural key as a quoted SQL column list
pub fn key_sql(t: &str) -> Option<String> {
    natural_key(t).map(|k| k.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", "))
}

/// reason codes (stable names: reports and tests use them)
pub mod reason {
    pub const COLS_MORE_THAN_HEADER: &str = "COLS_MORE_THAN_HEADER";
    pub const COLS_FEWER_THAN_HEADER: &str = "COLS_FEWER_THAN_HEADER";
    pub const DUPLICATE_KEY: &str = "DUPLICATE_KEY";
    pub const BAD_ADDRESS: &str = "BAD_ADDRESS";
    pub const BAD_NUMBER: &str = "BAD_NUMBER";
    pub const NO_TIME: &str = "NO_TIME";
    pub const TIME_INSANE: &str = "TIME_INSANE";
    pub const HEADER_NOT_SCHEMA: &str = "HEADER_NOT_SCHEMA";
    pub const LOAD_FAILED: &str = "LOAD_FAILED";
    pub const BOTH_POS_AND_NEG: &str = "BOTH_POS_AND_NEG";
    pub const NEG_RECIPIENT_CREATED: &str = "NEG_RECIPIENT_CREATED";
    pub const CENSORED: &str = "CENSORED";
    pub const SAME_EPISODE: &str = "SAME_EPISODE";
    pub const NON_FINITE: &str = "NON_FINITE";
}

/// per-stage reconciliation: in = out + dropped + quarantined
#[derive(Clone, Debug, Default)]
pub struct Recon {
    pub stage: String,
    pub rows_in: u64,
    pub out: u64,
    pub dropped: BTreeMap<String, u64>,
    pub quarantined: BTreeMap<String, u64>,
    /// extra measured lines for the report (not part of the sum)
    pub notes: Vec<String>,
    /// failed checks (a cleaner FAILS when this is not empty or the sum does not hold)
    pub fails: Vec<String>,
}

impl Recon {
    pub fn new(stage: &str) -> Recon {
        Recon { stage: stage.to_string(), ..Default::default() }
    }
    pub fn drop(&mut self, why: &str, n: u64) {
        *self.dropped.entry(why.to_string()).or_default() += n;
    }
    pub fn quarantine(&mut self, why: &str, n: u64) {
        *self.quarantined.entry(why.to_string()).or_default() += n;
    }
    pub fn n_dropped(&self) -> u64 {
        self.dropped.values().sum()
    }
    pub fn n_quarantined(&self) -> u64 {
        self.quarantined.values().sum()
    }
    pub fn reconciles(&self) -> bool {
        self.rows_in == self.out + self.n_dropped() + self.n_quarantined()
    }
    pub fn pass(&self) -> bool {
        self.reconciles() && self.fails.is_empty()
    }
    pub fn report(&self, run_ms: u64) -> String {
        let mut s = format!(
            "# clean {} — {}\n\nrun_ms {run_ms}\n\n| rows in | out | dropped | quarantined | in = out + dropped + quarantined |\n|---|---|---|---|---|\n| {} | {} | {} | {} | {} |\n\n",
            self.stage,
            if self.pass() { "PASS" } else { "FAIL" },
            self.rows_in,
            self.out,
            self.n_dropped(),
            self.n_quarantined(),
            if self.reconciles() { "yes" } else { "NO" }
        );
        for (k, m) in [("dropped", &self.dropped), ("quarantined", &self.quarantined)] {
            for (r, n) in m {
                let _ = writeln!(s, "- {k} {r}: {n}");
            }
        }
        for n in &self.notes {
            let _ = writeln!(s, "- {n}");
        }
        for f in &self.fails {
            let _ = writeln!(s, "- FAIL: {f}");
        }
        s
    }
    /// writes reports/intel/clean/<stage>_<date>.md and <stage>_latest.md
    pub fn write(&self, run_ms: u64) -> std::io::Result<()> {
        std::fs::create_dir_all("reports/intel/clean")?;
        let r = self.report(run_ms);
        std::fs::write(format!("reports/intel/clean/{}_{}.md", self.stage, date(run_ms)), &r)?;
        std::fs::write(format!("reports/intel/clean/{}_latest.md", self.stage), &r)
    }
}

/// yyyymmdd (UTC) of a unix ms time
pub fn date(ms: u64) -> String {
    let days = (ms / 86_400_000) as i64;
    // civil from days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}{m:02}{d:02}")
}

/// appends rows to data/intel/quarantine/<stage>/<date>.tsv: reason, source, original line (never deletes)
pub struct Quarantine {
    pub path: std::path::PathBuf,
    buf: String,
}

impl Quarantine {
    pub fn new(stage: &str, run_ms: u64) -> Quarantine {
        Quarantine { path: Path::new("data/intel/quarantine").join(stage).join(format!("{}.tsv", date(run_ms))), buf: String::new() }
    }
    pub fn put(&mut self, why: &str, source: &str, line: &str) {
        let _ = writeln!(self.buf, "{why}\t{source}\t{line}");
    }
    pub fn flush(&mut self) -> std::io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        std::fs::create_dir_all(self.path.parent().unwrap())?;
        let new = !self.path.exists();
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.path)?;
        if new {
            writeln!(f, "reason\tsource\tline")?;
        }
        f.write_all(self.buf.as_bytes())?;
        self.buf.clear();
        Ok(())
    }
}

/// row-level check of a staging row against its header: Ok or a reason code
pub fn check_row(head: &[&str], line: &str) -> Result<(), &'static str> {
    let c: Vec<&str> = line.split('\t').collect();
    if c.len() > head.len() {
        return Err(reason::COLS_MORE_THAN_HEADER);
    }
    let get = |k: &str| head.iter().position(|h| *h == k).and_then(|i| c.get(i)).copied();
    for k in ["from", "to", "mint", "funder", "recipient", "creator", "fee_payer"] {
        if let Some(v) = get(k) {
            if v != "-" && !v.is_empty() && crate::codec::key32(v).is_none() {
                return Err(reason::BAD_ADDRESS);
            }
        }
    }
    for k in ["lamports", "slot"] {
        if let Some(v) = get(k) {
            if v.parse::<u64>().is_err() {
                return Err(reason::BAD_NUMBER);
            }
        }
    }
    if let Some(v) = get("recv_ms") {
        if v == "-" || v.is_empty() {
            return Err(reason::NO_TIME);
        }
        // 2024-01-01 .. 2030-01-01
        if !v.parse::<u64>().is_ok_and(|t| (1_704_067_200_000..1_893_456_000_000).contains(&t)) {
            return Err(reason::TIME_INSANE);
        }
    }
    Ok(())
}

/// FNV-1a 64 of a text (dataset hash stored with the model; reruns must give the same hash)
pub fn fnv64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// end of the observation: the newest CREATE we saw (launches). Labels "did the wallet create within H" can only be
/// judged up to here; after gRPC stops, "now" is NOT the end of what we observed (a wallet creating after the capture
/// stopped would be a false negative). Censoring must use min(now, observation end).
pub fn obs_end_ms() -> Option<u64> {
    let s = src("launches")?;
    let o = crate::clean::duck_output(&["-no-agent", "-readonly", "-noheader", "-csv", DB, "-c", &format!("SELECT max(TRY_CAST(recv_ms AS BIGINT)) FROM {s}")]).ok()?;
    String::from_utf8_lossy(&o.stdout).trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FQ_HEAD: [&str; 4] = ["funder", "recv_ms", "lamports", "recipient"];

    #[test]
    fn real_k16_row_is_caught() {
        // real row from staging/funder_queue/0000498896.tsv (5 columns under the old 4-column header)
        let row = "AviWvPxWNyRE3YSUeALVY1KzSdvSPxXfBQCaU1QBTvdg\t1796026806595\t10004994700\t62GgqLbPrxsoAzwJnG5kYT7AP3shJXzzoFVKNUprLcP6\t0.010660";
        assert_eq!(check_row(&FQ_HEAD, row), Err(reason::COLS_MORE_THAN_HEADER));
        let ok = "HhSfg8wwLJo3HtPph5AyTMB1vzShtX7Aziq195mZBRzS\t1796025600243\t2051752236\t2msh3T1ypCHtnvVLpdCbCZCe7LAP4inJYMW6K1D5PSjU";
        assert_eq!(check_row(&FQ_HEAD, ok), Ok(()));
    }

    #[test]
    fn bad_address_number_time() {
        let a = "HhSfg8wwLJo3HtPph5AyTMB1vzShtX7Aziq195mZBRzS";
        assert_eq!(check_row(&FQ_HEAD, &format!("notanaddress\t1796025600243\t1\t{a}")), Err(reason::BAD_ADDRESS));
        assert_eq!(check_row(&FQ_HEAD, &format!("{a}\t1796025600243\tx\t{a}")), Err(reason::BAD_NUMBER));
        assert_eq!(check_row(&FQ_HEAD, &format!("{a}\t-\t1\t{a}")), Err(reason::NO_TIME));
        assert_eq!(check_row(&FQ_HEAD, &format!("{a}\t17960256\t1\t{a}")), Err(reason::TIME_INSANE));
    }

    #[test]
    fn recon_sum_and_hour_names() {
        let mut r = Recon::new("t");
        r.rows_in = 10;
        r.out = 6;
        r.drop(reason::DUPLICATE_KEY, 3);
        assert!(!r.reconciles());
        r.quarantine(reason::NO_TIME, 1);
        assert!(r.pass());
        r.fails.push("x".into());
        assert!(!r.pass());
        assert_eq!(file_hour(Path::new("a/0000498896.tsv")), Some(498896));
        assert_eq!(file_hour(Path::new("a/0000498896_1.tsv")), Some(498896));
        assert_eq!(file_hour(Path::new("a/0000498896.tsv.tmp")), None);
        assert_eq!(date(1796040000000), "20261130");
        assert_eq!(fnv64("a"), fnv64("a"));
    }
}

