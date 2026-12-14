//! pipeline — automatic data pipeline (owner 14 Dec 2026), fixed rules, no AI. Run from wallet_intel/.
//!
//! - 0 preflight: the DuckDB program runs on this machine (a Linux build from the VPS once broke ftrace), and
//!   the inputs exist.
//! - 1 pulls: state of the background pulls (CryptoHouse creates, chained funding, Helius); never started here.
//! - 2-3 clean: tools/entity/pipeline_clean.sql: format, duplicates, time, links, source comparison; bad rows
//!   go to data/intel/quarantine with a reason, nothing is deleted.
//! - 4 ontology: tools/entity/ontology_inputs.sql (clean data only) + ontology.
//! - 5 report: reports/intel/mutu_data.md (Indonesian, for the owner).
//!
//! Any failing step stops the run with its name and the reason; later steps never run on unchecked data.
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

const DUCKDB: &str = "tools/duckdb/duckdb.exe";

fn fail(step: &str, why: &str) -> ! {
    eprintln!("pipeline STOP at {step}: {why}");
    std::process::exit(1);
}

fn duck(step: &str, sql_file: &str) {
    let out = Command::new(DUCKDB).args(["-no-agent", "-c", &format!(".read {sql_file}")]).output().unwrap_or_else(|e| fail(step, &format!("cannot run DuckDB: {e}")));
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() || err.contains("Error") {
        fail(step, err.lines().next().unwrap_or("DuckDB failed"));
    }
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// done = the LAST line carries the done word (an older run's done line does not count); failures = lines with a fail word
fn log_state(path: &str, done_word: &str, fail_words: &[&str]) -> String {
    let txt = read(path);
    let last = txt.lines().last().unwrap_or("not started").chars().take(160).collect::<String>();
    let errors = txt.lines().filter(|l| fail_words.iter().any(|w| l.contains(w))).count();
    let state = if last.contains(done_word) { "selesai" } else if txt.is_empty() { "belum mulai" } else { "berjalan" };
    format!("{state}; gagal/sebagian: {errors}; baris terakhir: `{last}`")
}

fn main() {
    // 0. preflight
    let v = Command::new(DUCKDB).arg("--version").output();
    match v {
        Ok(o) if o.status.success() => {}
        _ => fail("preflight", "tools/duckdb/duckdb.exe does not run here (wrong build for this OS?)"),
    }
    for p in ["tools/entity/pipeline_clean.sql", "tools/entity/ontology_inputs.sql", "data/intel/entity/coin_results.tsv", "data/intel/ftrace/funder_coins.tsv"] {
        if !Path::new(p).exists() {
            fail("preflight", &format!("missing {p}"));
        }
    }
    for d in ["data/intel/clean", "data/intel/quarantine", "data/intel/ontology"] {
        std::fs::create_dir_all(d).unwrap_or_else(|e| fail("preflight", &format!("{d}: {e}")));
    }
    // 1. pulls (state only)
    let pulls = [
        ("Coin lahir (CryptoHouse)", log_state("logs/pull_creates.log", "PULL_DONE", &["FAILED"])),
        ("Penelusuran dana berantai (CryptoHouse)", log_state("logs/trace_roots.log", "SWEEP_DONE", &["FAILED", "PARTIAL"])),
        ("Helius (Algoritma 2)", log_state("logs/ftrace_pc.out", "ftrace done", &["PROVIDER_ERROR"])),
    ];
    // 2-3. clean
    duck("clean", "tools/entity/pipeline_clean.sql");
    // 4. ontology
    duck("ontology inputs", "tools/entity/ontology_inputs.sql");
    let o = Command::new("tools/entity/target/release/ontology.exe").output().unwrap_or_else(|e| fail("ontology", &e.to_string()));
    if !o.status.success() {
        fail("ontology", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("failed"));
    }
    let onto_line = String::from_utf8_lossy(&o.stderr).trim().to_string();

    // 5. report
    let mut r = String::new();
    writeln!(r, "# Mutu data (laporan otomatis pipeline)\n").unwrap();
    writeln!(r, "Dibuat oleh `tools/entity/target/release/pipeline.exe`. Aturan tetap, tanpa AI. Baris yang salah dikarantina di `data/intel/quarantine/` beserta alasannya; tidak ada yang dihapus.\n").unwrap();
    writeln!(r, "## Penarikan data di latar belakang\n").unwrap();
    for (name, st) in &pulls {
        writeln!(r, "- **{name}:** {st}").unwrap();
    }
    writeln!(r, "\n## Pemeriksaan per sumber\n").unwrap();
    writeln!(r, "| Sumber | Status | Baris |\n|---|---|--:|").unwrap();
    for l in read("data/intel/clean/dq_summary.tsv").lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() == 3 {
            let status = if f[1] == "clean" { "bersih".to_string() } else { format!("karantina: {}", f[1]) };
            writeln!(r, "| {} | {} | {} |", f[0], status, f[2]).unwrap();
        }
    }
    let hours = read("data/intel/clean/dq_hours.tsv");
    let (mut ok, mut missed, mut off) = (0, 0, 0);
    let mut missed_rows = String::new();
    for l in hours.lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        match f.get(4).copied() {
            Some("ok") => ok += 1,
            Some("gRPC off") => off += 1,
            Some(_) => {
                missed += 1;
                writeln!(missed_rows, "| {} | {} | {} | {} |", f[0], f[1], f[2], f[3]).unwrap();
            }
            None => {}
        }
    }
    writeln!(r, "\n## Perbandingan sumber per jam (gRPC vs CryptoHouse)\n").unwrap();
    writeln!(r, "- jam cocok (gRPC ≥ 90% dari CryptoHouse): {ok}\n- jam gRPC melewatkan > 10% coin: {missed}\n- jam gRPC mati (hanya CryptoHouse): {off}\n").unwrap();
    if !missed_rows.is_empty() {
        writeln!(r, "| Jam (UTC) | gRPC | CryptoHouse | Bagian gRPC |\n|---|--:|--:|--:|\n{missed_rows}").unwrap();
    }
    writeln!(r, "\n## Ontology\n\n`{onto_line}`").unwrap();
    std::fs::write("reports/intel/mutu_data.md", r).unwrap_or_else(|e| fail("report", &e.to_string()));
    println!("pipeline ok: reports/intel/mutu_data.md");
}
