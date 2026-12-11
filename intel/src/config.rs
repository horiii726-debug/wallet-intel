//! config/intel.toml: frozen parameters, each with value, reason, step, date and measuring command
//! (spec §10), plus a [decisions] table. Minimal TOML subset: [param.<name>] / [decisions] sections
//! with `key = "string"` lines.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub value: String,
    pub reason: String,
    pub step: String,
    pub date: String,
    pub command: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    pub params: BTreeMap<String, Param>,
    pub decisions: BTreeMap<String, String>,
}

fn unquote(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        Ok(s[1..s.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\"))
    } else {
        Err(format!("expected a quoted string: {s}"))
    }
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let mut c = Config::default();
        let mut section: Option<String> = None;
        let mut cur: BTreeMap<String, String> = BTreeMap::new();
        let flush = |section: &Option<String>, cur: &mut BTreeMap<String, String>, c: &mut Config| -> Result<(), String> {
            if let Some(s) = section {
                if let Some(name) = s.strip_prefix("param.") {
                    let g = |k: &str| cur.get(k).cloned().ok_or(format!("param {name}: missing {k}"));
                    c.params.insert(name.to_string(), Param { value: g("value")?, reason: g("reason")?, step: g("step")?, date: g("date")?, command: g("command")? });
                } else if s == "decisions" {
                    c.decisions.extend(cur.clone());
                }
            }
            cur.clear();
            Ok(())
        };
        for (i, raw) in text.lines().enumerate() {
            let l = raw.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            if l.starts_with('[') && l.ends_with(']') {
                flush(&section, &mut cur, &mut c)?;
                section = Some(l[1..l.len() - 1].trim().to_string());
                continue;
            }
            let (k, v) = l.split_once('=').ok_or(format!("line {}: expected key = value", i + 1))?;
            cur.insert(k.trim().to_string(), unquote(v)?);
        }
        flush(&section, &mut cur, &mut c)?;
        Ok(c)
    }

    pub fn to_text(&self) -> String {
        let mut s = String::from("# wallet-intel frozen parameters (spec §10). A value is only frozen after it was measured.\n\n[decisions]\n");
        for (k, v) in &self.decisions {
            s.push_str(&format!("{k} = {}\n", quote(v)));
        }
        for (n, p) in &self.params {
            s.push_str(&format!("\n[param.{n}]\nvalue = {}\nreason = {}\nstep = {}\ndate = {}\ncommand = {}\n", quote(&p.value), quote(&p.reason), quote(&p.step), quote(&p.date), quote(&p.command)));
        }
        s
    }

    pub fn get_f64(&self, name: &str) -> Option<f64> {
        self.params.get(name)?.value.parse().ok()
    }

    pub fn set(&mut self, name: &str, value: &str, reason: &str, step: &str, date: &str, command: &str) {
        self.params.insert(name.into(), Param { value: value.into(), reason: reason.into(), step: step.into(), date: date.into(), command: command.into() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut c = Config::default();
        c.decisions.insert("D1".into(), "Yellowstone gRPC".into());
        c.set("h_ms", "21600000", "KM q90 \"creators\"", "8", "2026-11-28", "backtest --measure");
        let back = Config::parse(&c.to_text()).unwrap();
        assert_eq!(back, c);
        assert_eq!(back.get_f64("h_ms"), Some(21_600_000.0));
        assert!(Config::parse("[param.x]\nvalue = \"1\"\n").is_err()); // missing provenance
    }
}
