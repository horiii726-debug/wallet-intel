//! featlab: every method of SOLANA_WALLET_INTELLIGENCE_FINAL_COMBINED.md that the stored data can test honestly,
//! as an add-on feature group, judged on unseen later data. Read-only. Report reports/intel/ml/featlab.md.
//!
//! As-of rule: a sample at time t sees creates, trades, coin outcomes and funding edges known at t. A creator funding
//! edge is visible only when the create it preceded happened at or before t (so the stored selection "recipient
//! created" is itself known at t). Groups are chosen on a validation slice inside TRAIN; TEST is only reported.
#![allow(clippy::needless_range_loop, clippy::type_complexity, clippy::approx_constant)]

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt::Write as _;

use intel::gbdt::{Gbdt, Params};
use intel::kfeat::{DevHist, Logit};

const H_MS: u64 = 3_600_000;
const HUB: usize = 50;
const SNAP_MS: u64 = 1_800_000;

fn q(sql: &str) -> Vec<Vec<String>> {
    let o = std::process::Command::new(intel::clean::DUCK)
        .args(["-no-agent", "-readonly", "-csv", "-noheader", "-separator", "\t", intel::clean::DB, "-c", sql])
        .output()
        .expect("duckdb");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).lines().map(|l| l.split('\t').map(|v| v.trim_matches('"').to_string()).collect()).collect()
}
fn num<T: std::str::FromStr>(s: &str) -> Option<T> {
    s.parse().ok()
}
fn l1p(v: f64) -> f64 {
    v.max(0.0).ln_1p()
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn unit(&mut self) -> f64 {
        (self.next() % 1_000_000) as f64 / 1e6
    }
}

// ---------------------------------------------------------------- data
struct Create { w: u32, t: u64, mint: String, mayhem: f64, nonsol: f64, signers: f64, user_ne: f64, creator_ne: f64, tx_index: f64 }
struct Edge { f: u32, to: u32, tf: u64, vis: u64, sol: f64 }
#[derive(Clone, Copy)]
struct Outcome { create_ms: u64, ath: Option<f64>, sell_s: Option<f64>, rug: bool, moon: bool, observed: bool }
struct Trade { t: u64, user: u32, buy: bool, sol: f64, price: f64 }

struct Ids { m: HashMap<String, u32> }
impl Ids {
    fn id(&mut self, s: &str) -> u32 {
        if let Some(&i) = self.m.get(s) { return i; }
        let i = self.m.len() as u32;
        self.m.insert(s.to_string(), i);
        i
    }
}

struct Data { creates: Vec<Create>, edges: Vec<Edge>, outcomes: HashMap<String, Outcome>, trades: HashMap<String, Vec<Trade>>, ids: Ids }

fn load() -> Data {
    let mut ids = Ids { m: HashMap::new() };
    let creates: Vec<Create> = q("SELECT any_value(fee_payer), min(TRY_CAST(recv_ms AS BIGINT)) t, mint, any_value(CAST(mayhem AS VARCHAR)), any_value(CAST(non_sol_quote AS VARCHAR)), any_value(signers), any_value(\"user\"), any_value(creator), any_value(tx_index) FROM launches WHERE mint IS NOT NULL AND fee_payer IS NOT NULL GROUP BY mint HAVING t IS NOT NULL ORDER BY t, any_value(sig)")
        .into_iter()
        .filter_map(|r| {
            Some(Create { w: ids.id(&r[0]), t: num(&r[1])?, mint: r[2].clone(), mayhem: (r[3] == "true") as u8 as f64, nonsol: (r[4] == "true") as u8 as f64, signers: r[5].split(',').count() as f64, user_ne: (r[6] != r[0]) as u8 as f64, creator_ne: (r[7] != r[0]) as u8 as f64, tx_index: l1p(num(&r[8]).unwrap_or(0.0)) })
        })
        .collect();
    let mut edges: Vec<Edge> = q("SELECT DISTINCT p.\"from\", p.\"to\", TRY_CAST(p.recv_ms AS BIGINT), TRY_CAST(p.lamports AS DOUBLE), l.ct FROM funding_pos_v2 p JOIN (SELECT sig, min(TRY_CAST(recv_ms AS BIGINT)) ct FROM launches GROUP BY sig) l ON l.sig = p.create_sig")
        .into_iter()
        .filter_map(|r| {
            let tf: u64 = num(&r[2])?;
            Some(Edge { f: ids.id(&r[0]), to: ids.id(&r[1]), tf, vis: num::<u64>(&r[4])?.max(tf), sol: num::<f64>(&r[3])? / 1e9 })
        })
        .collect();
    edges.sort_by_key(|e| (e.vis, e.tf, e.f, e.to));
    let outcomes = q("SELECT mint, TRY_CAST(create_ms AS BIGINT), TRY_CAST(liq_ath_x AS DOUBLE), TRY_CAST(dev_first_sell_s AS DOUBLE), class, CAST(drained AS VARCHAR), CAST(observed_window AS VARCHAR) FROM creator_coin_behavior")
        .into_iter()
        .filter_map(|r| Some((r[0].clone(), Outcome { create_ms: num(&r[1])?, ath: num(&r[2]), sell_s: num(&r[3]), rug: r[4] == "rug" || r[5] == "true", moon: r[4] == "moon", observed: r[6] == "true" })))
        .collect();
    let mut trades: HashMap<String, Vec<Trade>> = HashMap::new();
    for r in q("SELECT mint, TRY_CAST(recv_ms AS BIGINT) t, \"user\", CAST(is_buy AS VARCHAR), TRY_CAST(quote_amount AS DOUBLE), TRY_CAST(price_num AS DOUBLE) / NULLIF(TRY_CAST(price_den AS DOUBLE), 0) FROM trades WHERE mint IS NOT NULL ORDER BY t, sig") {
        let Some(t) = num(&r[1]) else { continue };
        let user = ids.id(&r[2]);
        trades.entry(r[0].clone()).or_default().push(Trade { t, user, buy: r[3] == "true", sol: num::<f64>(&r[4]).unwrap_or(0.0) / 1e9, price: num(&r[5]).unwrap_or(0.0) });
    }
    Data { creates, edges, outcomes, trades, ids }
}

// ---------------------------------------------------------------- as-of state
#[derive(Default, Clone)]
struct Wallet { hist: DevHist, times: Vec<u64>, mints: Vec<String> }

#[derive(Default, Clone, Copy)]
struct Node { pr: f64, eig: f64, btw: f64, clu: f64, com: usize }

#[derive(Default)]
struct State {
    wallets: HashMap<u32, Wallet>,
    inc: HashMap<u32, Vec<(u32, u64, u64, f64)>>,
    out: HashMap<u32, Vec<(u32, u64, u64, f64)>>,
    recips: HashMap<u32, HashSet<u32>>,
    funders: HashMap<u32, HashSet<u32>>,
    recent: VecDeque<(u64, u32)>,
    co: HashMap<u32, HashMap<u32, u32>>,
    snap: HashMap<u32, Node>,
    members: HashMap<usize, Vec<u32>>,
    next_snap: u64,
}

impl State {
    fn add_edge(&mut self, e: &Edge) {
        self.inc.entry(e.to).or_default().push((e.f, e.tf, e.vis, e.sol));
        self.out.entry(e.f).or_default().push((e.to, e.tf, e.vis, e.sol));
        self.recips.entry(e.f).or_default().insert(e.to);
        self.funders.entry(e.to).or_default().insert(e.f);
    }
    fn add_create(&mut self, c: &Create) {
        while self.recent.front().is_some_and(|x| x.0 + 2000 < c.t) {
            self.recent.pop_front();
        }
        let near: HashSet<u32> = self.recent.iter().filter(|x| x.1 != c.w).map(|x| x.1).collect();
        for u in near {
            *self.co.entry(c.w).or_default().entry(u).or_default() += 1;
            *self.co.entry(u).or_default().entry(c.w).or_default() += 1;
        }
        self.recent.push_back((c.t, c.w));
        let w = self.wallets.entry(c.w).or_default();
        w.hist.push(c.t);
        w.times.push(c.t);
        w.mints.push(c.mint.clone());
    }
    fn last_create(&self, w: u32) -> Option<u64> {
        self.wallets.get(&w).and_then(|x| x.times.last().copied())
    }

