//! Algorithm 4 (owner 11 Dec): on every Pump.fun create seen on ShredStream, look the creating wallet up in RAM.
//! The RAM list is `exec_cards`: wallets that RECEIVED a transfer (Algorithm 1) from a sender whose record
//! (Algorithm 2, `netfeat::report`) passed the RAM guard and ML-2. Everything is decided BEFORE the coin is born:
//! a create by a wallet in RAM is bought at once, nothing is analysed at the create (owner 11 Dec: no ML-3, be the
//! first buyer, in the create's own block).
//!
//! Everything here is a pure function of its inputs so live, replay and tests run the same code.
//! ML-2 is written by `autotune` only after its gates pass; without it the RAM list stays empty and nothing is bought.

use std::collections::HashMap;

use crate::gbdt::Gbdt;
use crate::netfeat::REP_NAMES;

/// the RAM list as a file (written by `execcards`, reloaded by `live sniper`)
/// in the VPS RAM (tmpfs /dev/shm, owner 11 Dec); the permanent copy is the DuckDB table exec_cards, and execcards
/// rebuilds this file every 30 minutes (also after a VPS restart, which empties /dev/shm)
pub const CARDS_PATH: &str = "/dev/shm/wallet_intel/exec_cards.tsv";
/// ML-2: is this sender's recipient worth a fast trade? (decides who goes into RAM)
pub const ML2_PATH: &str = "data/intel/models/ml2_CURRENT.txt";
/// the newest ML-2 candidate, also when it has NOT passed its test: shadow predictions only, never decides RAM
pub const ML2_SHADOW_PATH: &str = "data/intel/models/ml2_SHADOW.txt";

pub fn ml2_names() -> Vec<String> {
    REP_NAMES.iter().map(|s| s.to_string()).collect()
}

/// one wallet in RAM
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub wallet: String,
    pub funder: String,
    pub sol: f64,
    pub funded_ms: u64,
    pub p_create: f64,
    pub p_good: f64,
    /// funder report at the transfer (order = netfeat::REP_NAMES)
    pub rep: Vec<f64>,
}

impl Card {
    pub fn header() -> String {
        format!("wallet\tfunder\tsol\tfunded_ms\tp_create\tp_good\t{}", REP_NAMES.join("\t"))
    }
    pub fn to_line(&self) -> String {
        format!("{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{}", self.wallet, self.funder, self.sol, self.funded_ms, self.p_create, self.p_good, self.rep.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join("\t"))
    }
}

/// wallet -> card; a file with another header gives nothing (never a half-read list); per wallet the best p_good
pub fn parse_cards(text: &str) -> HashMap<String, Card> {
    let mut l = text.lines();
    let mut out: HashMap<String, Card> = HashMap::new();
    if l.next() != Some(Card::header().as_str()) {
        return out;
    }
    for line in l {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 6 + REP_NAMES.len() {
            continue;
        }
        let num = |i: usize| f[i].parse::<f64>().ok().filter(|v| v.is_finite());
        let (Some(sol), Ok(t), Some(pc), Some(pg)) = (num(2), f[3].parse::<u64>(), num(4), num(5)) else { continue };
        let Some(rep) = (6..f.len()).map(num).collect::<Option<Vec<f64>>>() else { continue };
        let c = Card { wallet: f[0].to_string(), funder: f[1].to_string(), sol, funded_ms: t, p_create: pc, p_good: pg, rep };
        match out.get(&c.wallet) {
            Some(o) if o.p_good >= c.p_good => {}
            _ => {
                out.insert(c.wallet.clone(), c);
            }
        }
    }
    out
}

/// a tree model with its feature list and decision threshold (chosen on validation by autotune)
#[derive(Clone, Debug)]
pub struct TreeModel {
    pub name: String,
    pub features: Vec<String>,
    pub threshold: f64,
    pub info: String,
    pub g: Gbdt,
}

