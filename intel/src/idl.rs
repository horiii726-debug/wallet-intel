//! Anchor IDL loader and IDL-driven Borsh decoder. Layouts come only from the official IDL files
//! (vendor/pump.json, vendor/pump_amm.json); nothing is hard-coded except the Borsh rules.
//! Events may be older than the IDL (fewer trailing fields): missing trailing fields decode as
//! `Val::Missing`, never as zero.

use std::collections::HashMap;

use crate::json::{self, Json};

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Bool,
    U8,
    U16,
    U32,
    U64,
    U128,
    I8,
    I16,
    I32,
    I64,
    I128,
    F32,
    F64,
    Str,
    Bytes,
    Key,
    Vec(Box<Ty>),
    Opt(Box<Ty>),
    Arr(Box<Ty>, usize),
    Def(String),
}

#[derive(Clone, Debug)]
pub enum TyDef {
    Struct(Vec<(String, Ty)>),
    Enum(Vec<(String, Vec<(String, Ty)>)>),
}

#[derive(Clone, Debug)]
pub struct IxDef {
    pub name: String,
    pub disc: Vec<u8>,
    pub accounts: Vec<String>,
    pub args: Vec<(String, Ty)>,
}

#[derive(Clone, Debug)]
pub struct EvDef {
    pub name: String,
    pub disc: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Idl {
    pub address: String,
    pub types: HashMap<String, TyDef>,
    pub events: Vec<EvDef>,
    pub ixs: Vec<IxDef>,
    /// account name -> fixed address found in the IDL
    pub fixed: HashMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    U(u128),
    I(i128),
    F(f64),
    B(bool),
    S(String),
    K([u8; 32]),
    Bytes(Vec<u8>),
    List(Vec<Val>),
    Rec(Vec<(String, Val)>),
    Var(String, Box<Val>),
    Nil,
    Missing,
}

impl Val {
    pub fn field(&self, n: &str) -> Option<&Val> {
        match self {
            Val::Rec(v) => v.iter().find(|(k, _)| k == n).map(|(_, x)| x),
            _ => None,
        }
    }
    pub fn u64(&self) -> Option<u64> {
        match self {
            Val::U(x) => u64::try_from(*x).ok(),
            Val::I(x) => u64::try_from(*x).ok(),
            _ => None,
        }
    }
    pub fn i128(&self) -> Option<i128> {
        match self {
            Val::U(x) => i128::try_from(*x).ok(),
            Val::I(x) => Some(*x),
            _ => None,
        }
    }
    pub fn key(&self) -> Option<[u8; 32]> {
        match self {
            Val::K(k) => Some(*k),
            _ => None,
        }
    }
    pub fn bool(&self) -> Option<bool> {
        match self {
            Val::B(b) => Some(*b),
            Val::Rec(v) if v.len() == 1 => v[0].1.bool(), // OptionBool tuple struct
            _ => None,
        }
    }
    pub fn is_missing(&self) -> bool {
        matches!(self, Val::Missing)
    }
}

fn parse_ty(v: &Json) -> Result<Ty, String> {
    if let Some(s) = v.str() {
        return Ok(match s {
            "bool" => Ty::Bool,
            "u8" => Ty::U8,
            "u16" => Ty::U16,
            "u32" => Ty::U32,
            "u64" => Ty::U64,
            "u128" => Ty::U128,
            "i8" => Ty::I8,
            "i16" => Ty::I16,
            "i32" => Ty::I32,
            "i64" => Ty::I64,
            "i128" => Ty::I128,
            "f32" => Ty::F32,
            "f64" => Ty::F64,
            "string" => Ty::Str,
            "bytes" => Ty::Bytes,
            "pubkey" | "publicKey" => Ty::Key,
            x => return Err(format!("unknown type {x}")),
        });
    }
    if let Some(x) = v.get("vec") {
        return Ok(Ty::Vec(Box::new(parse_ty(x)?)));
    }
    if let Some(x) = v.get("option") {
        return Ok(Ty::Opt(Box::new(parse_ty(x)?)));
    }
    if let Some(a) = v.get("array").and_then(|a| a.arr()) {
        let n = a.get(1).and_then(|n| n.u64()).ok_or("array len")? as usize;
        return Ok(Ty::Arr(Box::new(parse_ty(&a[0])?), n));
    }
    if let Some(d) = v.get("defined") {
        let name = d.str().or_else(|| d.get("name").and_then(|n| n.str())).ok_or("defined name")?;
        return Ok(Ty::Def(name.to_string()));
    }
    Err(format!("cannot parse type {v:?}"))
}

fn parse_fields(f: &Json) -> Result<Vec<(String, Ty)>, String> {
    let mut out = Vec::new();
    for (i, x) in f.arr().unwrap_or(&[]).iter().enumerate() {
        if let Some(n) = x.get("name").and_then(|n| n.str()) {
            out.push((n.to_string(), parse_ty(x.get("type").ok_or("field type")?)?));
        } else {
            out.push((i.to_string(), parse_ty(x)?)); // tuple field
        }
    }
    Ok(out)
}

fn flatten_accounts(v: &Json, out: &mut Vec<String>, fixed: &mut HashMap<String, String>) {
    for a in v.arr().unwrap_or(&[]) {
        if let Some(inner) = a.get("accounts") {
            flatten_accounts(inner, out, fixed);
            continue;
        }
        if let Some(n) = a.get("name").and_then(|n| n.str()) {
            out.push(n.to_string());
            if let Some(ad) = a.get("address").and_then(|x| x.str()) {
                fixed.insert(n.to_string(), ad.to_string());
            }
        }
    }
}

fn disc(v: Option<&Json>) -> Vec<u8> {
    v.and_then(|d| d.arr()).map(|a| a.iter().filter_map(|x| x.u64()).map(|x| x as u8).collect()).unwrap_or_default()
}

impl Idl {
    pub fn parse(text: &str) -> Result<Idl, String> {
        let j = json::parse(text)?;
        let address = j.get("address").and_then(|a| a.str()).ok_or("idl address")?.to_string();
        let mut types = HashMap::new();
        for t in j.get("types").and_then(|t| t.arr()).unwrap_or(&[]) {
            let name = t.get("name").and_then(|n| n.str()).ok_or("type name")?.to_string();
            let ty = t.get("type").ok_or("type body")?;
            match ty.get("kind").and_then(|k| k.str()) {
                Some("struct") => {
                    types.insert(name, TyDef::Struct(parse_fields(ty.get("fields").unwrap_or(&Json::Arr(vec![])))?));
                }
                Some("enum") => {
                    let mut vs = Vec::new();
                    for v in ty.get("variants").and_then(|v| v.arr()).unwrap_or(&[]) {
                        let vn = v.get("name").and_then(|n| n.str()).ok_or("variant")?.to_string();
                        vs.push((vn, parse_fields(v.get("fields").unwrap_or(&Json::Arr(vec![])))?));
                    }
                    types.insert(name, TyDef::Enum(vs));
                }
                _ => {} // type aliases etc. are not needed by the decoder
            }
        }
        let events = j
            .get("events")
            .and_then(|e| e.arr())
            .unwrap_or(&[])
            .iter()
            .filter_map(|e| Some(EvDef { name: e.get("name")?.str()?.to_string(), disc: disc(e.get("discriminator")) }))
            .collect();
        let mut fixed = HashMap::new();
        let mut ixs = Vec::new();
        for i in j.get("instructions").and_then(|e| e.arr()).unwrap_or(&[]) {
            let mut accounts = Vec::new();
            flatten_accounts(i.get("accounts").unwrap_or(&Json::Arr(vec![])), &mut accounts, &mut fixed);
            ixs.push(IxDef {
                name: i.get("name").and_then(|n| n.str()).ok_or("ix name")?.to_string(),
                disc: disc(i.get("discriminator")),
                accounts,
                args: parse_fields(i.get("args").unwrap_or(&Json::Arr(vec![])))?,
            });
        }
        Ok(Idl { address, types, events, ixs, fixed })
    }

