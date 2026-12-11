//! p_create model shared by `mltrain` (training) and the live sink (scoring EVERY candidate in real time, owner
//! 30 Nov: "analyse every transfer, not only known funders"). One feature definition = no train/serve skew.
//! Model file (written by mltrain): "model p_create v1 <ts>", "prior <p>", "features a,b,..", one line per feature
//! "name<TAB>weight<TAB>mean<TAB>sd", "intercept<TAB>b".

/// K18 (30 Nov): `*_missing` flags at the end; a missing value is imputed (log 0 / 3600 s) AND flagged, so it never
/// looks like a real value. Older model files without the flags still load (flag weight 0).
/// T3 (1 Dec): + the 14 local network features of `intel::netfeat` (same names as its NAMES), computed by ONE
/// implementation offline (dataset) and live (live_sink); a model file without them gives them weight 0.
pub const FEATS: [&str; 44] = [
    "log_sol", "b_fresh", "n_fresh_in_tx", "n_same_in_tx", "fan_out", "log_cu_price", "log_cu_limit", "jito", "nonce", "round_01", "round_001", "log_a_funded_age", "a_funded_unknown", "a_out_10m", "a_out_1h", "a_fresh_out_1h",
    "log_a_since_prev", "fam_hops", "log_fam_creators", "fam_moons", "fam_finals", "fam_rugs", "fam_quiet", "fam_down", "b_creates_before", "log_b_pre", "hour_sin",
    "cu_price_missing", "cu_limit_missing", "a_since_prev_missing",
    "net_funder_creators_before", "net_funder_coins_before", "net_funder_closed_coins", "net_funder_rug_share", "net_funder_med_first_sell_s", "net_funder_serial_max",
    "net_recip_launches_before", "net_recip_serial_24h", "net_recip_rug_share", "net_recip_closed_coins",
    "net_funder_own_launches", "net_funder_creators_24h", "net_funder_last_create_h", "net_funder_none",
];
/// number of transfer features before the network block
pub const N_BASE: usize = 30;

/// value of a network feature when the row does not carry it (the "no network evidence" value of netfeat)
fn net_default(name: &str) -> f64 {
    match name {
        "net_funder_rug_share" | "net_recip_rug_share" => 0.5,
        "net_funder_med_first_sell_s" => -1.0,
        "net_funder_last_create_h" => 48.0,
        "net_funder_none" => 1.0,
        _ => 0.0,
    }
}

/// features from a FEAT_HEADER-named row; `g(col)` returns the raw text ("-" / missing = unknown)
pub fn feats(g: &dyn Fn(&str) -> Option<String>) -> Vec<f64> {
    let num = |k: &str| g(k).and_then(|s| s.parse::<f64>().ok());
    let n = |k: &str| num(k).unwrap_or(0.0);
    let l1 = |v: f64| (1.0 + v.max(0.0)).ln();
    let age = num("a_funded_age_s");
    let hour = ((n("recv_ms") / 3_600_000.0) % 24.0) / 24.0 * std::f64::consts::TAU;
    let mut v = vec![
        l1(n("lamports") / 1e9),
        n("b_fresh"),
        n("n_fresh_in_tx"),
        n("n_same_in_tx"),
        n("fan_out"),
        l1(n("cu_price")),
        l1(n("cu_limit")),
        (n("jito_tip") > 0.0) as u8 as f64,
        n("nonce"),
        n("round_01"),
        n("round_001"),
        l1(age.unwrap_or(0.0)),
        age.is_none() as u8 as f64,
        n("a_out_10m"),
        n("a_out_1h"),
        n("a_fresh_out_1h"),
        l1(num("a_secs_since_prev").unwrap_or(3600.0)),
        n("fam_hops"),
        l1(n("fam_creators")),
        n("fam_moons"),
        n("fam_finals"),
        n("fam_rugs"),
        n("fam_quiet"),
        n("fam_down"),
        n("b_creates_before"),
        l1(n("b_pre") / 1e9),
        hour.sin(),
        num("cu_price").is_none() as u8 as f64,
        num("cu_limit").is_none() as u8 as f64,
        num("a_secs_since_prev").is_none() as u8 as f64,
    ];
    for name in &FEATS[N_BASE..] {
        v.push(num(name).unwrap_or_else(|| net_default(name)));
    }
    v
}

pub fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

#[derive(Clone, Debug)]
pub struct Model {
    pub file: String,
    pub prior: f64,
    pub w: Vec<f64>,
    pub mu: Vec<f64>,
    pub sd: Vec<f64>,
    pub b: f64,
    /// tree model (file header `model p_create gbdt`): (trees, log of the negative weight removed from the odds)
    pub trees: Option<(crate::gbdt::Gbdt, f64)>,
    /// owner 11 Dec: Isolation Forest score appended to the 44 features before the trees (file line `extra iforest_score`)
    pub iforest: Option<crate::iforest::IForest>,
    /// owner 11 Dec: Platt calibration from validation (`calib a b`): logit p -> a * logit p + b
    pub calib: Option<(f64, f64)>,
}

