//! Real-data kernel `k_a1_huff2` (v2): `src/huff.rs`-faithful 4-lookup unrolled batches!
//! 430/431 Wikidata blocks (24,979,255 syms), decoded into byte buffers (no hash in hot loop;
//! full byte-for-byte buffer parity verified BEFORE timing!).
//!   Arm 0: 1-block `B=10 u32` (24 KiB/blk, 4-lookup batch/refill)
//!   Arm 1: 2-block interleaved `B=9  u32` (24 KiB total L1d, 4-lookup batch/refill)
//!   Arm 2: 2-block interleaved `B=10 u16` (24 KiB total L1d, s1<32 & s2<16)
//!   Arm 3: 2-block interleaved `B=10 u32` (48 KiB total — L1d-spill control)

use std::time::Instant;

struct BlockRaw {
    data: Vec<u8>,
    bit_offset: usize,
    sels: Vec<u8>,
    all_lens: Vec<Vec<u8>>,
    eob: u16,
    max_syms: usize,
}

#[derive(Clone, Copy)]
struct BitBuf {
    pos: usize,
    acc: u64,
    live: u32,
}

impl BitBuf {
    #[inline(always)]
    fn new(data: &[u8], bit_pos: usize) -> Self {
        let mut b = Self { pos: bit_pos >> 3, acc: 0, live: 0 };
        b.refill(data);
        let skip = (bit_pos & 7) as u32;
        if skip > 0 {
            b.acc <<= skip;
            b.live -= skip;
        }
        b
    }
    #[inline(always)]
    fn refill(&mut self, data: &[u8]) {
        if self.pos + 8 <= data.len() {
            let word = u64::from_be_bytes(data[self.pos..self.pos + 8].try_into().unwrap());
            let shift = 64 - self.live;
            let bytes = (shift >> 3) as usize;
            self.acc |= (word >> (self.live & 63)) & (!0u64 >> (self.live & 63));
            self.pos += bytes;
            self.live += (bytes as u32) << 3;
        } else {
            while self.live <= 56 && self.pos < data.len() {
                self.acc |= (data[self.pos] as u64) << (56 - self.live);
                self.pos += 1;
                self.live += 8;
            }
        }
    }
    #[inline(always)]
    fn peek(&self, bits: u32) -> usize {
        (self.acc >> (64 - bits)) as usize
    }
    #[inline(always)]
    fn skip(&mut self, bits: u32) {
        self.acc <<= bits;
        self.live -= bits;
    }
}

struct TableU32 {
    lut: Vec<u32>,
    limit: [i32; 24],
    base: [i32; 24],
    perm: [u16; 258],
    min_l: u32,
}

impl TableU32 {
    fn build(lens: &[u8], bits: u32) -> Self {
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let mut counts = [0i32; 24];
        let mut min_l = 23u32;
        let mut max_l = 0u32;
        for &l in lens { counts[l as usize] += 1; min_l = min_l.min(l as u32); max_l = max_l.max(l as u32); }
        let mut base = [0i32; 24];
        let mut pos = [0usize; 24];
        let mut acc = 0i32;
        for i in 1..24 { base[i] = acc; pos[i] = acc as usize; acc += counts[i]; }
        let mut perm = [0u16; 258];
        for (j, &l) in lens.iter().enumerate() { perm[pos[l as usize]] = j as u16; pos[l as usize] += 1; }
        let mut limit = [0i32; 24];
        let mut v = 0i32;
        for i in min_l as usize..=max_l as usize { v += counts[i]; limit[i] = v - 1; v <<= 1; }
        for i in min_l as usize + 1..=max_l as usize { base[i] = ((limit[i - 1] + 1) << 1) - base[i]; }
        let size = 1usize << bits;
        let mut lut = vec![0u32; size];
        let mut a = 0i64;
        let mut filled = 0usize;
        // Pack: cnt<<24 | s2<<16 | s1<<8 | len
        for zn in min_l..=max_l.min(bits) {
            let hi = (limit[zn as usize] as i64).min((1i64 << zn) - 1);
            let sh = (bits - zn) as usize;
            for p in a..=hi {
                let sym = perm[(p as i32 - base[zn as usize]) as usize];
                let lo_i = (p as usize) << sh;
                let hi_i = ((p + 1) as usize) << sh;
                if sym <= 255 && sym != eob {
                    lut[lo_i..hi_i].fill((1u32 << 24) | ((sym as u32) << 8) | zn);
                }
                filled = hi_i;
            }
            a = 2 * a.max(hi + 1);
        }
        let mask = size - 1;
        let max_l1 = bits.saturating_sub(min_l);
        if max_l1 >= min_l {
            for w in 0..filled {
                let e = lut[w];
                if (e >> 24) != 1 { continue; }
                let l1 = e & 0xFF;
                if l1 > max_l1 { continue; }
                let e2 = lut[(w << l1) & mask];
                if (e2 >> 24) != 1 { continue; }
                let l2 = e2 & 0xFF;
                if l1 + l2 > bits { continue; }
                lut[w] = (2u32 << 24) | (((e2 >> 8) & 0xFF) << 16) | (((e >> 8) & 0xFF) << 8) | (l1 + l2);
            }
        }
        Self { lut, limit, base, perm, min_l }
    }

