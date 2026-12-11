//! Creator ("dev") quality: will THIS coin rise (liquid ATH >= 2x) — from the dev's and its funding family's earlier
//! coins and the dev's own buy in the create (owner 1 Dec: execute only devs whose coins rise, never devs that rug /
//! go quiet). Pure functions shared by `devqual` (training, evaluation, lists) and later live use.
//!
//! As-of rule: an earlier coin counts only once its outcome was KNOWN before this create: a rise when its ATH time had
//! passed, a rug when its drain time had passed, a "not risen" when it had been watched >= `JUDGE_S` without a rise.
//! Label: y = 1 when the coin's liquid ATH reached >= 2x while watched; y = 0 when it was watched >= JUDGE_S and did not;
//! otherwise censored (not used).

use crate::types::{SLOTS_PER_DAY, SLOT_S};

pub const JUDGE_S: f64 = 600.0;
pub const RISE_X: f64 = 2.0;
pub const FEATS: [&str; 13] = [
    "log_dev_buy_sol", "dev_buy_zero", "log_launches_before", "log_launches_24h", "log_min_since_prev", "no_prev",
    "log_dev_known", "dev_rise_share", "dev_rug_share", "log_family_known", "family_rise_share", "family_rug_share", "log_funding_sol",
];
/// prior means used to smooth shares (about the observed base rates), weight M_PRIOR coins
const P_RISE: f64 = 0.17;
const P_RUG: f64 = 0.6;
const M_PRIOR: f64 = 2.0;

#[derive(Clone, Debug)]
pub struct Coin {
    pub dev: u32,
    /// first funder of the create wallet (None = no funding seen)
    pub family: Option<u32>,
    pub create_slot: u64,
    pub obs_s: f64,
    /// liquid ATH multiple (None = never liquid) and its time
    pub ath_x: Option<f64>,
    pub ath_s: Option<f64>,
    /// drain time when drained
    pub drain_s: Option<f64>,
    pub dev_buy_sol: f64,
    pub funding_sol: Option<f64>,
}

impl Coin {
    pub fn label(&self) -> Option<bool> {
        if self.ath_x.is_some_and(|x| x >= RISE_X) {
            Some(true)
        } else if self.obs_s >= JUDGE_S {
            Some(false)
        } else {
            None
        }
    }
    fn at(&self, s: f64) -> f64 {
        self.create_slot as f64 + s / SLOT_S
    }
    /// (known?, rose?, rugged?) as seen at slot `t`
    pub fn known_at(&self, t: f64) -> (bool, bool, bool) {
        let rose = self.ath_x.is_some_and(|x| x >= RISE_X) && self.ath_s.is_some_and(|s| self.at(s) < t);
        let rug = self.drain_s.is_some_and(|s| self.at(s) < t);
        let judged = self.obs_s >= JUDGE_S && self.at(JUDGE_S) < t;
        (rose || rug || judged, rose, rug)
    }
}

fn share(k: usize, n: usize, p0: f64) -> f64 {
    (k as f64 + M_PRIOR * p0) / (n as f64 + M_PRIOR)
}

/// (known, rises, rugs) of the given earlier coins at slot t
fn tally<'a>(it: impl Iterator<Item = &'a Coin>, t: f64) -> (usize, usize, usize) {
    let (mut n, mut r, mut u) = (0, 0, 0);
    for p in it {
        let (k, rose, rug) = p.known_at(t);
        if k {
            n += 1;
            r += rose as usize;
            u += rug as usize;
        }
    }
    (n, r, u)
}

