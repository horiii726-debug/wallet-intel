//! Minimal HTTP/2 cleartext (h2c, prior knowledge) client for one gRPC call, std only.
//! Header block: HPACK literal-without-indexing, no Huffman (RFC 7541 §6.2.2). Server header
//! blocks are not decoded (only END_STREAM / RST / GOAWAY are acted on).

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct H2 {
    s: TcpStream,
    /// 30 Nov (K14): every write goes through this lock, so a reader thread and the main thread can both write
    pub w: Arc<Mutex<TcpStream>>,
    rbuf: Vec<u8>,
    grpc: Vec<u8>,
    unacked: u32,
    pub closed: bool,
    pub bytes_in: u64,
    /// printable text of the last server header block (grpc-status / grpc-message are often literal)
    pub last_headers: String,
    /// gRPC messages that arrived compressed
    pub compressed: u64,
}

fn frame(t: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(9 + payload.len());
    let l = payload.len() as u32;
    f.extend_from_slice(&[(l >> 16) as u8, (l >> 8) as u8, l as u8, t, flags]);
    f.extend_from_slice(&(stream & 0x7fff_ffff).to_be_bytes());
    f.extend_from_slice(payload);
    f
}

fn hpack_int(v: usize, prefix_bits: u8, first: u8, out: &mut Vec<u8>) {
    let max = (1usize << prefix_bits) - 1;
    if v < max {
        out.push(first | v as u8);
    } else {
        out.push(first | max as u8);
        let mut r = v - max;
        while r >= 128 {
            out.push((r % 128 + 128) as u8);
            r /= 128;
        }
        out.push(r as u8);
    }
}

fn hpack_lit(name: &str, value: &str, out: &mut Vec<u8>) {
    out.push(0x00); // literal without indexing, new name
    hpack_int(name.len(), 7, 0, out);
    out.extend_from_slice(name.as_bytes());
    hpack_int(value.len(), 7, 0, out);
    out.extend_from_slice(value.as_bytes());
}

/// send one gRPC message on stream 1 through a shared writer (used while a reader thread owns the H2)
pub fn send_on(w: &Arc<Mutex<TcpStream>>, msg: &[u8]) -> io::Result<()> {
    let mut g = w.lock().map_err(|_| io::Error::other("h2 writer lock poisoned"))?;
    g.write_all(&frame(0, 0, 1, &grpc_frame(msg)))?;
    g.flush()
}

/// polite close through a shared writer (RST_STREAM CANCEL + GOAWAY NO_ERROR + TCP shutdown); a reader thread
/// blocked in `read` wakes up with an error, so the provider slot is freed at once (1 connection allowed)
pub fn close_on(w: &Arc<Mutex<TcpStream>>) {
    if let Ok(mut g) = w.lock() {
        let mut b = frame(3, 0, 1, &8u32.to_be_bytes());
        let mut ga = 1u32.to_be_bytes().to_vec();
        ga.extend_from_slice(&0u32.to_be_bytes());
        b.extend(frame(7, 0, 0, &ga));
        let _ = g.write_all(&b);
        let _ = g.flush();
        let _ = g.shutdown(std::net::Shutdown::Both);
    }
}

pub fn grpc_frame(msg: &[u8]) -> Vec<u8> {
    let mut v = vec![0u8];
    v.extend_from_slice(&(msg.len() as u32).to_be_bytes());
    v.extend_from_slice(msg);
    v
}

impl H2 {
    pub fn connect(addr: &str, path: &str, headers: &[(String, String)], first_msg: &[u8], end_stream: bool) -> io::Result<H2> {
        let s = TcpStream::connect(addr)?;
        s.set_nodelay(true)?;
        s.set_read_timeout(Some(Duration::from_secs(30)))?;
        let w = Arc::new(Mutex::new(s.try_clone()?));
        let h = H2 { s, w, rbuf: Vec::new(), grpc: Vec::new(), unacked: 0, closed: false, bytes_in: 0, last_headers: String::new(), compressed: 0 };
        let mut out = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".to_vec();
        let mut settings = Vec::new();
        settings.extend_from_slice(&[0x00, 0x02, 0, 0, 0, 0]); // ENABLE_PUSH = 0
        settings.extend_from_slice(&[0x00, 0x04, 0x7f, 0xff, 0xff, 0xff]); // INITIAL_WINDOW_SIZE
        out.extend(frame(4, 0, 0, &settings));
        out.extend(frame(8, 0, 0, &0x7fff_0000u32.to_be_bytes())); // connection window
        let mut hb = Vec::new();
        hpack_lit(":method", "POST", &mut hb);
        hpack_lit(":scheme", "http", &mut hb);
        hpack_lit(":path", path, &mut hb);
        hpack_lit(":authority", addr, &mut hb);
        hpack_lit("content-type", "application/grpc", &mut hb);
        hpack_lit("te", "trailers", &mut hb);
        for (k, v) in headers {
            hpack_lit(k, v, &mut hb);
        }
        out.extend(frame(1, 0x4, 1, &hb));
        out.extend(frame(0, if end_stream { 0x1 } else { 0 }, 1, &grpc_frame(first_msg)));
        h.write(&out)?;
        Ok(h)
    }