    #[cold]
    #[inline(never)]
    fn decode_slow(&self, br: &mut BitBuf, data: &[u8]) -> u16 {
        let mut zn = self.min_l as usize;
        if br.live < 24 { br.refill(data); }
        let mut zvec = br.peek(zn as u32) as i32;
        br.skip(zn as u32);
        while zvec > self.limit[zn] {
            if br.live < 1 { br.refill(data); }
            zn += 1;
            zvec = (zvec << 1) | (br.peek(1) as i32);
            br.skip(1);
        }
        self.perm[(zvec - self.base[zn]) as usize]
    }
}

struct TableU16 {
    lut: Vec<u16>,
    limit: [i32; 24],
    base: [i32; 24],
    perm: [u16; 258],
    min_l: u32,
}

impl TableU16 {
    fn build(lens: &[u8], bits: u32) -> Self {
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let mut counts = [0i32; 24];
        let mut min_l = 23u32;
        let mut max_l = 0u32;
        for &l in lens { counts[l as usize] += 1; min_l = min_l.min(l as u32); max_l = max_l.max(l as u32); }
        let mut base = [0i32; 24];
        let mut pos = [0usize; 24];
        let mut acc = 0i32;
        for i in 1..24 { base[i] = acc; pos[i] = acc as usize; acc += counts[i]; }
        let mut perm = [0u16; 258];
        for (j, &l) in lens.iter().enumerate() { perm[pos[l as usize]] = j as u16; pos[l as usize] += 1; }
        let mut limit = [0i32; 24];
        let mut v = 0i32;
        for i in min_l as usize..=max_l as usize { v += counts[i]; limit[i] = v - 1; v <<= 1; }
        for i in min_l as usize + 1..=max_l as usize { base[i] = ((limit[i - 1] + 1) << 1) - base[i]; }
        let size = 1usize << bits;
        let mut lut = vec![0u16; size];
        let mut a = 0i64;
        let mut filled = 0usize;
        for zn in min_l..=max_l.min(bits) {
            let hi = (limit[zn as usize] as i64).min((1i64 << zn) - 1);
            let sh = (bits - zn) as usize;
            for p in a..=hi {
                let sym = perm[(p as i32 - base[zn as usize]) as usize];
                let lo_i = (p as usize) << sh;
                let hi_i = ((p + 1) as usize) << sh;
                if sym <= 255 && sym != eob {
                    lut[lo_i..hi_i].fill((sym << 4) | (zn as u16));
                }
                filled = hi_i;
            }
            a = 2 * a.max(hi + 1);
        }
        let mask = size - 1;
        let max_l1 = bits.saturating_sub(min_l);
        if max_l1 >= min_l {
            for w in 0..filled {
                let e = lut[w];
                if e == 0 || (e & 0x8000) != 0 { continue; }
                let s1 = (e >> 4) as u32;
                let l1 = (e & 0xF) as u32;
                if l1 > max_l1 || s1 >= 32 { continue; }
                let e2 = lut[(w << l1) & mask];
                if e2 == 0 || (e2 & 0x8000) != 0 { continue; }
                let s2 = (e2 >> 4) as u32;
                let l2 = (e2 & 0xF) as u32;
                if l1 + l2 > bits || s2 >= 16 { continue; }
                lut[w] = (0x8000 | (s1 << 10) | (s2 << 6) | (l1 + l2)) as u16;
            }
        }
        Self { lut, limit, base, perm, min_l }
    }