    pub fn event_by_disc(&self, d: &[u8]) -> Option<&EvDef> {
        self.events.iter().find(|e| e.disc == d)
    }

    pub fn ix_by_data(&self, data: &[u8]) -> Option<&IxDef> {
        self.ixs.iter().find(|i| !i.disc.is_empty() && data.starts_with(&i.disc))
    }

    /// Decode a struct type by name. Truncated data gives Missing for the remaining fields.
    pub fn decode_struct(&self, name: &str, data: &[u8]) -> Result<(Val, bool), String> {
        let mut r = Rd { b: data, p: 0 };
        match self.types.get(name) {
            Some(TyDef::Struct(fields)) => {
                let (v, trunc) = self.fields(fields, &mut r)?;
                Ok((v, trunc))
            }
            _ => Err(format!("struct {name} not in IDL")),
        }
    }

    fn fields(&self, fields: &[(String, Ty)], r: &mut Rd) -> Result<(Val, bool), String> {
        let mut out = Vec::with_capacity(fields.len());
        let mut trunc = false;
        for (n, t) in fields {
            if trunc || r.p >= r.b.len() {
                trunc = true;
                out.push((n.clone(), Val::Missing));
                continue;
            }
            let save = r.p;
            match self.val(t, r) {
                Ok(v) => out.push((n.clone(), v)),
                Err(_) => {
                    r.p = save;
                    trunc = true;
                    out.push((n.clone(), Val::Missing));
                }
            }
        }
        Ok((Val::Rec(out), trunc))
    }