    fn write(&self, b: &[u8]) -> io::Result<()> {
        let mut w = self.w.lock().map_err(|_| io::Error::other("h2 writer lock poisoned"))?;
        w.write_all(b)?;
        w.flush()
    }

    pub fn send_msg(&mut self, msg: &[u8]) -> io::Result<()> {
        self.write(&frame(0, 0, 1, &grpc_frame(msg)))
    }

    fn fill(&mut self, need: usize) -> io::Result<()> {
        let mut tmp = [0u8; 65536];
        while self.rbuf.len() < need {
            let n = self.s.read(&mut tmp)?;
            if n == 0 {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "connection closed"));
            }
            self.bytes_in += n as u64;
            self.rbuf.extend_from_slice(&tmp[..n]);
        }
        Ok(())
    }

    /// Next complete gRPC message on stream 1; Ok(None) when the server ended the stream.
    pub fn next_message(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            if self.grpc.len() >= 5 {
                let n = u32::from_be_bytes(self.grpc[1..5].try_into().unwrap()) as usize;
                if self.grpc.len() >= 5 + n {
                    let flag = self.grpc[0];
                    let m = self.grpc[5..5 + n].to_vec();
                    self.grpc.drain(..5 + n);
                    if flag != 0 {
                        // 30 Nov (G9): gzip-compressed message (we send grpc-accept-encoding: gzip)
                        self.compressed += 1;
                        return crate::inflate::gunzip(&m).map(Some).map_err(io::Error::other);
                    }
                    return Ok(Some(m));
                }
            }
            if self.closed {
                return Ok(None);
            }
            self.fill(9)?;
            let len = (self.rbuf[0] as usize) << 16 | (self.rbuf[1] as usize) << 8 | self.rbuf[2] as usize;
            let (t, flags) = (self.rbuf[3], self.rbuf[4]);
            let stream = u32::from_be_bytes(self.rbuf[5..9].try_into().unwrap()) & 0x7fff_ffff;
            self.fill(9 + len)?;
            let payload: Vec<u8> = self.rbuf[9..9 + len].to_vec();
            self.rbuf.drain(..9 + len);
            match t {
                0 => {
                    let mut p = &payload[..];
                    if flags & 0x8 != 0 && !p.is_empty() {
                        let pad = p[0] as usize;
                        p = &p[1..p.len().saturating_sub(pad)];
                    }
                    self.grpc.extend_from_slice(p);
                    self.unacked += len as u32;
                    if self.unacked > 1 << 20 {
                        let inc = self.unacked.to_be_bytes();
                        let mut w = frame(8, 0, 0, &inc);
                        w.extend(frame(8, 0, stream, &inc));
                        self.write(&w)?;
                        self.unacked = 0;
                    }
                    if flags & 0x1 != 0 {
                        self.closed = true;
                    }
                }
                1 | 9 => {
                    self.last_headers = payload.iter().map(|&c| if (32..127).contains(&c) { c as char } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
                    if flags & 0x1 != 0 && stream != 0 {
                        self.closed = true;
                    }
                }
                3 => {
                    let code = payload.get(0..4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()));
                    return Err(io::Error::other(format!("RST_STREAM error code {code}")));
                }
                4 => {
                    if flags & 0x1 == 0 {
                        self.write(&frame(4, 0x1, 0, &[]))?;
                    }
                }
                6 => {
                    if flags & 0x1 == 0 {
                        self.write(&frame(6, 0x1, 0, &payload))?;
                    }
                }
                7 => {
                    let code = payload.get(4..8).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()));
                    let msg = String::from_utf8_lossy(payload.get(8..).unwrap_or(&[])).into_owned();
                    return Err(io::Error::other(format!("GOAWAY code {code} {msg}")));
                }
                _ => {}
            }
        }
    }
}