    #[cold]
    #[inline(never)]
    fn decode_slow(&self, br: &mut BitBuf, data: &[u8]) -> u16 {
        let mut zn = self.min_l as usize;
        if br.live < 24 { br.refill(data); }
        let mut zvec = br.peek(zn as u32) as i32;
        br.skip(zn as u32);
        while zvec > self.limit[zn] {
            if br.live < 1 { br.refill(data); }
            zn += 1;
            zvec = (zvec << 1) | (br.peek(1) as i32);
            br.skip(1);
        }
        self.perm[(zvec - self.base[zn]) as usize]
    }
}

fn parse_blocks(corpus: &[u8]) -> Vec<BlockRaw> {
    struct R<'a> { d: &'a [u8], bp: usize }
    impl<'a> R<'a> {
        fn rem(&self) -> usize { (self.d.len() * 8).saturating_sub(self.bp) }
        fn read(&mut self, n: u32) -> u64 {
            let mut o = 0u64;
            for _ in 0..n { o = (o << 1) | ((self.d[self.bp >> 3] >> (7 - (self.bp & 7))) & 1) as u64; self.bp += 1; }
            o
        }
        fn peek(&self, n: u32) -> u64 {
            let mut o = 0u64;
            for i in 0..n {
                let p = self.bp + i as usize;
                let b = if (p >> 3) < self.d.len() { (self.d[p >> 3] >> (7 - (p & 7))) & 1 } else { 0 };
                o = (o << 1) | b as u64;
            }
            o
        }
    }
    let mut r = R { d: corpus, bp: 0 };
    assert_eq!(r.read(32) & 0xFFFF_FF00, 0x425A_6800);
    let mut blocks = Vec::new();
    loop {
        if r.rem() < 48 { break; }
        let hdr = r.read(48);
        if hdr == 0x1772_4538_5090 {
            r.bp += 32; r.bp = (r.bp + 7) & !7;
            if r.rem() >= 32 && (r.peek(32) & 0xFFFF_FF00) == 0x425A_6800 { r.bp += 32; continue; }
            break;
        }
        assert_eq!(hdr, 0x3141_5926_5359);
        r.bp += 32 + 1 + 24;
        let iu16 = r.read(16);
        let mut n_iu = 0;
        for i in 0..16 { if (iu16 & (1 << (15 - i))) != 0 { n_iu += r.read(16).count_ones() as usize; } }
        let alpha = n_iu + 2;
        let eob = (alpha - 1) as u16;
        let ng = r.read(3) as usize;
        let nsel = r.read(15) as usize;
        let mut mtf = [0u8, 1, 2, 3, 4, 5];
        let mut sels = Vec::with_capacity(nsel);
        for _ in 0..nsel {
            let mut j = 0; while r.read(1) == 1 { j += 1; }
            let v = mtf[j]; for k in (1..=j).rev() { mtf[k] = mtf[k - 1]; } mtf[0] = v; sels.push(v);
        }
        let mut all_lens = Vec::with_capacity(ng);
        for _ in 0..ng {
            let mut cur = r.read(5) as i32;
            let mut lens = Vec::with_capacity(alpha);
            for _ in 0..alpha {
                while r.read(1) == 1 { if r.read(1) == 0 { cur += 1; } else { cur -= 1; } }
                lens.push(cur as u8);
            }
            all_lens.push(lens);
        }
        let start_bp = r.bp;
        let tables: Vec<TableU32> = all_lens.iter().map(|l| TableU32::build(l, 10)).collect();
        let mut br = BitBuf::new(corpus, start_bp);
        let mut gi = 0usize; let mut ct = sels[0] as usize; let mut left = 50usize;
        loop {
            if left == 0 { gi += 1; ct = sels[gi] as usize; left = 50; }
            if br.live < 16 { br.refill(corpus); }
            let t = &tables[ct];
            let e = t.lut[br.peek(10)];
            let c = (e >> 24) as usize;
            if c != 0 && c <= left { br.skip(e & 0xFF); left -= c; }
            else { let s = t.decode_slow(&mut br, corpus); left -= 1; if s == eob { break; } }
        }
        let end_bp = br.pos * 8 - br.live as usize;
        let s_byte = start_bp >> 3;
        let e_byte = (end_bp + 7) >> 3;
        let end_pad = (e_byte + 16).min(corpus.len());
        blocks.push(BlockRaw {
            data: corpus[s_byte..end_pad].to_vec(),
            bit_offset: start_bp & 7,
            max_syms: nsel * 50 + 16,
            sels,
            all_lens,
            eob,
        });
        r.bp = end_bp;
    }
    blocks
}

