//! ontology — one map of who is who (owner 14 Dec 2026, "like Palantir", std only).
//!
//! Objects: WALLET, PERSON (all wallets of one dev, named by the main wallet), COIN, HUB (exchange / bot).
//! Links (every one with a time, so any question can be asked "as of" a moment):
//!   FUNDED   a -> b  first SOL into b came from a (chained trace, Helius, gRPC transfers)
//!   PAID_FOR a -> b  a paid the create of a coin whose creator is b
//!   CREATED  a -> mint
//! Persons are built by union-find over FUNDED and PAID_FOR, except links from a HUB (a funder of more than
//! HUB_LIMIT wallets): an exchange funds thousands of strangers, so it never joins them into one person.
//! The main wallet of a person = the member that is never the child of a non-hub FUNDED link and has the most
//! outgoing links (the top of the chain); ties by address.
//!
//! Input  (from wallet_intel/): data/intel/ontology/links.tsv  = type, a, b, ms, source
//!                              data/intel/ontology/coins.tsv  = mint, creator, payer, create_ms, class, ath_x,
//!                                                               liq_ath_x, migrated, source
//! Output: data/intel/ontology/wallet_person.tsv  wallet, person (main wallet), is_main, hub
//!         data/intel/ontology/person_report.tsv  person, wallets, coins, coins_with_result, migrated, rug, moon,
//!                                                 dead_or_flat, ath2x, ath5x, ath10x, best_ath, median_ath,
//!                                                 first_create_ms, last_create_ms
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};

const DIR: &str = "data/intel/ontology";
const HUB_LIMIT: usize = 30;

