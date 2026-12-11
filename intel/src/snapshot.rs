//! Step 9: intel layer (QUALIFIED only), provenance test, versioned snapshot with atomic swap,
//! dossiers for top GOOD / BAD families.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::qualify::Status;
use crate::reputation::Verdict;

#[derive(Clone, Debug, PartialEq)]
pub struct IntelRow {
    pub family_key: String,
    pub status: Status,
    pub verdict: Verdict,
    pub members: Vec<(String, String)>, // (wallet, roles)
    pub n_closed: usize,
    pub good_lb: f64,
    pub rug_lb: f64,
    pub exit_budget_ms: Option<f64>,
    pub evidence_ids: Vec<String>,
    pub as_of_slot: u64,
    pub data_version: String,
    pub label_version: String,
    pub model_version: String,
}

fn v2s(v: Verdict) -> &'static str {
    match v {
        Verdict::Good => "GOOD",
        Verdict::Bad => "BAD",
        Verdict::Neutral => "NEUTRAL",
        Verdict::TooFew => "TOO_FEW",
        Verdict::Unknown => "UNKNOWN",
    }
}

fn s2v(s: &str) -> Option<Verdict> {
    Some(match s {
        "GOOD" => Verdict::Good,
        "BAD" => Verdict::Bad,
        "NEUTRAL" => Verdict::Neutral,
        "TOO_FEW" => Verdict::TooFew,
        "UNKNOWN" => Verdict::Unknown,
        _ => return None,
    })
}

/// spec §9: only QUALIFIED rows may enter intel; every row needs evidence_ids, as_of_slot, versions.
pub fn provenance_check(rows: &[IntelRow]) -> Result<(), String> {
    for r in rows {
        if r.status != Status::Qualified {
            return Err(format!("{}: non-QUALIFIED row in intel", r.family_key));
        }
        if r.evidence_ids.is_empty() || r.as_of_slot == 0 || r.data_version.is_empty() || r.label_version.is_empty() || r.model_version.is_empty() {
            return Err(format!("{}: provenance incomplete", r.family_key));
        }
    }
    Ok(())
}

fn encode(rows: &[IntelRow]) -> String {
    let mut s = String::from("family_key\tverdict\tn_closed\tgood_lb\trug_lb\texit_budget_ms\tas_of_slot\tdata_v\tlabel_v\tmodel_v\tmembers\tevidence_ids\n");
    for r in rows {
        let mem: Vec<String> = r.members.iter().map(|(w, ro)| format!("{w}:{ro}")).collect();
        s.push_str(&format!(
            "{}\t{}\t{}\t{:.6}\t{:.6}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            r.family_key,
            v2s(r.verdict),
            r.n_closed,
            r.good_lb,
            r.rug_lb,
            r.exit_budget_ms.map_or("-".into(), |x| format!("{x:.0}")),
            r.as_of_slot,
            r.data_version,
            r.label_version,
            r.model_version,
            mem.join(","),
            r.evidence_ids.join(",")
        ));
    }
    s
}

fn decode(text: &str) -> Result<Vec<IntelRow>, String> {
    let mut out = Vec::new();
    for l in text.lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() != 12 {
            return Err(format!("bad snapshot line: {l}"));
        }
        out.push(IntelRow {
            family_key: f[0].into(),
            status: Status::Qualified,
            verdict: s2v(f[1]).ok_or("verdict")?,
            n_closed: f[2].parse().map_err(|_| "n_closed")?,
            good_lb: f[3].parse().map_err(|_| "good_lb")?,
            rug_lb: f[4].parse().map_err(|_| "rug_lb")?,
            exit_budget_ms: f[5].parse().ok(),
            as_of_slot: f[6].parse().map_err(|_| "slot")?,
            data_version: f[7].into(),
            label_version: f[8].into(),
            model_version: f[9].into(),
            members: f[10].split(',').filter(|x| !x.is_empty()).filter_map(|m| m.split_once(':').map(|(a, b)| (a.to_string(), b.to_string()))).collect(),
            evidence_ids: f[11].split(',').filter(|x| !x.is_empty()).map(String::from).collect(),
        });
    }
    Ok(out)
}

/// Write `snap_<version>.tsv`, then atomically replace the `CURRENT` pointer (write temp + rename).
pub fn publish(dir: &Path, version: &str, rows: &[IntelRow]) -> Result<PathBuf, String> {
    provenance_check(rows)?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("snap_{version}.tsv"));
    fs::write(&file, encode(rows)).map_err(|e| e.to_string())?;
    let tmp = dir.join("CURRENT.tmp");
    fs::write(&tmp, format!("snap_{version}.tsv")).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dir.join("CURRENT")).map_err(|e| e.to_string())?;
    Ok(file)
}

pub fn load_current(dir: &Path) -> io::Result<Vec<IntelRow>> {
    let name = fs::read_to_string(dir.join("CURRENT"))?;
    let text = fs::read_to_string(dir.join(name.trim()))?;
    decode(&text).map_err(io::Error::other)
}

/// Markdown dossier for one family (wallets + roles, launches, outcomes, timing, CI, evidence).
pub fn dossier(r: &IntelRow, launches: &[String]) -> String {
    let mut s = format!("# Family {} — {}\n\n", r.family_key, v2s(r.verdict));
    s.push_str(&format!("- as-of slot {}; data {} / labels {} / model {}\n", r.as_of_slot, r.data_version, r.label_version, r.model_version));
    s.push_str(&format!("- closed launches {}; good-rate Wilson LB {:.3}; rug-rate Wilson LB {:.3}; exit budget {}\n\n", r.n_closed, r.good_lb, r.rug_lb, r.exit_budget_ms.map_or("unknown".into(), |x| format!("{x:.0} ms"))));
    s.push_str("## Wallets\n\n| wallet | roles |\n|---|---|\n");
    for (w, ro) in &r.members {
        s.push_str(&format!("| `{w}` | {ro} |\n"));
    }
    s.push_str("\n## Launches\n\n| launch |\n|---|\n");
    for l in launches {
        s.push_str(&format!("| {l} |\n"));
    }
    s.push_str("\n## Evidence signatures\n\n");
    for e in &r.evidence_ids {
        s.push_str(&format!("- `{e}`\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(st: Status) -> IntelRow {
        IntelRow {
            family_key: "f1".into(),
            status: st,
            verdict: Verdict::Good,
            members: vec![("W1".into(), "main_wallet".into())],
            n_closed: 5,
            good_lb: 0.4,
            rug_lb: 0.1,
            exit_budget_ms: Some(8000.0),
            evidence_ids: vec!["E5:sig1".into()],
            as_of_slot: 99,
            data_version: "d1".into(),
            label_version: "l2".into(),
            model_version: "m1".into(),
        }
    }
    #[test]
    fn provenance_and_atomic_reload() {
        assert!(provenance_check(&[row(Status::Watch)]).is_err());
        let mut r = row(Status::Qualified);
        r.evidence_ids.clear();
        assert!(provenance_check(&[r]).is_err());
        let dir = std::env::temp_dir().join(format!("intel_snap_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        publish(&dir, "v1", &[row(Status::Qualified)]).unwrap();
        let mut r2 = row(Status::Qualified);
        r2.family_key = "f2".into();
        publish(&dir, "v2", &[r2.clone()]).unwrap();
        let back = load_current(&dir).unwrap();
        assert_eq!(back, vec![r2]);
        assert!(dir.join("snap_v1.tsv").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
