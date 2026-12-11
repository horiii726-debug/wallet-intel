//! installed models in plain numbers: of 100 alerts how many are right (threshold chosen on validation only)
use std::collections::HashMap;
use intel::kfeat::{self, DevHist, Logit};

fn main() {
    let c = kfeat::stored_creates().expect("creates");
    let t: Vec<u64> = c.iter().map(|x| x.t_ms).collect();
    let gaps = intel::dataset::capture_gaps_ms(t.clone());
    let (n, end) = (c.len(), t[c.len() - 1]);
    let mut h: HashMap<&str, DevHist> = HashMap::new();
    let x: Vec<Vec<f64>> = c.iter().map(|r| { let d = h.entry(&r.wallet).or_default(); d.push_tx(r.t_ms, r.tx); d.full() }).collect();
    let label = |upto: usize, stop: u64| -> Vec<Option<bool>> {
        let mut next = vec![None; upto];
        let mut last: HashMap<&str, usize> = HashMap::new();
        for i in 0..upto { if let Some(j) = last.insert(&c[i].wallet, i) { next[j] = Some(t[i]); } }
        (0..upto).map(|i| match next[i] {
            Some(a) if a <= stop && a - t[i] <= 3_600_000 => Some(true),
            _ if t[i] + 3_600_000 > stop || gaps.iter().any(|&(a, b)| a < t[i] + 3_600_000 && b > t[i]) => None,
            _ => Some(false),
        }).collect()
    };
    let cut = n * 6 / 10;
    let (before, full) = (label(cut, t[cut]), label(n, end));
    let train: Vec<usize> = (0..cut).filter(|&i| before[i].is_some()).collect();
    let k = train.len() * 3 / 4;
    let fit = |idx: &[usize]| Logit::fit(&idx.iter().map(|&i| x[i].clone()).collect::<Vec<_>>(), &idx.iter().map(|&i| before[i] == Some(true)).collect::<Vec<_>>(), &vec![1.0; idx.len()], 1500);
    let (m_fit, m) = (fit(&train[..k]), fit(&train));
    let mut v: Vec<(f64, bool)> = train[k..].iter().map(|&i| (m_fit.p(&x[i]), before[i] == Some(true))).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let test: Vec<(f64, bool)> = (cut..n).filter(|&i| full[i].is_some()).map(|i| (m.p(&x[i]), full[i] == Some(true))).collect();
    let pos = test.iter().filter(|r| r.1).count() as f64;
    println!("creator: {} test rows, {:.1} % really create again", test.len(), 100.0 * pos / test.len() as f64);
    for target in [0.9, 0.95, 0.98] {
        let (mut tp, mut thr) = (0.0, None);
        for (k, r) in v.iter().enumerate() {
            tp += r.1 as u8 as f64;
            if (k + 1 == v.len() || v[k + 1].0 != r.0) && tp / (k + 1) as f64 >= target { thr = Some(r.0); }
        }
        let Some(th) = thr else { println!("target {:.0} %: not reached", target * 100.0); continue };
        let hit: Vec<&(f64, bool)> = test.iter().filter(|r| r.0 >= th).collect();
        let right = hit.iter().filter(|r| r.1).count() as f64;
        println!("target {:.0} %: right {:.1} % of {} alerts, catches {:.1} % of events", target * 100.0, 100.0 * right / hit.len().max(1) as f64, hit.len(), 100.0 * right / pos);
    }
}
