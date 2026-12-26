//! An independent, slow, checked bzip2 reader: every block's header facts, symbols and bits.
//! Nothing here is shared with the decoder under study, so a capture is also a cross-check of it.

pub struct R<'a> {
    pub d: &'a [u8],
    pub at: usize,
}
impl R<'_> {
    pub fn bit(&mut self) -> u32 {
        let b = self.d.get(self.at >> 3).map_or(0, |b| b >> (7 - (self.at & 7)) & 1);
        self.at += 1;
        b as u32
    }
    pub fn bits(&mut self, n: u32) -> u64 {
        (0..n).fold(0, |a, _| a << 1 | self.bit() as u64)
    }
}

#[derive(Default, Clone)]
pub struct Block {
    pub level: u32,
    pub start_bit: usize,
    pub data_bit: usize,
    pub end_bit: usize,
    pub sel_bits: usize,
    pub len_bits: usize,
    pub orig_ptr: u32,
    pub seq: Vec<u8>,
    pub lens: Vec<Vec<u8>>,
    pub sel: Vec<u8>,
    /// symbols, the end excluded
    pub syms: Vec<u16>,
    /// the length in bits of each symbol's code, the end's last
    pub bits: Vec<u8>,
}

impl Block {
    pub fn alpha(&self) -> usize {
        self.seq.len() + 2
    }
}

/// Every block of every stream
pub fn blocks(d: &[u8]) -> Vec<Block> {
    let mut r = R { d, at: 0 };
    let mut out = Vec::new();
    while r.at / 8 + 4 <= d.len() {
        assert_eq!(r.bits(24), 0x42_5a68, "stream magic at bit {}", r.at);
        let level = r.bits(8) as u32 - 48;
        loop {
            let start_bit = r.at;
            let m = r.bits(48);
            if m == 0x1772_4538_5090 {
                r.bits(32);
                r.at = r.at.div_ceil(8) * 8;
                break;
            }
            assert_eq!(m, 0x3141_5926_5359, "block magic at bit {start_bit}");
            r.bits(32);
            assert_eq!(r.bit(), 0);
            let mut b = Block { level, start_bit, orig_ptr: r.bits(24) as u32, ..Default::default() };
            let used = r.bits(16);
            for i in 0..16 {
                if used >> (15 - i) & 1 == 1 {
                    let w = r.bits(16);
                    b.seq.extend((0..16).filter(|j| w >> (15 - j) & 1 == 1).map(|j| (i * 16 + j) as u8));
                }
            }
            let ng = r.bits(3) as usize;
            let ns = r.bits(15) as usize;
            let s0 = r.at;
            let mut mtf: Vec<u8> = (0..ng as u8).collect();
            for _ in 0..ns {
                let mut j = 0;
                while r.bit() == 1 {
                    j += 1;
                }
                let v = mtf.remove(j);
                mtf.insert(0, v);
                b.sel.push(v);
            }
            b.sel_bits = r.at - s0;
            let l0 = r.at;
            let alpha = b.alpha();
            for _ in 0..ng {
                let mut l = r.bits(5) as i32;
                let mut v = Vec::with_capacity(alpha);
                for _ in 0..alpha {
                    while r.bit() == 1 {
                        l += if r.bit() == 0 { 1 } else { -1 };
                    }
                    assert!((1..=20).contains(&l));
                    v.push(l as u8);
                }
                b.lens.push(v);
            }
            b.len_bits = r.at - l0;
            b.data_bit = r.at;
            let tabs: Vec<_> = b.lens.iter().map(|l| Canon::new(l)).collect();
            'data: for &g in &b.sel {
                for _ in 0..50 {
                    let (s, n) = tabs[g as usize].decode(&mut r);
                    b.bits.push(n);
                    if s as usize == alpha - 1 {
                        break 'data;
                    }
                    b.syms.push(s);
                }
            }
            b.end_bit = r.at;
            b.sel.truncate(b.bits.len().div_ceil(50));
            out.push(b);
        }
    }
    out
}

pub struct Canon {
    /// `(first code, first index, count)` of each length
    by_len: [(u32, u32, u32); 21],
    perm: Vec<u16>,
}
impl Canon {
    pub fn new(lens: &[u8]) -> Self {
        let mut by_len = [(0, 0, 0); 21];
        let mut perm = Vec::new();
        let mut code = 0u32;
        for l in 1..=20u8 {
            let first = perm.len() as u32;
            perm.extend((0..lens.len()).filter(|&s| lens[s] == l).map(|s| s as u16));
            let n = perm.len() as u32 - first;
            by_len[l as usize] = (code, first, n);
            code = (code + n) << 1;
        }
        Self { by_len, perm }
    }
    pub fn decode(&self, r: &mut R) -> (u16, u8) {
        let mut c = 0;
        for l in 1..=20 {
            c = c << 1 | r.bit();
            let (first, idx, n) = self.by_len[l];
            if c < first + n && c >= first {
                return (self.perm[(idx + c - first) as usize], l as u8);
            }
        }
        panic!("bad code");
    }
    /// each symbol's `(code, length)`
    pub fn codes(&self, alpha: usize) -> Vec<(u32, u8)> {
        let mut out = vec![(0, 0); alpha];
        for l in 1..=20 {
            let (first, idx, n) = self.by_len[l];
            for k in 0..n {
                out[self.perm[(idx + k) as usize] as usize] = (first + k, l as u8);
            }
        }
        out
    }
}

/// A block's maximal runs, `(byte, rows)`, with the leading run of front symbols as the first
pub fn runs(b: &Block) -> Vec<(u8, u32)> {
    let mut list = b.seq.clone();
    let mut out: Vec<(u8, u32)> = Vec::new();
    let (mut place, mut w) = (1u32, 0u32);
    for &s in &b.syms {
        if s < 2 {
            w += place << s;
            place <<= 1;
        } else {
            if w > 0 {
                match out.last_mut() {
                    Some(r) => r.1 += w,
                    None => out.push((list[0], w)),
                }
            }
            (place, w) = (1, 0);
            let c = list.remove(s as usize - 1);
            list.insert(0, c);
            out.push((c, 1));
        }
    }
    if w > 0 {
        match out.last_mut() {
            Some(r) => r.1 += w,
            None => out.push((list[0], w)),
        }
    }
    out
}