#[inline(always)]
unsafe fn step_u32(t: &TableU32, br: &mut BitBuf, data: &[u8], out: *mut u8, pos: &mut usize, eob: u16, bits: u32) -> bool {
    let e = *t.lut.get_unchecked(br.peek(bits));
    let c = (e >> 24) as usize;
    if c != 0 {
        br.skip(e & 0xFF);
        let pair = ((e >> 8) as u16).to_le_bytes();
        *out.add(*pos) = pair[0];
        *out.add(*pos + 1) = pair[1];
        *pos += c;
        false
    } else {
        let s = t.decode_slow(br, data);
        *out.add(*pos) = s as u8;
        *pos += 1;
        s == eob
    }
}

/// Arm 0: 1-block 4-lookup unrolled batch/refill (faithful to `src/huff.rs:842-847`)
#[inline(never)]
unsafe fn decode_one_u32_batch(blk: &BlockRaw, tables: &[TableU32], bits: u32, out: &mut [u8]) -> usize {
    let data = &blk.data;
    let mut br = BitBuf::new(data, blk.bit_offset);
    let op = out.as_mut_ptr();
    let mut pos = 0usize;
    let mut gi = 0usize;
    let mut t = &tables[blk.sels[0] as usize];
    let mut left = 50usize;
    loop {
        if left == 0 {
            gi += 1;
            t = &tables[*blk.sels.get_unchecked(gi) as usize];
            left = 50;
        }
        while left >= 8 {
            br.refill(data);
            let before = pos;
            if step_u32(t, &mut br, data, op, &mut pos, blk.eob, bits) { return pos; }
            if step_u32(t, &mut br, data, op, &mut pos, blk.eob, bits) { return pos; }
            if step_u32(t, &mut br, data, op, &mut pos, blk.eob, bits) { return pos; }
            if step_u32(t, &mut br, data, op, &mut pos, blk.eob, bits) { return pos; }
            left -= pos - before;
        }
        while left > 0 {
            if br.live < 16 { br.refill(data); }
            let e = *t.lut.get_unchecked(br.peek(bits));
            let c = (e >> 24) as usize;
            if c != 0 && c <= left {
                br.skip(e & 0xFF);
                let pair = ((e >> 8) as u16).to_le_bytes();
                *op.add(pos) = pair[0];
                *op.add(pos + 1) = pair[1];
                pos += c; left -= c;
            } else {
                let s = t.decode_slow(&mut br, data);
                *op.add(pos) = s as u8;
                pos += 1; left -= 1;
                if s == blk.eob { return pos; }
            }
        }
    }
}