/// 30 Nov fix: always close politely (RST_STREAM CANCEL on stream 1 + GOAWAY + TCP shutdown) so the provider
/// frees the connection slot. Hard kills left a stale "Live 1" session that blocked every new connect.
impl Drop for H2 {
    fn drop(&mut self) {
        let mut w = frame(3, 0, 1, &8u32.to_be_bytes());
        let mut ga = 1u32.to_be_bytes().to_vec(); // last stream id
        ga.extend_from_slice(&0u32.to_be_bytes()); // NO_ERROR
        w.extend(frame(7, 0, 0, &ga));
        let _ = self.write(&w);
        
        let _ = self.s.shutdown(std::net::Shutdown::Both);
    }
}

// ---------- protobuf helpers ----------

pub fn pb_varint(mut v: u64, out: &mut Vec<u8>) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

pub fn pb_key(field: u32, wt: u8, out: &mut Vec<u8>) {
    pb_varint(((field as u64) << 3) | wt as u64, out);
}

pub fn pb_bytes(field: u32, b: &[u8], out: &mut Vec<u8>) {
    pb_key(field, 2, out);
    pb_varint(b.len() as u64, out);
    out.extend_from_slice(b);
}

pub fn pb_uint(field: u32, v: u64, out: &mut Vec<u8>) {
    pb_key(field, 0, out);
    pb_varint(v, out);
}

#[derive(Debug, Clone, Copy)]
pub enum PbVal<'a> {
    V(u64),
    B(&'a [u8]),
    F64(u64),
    F32(u32),
}

/// iterate (field, value) of a protobuf message; None on malformed input
pub fn pb_fields(mut b: &[u8]) -> Option<Vec<(u32, PbVal<'_>)>> {
    let mut out = Vec::new();
    let rd = |b: &mut &[u8]| -> Option<u64> {
        let mut v = 0u64;
        for i in 0..10 {
            let x = *b.get(i)?;
            v |= ((x & 0x7f) as u64) << (7 * i);
            if x < 0x80 {
                *b = &b[i + 1..];
                return Some(v);
            }
        }
        None
    };
    while !b.is_empty() {
        let k = rd(&mut b)?;
        let (f, wt) = ((k >> 3) as u32, (k & 7) as u8);
        let v = match wt {
            0 => PbVal::V(rd(&mut b)?),
            1 => {
                let x = u64::from_le_bytes(b.get(..8)?.try_into().ok()?);
                b = &b[8..];
                PbVal::F64(x)
            }
            2 => {
                let n = rd(&mut b)? as usize;
                let x = b.get(..n)?;
                b = &b[n..];
                PbVal::B(x)
            }
            5 => {
                let x = u32::from_le_bytes(b.get(..4)?.try_into().ok()?);
                b = &b[4..];
                PbVal::F32(x)
            }
            _ => return None,
        };
        out.push((f, v));
    }
    Some(out)
}

/// packed or unpacked repeated varints
pub fn pb_packed(v: &PbVal) -> Vec<u64> {
    match v {
        PbVal::V(x) => vec![*x],
        PbVal::B(b) => {
            let mut out = Vec::new();
            let mut s = *b;
            while !s.is_empty() {
                let mut v = 0u64;
                let mut i = 0;
                loop {
                    let Some(&x) = s.get(i) else { return out };
                    v |= ((x & 0x7f) as u64) << (7 * i);
                    i += 1;
                    if x < 0x80 {
                        break;
                    }
                }
                s = &s[i..];
                out.push(v);
            }
            out
        }
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pb_roundtrip() {
        let mut m = Vec::new();
        pb_uint(6, 1, &mut m);
        pb_bytes(3, b"abc", &mut m);
        pb_uint(11, 300, &mut m);
        let f = pb_fields(&m).unwrap();
        assert_eq!(f.len(), 3);
        assert!(matches!(f[2], (11, PbVal::V(300))));
        let mut packed = Vec::new();
        pb_varint(1, &mut packed);
        pb_varint(300, &mut packed);
        assert_eq!(pb_packed(&PbVal::B(&packed)), vec![1, 300]);
        let mut h = Vec::new();
        hpack_int(300, 7, 0, &mut h);
        assert_eq!(h, vec![127, 173, 1]);
    }
}
