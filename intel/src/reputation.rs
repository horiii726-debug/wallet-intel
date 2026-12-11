//! Family verdict from as-of, decay-weighted, Wilson-bounded outcome rates (spec §6.3).

use crate::stats::{wilson, Z95};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// no closed history
    Unknown,
    TooFew,
    /// enough history but neither GOOD nor BAD (not in spec; logged in SOP_ISSUES)
    Neutral,
    Good,
    Bad,
}

/// BAD is checked first (safety wins).
pub fn verdict(n_count: usize, n_eff: f64, k_good: f64, k_rug: f64, n_min: f64, base_good_ub: f64, base_rug_ub: f64) -> Verdict {
    if n_count == 0 {
        return Verdict::Unknown;
    }
    if n_eff < n_min {
        return Verdict::TooFew;
    }
    let (rug_lb, _) = wilson(k_rug, n_eff, Z95);
    let (good_lb, _) = wilson(k_good, n_eff, Z95);
    if rug_lb > base_rug_ub {
        Verdict::Bad
    } else if good_lb > base_good_ub {
        Verdict::Good
    } else {
        Verdict::Neutral
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verdicts() {
        assert_eq!(verdict(0, 0.0, 0.0, 0.0, 3.0, 0.3, 0.5), Verdict::Unknown);
        assert_eq!(verdict(2, 2.0, 2.0, 0.0, 3.0, 0.3, 0.5), Verdict::TooFew);
        assert_eq!(verdict(20, 20.0, 18.0, 0.0, 3.0, 0.3, 0.5), Verdict::Good);
        assert_eq!(verdict(20, 20.0, 0.0, 19.0, 3.0, 0.3, 0.5), Verdict::Bad);
        assert_eq!(verdict(20, 20.0, 6.0, 10.0, 3.0, 0.3, 0.5), Verdict::Neutral);
    }
}
