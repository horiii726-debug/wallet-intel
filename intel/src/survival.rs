//! Kaplan–Meier (1958) with right censoring.

#[derive(Clone, Debug)]
pub struct KmStep {
    pub t: f64,
    pub s: f64,
    pub at_risk: usize,
    pub events: usize,
}

/// data: (time, event_observed). Events at a tie time are processed before censorings.
pub fn kaplan_meier(data: &[(f64, bool)]) -> Vec<KmStep> {
    let mut d = data.to_vec();
    d.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
    let n = d.len();
    let mut s = 1.0;
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let t = d[i].0;
        let mut j = i;
        let mut ev = 0;
        while j < n && d[j].0 == t {
            if d[j].1 {
                ev += 1;
            }
            j += 1;
        }
        let at_risk = n - i;
        if ev > 0 {
            s *= 1.0 - ev as f64 / at_risk as f64;
            out.push(KmStep { t, s, at_risk, events: ev });
        }
        i = j;
    }
    out
}

pub fn surv_at(c: &[KmStep], t: f64) -> f64 {
    c.iter().take_while(|s| s.t <= t).last().map_or(1.0, |s| s.s)
}

/// smallest t with 1 − S(t) ≥ q
pub fn time_quantile(c: &[KmStep], q: f64) -> Option<f64> {
    c.iter().find(|s| 1.0 - s.s >= q - 1e-12).map(|s| s.t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hand_example() {
        // (1,E) (2,C) (3,E) (4,E): S(1)=.75, S(3)=.375, S(4)=0
        let c = kaplan_meier(&[(1.0, true), (2.0, false), (3.0, true), (4.0, true)]);
        assert_eq!(c.len(), 3);
        assert!((surv_at(&c, 1.5) - 0.75).abs() < 1e-12);
        assert!((surv_at(&c, 3.0) - 0.375).abs() < 1e-12);
        assert!((surv_at(&c, 9.0) - 0.0).abs() < 1e-12);
        assert!((surv_at(&c, 0.5) - 1.0).abs() < 1e-12);
        assert_eq!(time_quantile(&c, 0.5), Some(3.0));
    }
}
