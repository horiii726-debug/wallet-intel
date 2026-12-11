//! Storage layers raw / staging / intel (spec §9) as hour-partitioned files (std only).
//! DuckDB (decision D2) will replace this backend once its build is possible on this machine
//! (the `duckdb` crate compiles C++); `schema.sql` holds the same tables as DDL.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

use crate::txview::TxView;
use crate::types::HOUR;

pub struct Store {
    pub root: PathBuf,
}

pub const TABLES: [&str; 6] = ["launches", "trades", "transfers", "migrations", "program_accounts", "candidates"];

pub fn header(table: &str) -> &'static str {
    match table {
        "launches" => "sig\tslot\ttx_index\ttop\tinner\tblock_time\trecv_ms\tmint\tbonding_curve\tuser\tcreator\tfee_payer\tsigners\tvariant\tmayhem\tquote_mint\tnon_sol_quote\ttotal_supply\tparser_version",
        "trades" => "sig\tslot\ttx_index\ttop\tinner\tblock_time\trecv_ms\tvenue\tmint\tpool\tuser\tis_buy\tquote_amount\tbase_amount\tprice_num\tprice_den\tliq_lamports\ttruncated",
        "transfers" => "sig\tslot\ttx_index\ttop\tinner\tblock_time\trecv_ms\tfrom\tto\tlamports\tkind",
        "migrations" => "sig\tslot\ttx_index\ttop\tinner\tblock_time\trecv_ms\tmint\tpool\tevent",
        "program_accounts" => "sig\tslot\taddress",
        "candidates" => "sig\tslot\trecipient\tfamily\tp_create\tmodel_version\texpires_ms",
        // live_sink tables (30 Nov); keep in sync with live_sink::FEAT_HEADER
        "funding_pos" => "create_sig\tcreate_slot\tmint\twallet\tsig\tslot\ttx_index\trecv_ms\tfrom\tto\tlamports\tkind\ttop_level\tsender_signed\tprogram_flow\tb_fresh\tn_fresh_in_tx\tn_same_in_tx\ta_pre\ta_post\tb_pre\tb_post\tn_signers\tn_top_ix\tfan_out",
        // v2 (owner flow 30 Nov): feature row = live_sink::FEAT_HEADER; built once per new file
        "funding_pos_v2" => Box::leak(format!("create_sig\tcreate_slot\tmint\twallet\tfilter_rule\t{}", crate::live_sink::FEAT_HEADER).into_boxed_str()),
        "transfers_neg_v2" => crate::live_sink::FEAT_HEADER,
        "scores" => Box::leak(format!("verdict\tscore\tchain\texpires_ms\tmodel\t{}", crate::live_sink::FEAT_HEADER).into_boxed_str()),
        "funder_queue" => "funder\trecv_ms\tlamports\trecipient\tp_create",
        "ml_scores" => "p_create\tmodel\tsig\trecv_ms\tfrom\tto\tlamports\tfunder_known\tsample_per_mille",
        "sim_trades" => "mint\tcreator\tcreate_slot\tp_create\tdecision\twhy\tentry_price\texit_x\texit_reason\tpnl_x\tlabel\tmodel\tcreator_min_sell_s\tplanned_exit_s\tdev_first_sell_s\texit_slot",
        "family_links" => "create_sig\tcreate_slot\tmint\twallet\tfund_lamports\thops\tfamily\tfunder_creators_asof\tfunder_moons_asof",
        // K7/K8 columns (30 Nov) at the end; keep in sync with live_sink::outcome_row
        "coin_outcome" => "event\tmint\tcreate_sig\tcreate_slot\tslot\tdev\tentry_price\tpeak_x\tlast_x\tn_trades\tdev_first_sell_s\tfamily\tlabel\tprov_label\tlabel_version\tliquid_peak_x\tmax_liq\tlast_liq\tis_mature",
        // owner 30 Nov (RPC off): every plain SOL transfer >= 0.01 SOL, the local history index (htrace)
        "xfer_index" => "slot\ttx_index\trecv_ms\tfrom\tto\tlamports",
        // K29: chain time per slot (from the gRPC block metas)
        "slot_times" => "slot\tblock_time\trecv_ms",
        "transfers_sample" => "sig\tslot\trecv_ms\tfrom\tto\tlamports\trule\tb_fresh",
        // 11 Dec: Algorithm 4, one row per ShredStream create whose signer is in the RAM list (live sniper)
        "alg4_hits" => "sig\tslot\trecv_ms\tmint\twallet\tfunder\tp_create\tp_good\tp_buy\tdecision\twhy\tmodel",
        // T2 (1 Dec): known-creator watch, one row per create (live_sink::known_row)
        "known_watch" => "sig\tslot\trecv_ms\tmint\tdev\tk\tp_next\thorizon_s",
        // T5 (1 Dec): every trade in slots 0..EARLY_SLOTS of every coin (live_sink::early_row)
        "early_trades" => "mint\tcreate_slot\tslot\ttx_index\tsig\tuser\tis_dev\tis_buy\tquote_amount\tbase_amount\tprice_num\tprice_den\tliq_lamports",
        "watch_hits" => "rep_creators\trep_moons\trep_finals\trep_last_slot\tsig\tslot\ttx_index\trecv_ms\tfrom\tto\tlamports\tkind\ttop_level\tsender_signed\tprogram_flow\tb_fresh\tn_fresh_in_tx\tn_same_in_tx\ta_pre\ta_post\tb_pre\tb_post\tn_signers\tn_top_ix\tfan_out",
        "transfers_neg" =>"sig\tslot\ttx_index\trecv_ms\tfrom\tto\tlamports\tkind\ttop_level\tsender_signed\tprogram_flow\tb_fresh\tn_fresh_in_tx\tn_same_in_tx\ta_pre\ta_post\tb_pre\tb_post\tn_signers\tn_top_ix\tfan_out",
        _ => "",
    }
}

