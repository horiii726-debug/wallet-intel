//! DQ6: decoder golden tests on REAL mainnet transactions (fetched by `cdata golden`, saved raw in tests/golden).
//! Expected values come from the transaction itself (signers, lamport balance changes), not from the decoder.
//! DQ4: every getTransaction / getBlock request in the source asks for maxSupportedTransactionVersion 1.

use intel::codec::b58_encode;
use intel::decode::{balance_check, decode, Programs, Venue, XferKind};
use intel::txview::TxView;
use std::path::{Path, PathBuf};

const HN74: &str = "HN74cGw1qnqFfqfg5ZugpXhs7cYvQxguppHNde9vpump";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn programs() -> Programs {
    let v = root().join("..").join("vendor");
    Programs::load(&std::fs::read_to_string(v.join("pump.json")).unwrap(), &std::fs::read_to_string(v.join("pump_amm.json")).unwrap()).unwrap()
}

fn load(kind: &str) -> Option<TxView> {
    let p = root().join("tests").join("golden").join(format!("real_{kind}.json"));
    let txt = std::fs::read_to_string(&p).ok()?;
    let j = intel::json::parse(&txt).expect("json");
    Some(TxView::from_rpc_json(j.get("result").expect("result")).expect("txview"))
}

fn delta(t: &TxView, key: &[u8; 32]) -> i128 {
    let i = t.keys.iter().position(|k| k == key).expect("key in tx");
    t.post[i] as i128 - t.pre[i] as i128
}

fn signer(t: &TxView, key: &[u8; 32]) -> bool {
    t.keys[..t.n_signers].contains(key)
}

fn common(t: &TxView, pr: &Programs) -> intel::decode::Decoded {
    assert!(t.success);
    let d = decode(t, pr);
    let (_, bad) = balance_check(t, &d, pr);
    assert_eq!(bad, 0, "balance check failed");
    d
}

#[test]
fn real_transfer() {
    let (pr, t) = (programs(), load("transfer").expect("run `cdata golden`"));
    let d = common(&t, &pr);
    // a System transfer to a wallet whose pre-balance was 0; its balance rose by exactly the amount
    let x = d.transfers.iter().find(|x| x.kind == XferKind::Transfer && t.pre[t.keys.iter().position(|k| *k == x.to).unwrap()] == 0).expect("fresh transfer");
    let into: u64 = d.transfers.iter().filter(|y| y.to == x.to).map(|y| y.lamports).sum();
    let out: u64 = d.transfers.iter().filter(|y| y.from == x.to).map(|y| y.lamports).sum();
    eprintln!("n_xfer {} into {into} out {out} delta {}", d.transfers.len(), delta(&t, &x.to));
    assert_eq!(delta(&t, &x.to), into as i128 - out as i128);
    assert!(signer(&t, &x.from));
}

#[test]
fn real_create() {
    let (pr, t) = (programs(), load("create").expect("run `cdata golden`"));
    let d = common(&t, &pr);
    let c = d.creates.first().expect("create");
    assert!(c.variant == "create" || c.variant == "create_v2", "variant must be known, got {}", c.variant);
    assert!(signer(&t, &c.user));
    assert!(b58_encode(&c.mint).ends_with("pump"));
}

#[test]
fn real_create_v2() {
    let pr = programs();
    let Some(t) = load("create_v2") else {
        eprintln!("SKIP: no real create_v2 tx found yet (reported by `cdata golden`)");
        return;
    };
    let d = common(&t, &pr);
    assert_eq!(d.creates.first().expect("create").variant, "create_v2");
}

#[test]
fn real_buy() {
    let (pr, t) = (programs(), load("buy").expect("run `cdata golden`"));
    let d = common(&t, &pr);
    let tr = d.trades.iter().find(|x| x.venue == Venue::Curve && x.is_buy).expect("curve buy");
    assert_eq!(tr.mint.map(|m| b58_encode(&m)).as_deref(), Some(HN74));
    // the buyer paid at least the quote amount (plus fees)
    assert!(-delta(&t, &tr.user) >= tr.quote_amount as i128);
    assert!(tr.base_amount > 0 && tr.price_den > 0);
}

#[test]
fn real_sell() {
    let (pr, t) = (programs(), load("sell").expect("run `cdata golden`"));
    let d = common(&t, &pr);
    let tr = d.trades.iter().find(|x| x.venue == Venue::Curve && !x.is_buy).expect("curve sell");
    assert_eq!(tr.mint.map(|m| b58_encode(&m)).as_deref(), Some(HN74));
    // the seller received at most the quote amount (fees deducted)
    assert!(delta(&t, &tr.user) <= tr.quote_amount as i128);
    assert!(tr.base_amount > 0);
}

#[test]
fn real_migrate() {
    let (pr, t) = (programs(), load("migrate").expect("run `cdata golden`"));
    let d = common(&t, &pr);
    let m = d.migrations.first().expect("migration");
    assert_eq!(b58_encode(&m.mint), HN74);
    assert!(m.pool.is_some());
}

#[test]
fn real_amm_swap() {
    let (pr, t) = (programs(), load("amm_swap").expect("run `cdata golden`"));
    let d = common(&t, &pr);
    let tr = d.trades.iter().find(|x| x.venue == Venue::Amm).expect("amm trade");
    // pool of HN74 from the migrate tx; the mint must be known (instruction context via log invoke stack)
    assert_eq!(tr.pool.map(|p| b58_encode(&p)).as_deref(), Some("GET11xiySXg9wqGDR9hgQ5Fh3DMbQsLP7ZQ3DCvRPxGY"));
    assert_eq!(tr.mint.map(|m| b58_encode(&m)).as_deref(), Some(HN74));
}

/// DQ4: every getTransaction / getBlock param string in the source asks for tx version 1
#[test]
fn dq4_tx_version_1_everywhere() {
    let mut bad = Vec::new();
    let mut n = 0;
    let mut stack = vec![root().join("src")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                continue;
            }
            for (i, l) in std::fs::read_to_string(&p).unwrap().lines().enumerate() {
                if l.contains("\"encoding\":\"json\"") || l.contains("maxSupportedTransactionVersion") {
                    n += 1;
                    if !l.contains("\"maxSupportedTransactionVersion\":1") {
                        bad.push(format!("{}:{}", p.display(), i + 1));
                    }
                }
            }
        }
    }
    assert!(n >= 4, "request builders not found");
    assert!(bad.is_empty(), "tx version != 1 at {bad:?}");
}