/// Platt mapping used by autotune and by every scorer of an installed model
pub fn calibrate(p: f64, c: (f64, f64)) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    sigmoid(c.0 * (p / (1.0 - p)).ln() + c.1)
}

impl Model {
    pub fn parse(file: &str, txt: &str) -> Option<Model> {
        if txt.starts_with("model p_create gbdt") {
            return Model::parse_gbdt(file, txt);
        }
        let mut m = Model { file: file.to_string(), prior: f64::NAN, w: vec![f64::NAN; FEATS.len()], mu: vec![0.0; FEATS.len()], sd: vec![1.0; FEATS.len()], b: f64::NAN, trees: None, iforest: None, calib: None };
        for l in txt.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if let Some(p) = l.strip_prefix("prior ") {
                m.prior = p.trim().parse().ok()?;
            } else if f.len() == 2 && f[0] == "intercept" {
                m.b = f[1].parse().ok()?;
            } else if f.len() == 4 {
                let j = FEATS.iter().position(|x| *x == f[0])?;
                m.w[j] = f[1].parse().ok()?;
                m.mu[j] = f[2].parse().ok()?;
                m.sd[j] = f[3].parse::<f64>().ok().filter(|s| *s > 0.0).unwrap_or(1.0);
            }
        }
        // K18: a model trained before the missing flags existed gives them weight 0
        for (j, f) in FEATS.iter().enumerate() {
            // T3: a model trained before the network block gives it weight 0 too
            if (f.ends_with("_missing") || j >= N_BASE) && m.w[j].is_nan() {
                m.w[j] = 0.0;
            }
        }
        (m.b.is_finite() && m.w.iter().all(|x| x.is_finite())).then_some(m)
    }
    /// model named in data/intel/models/CURRENT (the last model that passed the mltrain gate)
    pub fn load_current() -> Option<Model> {
        let path = std::fs::read_to_string("data/intel/models/CURRENT").ok()?.trim().to_string();
        Model::parse(&path, &std::fs::read_to_string(&path).ok()?)
    }
    /// the trees were built on column numbers, so the stored feature list must equal this build's FEATS
    fn parse_gbdt(file: &str, txt: &str) -> Option<Model> {
        let (head, trees) = txt.split_once("\ntrees\n")?;
        let get = |k: &str| head.lines().find_map(|l| l.strip_prefix(k).map(str::trim));
        if get("features ")? != FEATS.join(",") {
            return None;
        }
        // a model with the Isolation Forest column: trees see FEATS + 1 columns, the forest follows the trees
        let (trees, iforest) = if head.lines().any(|l| l.trim() == "extra iforest_score") {
            let (t, f) = trees.split_once("\niforest ")?;
            (t, Some(crate::iforest::IForest::from_text(&format!("iforest {f}"), FEATS.len())?))
        } else {
            (trees, None)
        };
        let g = crate::gbdt::Gbdt::from_text(trees, FEATS.len() + iforest.is_some() as usize)?;
        let z = vec![0.0; FEATS.len()];
        Some(Model { file: file.to_string(), prior: get("prior ")?.parse().ok()?, w: z.clone(), mu: z.clone(), sd: vec![1.0; FEATS.len()], b: 0.0, trees: Some((g, get("shift ")?.parse().ok()?)), iforest, calib: match get("calib ") {
            Some(v) => {
                let (a, b) = v.split_once(' ')?;
                let c = (a.parse::<f64>().ok()?, b.parse::<f64>().ok()?);
                (c.0.is_finite() && c.1.is_finite()).then_some(c)
            }
            None => None,
        } })
    }
    pub fn score(&self, x: &[f64]) -> f64 {
        if let Some((g, shift)) = &self.trees {
            let p = match &self.iforest {
                Some(f) => g.predict(&f.extend(x)),
                None => g.predict(x),
            }
            .clamp(1e-12, 1.0 - 1e-12);
            let q = sigmoid((p / (1.0 - p)).ln() - shift);
            return self.calib.map_or(q, |c| calibrate(q, c));
        }
        sigmoid(self.b + (0..FEATS.len()).map(|j| self.w[j] * (x[j] - self.mu[j]) / self.sd[j]).sum::<f64>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_and_score_roundtrip() {
        let mut txt = String::from("model p_create v1 1\nprior 0.01\nfeatures x\n");
        for (j, f) in FEATS.iter().enumerate() {
            txt.push_str(&format!("{f}\t{}\t0\t1\n", if j == 0 { 1.0 } else { 0.0 }));
        }
        txt.push_str("intercept\t-1\n");
        let m = Model::parse("t", &txt).unwrap();
        let mut x = vec![0.0; FEATS.len()];
        assert!((m.score(&x) - sigmoid(-1.0)).abs() < 1e-12);
        x[0] = 1.0;
        assert!((m.score(&x) - 0.5).abs() < 1e-12);
        assert!(Model::parse("t", "prior 0.1\nintercept\t1\n").is_none()); // missing weights
    }

    #[test]
    fn gbdt_model_with_isolation_forest_round_trips() {
        // the file autotune writes: trees on FEATS + forest score, forest stored after the trees
        let x: Vec<Vec<f64>> = (0..300).map(|i| (0..FEATS.len()).map(|j| ((i * 7 + j * 3) % 11) as f64).collect()).collect();
        let f = crate::iforest::IForest::fit(&x);
        let xe: Vec<Vec<f64>> = x.iter().map(|r| f.extend(r)).collect();
        let y: Vec<bool> = (0..300).map(|i| i % 5 == 0).collect();
        let g = crate::gbdt::Gbdt::fit(&xe, &y, &vec![1.0; 300], &crate::gbdt::Params { rounds: 5, depth: 2, lr: 0.3, min_leaf_hess: 1.0, lambda: 1.0, n_thresholds: 8 });
        let text = format!("model p_create gbdt 1\nprior 0.01\nshift 0\nhorizon_s 3600\nfeatures {}\nextra iforest_score\ntrees\n{}\n{}", FEATS.join(","), g.to_text().trim_end(), f.to_text());
        let m = Model::parse("m", &text).expect("model with forest reads back");
        assert!(m.iforest.is_some());
        let p = g.predict(&f.extend(&x[3])).clamp(1e-12, 1.0 - 1e-12);
        assert!((m.score(&x[3]) - sigmoid((p / (1.0 - p)).ln())).abs() < 1e-12);
        // a calib line maps the score exactly like autotune's calibrate()
        let mc = Model::parse("m", &text.replace("shift 0\n", "shift 0\ncalib 0.5 -1\n")).unwrap();
        assert_eq!(mc.calib, Some((0.5, -1.0)));
        assert!((mc.score(&x[3]) - calibrate(m.score(&x[3]), (0.5, -1.0))).abs() < 1e-12);
        // the same trees without the forest line are refused (column count differs)
        assert!(Model::parse("m", &text.replace("extra iforest_score\n", "")).is_none());
    }
}

#[cfg(test)]
mod k18 {
    use super::*;
    fn row<'a>(kv: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k: &str| kv.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_string())
    }
    #[test]
    fn missing_value_is_flagged_and_differs_from_a_real_zero() {
        let ix = |name: &str| FEATS.iter().position(|f| *f == name).unwrap();
        let missing = feats(&row(&[("cu_price", "-"), ("cu_limit", "-")]));
        let zero = feats(&row(&[("cu_price", "0"), ("cu_limit", "0"), ("a_secs_since_prev", "3600")]));
        assert_eq!(missing.len(), FEATS.len());
        assert_eq!(missing[ix("cu_price_missing")], 1.0);
        assert_eq!(missing[ix("cu_limit_missing")], 1.0);
        assert_eq!(missing[ix("a_since_prev_missing")], 1.0);
        assert_eq!(zero[ix("cu_price_missing")], 0.0);
        assert_eq!(zero[ix("a_since_prev_missing")], 0.0);
        assert_ne!(missing, zero, "a missing value must not look like a real 0");
    }
    #[test]
    fn old_model_without_flags_still_loads() {
        let mut txt = String::from("model p_create v1 1\nprior 0.01\n");
        for f in FEATS.iter().filter(|f| !f.ends_with("_missing")) {
            txt.push_str(&format!("{f}\t0.5\t0\t1\n"));
        }
        txt.push_str("intercept\t-1\n");
        let m = Model::parse("old", &txt).unwrap();
        assert!(FEATS.iter().zip(&m.w).all(|(f, w)| !f.ends_with("_missing") || *w == 0.0));
    }
    #[test]
    fn t3_network_names_match_netfeat_and_old_30_feature_model_loads() {
        assert_eq!(&FEATS[N_BASE..], &crate::netfeat::NAMES[..]);
        // a model file of the 30-feature generation (the CURRENT one before T3) still loads, network weight 0
        let mut txt = String::from("model p_create v1 1\nprior 0.01\n");
        for f in &FEATS[..N_BASE] {
            txt.push_str(&format!("{f}\t0.5\t0\t1\n"));
        }
        txt.push_str("intercept\t-1\n");
        let m = Model::parse("old30", &txt).unwrap();
        assert!(m.w[N_BASE..].iter().all(|w| *w == 0.0));
        // a row without network columns gets the "no evidence" values
        let x = feats(&row(&[]));
        assert_eq!(x[FEATS.iter().position(|f| *f == "net_funder_none").unwrap()], 1.0);
        assert_eq!(x[FEATS.iter().position(|f| *f == "net_funder_last_create_h").unwrap()], 48.0);
    }
}
