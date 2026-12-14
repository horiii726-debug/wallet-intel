//! Group wallets into "persons" (entities) as of each create, std only.
//!
//! Input `events.tsv` (time-sorted): `ms  ord  kind  a  b  c`
//! - `T` plain SOL transfer a -> b, c = sender's distinct recipients in the capture (hub test)
//! - `H` Helius funder a funded recipient b (who later created)
//! - `C` create: a = creator, b = fee payer, c = mint
//! - `M` curve complete (migrated): a = mint
//! - `Q` query, changes nothing: a = recipient, b = sender, c = row id; as-of person stats go to OUT.queries
//!
//! Links joined (union-find): payer <-> creator always; transfer / Helius sender <-> recipient
//! only when the sender is not a hub (distinct recipients <= LIMIT). Exchanges and bots fund
//! thousands of unrelated wallets, so they never join a group.
//!
//! At every create the group is read BEFORE this create is added, so every count is as-of.
//! Output per create: `ms  mint  creator  payer  wallet_prior  entity_prior  entity_size`.
//!
//! Usage: `entity EVENTS OUT LIMIT [attach]` (attach: transfers never merge two groups)
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};

struct Dsu {
    parent: Vec<usize>,
    size: Vec<usize>,
    creates: Vec<u32>,
    known: Vec<u32>,
    good: Vec<u32>,
    last: Vec<i64>,
    migrated: Vec<u32>,
}

