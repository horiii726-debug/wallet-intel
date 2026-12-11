//! Source-agnostic transaction view. The Yellowstone converter (Step 1, after the gRPC crates are
//! approved) and the RPC `getTransaction` JSON converter (G10) both produce this struct.
//! Field meaning follows yellowstone-grpc-proto `solana-storage.proto` (vendor/).

use crate::codec;
use crate::json::Json;

#[derive(Clone, Debug, PartialEq)]
pub struct CIx {
    pub program_idx: u8,
    pub accounts: Vec<u8>,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IIx {
    pub program_idx: u8,
    pub accounts: Vec<u8>,
    pub data: Vec<u8>,
    pub stack_height: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TxView {
    pub sig: [u8; 64],
    pub slot: u64,
    /// position of the transaction in its block (proto `index`)
    pub tx_index: u64,
    pub block_time: Option<i64>,
    /// local receive clock, ms
    pub recv_ms: u64,
    pub success: bool,
    pub fee: u64,
    /// static keys ++ loaded writable ++ loaded readonly
    pub keys: Vec<[u8; 32]>,
    pub n_signers: usize,
    pub top: Vec<CIx>,
    /// (index of top-level instruction, inner instructions in order)
    pub inner: Vec<(u32, Vec<IIx>)>,
    pub logs: Vec<String>,
    pub pre: Vec<u64>,
    pub post: Vec<u64>,
}

/// One executed instruction with resolved keys. `path` = (top index, inner index or None).
#[derive(Clone, Debug)]
pub struct RawIx {
    pub program: [u8; 32],
    pub accounts: Vec<[u8; 32]>,
    pub acc_idx: Vec<u8>,
    pub data: Vec<u8>,
    pub top: u32,
    pub inner: Option<u32>,
    pub stack_height: Option<u32>,
}

impl TxView {
    pub fn key(&self, i: u8) -> Option<[u8; 32]> {
        self.keys.get(i as usize).copied()
    }

    /// all instructions in execution order: each top-level one followed by its inner ones
    pub fn flatten(&self) -> Vec<RawIx> {
        let mut out = Vec::new();
        for (ti, c) in self.top.iter().enumerate() {
            let res = |idx: &[u8]| idx.iter().filter_map(|&a| self.key(a)).collect::<Vec<_>>();
            if let Some(p) = self.key(c.program_idx) {
                out.push(RawIx { program: p, accounts: res(&c.accounts), acc_idx: c.accounts.clone(), data: c.data.clone(), top: ti as u32, inner: None, stack_height: Some(1) });
            }
            for (idx, list) in &self.inner {
                if *idx as usize != ti {
                    continue;
                }
                for (ii, x) in list.iter().enumerate() {
                    if let Some(p) = self.key(x.program_idx) {
                        out.push(RawIx {
                            program: p,
                            accounts: res(&x.accounts),
                            acc_idx: x.accounts.clone(),
                            data: x.data.clone(),
                            top: ti as u32,
                            inner: Some(ii as u32),
                            stack_height: x.stack_height,
                        });
                    }
                }
            }
        }
        out
    }

    /// Compact binary form for the raw layer (≤ 48 h retention).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut o = Vec::new();
        o.extend_from_slice(&self.sig);
        for x in [self.slot, self.tx_index, self.recv_ms, self.fee] {
            o.extend_from_slice(&x.to_le_bytes());
        }
        o.push(self.block_time.is_some() as u8);
        o.extend_from_slice(&self.block_time.unwrap_or(0).to_le_bytes());
        o.push(self.success as u8);
        o.extend_from_slice(&(self.n_signers as u32).to_le_bytes());
        put_u32(&mut o, self.keys.len());
        for k in &self.keys {
            o.extend_from_slice(k);
        }
        put_u32(&mut o, self.top.len());
        for c in &self.top {
            o.push(c.program_idx);
            put_bytes(&mut o, &c.accounts);
            put_bytes(&mut o, &c.data);
        }
        put_u32(&mut o, self.inner.len());
        for (i, list) in &self.inner {
            o.extend_from_slice(&i.to_le_bytes());
            put_u32(&mut o, list.len());
            for x in list {
                o.push(x.program_idx);
                put_bytes(&mut o, &x.accounts);
                put_bytes(&mut o, &x.data);
                o.push(x.stack_height.is_some() as u8);
                o.extend_from_slice(&x.stack_height.unwrap_or(0).to_le_bytes());
            }
        }
        put_u32(&mut o, self.logs.len());
        for l in &self.logs {
            put_bytes(&mut o, l.as_bytes());
        }
        for v in [&self.pre, &self.post] {
            put_u32(&mut o, v.len());
            for x in v {
                o.extend_from_slice(&x.to_le_bytes());
            }
        }
        o
    }

    pub fn from_bytes(b: &[u8]) -> Option<TxView> {
        let mut r = R { b, p: 0 };
        let sig: [u8; 64] = r.take(64)?.try_into().ok()?;
        let (slot, tx_index, recv_ms, fee) = (r.u64()?, r.u64()?, r.u64()?, r.u64()?);
        let has_bt = r.u8()? == 1;
        let bt = r.u64()? as i64;
        let success = r.u8()? == 1;
        let n_signers = r.u32()? as usize;
        let nk = r.u32()? as usize;
        let mut keys = Vec::with_capacity(nk);
        for _ in 0..nk {
            keys.push(r.take(32)?.try_into().ok()?);
        }
        let nt = r.u32()? as usize;
        let mut top = Vec::with_capacity(nt);
        for _ in 0..nt {
            top.push(CIx { program_idx: r.u8()?, accounts: r.bytes()?, data: r.bytes()? });
        }
        let ni = r.u32()? as usize;
        let mut inner = Vec::with_capacity(ni);
        for _ in 0..ni {
            let idx = r.u32()?;
            let n = r.u32()? as usize;
            let mut list = Vec::with_capacity(n);
            for _ in 0..n {
                let (pi, acc, data) = (r.u8()?, r.bytes()?, r.bytes()?);
                let has = r.u8()? == 1;
                let sh = r.u32()?;
                list.push(IIx { program_idx: pi, accounts: acc, data, stack_height: if has { Some(sh) } else { None } });
            }
            inner.push((idx, list));
        }
        let nl = r.u32()? as usize;
        let mut logs = Vec::with_capacity(nl);
        for _ in 0..nl {
            logs.push(String::from_utf8(r.bytes()?).ok()?);
        }
        let mut bal = [Vec::new(), Vec::new()];
        for v in &mut bal {
            let n = r.u32()? as usize;
            for _ in 0..n {
                v.push(r.u64()?);
            }
        }
        let [pre, post] = bal;
        Some(TxView { sig, slot, tx_index, block_time: if has_bt { Some(bt) } else { None }, recv_ms, success, fee, keys, n_signers, top, inner, logs, pre, post })
    }

    /// RPC `getTransaction` with `encoding: "json"` → TxView (G10 independent check).
    /// `recv_ms` is set to 0: the RPC has no local receive clock.
    pub fn from_rpc_json(result: &Json) -> Result<TxView, String> {
        let tx = result.get("transaction").ok_or("no transaction")?;
        let msg = tx.get("message").ok_or("no message")?;
        let meta = result.get("meta").ok_or("no meta")?;
        let sig_s = tx.get("signatures").and_then(|s| s.arr()).and_then(|a| a.first()).and_then(|s| s.str()).ok_or("no signature")?;
        let sig: [u8; 64] = codec::b58_decode(sig_s).ok_or("bad sig")?.try_into().map_err(|_| "sig len")?;
        let mut keys: Vec<[u8; 32]> = Vec::new();
        for k in msg.get("accountKeys").and_then(|a| a.arr()).ok_or("no keys")? {
            keys.push(codec::key32(k.str().ok_or("key str")?).ok_or("bad key")?);
        }
        if let Some(la) = meta.get("loadedAddresses") {
            for part in ["writable", "readonly"] {
                for k in la.get(part).and_then(|a| a.arr()).unwrap_or(&[]) {
                    keys.push(codec::key32(k.str().ok_or("key str")?).ok_or("bad key")?);
                }
            }
        }
        let n_signers = msg.get("header").and_then(|h| h.get("numRequiredSignatures")).and_then(|n| n.u64()).ok_or("header")? as usize;
        let ix_of = |x: &Json| -> Result<(u8, Vec<u8>, Vec<u8>), String> {
            let pi = x.get("programIdIndex").and_then(|n| n.u64()).ok_or("programIdIndex")? as u8;
            let acc = x.get("accounts").and_then(|a| a.arr()).ok_or("accounts")?.iter().filter_map(|n| n.u64()).map(|n| n as u8).collect();
            let data = codec::b58_decode(x.get("data").and_then(|d| d.str()).ok_or("data")?).ok_or("bad data")?;
            Ok((pi, acc, data))
        };
        let mut top = Vec::new();
        for x in msg.get("instructions").and_then(|a| a.arr()).ok_or("instructions")? {
            let (program_idx, accounts, data) = ix_of(x)?;
            top.push(CIx { program_idx, accounts, data });
        }
        let mut inner = Vec::new();
        for g in meta.get("innerInstructions").and_then(|a| a.arr()).unwrap_or(&[]) {
            let idx = g.get("index").and_then(|n| n.u64()).ok_or("inner index")? as u32;
            let mut list = Vec::new();
            for x in g.get("instructions").and_then(|a| a.arr()).unwrap_or(&[]) {
                let (program_idx, accounts, data) = ix_of(x)?;
                let sh = x.get("stackHeight").and_then(|n| n.u64()).map(|n| n as u32);
                list.push(IIx { program_idx, accounts, data, stack_height: sh });
            }
            inner.push((idx, list));
        }
        let nums = |k: &str| -> Vec<u64> { meta.get(k).and_then(|a| a.arr()).unwrap_or(&[]).iter().filter_map(|n| n.u64()).collect() };
        Ok(TxView {
            sig,
            slot: result.get("slot").and_then(|n| n.u64()).ok_or("slot")?,
            tx_index: u64::MAX, // not returned by getTransaction
            block_time: result.get("blockTime").and_then(|n| n.i64()),
            recv_ms: 0,
            success: meta.get("err").is_none_or(|e| e.is_null()),
            fee: meta.get("fee").and_then(|n| n.u64()).unwrap_or(0),
            keys,
            n_signers,
            top,
            inner,
            logs: meta.get("logMessages").and_then(|a| a.arr()).unwrap_or(&[]).iter().filter_map(|s| s.str().map(String::from)).collect(),
            pre: nums("preBalances"),
            post: nums("postBalances"),
        })
    }
}

fn put_u32(o: &mut Vec<u8>, n: usize) {
    o.extend_from_slice(&(n as u32).to_le_bytes());
}

fn put_bytes(o: &mut Vec<u8>, b: &[u8]) {
    put_u32(o, b.len());
    o.extend_from_slice(b);
}

struct R<'a> {
    b: &'a [u8],
    p: usize,
}

impl R<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.p..self.p + n)?;
        self.p += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.u32()? as usize;
        Some(self.take(n)?.to_vec())
    }
}