    /// PageRank, eigenvector, sampled betweenness, clustering, one-level Louvain on the visible funding graph
    fn snapshot(&mut self) {
        let mut name: Vec<u32> = self.recips.keys().chain(self.funders.keys()).copied().collect::<HashSet<_>>().into_iter().collect();
        name.sort_unstable();
        let idx: HashMap<u32, usize> = name.iter().enumerate().map(|(i, &w)| (w, i)).collect();
        let n = name.len();
        self.snap.clear();
        self.members.clear();
        if n == 0 {
            return;
        }
        let mut dir = vec![Vec::new(); n];
        let mut und = vec![Vec::new(); n];
        for (f, rs) in &self.recips {
            for r in rs {
                let (a, b) = (idx[f], idx[r]);
                if a != b {
                    dir[a].push(b);
                    und[a].push(b);
                    und[b].push(a);
                }
            }
        }
        for v in und.iter_mut().chain(dir.iter_mut()) {
            v.sort_unstable();
            v.dedup();
        }
        let mut pr = vec![1.0 / n as f64; n];
        for _ in 0..30 {
            let dangling: f64 = (0..n).filter(|&i| dir[i].is_empty()).map(|i| pr[i]).sum();
            let mut nx = vec![0.15 / n as f64 + 0.85 * dangling / n as f64; n];
            for i in 0..n {
                for &j in &dir[i] {
                    nx[j] += 0.85 * pr[i] / dir[i].len() as f64;
                }
            }
            pr = nx;
        }
        let mut eig = vec![1.0; n];
        for _ in 0..40 {
            let nx: Vec<f64> = (0..n).map(|i| eig[i] + und[i].iter().map(|&j| eig[j]).sum::<f64>()).collect();
            let m = nx.iter().copied().fold(0.0, f64::max);
            eig = nx.iter().map(|v| v / m).collect();
        }
        let mut btw = vec![0.0; n];
        let mut rng = Rng(7);
        for _ in 0..200.min(n) {
            let s = rng.below(n);
            let (mut order, mut sigma, mut dist, mut delta) = (vec![s], vec![0.0; n], vec![usize::MAX; n], vec![0.0; n]);
            sigma[s] = 1.0;
            dist[s] = 0;
            let mut head = 0;
            while head < order.len() {
                let v = order[head];
                head += 1;
                for &u in &und[v] {
                    if dist[u] == usize::MAX {
                        dist[u] = dist[v] + 1;
                        order.push(u);
                    }
                    if dist[u] == dist[v] + 1 {
                        sigma[u] += sigma[v];
                    }
                }
            }
            for &v in order.iter().rev() {
                for &u in &und[v] {
                    if dist[u] == dist[v] + 1 {
                        delta[v] += sigma[v] / sigma[u] * (1.0 + delta[u]);
                    }
                }
                if v != s {
                    btw[v] += delta[v];
                }
            }
        }
        let clu: Vec<f64> = (0..n)
            .map(|i| {
                let nb = &und[i];
                if nb.len() < 2 || nb.len() > 100 {
                    return 0.0;
                }
                let mut links = 0.0;
                for a in 0..nb.len() {
                    for b in a + 1..nb.len() {
                        links += und[nb[a]].binary_search(&nb[b]).is_ok() as u8 as f64;
                    }
                }
                2.0 * links / (nb.len() * (nb.len() - 1)) as f64
            })
            .collect();
        let m2: f64 = und.iter().map(|v| v.len() as f64).sum::<f64>().max(1.0);
        let mut com: Vec<usize> = (0..n).collect();
        let mut tot: Vec<f64> = und.iter().map(|v| v.len() as f64).collect();
        for _ in 0..10 {
            let mut moved = false;
            for i in 0..n {
                let ki = und[i].len() as f64;
                let mut links: BTreeMap<usize, f64> = BTreeMap::new();
                for &j in &und[i] {
                    *links.entry(com[j]).or_default() += 1.0;
                }
                tot[com[i]] -= ki;
                let mut best = (links.get(&com[i]).copied().unwrap_or(0.0) - ki * tot[com[i]] / m2, com[i]);
                for (&c, &l) in &links {
                    let g = l - ki * tot[c] / m2;
                    if g > best.0 + 1e-12 {
                        best = (g, c);
                    }
                }
                tot[best.1] += ki;
                moved |= best.1 != com[i];
                com[i] = best.1;
            }
            if !moved {
                break;
            }
        }
        for i in 0..n {
            self.snap.insert(name[i], Node { pr: pr[i] * n as f64, eig: eig[i], btw: btw[i], clu: clu[i], com: com[i] });
            self.members.entry(com[i]).or_default().push(name[i]);
        }
    }