impl Store {
    pub fn open(root: &Path) -> io::Result<Store> {
        for d in ["raw/tx", "intel/snapshots", "meta"] {
            fs::create_dir_all(root.join(d))?;
        }
        for t in TABLES {
            fs::create_dir_all(root.join("staging").join(t))?;
        }
        Ok(Store { root: root.to_path_buf() })
    }

    fn part(&self, schema: &str, table: &str, hour: u64, ext: &str) -> PathBuf {
        self.root.join(schema).join(table).join(format!("{hour:010}.{ext}"))
    }

    pub fn append_raw(&self, hour: u64, tx: &TxView) -> io::Result<()> {
        let b = tx.to_bytes();
        let mut f = OpenOptions::new().create(true).append(true).open(self.part("raw", "tx", hour, "bin"))?;
        f.write_all(&(b.len() as u32).to_le_bytes())?;
        f.write_all(&b)
    }

    pub fn append_raw_many(&self, hour: u64, txs: &[TxView]) -> io::Result<()> {
        let f = OpenOptions::new().create(true).append(true).open(self.part("raw", "tx", hour, "bin"))?;
        let mut w = io::BufWriter::new(f);
        for tx in txs {
            let b = tx.to_bytes();
            w.write_all(&(b.len() as u32).to_le_bytes())?;
            w.write_all(&b)?;
        }
        w.flush()
    }