/// as-of features of coin i (coins sorted by create slot); `dev_launches[dev]` = sorted create slots of ALL launches
pub fn features(coins: &[Coin], i: usize, dev_launches: &[Vec<u64>]) -> Vec<f64> {
    let c = &coins[i];
    let t = c.create_slot as f64;
    let ls = &dev_launches[c.dev as usize];
    let before = ls.partition_point(|&s| s < c.create_slot);
    let l24 = before - ls.partition_point(|&s| s < c.create_slot.saturating_sub(SLOTS_PER_DAY));
    let prev_min = (before > 0).then(|| (c.create_slot - ls[before - 1]) as f64 * SLOT_S / 60.0);
    let earlier = &coins[..i];
    let (dn, dr, du) = tally(earlier.iter().filter(|p| p.dev == c.dev), t);
    let (fn_, fr, fu) = match c.family {
        Some(f) => tally(earlier.iter().filter(|p| p.family == Some(f) && p.dev != c.dev), t),
        None => (0, 0, 0),
    };
    vec![
        (1.0 + c.dev_buy_sol.max(0.0)).ln(),
        (c.dev_buy_sol <= 0.0) as u8 as f64,
        (1.0 + before as f64).ln(),
        (1.0 + l24 as f64).ln(),
        (1.0 + prev_min.unwrap_or(1440.0).min(1440.0)).ln(),
        prev_min.is_none() as u8 as f64,
        (1.0 + dn as f64).ln(),
        share(dr, dn, P_RISE),
        share(du, dn, P_RUG),
        (1.0 + fn_ as f64).ln(),
        share(fr, fn_, P_RISE),
        share(fu, fn_, P_RUG),
        (1.0 + c.funding_sol.unwrap_or(0.0).max(0.0)).ln(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coin(dev: u32, fam: Option<u32>, slot: u64, ath: Option<(f64, f64)>, drain: Option<f64>) -> Coin {
        Coin { dev, family: fam, create_slot: slot, obs_s: 7200.0, ath_x: ath.map(|a| a.0), ath_s: ath.map(|a| a.1), drain_s: drain, dev_buy_sol: 0.5, funding_sol: Some(2.0) }
    }

    #[test]
    fn labels() {
        assert_eq!(coin(0, None, 0, Some((3.0, 50.0)), None).label(), Some(true));
        assert_eq!(coin(0, None, 0, Some((1.5, 50.0)), None).label(), Some(false));
        let mut short = coin(0, None, 0, None, None);
        short.obs_s = 100.0;
        assert_eq!(short.label(), None); // watched too briefly to call it "not risen"
    }

    #[test]
    fn as_of_never_sees_the_future() {
        // dev 0: coin A rises at 100 s (slot ~467), coin B created at slot 200 must NOT know it yet; coin C at slot 10_000 does
        let coins = vec![coin(0, Some(9), 0, Some((3.0, 100.0)), None), coin(0, Some(9), 200, None, None), coin(0, Some(9), 10_000, None, None)];
        let ls = vec![vec![0, 200, 10_000]];
        let b = features(&coins, 1, &ls);
        assert_eq!(b[6], 0.0); // nothing known yet
        assert!((b[7] - P_RISE).abs() < 1e-12); // prior mean only
        let c = features(&coins, 2, &ls);
        // A known (rose at slot ~467) and B known (judged at 600 s = slot ~3004 < 10_000): 2 known, 1 rise
        assert!((c[6] - 3f64.ln()).abs() < 1e-12);
        assert!((c[7] - (1.0 + M_PRIOR * P_RISE) / (2.0 + M_PRIOR)).abs() < 1e-12);
    }

    #[test]
    fn family_excludes_own_dev_and_counts_other_wallets() {
        // family 9: dev 1 rose, dev 2 rugged; scoring dev 3 of the same family later
        let coins = vec![coin(1, Some(9), 0, Some((4.0, 10.0)), None), coin(2, Some(9), 10, Some((1.1, 5.0)), Some(20.0)), coin(3, Some(9), 100_000, None, None)];
        let ls = vec![vec![0], vec![10], vec![], vec![100_000]];
        let f = features(&coins, 2, &ls);
        assert!((f[9] - 3f64.ln()).abs() < 1e-12); // 2 family coins known
        assert!((f[10] - (1.0 + M_PRIOR * P_RISE) / (2.0 + M_PRIOR)).abs() < 1e-12);
        assert!((f[11] - (1.0 + M_PRIOR * P_RUG) / (2.0 + M_PRIOR)).abs() < 1e-12);
        assert_eq!(f[6], 0.0); // dev 3 has no own history
    }
}