    /// blocks that describe wallet `w` at time t (names in WALLET_GROUPS, same order)
    fn wallet_blocks(&self, d: &Data, w: u32, t: u64) -> Vec<Vec<f64>> {
        let empty = Wallet::default();
        let wl = self.wallets.get(&w).unwrap_or(&empty);
        let base = wl.hist.feats().to_vec();
        let gaps: Vec<f64> = wl.times.windows(2).map(|x| (x[1] - x[0]) as f64 / 1000.0).collect();
        let k = wl.times.len() as f64;
        // Poisson / dispersion
        let age_h = wl.times.first().map_or(0.0, |&f| (t.saturating_sub(f)) as f64 / H_MS as f64);
        let lambda = if k >= 2.0 { (k - 1.0) / age_h.max(1.0 / 60.0) } else { 0.0 };
        let mean = gaps.iter().sum::<f64>() / gaps.len().max(1) as f64;
        let var = gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len().max(1) as f64;
        let last_h = wl.times.iter().rev().take_while(|&&x| x + H_MS > t).count() as f64;
        let poisson = vec![l1p(lambda), 1.0 - (-lambda).exp(), l1p(var / (mean * mean).max(1.0)), l1p(last_h)];
        // CUSUM on log gaps against the wallet's own earlier baseline
        let lg: Vec<f64> = gaps.iter().map(|g| g.max(0.1).ln()).collect();
        let (mut up, mut down, mut sum, mut sq) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for (i, &x) in lg.iter().enumerate() {
            if i >= 3 {
                let mu = sum / i as f64;
                let sd = (sq / i as f64 - mu * mu).max(0.0).sqrt().max(0.3);
                up = (up + (mu - x) / sd - 0.5).clamp(0.0, 20.0);
                down = (down + (x - mu) / sd - 0.5).clamp(0.0, 20.0);
            }
            sum += x;
            sq += x * x;
        }
        let cusum = vec![up, down, (up > 2.0) as u8 as f64];
        // robust z-score of the last gap
        let z = if lg.len() >= 4 {
            let mut s = lg.clone();
            s.sort_by(|a, b| a.total_cmp(b));
            let med = s[s.len() / 2];
            let mut dev: Vec<f64> = s.iter().map(|v| (v - med).abs()).collect();
            dev.sort_by(|a, b| a.total_cmp(b));
            ((lg[lg.len() - 1] - med) / (1.4826 * dev[dev.len() / 2] + 0.1)).clamp(-20.0, 20.0)
        } else {
            0.0
        };
        let zscore = vec![z, z.abs()];
        // funding of this wallet (spec 4.3)
        let none = Vec::new();
        let inc = self.inc.get(&w).unwrap_or(&none);
        let funders = self.funders.get(&w);
        let nf = funders.map_or(0, HashSet::len) as f64;
        let last = inc.iter().max_by_key(|x| x.1);
        let funding = vec![
            l1p(inc.len() as f64),
            l1p(nf),
            last.map_or(0.0, |x| l1p(x.3)),
            last.map_or(0.0, |x| l1p((x.2 - x.1) as f64 / 1000.0)),
            last.map_or(14.0, |x| l1p(t.saturating_sub(x.1) as f64 / 1000.0)),
            last.map_or(0.0, |x| l1p(self.recips.get(&x.0).map_or(0, HashSet::len) as f64)),
            last.map_or(0.0, |x| (inc.iter().filter(|y| (y.3 - x.3).abs() < 1e-4).count() > 1) as u8 as f64),
        ];
        let degree = vec![l1p(nf), l1p(inc.iter().map(|x| x.3).sum()), l1p(self.recips.get(&w).map_or(0, HashSet::len) as f64)];
        // shared funders: siblings, Jaccard, hypergeometric
        let mut sib: Vec<u32> = funders.map_or(Vec::new(), |fs| {
            fs.iter().filter_map(|f| self.recips.get(f)).filter(|r| r.len() <= HUB).flat_map(|r| r.iter().copied()).filter(|&s| s != w).collect()
        });
        sib.sort_unstable();
        sib.dedup();
        let total_f = self.recips.len() as f64;
        let (mut jac, mut hyp) = (0.0f64, 0.0f64);
        if let Some(fs) = funders {
            for s in sib.iter().take(200) {
                let Some(g) = self.funders.get(s) else { continue };
                let inter = fs.intersection(g).count() as f64;
                if inter > 0.0 {
                    jac = jac.max(inter / (fs.len() as f64 + g.len() as f64 - inter));
                    hyp = hyp.max(-hyper_tail(total_f, fs.len() as f64, g.len() as f64, inter).max(1e-300).log10());
                }
            }
        }
        let recent = |ws: &mut dyn Iterator<Item = u32>, win: u64| ws.filter(|&s| self.last_create(s).is_some_and(|x| x + win > t)).count() as f64;
        let jaccard = vec![l1p(sib.len() as f64), jac, l1p(recent(&mut sib.iter().copied(), H_MS))];
        let hyper = vec![hyp];
        let nd = self.snap.get(&w).copied().unwrap_or_default();
        let known = self.snap.contains_key(&w);
        let community = if known { self.members.get(&nd.com).map_or(0, Vec::len) as f64 } else { 0.0 };
        let community_recent = if known { self.members.get(&nd.com).map_or(0.0, |m| recent(&mut m.iter().copied().filter(|&s| s != w), H_MS)) } else { 0.0 };
        // lock-step partners (cross-correlation of create times)
        let partners: Vec<(u32, u32)> = self.co.get(&w).map_or(Vec::new(), |m| m.iter().filter(|x| *x.1 >= 2).map(|x| (*x.0, *x.1)).collect());
        let maxco = partners.iter().map(|x| x.1).max().unwrap_or(0) as f64;
        let xcorr = vec![l1p(partners.len() as f64), (maxco / k.max(1.0)).min(1.0), l1p(recent(&mut partners.iter().map(|x| x.0), 600_000))];
        // creator performance and dev behaviour on earlier coins
        let (mut n, mut moon, mut rug, mut aths, mut sells) = (0.0, 0.0, 0.0, Vec::new(), Vec::new());
        for m in wl.mints.iter().rev().take(50) {
            let Some(o) = d.outcomes.get(m) else { continue };
            if let Some(s) = o.sell_s {
                if o.create_ms + (s * 1000.0) as u64 <= t {
                    sells.push(s);
                }
            }
            if o.observed && o.create_ms + 7_200_000 <= t {
                n += 1.0;
                moon += o.moon as u8 as f64;
                rug += o.rug as u8 as f64;
                aths.push(o.ath.unwrap_or(0.0));
            }
        }
        aths.sort_by(|a, b| a.total_cmp(b));
        sells.sort_by(|a, b| a.total_cmp(b));
        let perf = vec![l1p(n), (moon + 0.5) / (n + 5.0), (rug + 1.0) / (n + 2.0), l1p(aths.get(aths.len() / 2).copied().unwrap_or(0.0))];
        let dev = vec![
            l1p(sells.len() as f64),
            sells.get(sells.len() / 2).map_or(10.0, |&s| l1p(s)),
            sells.first().map_or(10.0, |&s| l1p(s)),
            (sells.iter().filter(|&&s| s <= 10.0).count() as f64 + 1.0) / (sells.len() as f64 + 2.0),
        ];
        // demand on the wallet's previous coin (trades before t)
        let prev = wl.mints.len().checked_sub(1).map(|i| (&wl.mints[i], wl.times[i]));
        let market = match prev {
            None => vec![0.0; 10],
            Some((m, ct)) => {
                let tr: Vec<&Trade> = d.trades.get(m).map_or(Vec::new(), |v| v.iter().filter(|x| x.t < t).collect());
                let buys = tr.iter().filter(|x| x.buy).count() as f64;
                let buyers = tr.iter().filter(|x| x.buy && x.user != w).map(|x| x.user).collect::<HashSet<_>>().len() as f64;
                let bsol: f64 = tr.iter().filter(|x| x.buy && x.user != w).map(|x| x.sol).sum();
                let ssol: f64 = tr.iter().filter(|x| !x.buy).map(|x| x.sol).sum();
                let net = bsol - ssol;
                let px: Vec<f64> = tr.iter().map(|x| x.price).filter(|&p| p > 0.0).collect();
                let first = px.first().copied().unwrap_or(0.0);
                let last_px = px.last().copied().unwrap_or(0.0);
                let peak = px.iter().copied().fold(0.0, f64::max);
                let ratio = |a: f64, b: f64| if a > 0.0 && b > 0.0 { (a / b).ln().clamp(-10.0, 10.0) } else { 0.0 };
                vec![
                    l1p(t.saturating_sub(ct) as f64 / 1000.0),
                    l1p(buys),
                    l1p(tr.len() as f64 - buys),
                    l1p(buyers),
                    l1p(bsol),
                    net.signum() * l1p(net.abs()),
                    tr.last().map_or(14.0, |x| l1p((t - x.t) as f64 / 1000.0)),
                    tr.iter().any(|x| !x.buy && x.user == w) as u8 as f64,
                    ratio(last_px, first),
                    ratio(last_px, peak),
                ]
            }
        };
        vec![
            base, poisson, cusum, zscore, funding, degree, jaccard, hyper,
            vec![nd.pr], vec![nd.eig], vec![l1p(nd.btw)], vec![nd.clu], vec![l1p(community), l1p(community_recent)],
            xcorr, perf, dev, market,
        ]
    }
}

const WALLET_GROUPS: [&str; 17] = [
    "riwayat create (dasar)", "Poisson", "CUSUM / change-point", "Z-score robust", "pola funding (Algoritma 1)", "Degree / weighted degree", "Jaccard / shared funder", "Hypergeometric",
    "PageRank", "Eigenvector centrality", "Betweenness centrality", "Clustering coefficient", "Louvain (komunitas)",
    "Cross-correlation", "performa creator", "perilaku DEV", "pasar coin sebelumnya",
];

fn hyper_tail(nn: f64, k: f64, n: f64, x: f64) -> f64 {
    let lg = |v: f64| -> f64 { (1..=v.round() as u64).map(|i| (i as f64).ln()).sum() };
    let choose = |a: f64, b: f64| if b < 0.0 || b > a { f64::NEG_INFINITY } else { lg(a) - lg(b) - lg(a - b) };
    let mut p = 0.0;
    let mut i = x;
    while i <= k.min(n) {
        p += (choose(k, i) + choose(nn - k, n - i) - choose(nn, n)).exp();
        i += 1.0;
    }
    p.min(1.0)
}

// ---------------------------------------------------------------- unsupervised / train-only blocks
struct Fitted { mu: Vec<f64>, sd: Vec<f64>, inv: Vec<Vec<f64>>, pos: Vec<f64>, neg: Vec<f64>, forest: Vec<Tree> }
enum Tree { Leaf(usize), Split(usize, f64, Box<Tree>, Box<Tree>) }