impl TreeModel {
    pub fn to_text(&self) -> String {
        format!("model {}\nfeatures {}\nthreshold {}\ninfo {}\ntrees\n{}", self.name, self.features.join(","), self.threshold, self.info.replace('\n', " "), self.g.to_text())
    }
    pub fn parse(txt: &str) -> Option<TreeModel> {
        let (head, trees) = txt.split_once("\ntrees\n")?;
        let get = |k: &str| head.lines().find_map(|l| l.strip_prefix(k)).map(str::trim);
        let features: Vec<String> = get("features ")?.split(',').map(String::from).collect();
        Some(TreeModel { name: get("model ")?.to_string(), threshold: get("threshold ")?.parse().ok().filter(|t: &f64| t.is_finite())?, info: get("info ").unwrap_or("").to_string(), g: Gbdt::from_text(trees, features.len())?, features })
    }
    /// the installed model, only when it was trained on exactly these features
    pub fn load(path: &str, names: &[String]) -> Option<TreeModel> {
        TreeModel::parse(&std::fs::read_to_string(path).ok()?).filter(|m| m.features == names)
    }
    pub fn p(&self, x: &[f64]) -> f64 {
        self.g.predict(x)
    }
}

/// Algorithm 4's answer for one create: the card that matched (always a BUY)
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub wallet: String,
    pub funder: String,
    pub p_create: f64,
    pub p_good: f64,
}

/// `signers`: the create transaction's signing wallets, fee payer first. None = not one of our wallets; Some = buy now.
pub fn decide(cards: &HashMap<String, Card>, signers: &[String]) -> Option<Hit> {
    let c = signers.iter().find_map(|s| cards.get(s))?;
    Some(Hit { wallet: c.wallet.clone(), funder: c.funder.clone(), p_create: c.p_create, p_good: c.p_good })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(w: &str, pg: f64) -> Card {
        Card { wallet: w.into(), funder: "F".into(), sol: 1.5, funded_ms: 7, p_create: 0.3, p_good: pg, rep: (0..REP_NAMES.len()).map(|i| i as f64 / 10.0).collect() }
    }

    #[test]
    fn cards_round_trip_and_keep_best_per_wallet() {
        let mut t = Card::header();
        for c in [card("W1", 0.2), card("W1", 0.4), card("W2", 0.1)] {
            t.push('\n');
            t.push_str(&c.to_line());
        }
        t.push_str("\nbroken\tline\n");
        let m = parse_cards(&t);
        assert_eq!(m.len(), 2);
        assert_eq!(m["W1"].p_good, 0.4);
        assert_eq!(m["W2"], card("W2", 0.1));
        assert!(parse_cards("other header\nW1\tF").is_empty());
    }

    #[test]
    fn a_card_in_ram_is_bought_at_once() {
        let cards: HashMap<String, Card> = [("B".to_string(), card("B", 0.5))].into();
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(decide(&cards, &s(&["X", "Y"])), None); // not ours: nothing
        let h = decide(&cards, &s(&["X", "B"])).expect("hit on the second signer");
        assert_eq!((h.wallet.as_str(), h.funder.as_str(), h.p_good), ("B", "F", 0.5));
        assert_eq!(decide(&HashMap::new(), &s(&["B"])), None); // empty RAM: never buys
    }

    #[test]
    fn model_text_round_trip_and_feature_check() {
        let n = ml2_names().len();
        let txt = format!("model ml2 test\nfeatures {}\nthreshold 0.25\ninfo t\ntrees\ngbdt 0 1 1\nS {} 1.5;L -3;L 3\n", ml2_names().join(","), n - 1);
        let m = TreeModel::parse(&txt).expect("model parses");
        let back = TreeModel::parse(&m.to_text()).expect("reads back");
        assert_eq!((back.threshold, back.features.clone()), (0.25, ml2_names()));
        assert!(TreeModel::parse(&m.to_text().replace("threshold 0.25", "threshold x")).is_none());
        let path = std::env::temp_dir().join("alg4_model_test.txt");
        std::fs::write(&path, m.to_text()).unwrap();
        assert!(TreeModel::load(path.to_str().unwrap(), &ml2_names()).is_some());
        assert!(TreeModel::load(path.to_str().unwrap(), &ml2_names()[1..]).is_none()); // other feature list: refused
    }
}