    pub fn read_raw(&self, hour: u64) -> io::Result<Vec<TxView>> {
        let mut buf = Vec::new();
        match fs::File::open(self.part("raw", "tx", hour, "bin")) {
            Ok(mut f) => f.read_to_end(&mut buf)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e),
        };
        let mut out = Vec::new();
        let mut p = 0;
        while p + 4 <= buf.len() {
            let n = u32::from_le_bytes(buf[p..p + 4].try_into().unwrap()) as usize;
            p += 4;
            let tx = buf.get(p..p + n).and_then(TxView::from_bytes).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "corrupt raw record"))?;
            out.push(tx);
            p += n;
        }
        Ok(out)
    }

    pub fn append_rows(&self, schema: &str, table: &str, hour: u64, rows: &[String]) -> io::Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        fs::create_dir_all(self.root.join(schema).join(table))?;
        let head = header(table.trim_end_matches("_pinned"));
        let path = self.writable_part(schema, table, hour, head)?;
        let new = !path.exists();
        let mut f = OpenOptions::new().create(true).append(true).open(path)?;
        if new {
            writeln!(f, "{head}")?;
        }
        for r in rows {
            writeln!(f, "{r}")?;
        }
        Ok(())
    }

    /// K16 (30 Nov): the hour file to append to. A file whose header is not the current schema (written by an older
    /// build) is never appended to: rows go to `<hour>_<n>.tsv` with the current header instead.
    fn writable_part(&self, schema: &str, table: &str, hour: u64, head: &str) -> io::Result<PathBuf> {
        for n in 0..1000u32 {
            let p = if n == 0 { self.part(schema, table, hour, "tsv") } else { self.root.join(schema).join(table).join(format!("{hour:010}_{n}.tsv")) };
            match fs::File::open(&p) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(p),
                Err(e) => return Err(e),
                Ok(f) => {
                    let mut first = String::new();
                    BufReader::new(f).read_line(&mut first)?;
                    if head.is_empty() || first.trim_end() == head {
                        return Ok(p);
                    }
                }
            }
        }
        Err(io::Error::other("no writable hour file (1000 header versions)"))
    }

    pub fn read_rows(&self, schema: &str, table: &str, hour: u64) -> io::Result<Vec<String>> {
        match fs::File::open(self.part(schema, table, hour, "tsv")) {
            Ok(f) => Ok(BufReader::new(f).lines().skip(1).collect::<io::Result<Vec<_>>>()?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(e),
        }
    }

    pub fn hours(&self, schema: &str, table: &str) -> Vec<u64> {
        let mut v: Vec<u64> = fs::read_dir(self.root.join(schema).join(table))
            // `<hour>.<ext>` or `<hour>_<n>.<ext>` (K16 second file of an hour)
            .map(|rd| rd.filter_map(|e| e.ok()?.path().file_stem()?.to_str()?.split('_').next()?.parse().ok()).collect())
            .unwrap_or_default();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub fn log(&self, file: &str, line: &str) -> io::Result<()> {
        let mut f = OpenOptions::new().create(true).append(true).open(self.root.join("meta").join(file))?;
        writeln!(f, "{line}")
    }

    pub fn read_log(&self, file: &str) -> Vec<String> {
        fs::read_to_string(self.root.join("meta").join(file)).map(|s| s.lines().map(String::from).collect()).unwrap_or_default()
    }

    /// counts per hour for the G3 reconcile: raw tx written vs tx compacted
    pub fn count(&self, kind: &str, hour: u64, n: u64) -> io::Result<()> {
        self.log("counts.tsv", &format!("{kind}\t{hour}\t{n}"))
    }

    pub fn counts(&self, hour: u64) -> (u64, u64) {
        let (mut raw, mut comp) = (0, 0);
        for l in self.read_log("counts.tsv") {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() == 3 && f[1].parse::<u64>().ok() == Some(hour) {
                let n: u64 = f[2].parse().unwrap_or(0);
                match f[0] {
                    "raw" => raw += n,
                    "compacted" => comp += n,
                    _ => {}
                }
            }
        }
        (raw, comp)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub raw_keep_ms: u64,
    pub compact_keep_ms: u64,
    pub candidate_keep_ms: u64,
}

#[derive(Clone, Debug)]
pub struct Deletion {
    pub table: String,
    pub hour: u64,
    pub rows: usize,
    pub pinned_kept: usize,
    pub min_slot: Option<u64>,
    pub max_slot: Option<u64>,
}

fn slot_range(rows: &[String]) -> (Option<u64>, Option<u64>) {
    let s: Vec<u64> = rows.iter().filter_map(|r| r.split('\t').nth(1)?.parse().ok()).collect();
    (s.iter().min().copied(), s.iter().max().copied())
}

/// Retention (spec §1A, D5). Raw: only after the hour reconciles. Rows whose signature is
/// referenced by an intel row (`pinned`) are moved to `<table>_pinned` before a delete.
pub fn run_retention(st: &Store, now_ms: u64, pol: &Policy, pinned: &HashSet<String>) -> io::Result<Vec<Deletion>> {
    let mut out = Vec::new();
    for hour in st.hours("raw", "tx") {
        let end = (hour + 1) * HOUR;
        if end + pol.raw_keep_ms > now_ms {
            continue;
        }
        let (raw, comp) = st.counts(hour);
        if raw == 0 || raw != comp {
            st.log("retention_blocked.tsv", &format!("raw\t{hour}\traw={raw}\tcompacted={comp}\tnot reconciled"))?;
            continue;
        }
        let txs = st.read_raw(hour)?;
        let path = st.part("raw", "tx", hour, "bin");
        fs::remove_file(&path)?;
        let slots: Vec<u64> = txs.iter().map(|t| t.slot).collect();
        let d = Deletion { table: "raw.tx".into(), hour, rows: txs.len(), pinned_kept: 0, min_slot: slots.iter().min().copied(), max_slot: slots.iter().max().copied() };
        log_deletion(st, &d, now_ms)?;
        out.push(d);
    }
    for t in TABLES {
        let keep = if t == "candidates" { pol.candidate_keep_ms } else { pol.compact_keep_ms };
        for hour in st.hours("staging", t) {
            if (hour + 1) * HOUR + keep > now_ms {
                continue;
            }
            let rows = st.read_rows("staging", t, hour)?;
            let keepers: Vec<String> = rows.iter().filter(|r| r.split('\t').next().is_some_and(|s| pinned.contains(s))).cloned().collect();
            st.append_rows("staging", &format!("{t}_pinned"), 0, &keepers)?;
            fs::remove_file(st.part("staging", t, hour, "tsv"))?;
            let (a, b) = slot_range(&rows);
            let d = Deletion { table: format!("staging.{t}"), hour, rows: rows.len(), pinned_kept: keepers.len(), min_slot: a, max_slot: b };
            log_deletion(st, &d, now_ms)?;
            out.push(d);
        }
    }
    Ok(out)
}

fn log_deletion(st: &Store, d: &Deletion, now_ms: u64) -> io::Result<()> {
    st.log(
        "deletions.tsv",
        &format!("{}\t{}\t{}\t{}\t{}\t{}\t{}", d.table, d.hour, d.rows, d.pinned_kept, d.min_slot.map_or("-".into(), |x| x.to_string()), d.max_slot.map_or("-".into(), |x| x.to_string()), now_ms),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("intel_test_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn retention_rules() {
        let root = tmp("ret");
        let st = Store::open(&root).unwrap();
        let tx = TxView { sig: [1; 64], slot: 5, tx_index: 0, block_time: None, recv_ms: 0, success: true, fee: 0, keys: vec![], n_signers: 0, top: vec![], inner: vec![], logs: vec![], pre: vec![], post: vec![] };
        // hour 0 reconciled, hour 1 not
        st.append_raw(0, &tx).unwrap();
        st.count("raw", 0, 1).unwrap();
        st.count("compacted", 0, 1).unwrap();
        st.append_raw(1, &tx).unwrap();
        st.count("raw", 1, 1).unwrap();
        st.append_rows("staging", "transfers", 0, &["keepme\t5\t0".into(), "dropme\t6\t0".into()]).unwrap();
        let pol = Policy { raw_keep_ms: 48 * HOUR, compact_keep_ms: 14 * 24 * HOUR, candidate_keep_ms: 6 * HOUR };
        // at 49 h: raw hour 0 deleted, raw hour 1 blocked (not reconciled), staging kept (R = 14 d)
        let pinned: HashSet<String> = ["keepme".to_string()].into_iter().collect();
        let d = run_retention(&st, 49 * HOUR + HOUR, &pol, &pinned).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(st.hours("raw", "tx"), vec![1]);
        // at 15 days: staging hour 0 deleted, pinned row kept
        let d2 = run_retention(&st, 15 * 24 * HOUR, &pol, &pinned).unwrap();
        assert!(d2.iter().any(|x| x.table == "staging.transfers" && x.rows == 2 && x.pinned_kept == 1));
        assert_eq!(st.read_rows("staging", "transfers_pinned", 0).unwrap(), vec!["keepme\t5\t0".to_string()]);
        assert!(st.read_log("deletions.tsv").len() >= 2);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn k16_old_header_file_is_never_appended_to() {
        // the real 30 Nov case: funder_queue hour file written with the 4-column header of an older build
        let root = tmp("k16");
        let st = Store::open(&root).unwrap();
        let dir = root.join("staging").join("funder_queue");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("0000498896.tsv"), "funder\trecv_ms\tlamports\trecipient\nHhSf\t1796025600243\t2051752236\t2msh\n").unwrap();
        let row = "AviW\t1796026806595\t10004994700\t62Gg\t0.010660".to_string();
        st.append_rows("staging", "funder_queue", 498896, std::slice::from_ref(&row)).unwrap();
        st.append_rows("staging", "funder_queue", 498896, std::slice::from_ref(&row)).unwrap();
        // old file untouched, new rows in <hour>_1.tsv under the current header
        assert_eq!(fs::read_to_string(dir.join("0000498896.tsv")).unwrap().lines().count(), 2);
        let new = fs::read_to_string(dir.join("0000498896_1.tsv")).unwrap();
        let mut l = new.lines();
        assert_eq!(l.next(), Some(header("funder_queue")));
        assert_eq!(l.filter(|r| *r == row).count(), 2);
        assert_eq!(st.hours("staging", "funder_queue"), vec![498896]);
        let _ = fs::remove_dir_all(&root);
    }
}