impl Dsu {
    fn add(&mut self) -> usize {
        let i = self.parent.len();
        self.parent.push(i);
        self.size.push(1);
        self.creates.push(0);
        self.known.push(0);
        self.good.push(0);
        self.last.push(i64::MIN);
        self.migrated.push(0);
        i
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra == rb {
            return;
        }
        let (big, small) = if self.size[ra] >= self.size[rb] { (ra, rb) } else { (rb, ra) };
        self.parent[small] = big;
        self.size[big] += self.size[small];
        self.creates[big] += self.creates[small];
        self.known[big] += self.known[small];
        self.good[big] += self.good[small];
        self.last[big] = self.last[big].max(self.last[small]);
        self.migrated[big] += self.migrated[small];
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || args.len() > 6 {
        eprintln!("usage: entity EVENTS OUT LIMIT [attach|merge] [OUTCOMES]");
        std::process::exit(2);
    }
    let limit: u64 = args[3].parse().expect("LIMIT must be a number");
    let attach = args.get(4).map(|s| s == "attach").unwrap_or(false);
    // OUTCOMES: `mint\tgood` (good = 1 or 0). A coin result counts for its person only from
    // create + 1 h on, so a create never sees the result of a coin that was still young.
    let outcome: HashMap<String, bool> = args.get(5).map(|p| std::fs::read_to_string(p).expect("read outcomes").lines().filter_map(|l| l.split_once('\t').map(|(m, g)| (m.to_string(), g == "1"))).collect()).unwrap_or_default();
    const RESULT_DELAY_MS: i64 = 3_600_000;
    let mut pending: std::collections::VecDeque<(i64, usize, bool)> = std::collections::VecDeque::new();
    let mut wallet_known: HashMap<usize, (u32, u32)> = HashMap::new();
    let input = BufReader::new(File::open(&args[1]).expect("open events"));
    let mut out = BufWriter::new(File::create(&args[2]).expect("create out"));
    let mut qout = BufWriter::new(File::create(format!("{}.queries", args[2])).expect("create query out"));
    writeln!(qout, "row\tr_person_creates\tr_person_last_ms\tr_person_size\ts_person_creates\ts_person_last_ms\ts_person_size\tr_wallet_creates\tr_person_good\tr_person_known\tr_group\ts_group").unwrap();
    writeln!(out, "ms\tmint\tcreator\tpayer\twallet_prior\tentity_prior\tentity_size\twallet_known\twallet_good\tentity_known\tentity_good\tentity_last_ms\tgroup\twallet_migrated\tentity_migrated").unwrap();

    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut dsu = Dsu { parent: vec![], size: vec![], creates: vec![], known: vec![], good: vec![], last: vec![], migrated: vec![] };
    let mut wallet_creates: HashMap<usize, u32> = HashMap::new();
    // M events (curve complete = migrated): credited to the creating wallet and its person from that moment
    let mut mint_creator: HashMap<String, usize> = HashMap::new();
    let mut wallet_migr: HashMap<usize, u32> = HashMap::new();
    let mut id = |w: &str, dsu: &mut Dsu| -> usize {
        if let Some(&i) = ids.get(w) {
            return i;
        }
        let i = dsu.add();
        ids.insert(w.to_string(), i);
        i
    };
    let (mut links, mut hubs_skipped, mut creates) = (0u64, 0u64, 0u64);

    for line in input.lines() {
        let line = line.expect("read line");
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 6 {
            continue;
        }
        let now: i64 = f[0].parse().unwrap_or(0);
        while pending.front().is_some_and(|&(t, _, _)| t <= now) {
            let (_, w, g) = pending.pop_front().unwrap();
            let r = dsu.find(w);
            dsu.known[r] += 1;
            dsu.good[r] += g as u32;
            let e = wallet_known.entry(w).or_insert((0, 0));
            e.0 += 1;
            e.1 += g as u32;
        }
        match f[2] {
            "T" | "H" => {
                let deg: u64 = f[5].parse().unwrap_or(0);
                if f[2] == "T" && deg > limit {
                    hubs_skipped += 1;
                    continue;
                }
                let (a, b) = (id(f[3], &mut dsu), id(f[4], &mut dsu));
                // attach mode: a transfer only pulls a wallet that is still alone into the sender's
                // group; it never merges two existing groups (that chains strangers together)
                if attach {
                    let (ra, rb) = (dsu.find(a), dsu.find(b));
                    if ra != rb && dsu.size[ra] > 1 && dsu.size[rb] > 1 {
                        continue;
                    }
                }
                dsu.union(a, b);
                links += 1;
            }
            "Q" => {
                // query (no change): as-of person stats for a transfer row. a = recipient, b = sender, c = row id
                let (r, s) = (id(f[3], &mut dsu), id(f[4], &mut dsu));
                let (rr, rs) = (dsu.find(r), dsu.find(s));
                let fmt = |x: i64| if x == i64::MIN { "-".to_string() } else { x.to_string() };
                writeln!(qout, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", f[5], dsu.creates[rr], fmt(dsu.last[rr]), dsu.size[rr], dsu.creates[rs], fmt(dsu.last[rs]), dsu.size[rs], *wallet_creates.get(&r).unwrap_or(&0), dsu.good[rr], dsu.known[rr], rr, rs).unwrap();
            }
            "M" => {
                if let Some(&c) = mint_creator.get(f[3]) {
                    let r = dsu.find(c);
                    dsu.migrated[r] += 1;
                    *wallet_migr.entry(c).or_insert(0) += 1;
                }
            }
            "C" => {
                creates += 1;
                let c = id(f[3], &mut dsu);
                let p = id(f[4], &mut dsu);
                let wallet_prior = *wallet_creates.get(&c).unwrap_or(&0);
                let (rc, rp) = (dsu.find(c), dsu.find(p));
                let mut prior = dsu.creates[rc];
                let mut size = dsu.size[rc];
                let (mut ek, mut eg) = (dsu.known[rc], dsu.good[rc]);
                let mut elast = dsu.last[rc];
                let mut emig = dsu.migrated[rc];
                if rp != rc {
                    prior += dsu.creates[rp];
                    size += dsu.size[rp];
                    ek += dsu.known[rp];
                    eg += dsu.good[rp];
                    elast = elast.max(dsu.last[rp]);
                    emig += dsu.migrated[rp];
                }
                let (wk, wg) = *wallet_known.get(&c).unwrap_or(&(0, 0));
                if let Some(&g) = outcome.get(f[5]) {
                    pending.push_back((now + RESULT_DELAY_MS, c, g));
                }
                dsu.union(c, p);
                let r = dsu.find(c);
                dsu.creates[r] += 1;
                dsu.last[r] = now;
                let elast_s = if elast == i64::MIN { "-".to_string() } else { elast.to_string() };
                let wmig = *wallet_migr.get(&c).unwrap_or(&0);
                mint_creator.insert(f[5].to_string(), c);
                writeln!(out, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", f[0], f[5], f[3], f[4], wallet_prior, prior, size, wk, wg, ek, eg, elast_s, r, wmig, emig).unwrap();
                *wallet_creates.entry(c).or_insert(0) += 1;
            }
            _ => {}
        }
    }
    out.flush().unwrap();
    qout.flush().unwrap();
    eprintln!("limit {limit}: {creates} creates, {links} links joined, {hubs_skipped} hub transfers skipped, {} wallets", dsu.parent.len());
}