struct Dsu {
    p: Vec<usize>,
}
impl Dsu {
    fn find(&mut self, mut x: usize) -> usize {
        while self.p[x] != x {
            self.p[x] = self.p[self.p[x]];
            x = self.p[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.p[ra.max(rb)] = ra.min(rb);
        }
    }
}

fn lines(path: &str) -> Vec<Vec<String>> {
    let f = File::open(path).unwrap_or_else(|e| panic!("open {path}: {e}"));
    BufReader::new(f).lines().map_while(Result::ok).filter(|l| !l.is_empty()).map(|l| l.split('\t').map(str::to_string).collect()).collect()
}

fn main() {
    let links = lines(&format!("{DIR}/links.tsv"));
    let coins = lines(&format!("{DIR}/coins.tsv"));
    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut names: Vec<String> = Vec::new();
    let mut id = |w: &str| -> usize {
        if let Some(&i) = ids.get(w) {
            return i;
        }
        names.push(w.to_string());
        ids.insert(w.to_string(), names.len() - 1);
        names.len() - 1
    };
    // funder out-degree over FUNDED links decides hubs
    let mut out_funded: HashMap<String, usize> = HashMap::new();
    for l in &links {
        if l[0] == "FUNDED" {
            *out_funded.entry(l[1].clone()).or_insert(0) += 1;
        }
    }
    let is_hub = |w: &str| out_funded.get(w).copied().unwrap_or(0) > HUB_LIMIT;
    let mut edges: Vec<(usize, usize, bool)> = Vec::new(); // (a, b, funded)
    for l in &links {
        if l.len() < 3 || l[1].is_empty() || l[2].is_empty() || l[1] == l[2] {
            continue;
        }
        if (l[0] == "FUNDED" || l[0] == "PAID_FOR") && !is_hub(&l[1]) {
            edges.push((id(&l[1]), id(&l[2]), l[0] == "FUNDED"));
        }
    }
    for c in &coins {
        id(&c[1]);
        if c.len() > 2 && !c[2].is_empty() && c[2] != "-" {
            id(&c[2]);
        }
    }
    let n = names.len();
    let mut dsu = Dsu { p: (0..n).collect() };
    let mut is_child = vec![false; n];
    let mut outdeg = vec![0usize; n];
    for &(a, b, funded) in &edges {
        dsu.union(a, b);
        if funded {
            is_child[b] = true;
        }
        outdeg[a] += 1;
    }
    // main wallet per person
    let mut main: HashMap<usize, usize> = HashMap::new();
    for w in 0..n {
        let r = dsu.find(w);
        let better = |cur: usize| -> bool {
            let key = |x: usize| (!is_child[x], outdeg[x], std::cmp::Reverse(names[x].clone()));
            key(w) > key(cur)
        };
        match main.get(&r) {
            Some(&cur) if !better(cur) => {}
            _ => {
                main.insert(r, w);
            }
        }
    }
    let mut size: HashMap<usize, usize> = HashMap::new();
    for w in 0..n {
        *size.entry(dsu.find(w)).or_insert(0) += 1;
    }
    let mut wp = BufWriter::new(File::create(format!("{DIR}/wallet_person.tsv")).expect("create wallet_person"));
    writeln!(wp, "wallet\tperson\tis_main\thub").unwrap();
    for w in 0..n {
        let m = main[&dsu.find(w)];
        writeln!(wp, "{}\t{}\t{}\t{}", names[w], names[m], (m == w) as u8, is_hub(&names[w]) as u8).unwrap();
    }
    for (h, _) in out_funded.iter().filter(|(k, _)| is_hub(k)) {
        if !ids.contains_key(h) {
            writeln!(wp, "{h}\t{h}\t1\t1").unwrap();
        }
    }
    wp.flush().unwrap();

    // person report: coins of every wallet of the person (creator side)
    #[derive(Default)]
    struct Rep {
        coins: u32,
        with_result: u32,
        migrated: u32,
        rug: u32,
        moon: u32,
        quiet: u32,
        a2: u32,
        a5: u32,
        a10: u32,
        aths: Vec<f64>,
        first: i64,
        last: i64,
    }
    let mut rep: HashMap<usize, Rep> = HashMap::new();
    for c in &coins {
        if c.len() < 9 {
            continue;
        }
        let w = ids[&c[1]];
        let r = rep.entry(dsu.find(w)).or_insert_with(|| Rep { first: i64::MAX, last: i64::MIN, ..Default::default() });
        r.coins += 1;
        let t: i64 = c[3].parse().unwrap_or(0);
        r.first = r.first.min(t);
        r.last = r.last.max(t);
        let class = c[4].as_str();
        if c[7] == "true" || class == "migrated" {
            r.migrated += 1;
        }
        match class {
            "rug" => r.rug += 1,
            "moon" => r.moon += 1,
            "dead" | "flat" => r.quiet += 1,
            _ => {}
        }
        if matches!(class, "migrated" | "moon" | "rug" | "dead" | "flat") {
            r.with_result += 1;
        }
        if let Ok(a) = c[5].parse::<f64>() {
            r.aths.push(a);
            r.a2 += (a >= 2.0) as u32;
            r.a5 += (a >= 5.0) as u32;
            r.a10 += (a >= 10.0) as u32;
        }
    }
    let mut pr = BufWriter::new(File::create(format!("{DIR}/person_report.tsv")).expect("create person_report"));
    writeln!(pr, "person\twallets\tcoins\tcoins_with_result\tmigrated\trug\tmoon\tdead_or_flat\tath2x\tath5x\tath10x\tbest_ath\tmedian_ath\tfirst_create_ms\tlast_create_ms").unwrap();
    let mut rows: Vec<(&usize, &mut Rep)> = rep.iter_mut().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1.coins));
    for (root, r) in rows {
        r.aths.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let best = r.aths.last().copied().map(|x| format!("{x:.2}")).unwrap_or_else(|| "-".into());
        let med = if r.aths.is_empty() { "-".to_string() } else { format!("{:.2}", r.aths[r.aths.len() / 2]) };
        writeln!(pr, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", names[main[root]], size[root], r.coins, r.with_result, r.migrated, r.rug, r.moon, r.quiet, r.a2, r.a5, r.a10, best, med, r.first, r.last).unwrap();
    }
    pr.flush().unwrap();
    let hubs = out_funded.keys().filter(|k| is_hub(k)).count();
    eprintln!("ontology: {n} wallets, {} links used, {} persons with coins, {hubs} hubs", edges.len(), rep.len());
}
