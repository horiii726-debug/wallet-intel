//! The single as-of qualification function (spec §9, SOP Step 7 item 6). One implementation.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Qualified,
    Watch,
    Rejected,
}

#[derive(Clone, Copy, Debug)]
pub struct FamilyFacts {
    pub members: u32,
    /// family exists only through a joinable STRONG + independent evidence pair
    pub strong_join: bool,
    pub n_closed_labeled: usize,
    pub evidence_complete: bool,
    pub coverage_ok: bool,
    pub creator_verified: bool,
}

pub fn qualified(f: &FamilyFacts, n_min: f64) -> (Status, &'static str) {
    if !f.coverage_ok {
        return (Status::Rejected, "coverage_leak_test_failed");
    }
    if !f.evidence_complete {
        return (Status::Rejected, "provenance_incomplete");
    }
    if !f.creator_verified {
        return (Status::Rejected, "creator_not_verified");
    }
    if f.members < 2 || !f.strong_join {
        return (Status::Watch, "no_family_join");
    }
    if (f.n_closed_labeled as f64) < n_min {
        return (Status::Watch, "too_few_closed_launches");
    }
    (Status::Qualified, "ok")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules() {
        let mut f = FamilyFacts { members: 3, strong_join: true, n_closed_labeled: 5, evidence_complete: true, coverage_ok: true, creator_verified: true };
        assert_eq!(qualified(&f, 3.0).0, Status::Qualified);
        f.n_closed_labeled = 2;
        assert_eq!(qualified(&f, 3.0).0, Status::Watch);
        f.coverage_ok = false;
        assert_eq!(qualified(&f, 3.0).0, Status::Rejected);
    }
}