    fn val(&self, t: &Ty, r: &mut Rd) -> Result<Val, String> {
        Ok(match t {
            Ty::Bool => Val::B(r.take(1)?[0] != 0),
            Ty::U8 => Val::U(r.take(1)?[0] as u128),
            Ty::U16 => Val::U(u16::from_le_bytes(r.arr()?) as u128),
            Ty::U32 => Val::U(u32::from_le_bytes(r.arr()?) as u128),
            Ty::U64 => Val::U(u64::from_le_bytes(r.arr()?) as u128),
            Ty::U128 => Val::U(u128::from_le_bytes(r.arr()?)),
            Ty::I8 => Val::I(r.take(1)?[0] as i8 as i128),
            Ty::I16 => Val::I(i16::from_le_bytes(r.arr()?) as i128),
            Ty::I32 => Val::I(i32::from_le_bytes(r.arr()?) as i128),
            Ty::I64 => Val::I(i64::from_le_bytes(r.arr()?) as i128),
            Ty::I128 => Val::I(i128::from_le_bytes(r.arr()?)),
            Ty::F32 => Val::F(f32::from_le_bytes(r.arr()?) as f64),
            Ty::F64 => Val::F(f64::from_le_bytes(r.arr()?)),
            Ty::Str => {
                let n = u32::from_le_bytes(r.arr()?) as usize;
                Val::S(String::from_utf8_lossy(r.take(n)?).into_owned())
            }
            Ty::Bytes => {
                let n = u32::from_le_bytes(r.arr()?) as usize;
                Val::Bytes(r.take(n)?.to_vec())
            }
            Ty::Key => Val::K(r.arr()?),
            Ty::Vec(inner) => {
                let n = u32::from_le_bytes(r.arr()?) as usize;
                if n > r.b.len() {
                    return Err("vec length exceeds data".into());
                }
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(self.val(inner, r)?);
                }
                Val::List(v)
            }
            Ty::Opt(inner) => match r.take(1)?[0] {
                0 => Val::Nil,
                1 => self.val(inner, r)?,
                x => return Err(format!("bad option tag {x}")),
            },
            Ty::Arr(inner, n) => {
                let mut v = Vec::with_capacity(*n);
                for _ in 0..*n {
                    v.push(self.val(inner, r)?);
                }
                Val::List(v)
            }
            Ty::Def(name) => match self.types.get(name) {
                Some(TyDef::Struct(f)) => {
                    let (v, trunc) = self.fields(f, r)?;
                    if trunc {
                        return Err(format!("nested {name} truncated"));
                    }
                    v
                }
                Some(TyDef::Enum(vs)) => {
                    let tag = r.take(1)?[0] as usize;
                    let (vn, f) = vs.get(tag).ok_or_else(|| format!("bad enum tag {tag} for {name}"))?;
                    let (v, trunc) = self.fields(f, r)?;
                    if trunc {
                        return Err(format!("enum {name} truncated"));
                    }
                    Val::Var(vn.clone(), Box::new(v))
                }
                None => return Err(format!("type {name} not in IDL")),
            },
        })
    }