fn c_of(n: usize) -> f64 {
    if n <= 1 { 0.0 } else { 2.0 * ((n as f64 - 1.0).ln() + 0.5772) - 2.0 * (n as f64 - 1.0) / n as f64 }
}
fn grow(x: &[&[f64]], idx: Vec<usize>, depth: usize, r: &mut Rng) -> Tree {
    if depth >= 8 || idx.len() <= 1 {
        return Tree::Leaf(idx.len());
    }
    let d = x[0].len();
    for _ in 0..d {
        let f = r.below(d);
        let (lo, hi) = idx.iter().fold((f64::MAX, f64::MIN), |a, &i| (a.0.min(x[i][f]), a.1.max(x[i][f])));
        if hi > lo {
            let s = lo + r.unit() * (hi - lo);
            let (a, b): (Vec<usize>, Vec<usize>) = idx.into_iter().partition(|&i| x[i][f] <= s);
            return Tree::Split(f, s, Box::new(grow(x, a, depth + 1, r)), Box::new(grow(x, b, depth + 1, r)));
        }
    }
    Tree::Leaf(idx.len())
}
fn path(t: &Tree, x: &[f64], d: f64) -> f64 {
    match t {
        Tree::Leaf(n) => d + c_of(*n),
        Tree::Split(f, s, a, b) => path(if x[*f] <= *s { a } else { b }, x, d + 1.0),
    }
}

impl Fitted {
    fn fit(x: &[&[f64]], y: &[bool]) -> Fitted {
        let (n, d) = (x.len() as f64, x[0].len());
        let mu: Vec<f64> = (0..d).map(|j| x.iter().map(|r| r[j]).sum::<f64>() / n).collect();
        let sd: Vec<f64> = (0..d).map(|j| (x.iter().map(|r| (r[j] - mu[j]).powi(2)).sum::<f64>() / n).sqrt().max(1e-6)).collect();
        let z: Vec<Vec<f64>> = x.iter().map(|r| (0..d).map(|j| (r[j] - mu[j]) / sd[j]).collect()).collect();
        let mut a = vec![vec![0.0; 2 * d]; d];
        for i in 0..d {
            for j in 0..d {
                a[i][j] = z.iter().map(|r| r[i] * r[j]).sum::<f64>() / n + if i == j { 0.05 } else { 0.0 };
            }
            a[i][d + i] = 1.0;
        }
        for c in 0..d {
            let p = a[c][c];
            for j in 0..2 * d {
                a[c][j] /= p;
            }
            for r in 0..d {
                if r != c {
                    let f = a[r][c];
                    for j in 0..2 * d {
                        a[r][j] -= f * a[c][j];
                    }
                }
            }
        }
        let inv = a.iter().map(|r| r[d..].to_vec()).collect();
        let centroid = |cls: bool| -> Vec<f64> {
            let m: Vec<&Vec<f64>> = z.iter().zip(y).filter(|v| *v.1 == cls).map(|v| v.0).collect();
            (0..d).map(|j| m.iter().map(|r| r[j]).sum::<f64>() / m.len().max(1) as f64).collect()
        };
        let (pos, neg) = (centroid(true), centroid(false));
        let mut r = Rng(99);
        let forest = (0..100)
            .map(|_| {
                let idx: Vec<usize> = (0..256).map(|_| r.below(x.len())).collect();
                grow(x, idx, 0, &mut r)
            })
            .collect();
        Fitted { mu, sd, inv, pos, neg, forest }
    }
    /// [cosine], [mahalanobis], [isolation forest]
    fn blocks(&self, x: &[f64]) -> [Vec<f64>; 3] {
        let d = x.len();
        let z: Vec<f64> = (0..d).map(|j| ((x[j] - self.mu[j]) / self.sd[j]).clamp(-30.0, 30.0)).collect();
        let cos = |c: &[f64]| {
            let dot: f64 = z.iter().zip(c).map(|(a, b)| a * b).sum();
            let n = z.iter().map(|a| a * a).sum::<f64>().sqrt() * c.iter().map(|a| a * a).sum::<f64>().sqrt();
            dot / n.max(1e-9)
        };
        let m2: f64 = (0..d).map(|i| z[i] * (0..d).map(|j| self.inv[i][j] * z[j]).sum::<f64>()).sum();
        let h = self.forest.iter().map(|t| path(t, x, 0.0)).sum::<f64>() / self.forest.len() as f64;
        [vec![cos(&self.pos) - cos(&self.neg)], vec![l1p(m2)], vec![2f64.powf(-h / c_of(256))]]
    }
}

// ---------------------------------------------------------------- tasks, models, metrics
struct Set { name: &'static str, groups: Vec<&'static str>, blocks: Vec<Vec<Vec<f64>>>, y: Vec<bool>, train_ok: Vec<bool>, test_ok: Vec<bool>, who: Vec<u32>, w: Vec<f64>, t: Vec<u64>, hz: u64, fit_end: usize, train_end: usize, shift: f64 }

