//! DEFLATE (RFC 1951) + gzip (RFC 1952) decoder, std only (30 Nov 2026, K14/G9): gRPC message compression lets
//! the same stream fit the home link. Used only for gRPC messages flagged compressed with `grpc-encoding: gzip`.

struct Bits<'a> {
    b: &'a [u8],
    pos: usize,
    bit: u32,
    nbits: u32,
}

impl<'a> Bits<'a> {
    fn need(&mut self, n: u32) -> Result<(), String> {
        while self.nbits < n {
            let byte = *self.b.get(self.pos).ok_or("deflate: unexpected end")?;
            self.pos += 1;
            self.bit |= (byte as u32) << self.nbits;
            self.nbits += 8;
        }
        Ok(())
    }
    fn get(&mut self, n: u32) -> Result<u32, String> {
        if n == 0 {
            return Ok(0);
        }
        self.need(n)?;
        let v = self.bit & ((1u32 << n) - 1);
        self.bit >>= n;
        self.nbits -= n;
        Ok(v)
    }
    fn align(&mut self) {
        let r = self.nbits % 8;
        self.bit >>= r;
        self.nbits -= r;
    }
}

/// canonical Huffman table: counts per length + symbols sorted by code
struct Huff {
    count: [u16; 16],
    sym: Vec<u16>,
}

impl Huff {
    fn new(lens: &[u8]) -> Result<Huff, String> {
        let mut count = [0u16; 16];
        for &l in lens {
            count[l as usize] += 1;
        }
        count[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + count[i - 1];
        }
        let mut sym = vec![0u16; lens.len()];
        for (s, &l) in lens.iter().enumerate() {
            if l != 0 {
                sym[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        Ok(Huff { count, sym })
    }
    fn decode(&self, br: &mut Bits) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= br.get(1)? as i32;
            let c = self.count[len] as i32;
            if code - c < first {
                return Ok(self.sym[(index + (code - first)) as usize]);
            }
            index += c;
            first += c;
            first <<= 1;
            code <<= 1;
        }
        Err("deflate: bad huffman code".into())
    }
}

const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn codes(br: &mut Bits, out: &mut Vec<u8>, lit: &Huff, dist: &Huff) -> Result<(), String> {
    loop {
        let s = lit.decode(br)? as usize;
        if s < 256 {
            out.push(s as u8);
        } else if s == 256 {
            return Ok(());
        } else {
            let i = s - 257;
            if i >= 29 {
                return Err("deflate: bad length symbol".into());
            }
            let len = LBASE[i] as usize + br.get(LEXT[i] as u32)? as usize;
            let d = dist.decode(br)? as usize;
            if d >= 30 {
                return Err("deflate: bad distance symbol".into());
            }
            let dd = DBASE[d] as usize + br.get(DEXT[d] as u32)? as usize;
            if dd > out.len() {
                return Err("deflate: distance too far".into());
            }
            let start = out.len() - dd;
            for k in 0..len {
                let c = out[start + k];
                out.push(c);
            }
        }
    }
}

/// raw DEFLATE stream → bytes
pub fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut br = Bits { b: data, pos: 0, bit: 0, nbits: 0 };
    let mut out = Vec::with_capacity(data.len() * 3);
    loop {
        let last = br.get(1)?;
        match br.get(2)? {
            0 => {
                br.align();
                let len = br.get(16)? as usize;
                let nlen = br.get(16)? as usize;
                if len != (!nlen & 0xffff) {
                    return Err("deflate: stored length mismatch".into());
                }
                // the bit buffer is empty after align + 32 bits read
                let p = br.pos;
                let chunk = data.get(p..p + len).ok_or("deflate: stored block past end")?;
                out.extend_from_slice(chunk);
                br.pos += len;
            }
            1 => {
                let mut l = [0u8; 288];
                l[..144].fill(8);
                l[144..256].fill(9);
                l[256..280].fill(7);
                l[280..].fill(8);
                let lit = Huff::new(&l)?;
                let dist = Huff::new(&[5u8; 30])?;
                codes(&mut br, &mut out, &lit, &dist)?;
            }
            2 => {
                let hlit = br.get(5)? as usize + 257;
                let hdist = br.get(5)? as usize + 1;
                let hclen = br.get(4)? as usize + 4;
                const ORD: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let mut cl = [0u8; 19];
                for &o in ORD.iter().take(hclen) {
                    cl[o] = br.get(3)? as u8;
                }
                let clh = Huff::new(&cl)?;
                let mut lens = vec![0u8; hlit + hdist];
                let mut i = 0;
                while i < hlit + hdist {
                    let s = clh.decode(&mut br)?;
                    match s {
                        0..=15 => {
                            lens[i] = s as u8;
                            i += 1;
                        }
                        16 => {
                            let prev = *lens.get(i.wrapping_sub(1)).ok_or("deflate: repeat without previous")?;
                            for _ in 0..3 + br.get(2)? {
                                *lens.get_mut(i).ok_or("deflate: too many lengths")? = prev;
                                i += 1;
                            }
                        }
                        17 => i += 3 + br.get(3)? as usize,
                        _ => i += 11 + br.get(7)? as usize,
                    }
                }
                if i > hlit + hdist {
                    return Err("deflate: too many lengths".into());
                }
                let lit = Huff::new(&lens[..hlit])?;
                let dist = Huff::new(&lens[hlit..])?;
                codes(&mut br, &mut out, &lit, &dist)?;
            }
            _ => return Err("deflate: bad block type".into()),
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

/// gzip member → bytes (header flags handled; CRC not checked: gRPC frames are already length-checked)
pub fn gunzip(d: &[u8]) -> Result<Vec<u8>, String> {
    if d.len() < 18 || d[0] != 0x1f || d[1] != 0x8b || d[2] != 8 {
        return Err("gzip: bad header".into());
    }
    let flg = d[3];
    let mut p = 10;
    if flg & 4 != 0 {
        let xlen = *d.get(p).ok_or("gzip: short")? as usize | (*d.get(p + 1).ok_or("gzip: short")? as usize) << 8;
        p += 2 + xlen;
    }
    for bit in [8u8, 16] {
        if flg & bit != 0 {
            while *d.get(p).ok_or("gzip: short")? != 0 {
                p += 1;
            }
            p += 1;
        }
    }
    if flg & 2 != 0 {
        p += 2;
    }
    inflate(d.get(p..).ok_or("gzip: short")?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_huffman_hello() {
        // raw deflate of "hello" (zlib level 6, fixed Huffman block)
        assert_eq!(inflate(&[0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00]).unwrap(), b"hello");
    }
    #[test]
    fn stored_block_and_gzip_header() {
        let mut g = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
        g.extend_from_slice(&[0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c']);
        g.extend_from_slice(&[0; 8]);
        assert_eq!(gunzip(&g).unwrap(), b"abc");
    }
    #[test]
    fn back_reference() {
        // "aaaaaaaaaa" = literal 'a' + length 9 distance 1 (fixed Huffman): zlib output 4b 4c 84 01 00
        assert_eq!(inflate(&[0x4b, 0x4c, 0x84, 0x01, 0x00]).unwrap(), b"aaaaaaaaaa");
    }
}