    /// Encode a record (tests only: builds fixtures from the IDL layout, never from guesses).
    pub fn encode_struct(&self, name: &str, v: &Val) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        match self.types.get(name) {
            Some(TyDef::Struct(f)) => self.enc_fields(f, v, &mut out)?,
            _ => return Err(format!("struct {name} not in IDL")),
        }
        Ok(out)
    }

    fn enc_fields(&self, f: &[(String, Ty)], v: &Val, out: &mut Vec<u8>) -> Result<(), String> {
        for (n, t) in f {
            let x = v.field(n).ok_or_else(|| format!("missing field {n}"))?;
            self.enc(t, x, out)?;
        }
        Ok(())
    }

    fn enc(&self, t: &Ty, v: &Val, out: &mut Vec<u8>) -> Result<(), String> {
        let u = |v: &Val| v.i128().ok_or("expected integer".to_string());
        match t {
            Ty::Bool => out.push(v.bool().ok_or("bool")? as u8),
            Ty::U8 | Ty::I8 => out.push(u(v)? as u8),
            Ty::U16 | Ty::I16 => out.extend_from_slice(&(u(v)? as u16).to_le_bytes()),
            Ty::U32 | Ty::I32 => out.extend_from_slice(&(u(v)? as u32).to_le_bytes()),
            Ty::U64 | Ty::I64 => out.extend_from_slice(&(u(v)? as u64).to_le_bytes()),
            Ty::U128 | Ty::I128 => out.extend_from_slice(&(u(v)? as u128).to_le_bytes()),
            Ty::F32 | Ty::F64 => return Err("float encode unsupported".into()),
            Ty::Str => {
                let Val::S(s) = v else { return Err("string".into()) };
                out.extend_from_slice(&(s.len() as u32).to_le_bytes());
                out.extend_from_slice(s.as_bytes());
            }
            Ty::Bytes => {
                let Val::Bytes(b) = v else { return Err("bytes".into()) };
                out.extend_from_slice(&(b.len() as u32).to_le_bytes());
                out.extend_from_slice(b);
            }
            Ty::Key => out.extend_from_slice(&v.key().ok_or("key")?),
            Ty::Vec(inner) => {
                let Val::List(l) = v else { return Err("list".into()) };
                out.extend_from_slice(&(l.len() as u32).to_le_bytes());
                for x in l {
                    self.enc(inner, x, out)?;
                }
            }
            Ty::Opt(inner) => match v {
                Val::Nil => out.push(0),
                x => {
                    out.push(1);
                    self.enc(inner, x, out)?;
                }
            },
            Ty::Arr(inner, _) => {
                let Val::List(l) = v else { return Err("array".into()) };
                for x in l {
                    self.enc(inner, x, out)?;
                }
            }
            Ty::Def(name) => match self.types.get(name) {
                Some(TyDef::Struct(f)) => self.enc_fields(f, v, out)?,
                Some(TyDef::Enum(vs)) => {
                    let Val::Var(vn, inner) = v else { return Err("enum".into()) };
                    let tag = vs.iter().position(|(n, _)| n == vn).ok_or("variant")?;
                    out.push(tag as u8);
                    self.enc_fields(&vs[tag].1, inner, out)?;
                }
                None => return Err(format!("type {name} missing")),
            },
        }
        Ok(())
    }

    /// Fixture value with defaults for every field of a struct (tests and golden fixtures).
    pub fn default_struct(&self, name: &str) -> Option<Val> {
        match self.types.get(name)? {
            TyDef::Struct(f) => Some(Val::Rec(f.iter().map(|(n, t)| (n.clone(), self.default_val(t))).collect())),
            _ => None,
        }
    }

    fn default_val(&self, t: &Ty) -> Val {
        match t {
            Ty::Bool => Val::B(false),
            Ty::U8 | Ty::U16 | Ty::U32 | Ty::U64 | Ty::U128 => Val::U(0),
            Ty::I8 | Ty::I16 | Ty::I32 | Ty::I64 | Ty::I128 => Val::I(0),
            Ty::F32 | Ty::F64 => Val::F(0.0),
            Ty::Str => Val::S(String::new()),
            Ty::Bytes => Val::Bytes(vec![]),
            Ty::Key => Val::K([0; 32]),
            Ty::Vec(_) => Val::List(vec![]),
            Ty::Opt(_) => Val::Nil,
            Ty::Arr(inner, n) => Val::List((0..*n).map(|_| self.default_val(inner)).collect()),
            Ty::Def(name) => match self.types.get(name) {
                Some(TyDef::Struct(f)) => Val::Rec(f.iter().map(|(n, t)| (n.clone(), self.default_val(t))).collect()),
                Some(TyDef::Enum(vs)) => {
                    Val::Var(vs[0].0.clone(), Box::new(Val::Rec(vs[0].1.iter().map(|(n, t)| (n.clone(), self.default_val(t))).collect())))
                }
                None => Val::Missing,
            },
        }
    }
}