/// Arm 1 & Arm 3: 2-block interleaved 4-lookup unrolled batch/refill!
#[inline(never)]
unsafe fn decode_pair_u32_batch(
    b0: &BlockRaw, t0s: &[TableU32], out0: &mut [u8],
    b1: &BlockRaw, t1s: &[TableU32], out1: &mut [u8],
    bits: u32,
) -> (usize, usize) {
    let (d0, d1) = (&b0.data, &b1.data);
    let mut br0 = BitBuf::new(d0, b0.bit_offset);
    let mut br1 = BitBuf::new(d1, b1.bit_offset);
    let (op0, op1) = (out0.as_mut_ptr(), out1.as_mut_ptr());
    let (mut p0, mut p1) = (0usize, 0usize);
    let (mut g0, mut g1) = (0usize, 0usize);
    let mut t0 = &t0s[b0.sels[0] as usize];
    let mut t1 = &t1s[b1.sels[0] as usize];
    let (mut l0, mut l1) = (50usize, 50usize);
    let (mut done0, mut done1) = (false, false);
    while !done0 && !done1 {
        if l0 == 0 { g0 += 1; t0 = &t0s[*b0.sels.get_unchecked(g0) as usize]; l0 = 50; }
        if l1 == 0 { g1 += 1; t1 = &t1s[*b1.sels.get_unchecked(g1) as usize]; l1 = 50; }
        if l0 >= 8 && l1 >= 8 {
            br0.refill(d0);
            br1.refill(d1);
            let (bf0, bf1) = (p0, p1);
            for _ in 0..4 {
                if step_u32(t0, &mut br0, d0, op0, &mut p0, b0.eob, bits) { done0 = true; break; }
                if step_u32(t1, &mut br1, d1, op1, &mut p1, b1.eob, bits) { done1 = true; break; }
            }
            l0 = l0.saturating_sub(p0 - bf0);
            l1 = l1.saturating_sub(p1 - bf1);
        } else {
            if l0 < 8 {
                while l0 > 0 && !done0 {
                    if br0.live < 16 { br0.refill(d0); }
                    let e = *t0.lut.get_unchecked(br0.peek(bits));
                    let c = (e >> 24) as usize;
                    if c != 0 && c <= l0 {
                        br0.skip(e & 0xFF);
                        let pair = ((e >> 8) as u16).to_le_bytes();
                        *op0.add(p0) = pair[0]; *op0.add(p0 + 1) = pair[1];
                        p0 += c; l0 -= c;
                    } else {
                        let s = t0.decode_slow(&mut br0, d0);
                        *op0.add(p0) = s as u8; p0 += 1; l0 -= 1;
                        if s == b0.eob { done0 = true; }
                    }
                }
            }
            if l1 < 8 {
                while l1 > 0 && !done1 {
                    if br1.live < 16 { br1.refill(d1); }
                    let e = *t1.lut.get_unchecked(br1.peek(bits));
                    let c = (e >> 24) as usize;
                    if c != 0 && c <= l1 {
                        br1.skip(e & 0xFF);
                        let pair = ((e >> 8) as u16).to_le_bytes();
                        *op1.add(p1) = pair[0]; *op1.add(p1 + 1) = pair[1];
                        p1 += c; l1 -= c;
                    } else {
                        let s = t1.decode_slow(&mut br1, d1);
                        *op1.add(p1) = s as u8; p1 += 1; l1 -= 1;
                        if s == b1.eob { done1 = true; }
                    }
                }
            }
        }
    }
    while !done0 {
        if l0 == 0 { g0 += 1; t0 = &t0s[*b0.sels.get_unchecked(g0) as usize]; l0 = 50; }
        if br0.live < 16 { br0.refill(d0); }
        let e = *t0.lut.get_unchecked(br0.peek(bits));
        let c = (e >> 24) as usize;
        if c != 0 && c <= l0 {
            br0.skip(e & 0xFF);
            let pair = ((e >> 8) as u16).to_le_bytes();
            *op0.add(p0) = pair[0]; *op0.add(p0 + 1) = pair[1];
            p0 += c; l0 -= c;
        } else {
            let s = t0.decode_slow(&mut br0, d0);
            *op0.add(p0) = s as u8; p0 += 1; l0 -= 1;
            if s == b0.eob { done0 = true; }
        }
    }
    while !done1 {
        if l1 == 0 { g1 += 1; t1 = &t1s[*b1.sels.get_unchecked(g1) as usize]; l1 = 50; }
        if br1.live < 16 { br1.refill(d1); }
        let e = *t1.lut.get_unchecked(br1.peek(bits));
        let c = (e >> 24) as usize;
        if c != 0 && c <= l1 {
            br1.skip(e & 0xFF);
            let pair = ((e >> 8) as u16).to_le_bytes();
            *op1.add(p1) = pair[0]; *op1.add(p1 + 1) = pair[1];
            p1 += c; l1 -= c;
        } else {
            let s = t1.decode_slow(&mut br1, d1);
            *op1.add(p1) = s as u8; p1 += 1; l1 -= 1;
            if s == b1.eob { done1 = true; }
        }
    }
    (p0, p1)
}

#[inline(always)]
unsafe fn step_u16(t: &TableU16, br: &mut BitBuf, data: &[u8], out: *mut u8, pos: &mut usize, eob: u16, bits: u32) -> bool {
    let e = *t.lut.get_unchecked(br.peek(bits)) as u32;
    if e != 0 {
        br.skip(e & 0xF);
        if (e & 0x8000) != 0 {
            *out.add(*pos) = ((e >> 10) & 0x1F) as u8;
            *out.add(*pos + 1) = ((e >> 6) & 0xF) as u8;
            *pos += 2;
        } else {
            *out.add(*pos) = (e >> 4) as u8;
            *pos += 1;
        }
        false
    } else {
        let s = t.decode_slow(br, data);
        *out.add(*pos) = s as u8;
        *pos += 1;
        s == eob
    }
}