impl Set {
    fn x(&self, i: usize, g: &[usize]) -> Vec<f64> {
        let mut v = self.blocks[i][0].clone();
        for &k in g {
            v.extend_from_slice(&self.blocks[i][k]);
        }
        v
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind { Logistic, Tree(usize, usize) }

/// predictions for `eval` after fitting on `train`; `shift` = log of the negative weight (unweighted tree fit)
fn predict(s: &Set, kind: Kind, g: &[usize], train: &[usize], eval: &[usize], labels: Option<&[bool]>) -> Vec<f64> {
    let x: Vec<Vec<f64>> = train.iter().map(|&i| s.x(i, g)).collect();
    let y: Vec<bool> = match labels { Some(l) => l.to_vec(), None => train.iter().map(|&i| s.y[i]).collect() };
    match kind {
        Kind::Logistic => {
            let m = Logit::fit(&x, &y, &vec![1.0; x.len()], 1200);
            eval.iter().map(|&i| shift(m.p(&s.x(i, g)), s.shift)).collect()
        }
        Kind::Tree(depth, rounds) => {
            let m = Gbdt::fit(&x, &y, &vec![1.0; x.len()], &Params { rounds, depth, lr: 0.08, min_leaf_hess: 3.0, lambda: 1.0, n_thresholds: 24 });
            eval.iter().map(|&i| shift(m.predict(&s.x(i, g)), s.shift)).collect()
        }
    }
}
fn shift(p: f64, sh: f64) -> f64 {
    if sh == 0.0 { return p; }
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    1.0 / (1.0 + (-((p / (1.0 - p)).ln() - sh)).exp())
}
fn loss(p: f64, y: bool) -> f64 {
    -(if y { p } else { 1.0 - p }).clamp(1e-9, 1.0).ln()
}
fn logloss(s: &Set, idx: &[usize], p: &[f64]) -> f64 {
    let w: f64 = idx.iter().map(|&i| s.w[i]).sum();
    idx.iter().zip(p).map(|(&i, &p)| s.w[i] * loss(p, s.y[i])).sum::<f64>() / w
}
/// (AUC, average precision), weighted
fn ranks(s: &Set, idx: &[usize], p: &[f64]) -> (f64, f64) {
    let mut o: Vec<usize> = (0..p.len()).collect();
    o.sort_by(|&a, &b| p[b].total_cmp(&p[a]));
    let (mut tp, mut fp, mut auc, mut ap) = (0.0, 0.0, 0.0, 0.0);
    let mut i = 0;
    while i < o.len() {
        let (mut dt, mut df, v) = (0.0, 0.0, p[o[i]]);
        while i < o.len() && p[o[i]] == v {
            let r = idx[o[i]];
            if s.y[r] { dt += s.w[r] } else { df += s.w[r] }
            i += 1;
        }
        auc += df * (tp + dt / 2.0);
        tp += dt;
        fp += df;
        ap += dt * tp / (tp + fp);
    }
    (auc / (tp * fp).max(1e-12), ap / tp.max(1e-12))
}
/// 95 % interval of (log-loss new - old), resampling whole wallets
fn ci(s: &Set, idx: &[usize], new: &[f64], old: &[f64]) -> (f64, f64) {
    let mut per: BTreeMap<u32, (f64, f64)> = BTreeMap::new();
    for (k, &i) in idx.iter().enumerate() {
        let e = per.entry(s.who[i]).or_default();
        e.0 += s.w[i] * (loss(new[k], s.y[i]) - loss(old[k], s.y[i]));
        e.1 += s.w[i];
    }
    let v: Vec<(f64, f64)> = per.into_values().collect();
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    let mut d: Vec<f64> = (0..4000)
        .map(|_| {
            let (mut a, mut b) = (0.0, 0.0);
            for _ in 0..v.len() {
                let e = v[r.below(v.len())];
                a += e.0;
                b += e.1;
            }
            a / b.max(1e-12)
        })
        .collect();
    d.sort_by(|a, b| a.total_cmp(b));
    // owner 12 Dec (SOP): many groups are tested on the same rows: Bonferroni over them (Dunn 1961)
    let k = s.groups.len().max(1) + 3;
    let e = ((d.len() as f64 * 0.025 / k as f64) as usize).min(d.len() / 2);
    (d[e], d[d.len() - 1 - e])
}
/// isotonic regression (pool adjacent violators) fitted on (p, y, w), applied to q
fn isotonic(p: &[f64], y: &[bool], w: &[f64], q: &[f64]) -> Vec<f64> {
    let mut o: Vec<usize> = (0..p.len()).collect();
    o.sort_by(|&a, &b| p[a].total_cmp(&p[b]));
    let mut b: Vec<(f64, f64, f64)> = Vec::new(); // (upper p, sum wy, sum w)
    for i in o {
        b.push((p[i], w[i] * y[i] as u8 as f64, w[i]));
        while b.len() > 1 && b[b.len() - 2].1 / b[b.len() - 2].2 >= b[b.len() - 1].1 / b[b.len() - 1].2 {
            let l = b.pop().expect("block");
            let k = b.last_mut().expect("block");
            *k = (l.0, k.1 + l.1, k.2 + l.2);
        }
    }
    q.iter().map(|&v| {
        let k = b.partition_point(|x| x.0 < v).min(b.len() - 1);
        (b[k].1 / b[k].2).clamp(1e-4, 1.0 - 1e-4)
    }).collect()
}

/// the same comparison on three consecutive later blocks: a real gain should show in all of them
fn walk(s: &Set, kind: Kind, winners: &[usize], r: &mut String) {
    if winners.is_empty() {
        r.push_str("\nNo group wins on its own, so nothing is retested.\n");
        return;
    }
    let n = s.y.len();
    let _ = writeln!(r, "\n### Retest of winners on 3 time slices (log-loss change vs base; negative = better)\n\n| group | slice 1 | slice 2 | slice 3 | wins in |\n|---|--:|--:|--:|--:|");
    let mut sets: Vec<(String, Vec<usize>)> = winners.iter().map(|&k| (s.groups[k].to_string(), vec![k])).collect();
    if winners.len() > 1 {
        sets.push(("ALL winners combined".to_string(), winners.to_vec()));
    }
    let folds: Vec<(Vec<usize>, Vec<usize>)> = [0.40, 0.55, 0.70].iter().map(|&f| {
        let a = (n as f64 * f) as usize;
        let b = if f > 0.6 { n } else { (n as f64 * (f + 0.15)) as usize };
        let train = (0..a).filter(|&i| (s.train_ok[i] || s.test_ok[i]) && s.t[i] + s.hz <= s.t[a]).collect();
        let test = (a..b).filter(|&i| s.test_ok[i] || s.train_ok[i]).collect();
        (train, test)
    }).collect();
    let base: Vec<Vec<f64>> = folds.iter().map(|(tr, te)| predict(s, kind, &[], tr, te, None)).collect();
    for (name, g) in sets {
        let d: Vec<f64> = folds.iter().zip(&base).map(|((tr, te), b)| logloss(s, te, &predict(s, kind, &g, tr, te, None)) - logloss(s, te, b)).collect();
        let _ = writeln!(r, "| {name} | {:+.5} | {:+.5} | {:+.5} | {} of 3 |", d[0], d[1], d[2], d.iter().filter(|&&v| v < 0.0).count());
    }
}

// ---------------------------------------------------------------- one task
fn run(s: &Set, r: &mut String) {
    let n = s.y.len();
    let fit: Vec<usize> = (0..s.fit_end).filter(|&i| s.train_ok[i]).collect();
    let val: Vec<usize> = (s.fit_end..s.train_end).filter(|&i| s.train_ok[i]).collect();
    let train: Vec<usize> = (0..s.train_end).filter(|&i| s.train_ok[i]).collect();
    let test: Vec<usize> = (s.train_end..n).filter(|&i| s.test_ok[i]).collect();
    let pos = |v: &[usize]| v.iter().filter(|&&i| s.y[i]).count();
    let _ = writeln!(r, "\n## {}\n\nLatih {} ({} positif), validasi {} ({}), uji {} ({}).\n", s.name, fit.len(), pos(&fit), val.len(), pos(&val), test.len(), pos(&test));
    let kinds: &[Kind] = if s.shift == 0.0 { &[Kind::Logistic, Kind::Tree(2, 80)] } else { &[Kind::Tree(3, 150)] };
    let eval = |kind: Kind, g: &[usize]| -> (f64, Vec<f64>) {
        let v = logloss(s, &val, &predict(s, kind, g, &fit, &val, None));
        (v, predict(s, kind, g, &train, &test, None))
    };
    let mut winners: Vec<(usize, Kind)> = Vec::new();
    let mut overall: Option<(f64, Kind, Vec<usize>, Vec<f64>)> = None;
    let mut base_ref: Option<Vec<f64>> = None;
    for &kind in kinds {
        let label = if kind == Kind::Logistic { "logistik" } else { "model pohon (GBDT)" };
        let (bv, bp) = eval(kind, &[]);
        base_ref.get_or_insert_with(|| bp.clone());
        let _ = writeln!(r, "### {label}: base + ONE group\n\n| group | validation log-loss | test log-loss | test AUC | test PR-AUC | test change vs base (95 %) |\n|---|--:|--:|--:|--:|---|");
        let (auc, ap) = ranks(s, &test, &bp);
        let _ = writeln!(r, "| {} | {bv:.5} | {:.5} | {auc:.3} | {ap:.3} | - |", s.groups[0], logloss(s, &test, &bp));
        let singles: Vec<(f64, Vec<f64>)> = std::thread::scope(|sc| {
            let h: Vec<_> = (1..s.groups.len()).map(|k| { let eval = &eval; sc.spawn(move || eval(kind, &[k])) }).collect();
            h.into_iter().map(|h| h.join().expect("thread")).collect()
        });
        for (k, (v, p)) in singles.iter().enumerate() {
            let (auc, ap) = ranks(s, &test, p);
            let (lo, hi) = ci(s, &test, p, &bp);
            if hi < 0.0 {
                winners.push((k + 1, kind));
            }
            let mark = if hi < 0.0 { " **menang**" } else if lo > 0.0 { " merusak" } else { "" };
            let _ = writeln!(r, "| {} | {v:.5} | {:.5} | {auc:.3} | {ap:.3} | [{lo:+.5}, {hi:+.5}]{mark} |", s.groups[k + 1], logloss(s, &test, p));
        }
        // forward selection on VALIDATION only
        let (mut chosen, mut best): (Vec<usize>, f64) = (Vec::new(), bv);
        loop {
            let cand: Vec<usize> = (1..s.groups.len()).filter(|k| !chosen.contains(k)).collect();
            let got: Vec<(f64, usize)> = std::thread::scope(|sc| {
                let h: Vec<_> = cand.iter().map(|&k| {
                    let (chosen, fit, val) = (&chosen, &fit, &val);
                    sc.spawn(move || { let mut g = chosen.clone(); g.push(k); (logloss(s, val, &predict(s, kind, &g, fit, val, None)), k) })
                }).collect();
                h.into_iter().map(|h| h.join().expect("thread")).collect()
            });
            let Some(&(v, k)) = got.iter().min_by(|a, b| a.0.total_cmp(&b.0)) else { break };
            if v > best * 0.995 || chosen.len() >= 8 {
                break;
            }
            best = v;
            chosen.push(k);
        }
        let chosen_p = if chosen.is_empty() { bp.clone() } else { predict(s, kind, &chosen, &train, &test, None) };
        let names: Vec<&str> = chosen.iter().map(|&k| s.groups[k]).collect();
        let (lo, hi) = ci(s, &test, &chosen_p, &bp);
        let (auc, ap) = ranks(s, &test, &chosen_p);
        let _ = writeln!(r, "\nChosen on validation: **{}** → test log-loss {:.5}, AUC {auc:.3}, PR-AUC {ap:.3}, change vs base [{lo:+.5}, {hi:+.5}]\n", if names.is_empty() { "no addition".to_string() } else { names.join(" + ") }, logloss(s, &test, &chosen_p));
        if overall.as_ref().is_none_or(|o| best < o.0) {
            overall = Some((best, kind, chosen, chosen_p));
        }
    }
    let (_, kind, g, p) = overall.expect("model");
    let mut won: Vec<usize> = winners.iter().filter(|w| w.1 == kinds[0]).map(|w| w.0).collect();
    won.dedup();
    walk(s, kinds[0], &won, r);
    let base = base_ref.expect("base");
    // calibration and ensemble on top of the winner
    let pv = predict(s, kind, &g, &fit, &val, None);
    let yv: Vec<bool> = val.iter().map(|&i| s.y[i]).collect();
    let wv: Vec<f64> = val.iter().map(|&i| s.w[i]).collect();
    let cal = isotonic(&pv, &yv, &wv, &p);
    let _ = writeln!(r, "### After the winners\n\n| addition | test log-loss | test AUC | change vs winners (95 %) |\n|---|--:|--:|---|");
    let mut extra = vec![("isotonic calibration (from validation)", cal)];
    if s.shift == 0.0 {
        let other = match kind { Kind::Logistic => Kind::Tree(2, 80), Kind::Tree(..) => Kind::Logistic };
        let o = predict(s, other, &g, &train, &test, None);
        extra.push(("gabungan logistik + GBDT", p.iter().zip(&o).map(|(a, b)| (a + b) / 2.0).collect()));
    }
    for (name, e) in &extra {
        let (lo, hi) = ci(s, &test, e, &p);
        let _ = writeln!(r, "| {name} | {:.5} | {:.3} | [{lo:+.5}, {hi:+.5}] |", logloss(s, &test, e), ranks(s, &test, e).0);
    }
    // leak check: shuffled training labels must give AUC near 0.5
    let mut sh: Vec<bool> = train.iter().map(|&i| s.y[i]).collect();
    let mut rng = Rng(12345);
    let mut aucs = Vec::new();
    for _ in 0..5 {
        for i in (1..sh.len()).rev() {
            sh.swap(i, rng.below(i + 1));
        }
        aucs.push((ranks(s, &test, &predict(s, kind, &g, &train, &test, Some(&sh))).0 * 1000.0).round() / 1000.0);
    }
    let mean = aucs.iter().sum::<f64>() / aucs.len() as f64;
    let (lo, hi) = ci(s, &test, &p, &base);
    let _ = writeln!(r, "\n**Leak check** (training labels shuffled 5 times): mean test AUC {mean:.3} (should be about 0.5): {aucs:?}\n");
    let (auc, ap) = ranks(s, &test, &p);
    let (bauc, bap) = ranks(s, &test, &base);
    let _ = writeln!(r, "**FINAL RESULT**: base log-loss {:.5}, AUC {bauc:.3}, PR-AUC {bap:.3} -> best {:.5}, AUC {auc:.3}, PR-AUC {ap:.3}; change [{lo:+.5}, {hi:+.5}]", logloss(s, &test, &base), logloss(s, &test, &p));
}

// ---------------------------------------------------------------- build the three tasks
fn main() {
    let d = load();
    let times: Vec<u64> = d.creates.iter().map(|c| c.t).collect();
    let gaps = intel::dataset::capture_gaps_ms(times.clone());
    let end = *times.last().expect("no creates");
    // owner 11 Dec: no time limit on "will B create" (label = created at any time up to the end of the data)
    let ds = intel::dataset::pcreate_from_duckdb(end + 1, u64::MAX, 100.0).expect("pcreate");
    let xf = load_xfer();
    let xf_from = xf.out.values().flat_map(|v| v.first().map(|e| e.0)).min().unwrap_or(0);
    let covered = ds.rows.iter().filter(|r| r.t > xf_from).count();
    eprintln!("xfer_index: {} senders; p_create rows after its start: {covered} of {}", xf.out.len(), ds.rows.len());
    eprintln!("data: {} creates, {} funding edges, {} p_create rows", d.creates.len(), d.edges.len(), ds.rows.len());

    let mut st = State::default();
    let (mut ci_, mut ei, mut pi) = (0usize, 0usize, 0usize);
    let advance = |st: &mut State, t: u64, ei: &mut usize| {
        while *ei < d.edges.len() && d.edges[*ei].vis <= t {
            st.add_edge(&d.edges[*ei]);
            *ei += 1;
        }
        if t >= st.next_snap {
            st.snapshot();
            st.next_snap = t + SNAP_MS;
        }
    };
    // known creator: one sample per create, state includes this create
    let mut kb: Vec<Vec<Vec<f64>>> = Vec::new();
    // p_create: rows are time-ordered; state holds creates strictly before the funding
    let mut pb: Vec<Vec<Vec<f64>>> = Vec::new();
    let mut ids = Ids { m: d.ids.m.clone() };
    let mut pw = Vec::new();
    while ci_ < d.creates.len() || pi < ds.rows.len() {
        let tc = d.creates.get(ci_).map_or(u64::MAX, |c| c.t);
        let tp = ds.rows.get(pi).map_or(u64::MAX, |r| r.t);
        if tp <= tc {
            let row = &ds.rows[pi];
            advance(&mut st, row.t, &mut ei);
            let (f, b) = (ids.id(&row.funder), ids.id(&row.to));
            let none = Vec::new();
            let out = st.out.get(&f).unwrap_or(&none);
            let n = out.len() as f64;
            let span_h = out.iter().map(|x| x.1).min().map_or(0.0, |m| row.t.saturating_sub(m) as f64 / H_MS as f64);
            let rate = if n > 0.0 { n / span_h.max(0.25) } else { 0.0 };
            let med = |mut v: Vec<f64>| { v.sort_by(|a, b| a.total_cmp(b)); v.get(v.len() / 2).copied() };
            let delay = med(out.iter().map(|x| (x.2 - x.1) as f64 / 1000.0).collect());
            let amt = med(out.iter().map(|x| x.3).collect());
            let algo2 = vec![
                l1p(n),
                l1p(out.iter().filter(|x| x.1 + H_MS > row.t).count() as f64),
                out.iter().map(|x| x.1).max().map_or(14.0, |m| l1p(row.t.saturating_sub(m) as f64 / 1000.0)),
                delay.map_or(10.0, l1p),
                amt.map_or(0.0, |a| (row.x[0] - l1p(a)).abs()),
                1.0 - (-rate).exp(),
            ];
            let wb = st.wallet_blocks(&d, b, row.t);
            let wf = st.wallet_blocks(&d, f, row.t);
            // base = the 44 production features, then add-on groups
            let mut blocks = vec![row.x.clone(), algo2, wb[0].clone(), wf[0].clone()];
            for k in [1usize, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16] {
                // funding-graph groups describe the funder only: the recipient's incoming funding is the label
                blocks.push(if (5..=12).contains(&k) { wf[k].clone() } else { wf[k].iter().chain(wb[k].iter()).copied().collect() });
            }
            blocks.extend(research_blocks(&xf, &st, &ids, &row.funder, &row.to, row.t, row.sol));
            pb.push(blocks);
            pw.push(f);
            pi += 1;
        } else {
            let c = &d.creates[ci_];
            advance(&mut st, c.t, &mut ei);
            st.add_create(c);
            let mut b = st.wallet_blocks(&d, c.w, c.t);
            b.push(vec![c.mayhem, c.nonsol, c.signers, c.user_ne, c.creator_ne, c.tx_index]);
            kb.push(b);
            ci_ += 1;
        }
    }
    let with_funding = kb.iter().filter(|b| b[5][0] > 0.0).count();

    let mut r = String::from("# featlab: every method from the spec tested as extra features\n\nTime order: train on old data, choose on validation, test on the newest data. Lower log-loss is better. \"wins\" = the whole 95 % interval is below 0.\n");
    let _ = writeln!(r, "\nData: {} creates, {} wallets, {} creator funding links, {} p_create rows. Creates whose wallet has visible funding: {:.1} %.", d.creates.len(), d.creates.iter().map(|c| c.w).collect::<HashSet<_>>().len(), d.edges.len(), ds.rows.len(), 100.0 * with_funding as f64 / kb.len() as f64);

    // cosine / Mahalanobis / isolation forest are fitted on the older fit slice only
    let add_fitted = |blocks: &mut Vec<Vec<Vec<f64>>>, groups: &mut Vec<&'static str>, y: &[bool], ok: &[bool], fit_end: usize| {
        let idx: Vec<usize> = (0..fit_end).filter(|&i| ok[i]).collect();
        let f = {
            let x: Vec<&[f64]> = idx.iter().map(|&i| blocks[i][0].as_slice()).collect();
            let yy: Vec<bool> = idx.iter().map(|&i| y[i]).collect();
            Fitted::fit(&x, &yy)
        };
        for b in blocks.iter_mut() {
            let e = f.blocks(&b[0]);
            b.extend(e);
        }
        groups.extend(["Cosine similarity", "Mahalanobis", "Isolation Forest"]);
    };
    // Bayes: beta posterior of "gap <= H" with the train base rate per history size as prior
    let add_bayes = |blocks: &mut Vec<Vec<Vec<f64>>>, groups: &mut Vec<&'static str>, w: &[u32], y: &[bool], ok: &[bool], fit_end: usize| {
        let mut seen: HashMap<u32, (u64, f64, f64)> = HashMap::new();
        let mut hist = Vec::with_capacity(w.len());
        for i in 0..w.len() {
            let e = seen.entry(w[i]).or_insert((0, 0.0, 0.0));
            if e.0 > 0 {
                e.1 += 1.0;
                e.2 += (d.creates[i].t - e.0 <= H_MS) as u8 as f64;
            }
            e.0 = d.creates[i].t;
            hist.push((intel::known::bucket(e.1 as u32 + 1), e.1, e.2));
        }
        let mut prior = [(1.0, 2.0); 5];
        for i in 0..fit_end {
            if ok[i] {
                let p = &mut prior[hist[i].0];
                p.0 += y[i] as u8 as f64;
                p.1 += 1.0;
            }
        }
        for (i, b) in blocks.iter_mut().enumerate() {
            let (k, n, s) = hist[i];
            let p0: f64 = prior[k].0 / prior[k].1;
            let (a, bb) = (s + 4.0 * p0, n - s + 4.0 * (1.0 - p0));
            let m = a / (a + bb);
            let sd = (a * bb / ((a + bb).powi(2) * (a + bb + 1.0))).sqrt();
            b.push(vec![m, (m / (1.0 - m).max(1e-6)).max(1e-6).ln(), m - 1.64 * sd]);
        }
        groups.push("Bayes (prior kohort)");
    };