pub fn set_field(v: &mut Val, n: &str, x: Val) {
    if let Val::Rec(f) = v {
        if let Some(slot) = f.iter_mut().find(|(k, _)| k == n) {
            slot.1 = x;
        }
    }
}

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}

impl Rd<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.p + n > self.b.len() {
            return Err("eof".into());
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    fn arr<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.take(N)?.try_into().unwrap())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::codec::anchor_disc;

    pub fn vendor(name: &str) -> String {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("vendor").join(name);
        std::fs::read_to_string(p).expect("vendor IDL missing")
    }

    #[test]
    fn idl_discriminators_match_anchor_rule() {
        // independent check: sha256("event:<Name>")[..8] must equal the IDL value
        for f in ["pump.json", "pump_amm.json"] {
            let idl = Idl::parse(&vendor(f)).unwrap();
            for e in &idl.events {
                assert_eq!(e.disc, anchor_disc("event", &e.name).to_vec(), "{f} {}", e.name);
            }
            for i in &idl.ixs {
                assert_eq!(i.disc, anchor_disc("global", &i.name).to_vec(), "{f} {}", i.name);
            }
        }
    }

    #[test]
    fn roundtrip_and_truncation() {
        let idl = Idl::parse(&vendor("pump.json")).unwrap();
        let mut v = idl.default_struct("TradeEvent").unwrap();
        set_field(&mut v, "sol_amount", Val::U(123));
        set_field(&mut v, "is_buy", Val::B(true));
        set_field(&mut v, "ix_name", Val::S("buy".into()));
        let bytes = idl.encode_struct("TradeEvent", &v).unwrap();
        let (d, trunc) = idl.decode_struct("TradeEvent", &bytes).unwrap();
        assert!(!trunc);
        assert_eq!(d, v);
        // an older event with fewer trailing fields: prefix decodes, the rest is Missing
        let (d2, trunc2) = idl.decode_struct("TradeEvent", &bytes[..8 + 32]).unwrap();
        assert!(trunc2);
        assert_eq!(d2.field("sol_amount").unwrap().u64(), Some(123));
        assert!(d2.field("is_buy").unwrap().is_missing());
    }
}