/// Arm 2: 2-block interleaved `B=10 u16` (24 KiB total L1d)
#[inline(never)]
unsafe fn decode_pair_u16_batch(
    b0: &BlockRaw, t0s: &[TableU16], out0: &mut [u8],
    b1: &BlockRaw, t1s: &[TableU16], out1: &mut [u8],
    bits: u32,
) -> (usize, usize) {
    let (d0, d1) = (&b0.data, &b1.data);
    let mut br0 = BitBuf::new(d0, b0.bit_offset);
    let mut br1 = BitBuf::new(d1, b1.bit_offset);
    let (op0, op1) = (out0.as_mut_ptr(), out1.as_mut_ptr());
    let (mut p0, mut p1) = (0usize, 0usize);
    let (mut g0, mut g1) = (0usize, 0usize);
    let mut t0 = &t0s[b0.sels[0] as usize];
    let mut t1 = &t1s[b1.sels[0] as usize];
    let (mut l0, mut l1) = (50usize, 50usize);
    let (mut done0, mut done1) = (false, false);
    while !done0 && !done1 {
        if l0 == 0 { g0 += 1; t0 = &t0s[*b0.sels.get_unchecked(g0) as usize]; l0 = 50; }
        if l1 == 0 { g1 += 1; t1 = &t1s[*b1.sels.get_unchecked(g1) as usize]; l1 = 50; }
        if l0 >= 8 && l1 >= 8 {
            br0.refill(d0);
            br1.refill(d1);
            let (bf0, bf1) = (p0, p1);
            for _ in 0..4 {
                if step_u16(t0, &mut br0, d0, op0, &mut p0, b0.eob, bits) { done0 = true; break; }
                if step_u16(t1, &mut br1, d1, op1, &mut p1, b1.eob, bits) { done1 = true; break; }
            }
            l0 = l0.saturating_sub(p0 - bf0);
            l1 = l1.saturating_sub(p1 - bf1);
        } else {
            if l0 < 8 {
                while l0 > 0 && !done0 {
                    if br0.live < 16 { br0.refill(d0); }
                    let e = *t0.lut.get_unchecked(br0.peek(bits)) as u32;
                    let c = if e == 0 { 0 } else if (e & 0x8000) != 0 { 2 } else { 1 };
                    if c != 0 && c <= l0 {
                        br0.skip(e & 0xF);
                        if c == 2 { *op0.add(p0) = ((e >> 10) & 0x1F) as u8; *op0.add(p0 + 1) = ((e >> 6) & 0xF) as u8; }
                        else { *op0.add(p0) = (e >> 4) as u8; }
                        p0 += c; l0 -= c;
                    } else {
                        let s = t0.decode_slow(&mut br0, d0);
                        *op0.add(p0) = s as u8; p0 += 1; l0 -= 1;
                        if s == b0.eob { done0 = true; }
                    }
                }
            }
            if l1 < 8 {
                while l1 > 0 && !done1 {
                    if br1.live < 16 { br1.refill(d1); }
                    let e = *t1.lut.get_unchecked(br1.peek(bits)) as u32;
                    let c = if e == 0 { 0 } else if (e & 0x8000) != 0 { 2 } else { 1 };
                    if c != 0 && c <= l1 {
                        br1.skip(e & 0xF);
                        if c == 2 { *op1.add(p1) = ((e >> 10) & 0x1F) as u8; *op1.add(p1 + 1) = ((e >> 6) & 0xF) as u8; }
                        else { *op1.add(p1) = (e >> 4) as u8; }
                        p1 += c; l1 -= c;
                    } else {
                        let s = t1.decode_slow(&mut br1, d1);
                        *op1.add(p1) = s as u8; p1 += 1; l1 -= 1;
                        if s == b1.eob { done1 = true; }
                    }
                }
            }
        }
    }
    while !done0 {
        if l0 == 0 { g0 += 1; t0 = &t0s[*b0.sels.get_unchecked(g0) as usize]; l0 = 50; }
        if br0.live < 16 { br0.refill(d0); }
        let e = *t0.lut.get_unchecked(br0.peek(bits)) as u32;
        let c = if e == 0 { 0 } else if (e & 0x8000) != 0 { 2 } else { 1 };
        if c != 0 && c <= l0 {
            br0.skip(e & 0xF);
            if c == 2 { *op0.add(p0) = ((e >> 10) & 0x1F) as u8; *op0.add(p0 + 1) = ((e >> 6) & 0xF) as u8; }
            else { *op0.add(p0) = (e >> 4) as u8; }
            p0 += c; l0 -= c;
        } else {
            let s = t0.decode_slow(&mut br0, d0);
            *op0.add(p0) = s as u8; p0 += 1; l0 -= 1;
            if s == b0.eob { done0 = true; }
        }
    }
    while !done1 {
        if l1 == 0 { g1 += 1; t1 = &t1s[*b1.sels.get_unchecked(g1) as usize]; l1 = 50; }
        if br1.live < 16 { br1.refill(d1); }
        let e = *t1.lut.get_unchecked(br1.peek(bits)) as u32;
        let c = if e == 0 { 0 } else if (e & 0x8000) != 0 { 2 } else { 1 };
        if c != 0 && c <= l1 {
            br1.skip(e & 0xF);
            if c == 2 { *op1.add(p1) = ((e >> 10) & 0x1F) as u8; *op1.add(p1 + 1) = ((e >> 6) & 0xF) as u8; }
            else { *op1.add(p1) = (e >> 4) as u8; }
            p1 += c; l1 -= c;
        } else {
            let s = t1.decode_slow(&mut br1, d1);
            *op1.add(p1) = s as u8; p1 += 1; l1 -= 1;
            if s == b1.eob { done1 = true; }
        }
    }
    (p0, p1)
}