    let n = d.creates.len();
    let who: Vec<u32> = d.creates.iter().map(|c| c.w).collect();
    // task A: create again within 60 min
    {
        let cut = n * 6 / 10;
        let fit_end = cut * 3 / 4;
        let label = |upto: usize, stop: u64| -> (Vec<bool>, Vec<bool>) {
            let mut next = vec![None; upto];
            let mut last: HashMap<u32, usize> = HashMap::new();
            for i in 0..upto {
                if let Some(j) = last.insert(who[i], i) {
                    next[j] = Some(times[i]);
                }
            }
            let (mut y, mut ok) = (vec![false; upto], vec![false; upto]);
            for i in 0..upto {
                match next[i] {
                    Some(x) if x <= stop && x - times[i] <= H_MS => (y[i], ok[i]) = (true, true),
                    _ => ok[i] = times[i] + H_MS <= stop && !gaps.iter().any(|&(a, b)| a < times[i] + H_MS && b > times[i]),
                }
            }
            (y, ok)
        };
        let (ty, tok) = label(cut, times[cut]);
        let (fy, fok) = label(n, end);
        let mut y = ty;
        y.extend_from_slice(&fy[cut..]);
        let mut train_ok = tok;
        train_ok.resize(n, false);
        let mut groups: Vec<&'static str> = WALLET_GROUPS.to_vec();
        groups.push("data transaksi create");
        let mut blocks = kb.clone();
        add_fitted(&mut blocks, &mut groups, &y, &train_ok, fit_end);
        add_bayes(&mut blocks, &mut groups, &who, &y, &train_ok, fit_end);
        let set = Set { name: "A. Known creator: creates again within 60 minutes?", groups, blocks, y, train_ok, test_ok: fok, who: who.clone(), w: vec![1.0; n], t: times.clone(), hz: H_MS, fit_end, train_end: cut, shift: 0.0 };
        run(&set, &mut r);
        std::fs::write("reports/intel/ml/featlab.md", &r).expect("report");
        eprintln!("task A done");
    }
    // task C: does the new coin reach 2x with liquidity? (only coins watched for the whole window)
    {
        let idx: Vec<usize> = (0..n).filter(|&i| d.outcomes.get(&d.creates[i].mint).is_some_and(|o| o.observed)).collect();
        let m = idx.len();
        let cut = m * 6 / 10;
        let fit_end = cut * 3 / 4;
        let y: Vec<bool> = idx.iter().map(|&i| d.outcomes[&d.creates[i].mint].ath.is_some_and(|a| a >= 2.0)).collect();
        let t: Vec<u64> = idx.iter().map(|&i| times[i]).collect();
        let cut_t = t[cut];
        let mut train_ok: Vec<bool> = (0..m).map(|k| k < cut && t[k] + 7_200_000 <= cut_t).collect();
        // if the 2 h rule leaves too little, train on rows before the split (their windows overlap the test start)
        // the validation slice must not be empty either
        let strict = train_ok.iter().filter(|&&v| v).count() >= 150 && train_ok[fit_end..cut].iter().filter(|&&v| v).count() >= 100;
        if !strict {
            train_ok = (0..m).map(|k| k < cut).collect();
        }
        let mut groups: Vec<&'static str> = WALLET_GROUPS.to_vec();
        groups.push("data transaksi create");
        let mut blocks: Vec<Vec<Vec<f64>>> = idx.iter().map(|&i| kb[i].clone()).collect();
        add_fitted(&mut blocks, &mut groups, &y, &train_ok, fit_end);
        let ct: Vec<u64> = idx.iter().map(|&i| times[i]).collect();
        let set = Set { t: ct, hz: 7_200_000, name: "C. New coin: rises 2x? (this decides profit)", groups, blocks, y, train_ok, test_ok: vec![true; m], who: idx.iter().map(|&i| who[i]).collect(), w: vec![1.0; m], fit_end, train_end: cut, shift: 0.0 };
        run(&set, &mut r);
        if !strict {
            r.push_str("\nNote: the 2-hour window of the training rows touches the start of the test data (data too short to split fully).\n");
        }
        std::fs::write("reports/intel/ml/featlab.md", &r).expect("report");
        eprintln!("task C done");
    }
    // task B: p_create
    {
        let m = ds.rows.len();
        let cut = m * 7 / 10;
        let fit_end = cut * 3 / 4;
        let mut groups: Vec<&'static str> = vec!["44 production features (base)", "funder history (Algorithm 2 + Poisson)", "recipient create history", "funder create history"];
        for k in [1usize, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16] {
            groups.push(WALLET_GROUPS[k]);
        }
        groups.extend(RESEARCH_GROUPS);
        let y: Vec<bool> = ds.rows.iter().map(|x| x.y > 0.5).collect();
        let train_ok = vec![true; m];
        let mut blocks = pb;
        add_fitted(&mut blocks, &mut groups, &y, &train_ok, fit_end);
        let bt: Vec<u64> = ds.rows.iter().map(|x| x.t).collect();
        let set = Set { t: bt, hz: 0, name: "B. New wallet received SOL: creates a coin (no time limit)?", groups, blocks, y, train_ok, test_ok: vec![true; m], who: pw, w: ds.rows.iter().map(|x| x.w).collect(), fit_end, train_end: cut, shift: 100f64.ln() };
        run(&set, &mut r);
        std::fs::write("reports/intel/ml/featlab.md", &r).expect("report");
        eprintln!("task B done");
    }
}

