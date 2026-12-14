//! pagerank — importance of every wallet in the funding graph (owner 14 Dec 2026), std only.
//! Usage: `pagerank LINKS.tsv CUTOFF_MS OUT.tsv`. LINKS: header, then `f kid ms` (funder, funded wallet, time).
//! Only links before CUTOFF_MS are used, so a model trained before the cutoff never sees later links.
//! Reverse PageRank: money flows funder -> kid, and a wallet is important when it funds wallets that fund
//! others (the main wallet of a dev "pyramid" gets the highest score). Damping 0.85, 30 rounds.
//! Output: `wallet  pr  kids` (pr scaled so the average wallet = 1).
use std::collections::HashMap;
use std::fmt::Write as _;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 {
        eprintln!("usage: pagerank LINKS.tsv CUTOFF_MS OUT.tsv");
        std::process::exit(2);
    }
    let cutoff: i64 = a[2].parse().expect("CUTOFF_MS");
    let txt = std::fs::read_to_string(&a[1]).expect("read links");
    let mut id: HashMap<String, usize> = HashMap::new();
    let mut names: Vec<String> = Vec::new();
    let mut edges: Vec<(usize, usize)> = Vec::new();
    let mut get = |s: &str, names: &mut Vec<String>| -> usize {
        if let Some(&i) = id.get(s) { return i; }
        id.insert(s.to_string(), names.len());
        names.push(s.to_string());
        names.len() - 1
    };
    for l in txt.lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 3 { continue; }
        let Ok(ms) = f[2].parse::<i64>() else { continue };
        if ms >= cutoff { continue; }
        let (u, v) = (get(f[0], &mut names), get(f[1], &mut names));
        // reverse edge: importance flows from the funded wallet back to its funder
        edges.push((v, u));
    }
    let n = names.len();
    let mut outdeg = vec![0usize; n];
    let mut kids = vec![0usize; n];
    for &(v, u) in &edges { outdeg[v] += 1; kids[u] += 1; }
    let d = 0.85;
    let mut pr = vec![1.0 / n as f64; n];
    for _ in 0..30 {
        let dangling: f64 = (0..n).filter(|&i| outdeg[i] == 0).map(|i| pr[i]).sum();
        let mut nx = vec![(1.0 - d) / n as f64 + d * dangling / n as f64; n];
        for &(v, u) in &edges { nx[u] += d * pr[v] / outdeg[v] as f64; }
        pr = nx;
    }
    let mut o = String::from("wallet\tpr\tkids\n");
    for ((name, p), k) in names.iter().zip(&pr).zip(&kids) { writeln!(o, "{name}\t{:.4}\t{k}", p * n as f64).unwrap(); }
    std::fs::write(&a[3], o).expect("write out");
    eprintln!("pagerank: {n} wallets, {} links before the cutoff", edges.len());
}