fn main() {
    let corpus = std::fs::read("corpora/wikidata.bz2").expect("read corpora/wikidata.bz2");
    let blocks = parse_blocks(&corpus);
    let n_pairs = blocks.len() / 2;
    let max_out = blocks.iter().map(|b| b.max_syms).max().unwrap() + 64;
    let mut o0 = vec![0u8; max_out];
    let mut o1 = vec![0u8; max_out];
    let mut r0 = vec![0u8; max_out];
    let mut r1 = vec![0u8; max_out];
    let mut total_syms = 0usize;

    // Exactness verification BEFORE timing (full byte-for-byte decoded symbol stream!)
    for p in 0..n_pairs {
        let (b0, b1) = (&blocks[2 * p], &blocks[2 * p + 1]);
        let t0: Vec<TableU32> = b0.all_lens.iter().map(|l| TableU32::build(l, 10)).collect();
        let t1: Vec<TableU32> = b1.all_lens.iter().map(|l| TableU32::build(l, 10)).collect();
        let (n0, n1) = unsafe {
            (decode_one_u32_batch(b0, &t0, 10, &mut r0), decode_one_u32_batch(b1, &t1, 10, &mut r1))
        };
        total_syms += n0 + n1;
        // Arm 1: B=9 u32
        let t0_9: Vec<TableU32> = b0.all_lens.iter().map(|l| TableU32::build(l, 9)).collect();
        let t1_9: Vec<TableU32> = b1.all_lens.iter().map(|l| TableU32::build(l, 9)).collect();
        let (m0, m1) = unsafe { decode_pair_u32_batch(b0, &t0_9, &mut o0, b1, &t1_9, &mut o1, 9) };
        assert_eq!((m0, m1), (n0, n1), "len B9 mismatch pair {p}");
        assert_eq!(&o0[..m0], &r0[..n0], "B9 data mismatch blk {}", 2 * p);
        assert_eq!(&o1[..m1], &r1[..n1], "B9 data mismatch blk {}", 2 * p + 1);
        // Arm 2: B=10 u16
        let t0_u: Vec<TableU16> = b0.all_lens.iter().map(|l| TableU16::build(l, 10)).collect();
        let t1_u: Vec<TableU16> = b1.all_lens.iter().map(|l| TableU16::build(l, 10)).collect();
        let (u0, u1) = unsafe { decode_pair_u16_batch(b0, &t0_u, &mut o0, b1, &t1_u, &mut o1, 10) };
        assert_eq!((u0, u1), (n0, n1), "len u16 mismatch pair {p}");
        assert_eq!(&o0[..u0], &r0[..n0], "u16 data mismatch blk {}", 2 * p);
        assert_eq!(&o1[..u1], &r1[..n1], "u16 data mismatch blk {}", 2 * p + 1);
    }
    println!("EXACTNESS OK (4-lookup batch): {}/{} blocks ({} syms exact)", n_pairs * 2, blocks.len(), total_syms);

    let rounds = 11usize;
    let mut td = vec![Vec::new(); 4];
    let mut tb = vec![Vec::new(); 4];
    for r in 0..rounds {
        for off in 0..4 {
            let arm = (r + off) % 4;
            let mut b_ns = 0u128;
            let mut d_ns = 0u128;
            let mut sink = 0u64;
            for p in 0..n_pairs {
                let (b0, b1) = (&blocks[2 * p], &blocks[2 * p + 1]);
                unsafe {
                    match arm {
                        0 => {
                            let s = Instant::now();
                            let t0: Vec<TableU32> = b0.all_lens.iter().map(|l| TableU32::build(l, 10)).collect();
                            b_ns += s.elapsed().as_nanos();
                            let s = Instant::now();
                            let n0 = decode_one_u32_batch(b0, &t0, 10, &mut o0);
                            d_ns += s.elapsed().as_nanos();
                            let s = Instant::now();
                            let t1: Vec<TableU32> = b1.all_lens.iter().map(|l| TableU32::build(l, 10)).collect();
                            b_ns += s.elapsed().as_nanos();
                            let s = Instant::now();
                            let n1 = decode_one_u32_batch(b1, &t1, 10, &mut o1);
                            d_ns += s.elapsed().as_nanos();
                            sink = sink.wrapping_add((n0 + n1) as u64 ^ o0[0] as u64);
                        }
                        1 => {
                            let s = Instant::now();
                            let t0: Vec<TableU32> = b0.all_lens.iter().map(|l| TableU32::build(l, 9)).collect();
                            let t1: Vec<TableU32> = b1.all_lens.iter().map(|l| TableU32::build(l, 9)).collect();
                            b_ns += s.elapsed().as_nanos();
                            let s = Instant::now();
                            let (n0, n1) = decode_pair_u32_batch(b0, &t0, &mut o0, b1, &t1, &mut o1, 9);
                            d_ns += s.elapsed().as_nanos();
                            sink = sink.wrapping_add((n0 + n1) as u64 ^ o0[0] as u64);
                        }
                        2 => {
                            let s = Instant::now();
                            let t0: Vec<TableU16> = b0.all_lens.iter().map(|l| TableU16::build(l, 10)).collect();
                            let t1: Vec<TableU16> = b1.all_lens.iter().map(|l| TableU16::build(l, 10)).collect();
                            b_ns += s.elapsed().as_nanos();
                            let s = Instant::now();
                            let (n0, n1) = decode_pair_u16_batch(b0, &t0, &mut o0, b1, &t1, &mut o1, 10);
                            d_ns += s.elapsed().as_nanos();
                            sink = sink.wrapping_add((n0 + n1) as u64 ^ o0[0] as u64);
                        }
                        _ => {
                            let s = Instant::now();
                            let t0: Vec<TableU32> = b0.all_lens.iter().map(|l| TableU32::build(l, 10)).collect();
                            let t1: Vec<TableU32> = b1.all_lens.iter().map(|l| TableU32::build(l, 10)).collect();
                            b_ns += s.elapsed().as_nanos();
                            let s = Instant::now();
                            let (n0, n1) = decode_pair_u32_batch(b0, &t0, &mut o0, b1, &t1, &mut o1, 10);
                            d_ns += s.elapsed().as_nanos();
                            sink = sink.wrapping_add((n0 + n1) as u64 ^ o0[0] as u64);
                        }
                    }
                }
            }
            std::hint::black_box(sink);
            td[arm].push(d_ns as f64 / 1e6);
            tb[arm].push(b_ns as f64 / 1e6);
        }
    }
    let names = [
        "Arm 0: 1-blk B=10 u32 (24K)",
        "Arm 1: 2-blk B=9  u32 (24K)",
        "Arm 2: 2-blk B=10 u16 (24K)",
        "Arm 3: 2-blk B=10 u32 (48K)",
    ];
    let med = |v: &mut Vec<f64>| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] };
    let b0_d = med(&mut td[0].clone());
    let b0_t = b0_d + med(&mut tb[0].clone());
    for i in 0..4 {
        let d = med(&mut td[i]);
        let b = med(&mut tb[i]);
        let tot = d + b;
        println!(
            "{}: decode={:6.2} ms ({:.3}x)  build={:5.2} ms  total={:6.2} ms ({:.3}x)  {:.2} ns/sym",
            names[i], d, d / b0_d, b, tot, tot / b0_t, tot * 1e6 / total_syms as f64
        );
    }
}