// ---------------------------------------------------------------- research features (owner 11 Dec)
// Methods from the literature (not meme-coin papers), each tested as an add-on group for task B, strictly as-of the
// transfer time t. Tested on 11 Dec (featlab_riset1.md / featlab_riset2.md) and DELETED because they did not help:
//   burstiness & memory (Goh & Barabasi 2008), empirical-Bayes conversion (Efron & Morris 1975), Benford digits +
//   roundness (Nigrini 1999), daily/weekly rhythm, Adamic-Adar / Resource Allocation (Liben-Nowell & Kleinberg 2007;
//   Zhou, Lu & Zhang 2009), Shannon entropy + Gini (made it worse), Katz paths (Katz 1953), upstream funders.
// Kept: better on the test rows (95 % range below 0) but the transfer index only covers the newest slice yet, so
// they are re-tested as data grows before any of them goes into ML-1.
//  R2  Hawkes-style decayed intensity of the sender's transfers and creator fundings (Hawkes 1971; arXiv 1603.09449)
//  R3  higher moments of timing + receive-to-send delay (Lin et al. arXiv 1903.07994; Bartoletti et al. 1803.00646)
//  R10 sender lifetime, active hours, volume, balance (Bartoletti 2018; Farrugia et al. 2020)
//  R12 the recipient's own activity before the transfer
const RESEARCH_GROUPS: [&str; 4] = [
    "R2 intensitas Hawkes (Hawkes 1971, TiDeH)",
    "R3 momen waktu + jeda terima-kirim (Lin 2019, Bartoletti 2018)",
    "R10 sender age, active hours, balance (Bartoletti 2018, Farrugia 2020)",
    "R12 recipient activity before the transfer",
];

/// every plain SOL transfer >= 0.01 SOL the stream recorded (xfer_index), by sender and by recipient, time-sorted
struct Xf {
    out: HashMap<String, Vec<(u64, String, f64)>>,
    inn: HashMap<String, Vec<(u64, String, f64)>>,
}

fn load_xfer() -> Xf {
    let mut x = Xf { out: HashMap::new(), inn: HashMap::new() };
    for r in q("SELECT \"from\", \"to\", TRY_CAST(recv_ms AS BIGINT) t, TRY_CAST(lamports AS DOUBLE) / 1e9 FROM xfer_index WHERE TRY_CAST(recv_ms AS BIGINT) IS NOT NULL ORDER BY t") {
        if r.len() < 4 {
            continue;
        }
        let (Some(t), Some(sol)) = (num::<u64>(&r[2]), num::<f64>(&r[3])) else { continue };
        x.out.entry(r[0].clone()).or_default().push((t, r[1].clone(), sol));
        x.inn.entry(r[1].clone()).or_default().push((t, r[0].clone(), sol));
    }
    x
}

fn before<T>(v: Option<&Vec<(u64, String, T)>>, t: u64) -> &[(u64, String, T)] {
    v.map_or(&[], |v| &v[..v.partition_point(|e| e.0 < t)])
}

fn mean_sd(v: &[f64]) -> (f64, f64) {
    let n = v.len().max(1) as f64;
    let m = v.iter().sum::<f64>() / n;
    (m, (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt())
}

/// the kept research blocks of one p_create row
fn research_blocks(xf: &Xf, st: &State, ids: &Ids, funder: &str, to: &str, t: u64, sol: f64) -> Vec<Vec<f64>> {
    let ao = before(xf.out.get(funder), t);
    let ai = before(xf.inn.get(funder), t);
    let times: Vec<f64> = ao.iter().map(|e| e.0 as f64 / 1000.0).collect();
    let tau: Vec<f64> = times.windows(2).map(|w| (w[1] - w[0]).max(0.001)).collect();
    // R2
    let ts = t as f64 / 1000.0;
    let decay = |ev: &[f64], beta: f64| ev.iter().map(|x| (-beta * (ts - x).max(0.0)).exp()).sum::<f64>();
    let cf: Vec<f64> = ids.m.get(funder).and_then(|f| st.out.get(f)).map_or(vec![], |v| v.iter().filter(|e| e.2 <= t).map(|e| e.1 as f64 / 1000.0).collect());
    let recent = &times[times.len().saturating_sub(2000)..];
    let mut r2: Vec<f64> = [1.0 / 60.0, 1.0 / 600.0, 1.0 / 3600.0].iter().map(|&b| l1p(decay(recent, b))).collect();
    r2.extend([1.0 / 600.0, 1.0 / 3600.0, 1.0 / 86400.0].iter().map(|&b| l1p(decay(&cf, b))));
    // R3
    let lt: Vec<f64> = tau.iter().map(|x| x.ln()).collect();
    let (skew, kurt) = match mean_sd(&lt) {
        (m, s) if lt.len() >= 4 && s > 1e-9 => {
            let n = lt.len() as f64;
            (lt.iter().map(|x| ((x - m) / s).powi(3)).sum::<f64>() / n, lt.iter().map(|x| ((x - m) / s).powi(4)).sum::<f64>() / n - 3.0)
        }
        _ => (0.0, 0.0),
    };
    let (delay, ratio) = ai.last().map_or((14.0, 0.0), |e| (l1p(t.saturating_sub(e.0) as f64 / 1000.0), (sol / e.2.max(1e-9)).min(10.0)));
    let r3 = vec![skew.clamp(-20.0, 20.0), kurt.clamp(-20.0, 50.0), delay, ratio, (!ai.is_empty()) as u8 as f64];
    // R10
    let first = ao.first().map(|e| e.0).into_iter().chain(ai.first().map(|e| e.0)).min();
    let life = first.map_or(0.0, |f| t.saturating_sub(f) as f64 / 1000.0);
    let hours: HashSet<u64> = ao.iter().chain(ai.iter()).map(|e| e.0 / 3_600_000).collect();
    let (sin, sout) = (ai.iter().map(|e| e.2).sum::<f64>(), ao.iter().map(|e| e.2).sum::<f64>());
    let bal = sin - sout;
    let r10 = vec![l1p(life), l1p(hours.len() as f64), l1p(sout), bal.signum() * l1p(bal.abs()), first.is_some() as u8 as f64];
    // R12
    let (bi, bo) = (before(xf.inn.get(to), t), before(xf.out.get(to), t));
    let r12 = vec![l1p(bi.len() as f64), l1p(bo.len() as f64), (!bo.is_empty()) as u8 as f64, bi.last().map_or(14.0, |e| l1p(t.saturating_sub(e.0) as f64 / 1000.0))];
    vec![r2, r3, r10, r12]
}
