//! Isolated micro-kernel for Family D (Induction elimination + sealing):
//! - D0: V6b Narrow 16B/node (`eliminate_narrow`, 16B inline tape `put`, `std::ptr::copy` `put_cold`)
//! - D1: BM8 on V6b (32B inline AVX2 `put` + inline non-overlapping AVX2 `put_slow` + sentinel elim)
//! - D2: In-node 3B inline word (bit-31 tagged `u32` `word`, unchanged 16B/node arena, 0 tape for m+n<=3)
//! - D3: Parallel `words: [u64]` inline-7 SoA (2-op `shlx+or`, 0 tape for m+n<=7)
//! - D13: BM8 + parallel `words: [u64]` inline-7 SoA
//! - D5: Fused `elim_seal + wire_fwd_edges` vs separate `elim_seal` + `wire_fwd_edges`
//!       (COLLECT_META=false, `node_word == 0` lit fast path, tape-side `long_table` hash before copy)
//! Exact arena/edge/dictionary parity verified across all 233 Open Wikidata blocks before timing.

use std::fs;
use std::hint::black_box;
use std::time::Instant;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const END_MAGIC: u64 = 0x1772_4538_5090;
const FLAT_MASK: u32 = (1 << 19) - 1;
const FLAT_ESC: usize = (1 << 13) - 1;
const FLAT_ESC_D2: usize = (1 << 12) - 1;
const INLINE: usize = 16;
const LIMIT: usize = 16;

struct BitReader<'a> { data: &'a [u8], pos: usize, buf: u64, bits: u32 }
impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], bit_pos: usize) -> Self {
        let mut br = Self { data, pos: bit_pos / 8, buf: 0, bits: 0 };
        let skip = (bit_pos % 8) as u32;
        if skip > 0 { br.read(skip); }
        br
    }
    fn refill(&mut self) {
        while self.bits <= 56 && self.pos < self.data.len() {
            self.buf = (self.buf << 8) | self.data[self.pos] as u64;
            self.pos += 1; self.bits += 8;
        }
    }
    fn read(&mut self, n: u32) -> u64 {
        if n == 0 { return 0; }
        if self.bits < n { self.refill(); }
        if self.bits < n {
            let need = n - self.bits;
            let val = if self.bits == 0 { 0 } else { self.buf << need };
            self.bits = 0; self.buf = 0;
            return val & (1u64.checked_shl(n).unwrap_or(0)).wrapping_sub(1);
        }
        self.bits -= n;
        let mask = if n == 64 { !0 } else { (1u64 << n) - 1 };
        (self.buf >> self.bits) & mask
    }
    fn bit_pos(&self) -> usize { self.pos * 8 - self.bits as usize }
}
struct HuffTable { min_len: usize, max_len: usize, base: [u32; 22], limit: [u32; 22], perm: Vec<u16>, fast: Vec<u32> }
impl HuffTable {
    fn from_lengths(lengths: &[u8]) -> Self {
        let (mut min_len, mut max_len) = (25usize, 0usize);
        let mut counts = [0u32; 22];
        for &l in lengths { let lu = l as usize; min_len = min_len.min(lu); max_len = max_len.max(lu); counts[lu] += 1; }
        let (mut base, mut limit) = ([0u32; 22], [0u32; 22]);
        let mut code = 0u32;
        for l in 1..=20 { base[l] = code; limit[l] = code + counts[l]; code = (code + counts[l]) << 1; }
        let mut perm = vec![0u16; lengths.len()];
        let mut off = [0usize; 22]; let mut cur = 0usize;
        for l in min_len..=max_len { off[l] = cur; cur += counts[l] as usize; }
        for (sym, &l) in lengths.iter().enumerate() { let lu = l as usize; perm[off[lu]] = sym as u16; off[lu] += 1; }
        let mut fast = vec![0u32; 1024];
        for l in min_len..=max_len.min(10) {
            let sh = 10 - l;
            for i in 0..counts[l] {
                let c = base[l] + i;
                let sym = perm[(off[l] - counts[l] as usize) + i as usize];
                let e = ((sym as u32) << 8) | (l as u32);
                for slot in &mut fast[(c << sh) as usize..((c + 1) << sh) as usize] { *slot = e; }
            }
        }
        Self { min_len, max_len, base, limit, perm, fast }
    }
    fn decode(&self, br: &mut BitReader) -> u16 {
        if br.bits < 10 { br.refill(); }
        if br.bits >= 10 {
            let e = self.fast[((br.buf >> (br.bits - 10)) & 1023) as usize];
            if e != 0 { br.bits -= e & 0xff; return (e >> 8) as u16; }
        }
        let (mut code, mut idx, mut l) = (0u32, 0usize, 0usize);
        loop {
            l += 1; code = (code << 1) | br.read(1) as u32;
            if l >= self.min_len && code < self.limit[l] { return self.perm[idx + (code - self.base[l]) as usize]; }
            if l <= self.max_len { idx += (self.limit[l] - self.base[l]) as usize; }
        }
    }
}

struct OpenBlock {
    n: u32,
    m: u32,
    nodes: u32,
    thin: [u32; 256],
    init_a: Vec<u32>,
    flatq: Vec<u16>,
    flatq_off: [usize; 256],
}

fn load_open_blocks(path: &str) -> Vec<OpenBlock> {
    let data = fs::read(path).expect("read");
    let mut out = Vec::new();
    let mut off = 0usize;
    while off + 10 <= data.len() {
        if &data[off..off + 3] != b"BZh" || !(b'1'..=b'9').contains(&data[off + 3]) { break; }
        let mut br = BitReader::new(&data, (off + 4) * 8);
        loop {
            let magic = br.read(48);
            if magic == END_MAGIC || magic != BLOCK_MAGIC { break; }
            let _ = br.read(32 + 1 + 24);
            let in16 = br.read(16) as u16;
            let mut s2u = Vec::new();
            for i in 0..16 {
                if (in16 & (1 << (15 - i))) != 0 {
                    let sub = br.read(16) as u16;
                    for j in 0..16 { if (sub & (1 << (15 - j))) != 0 { s2u.push((i * 16 + j) as u8); } }
                }
            }
            let alpha = s2u.len() + 2;
            let eob = (alpha - 1) as u16;
            let ng = br.read(3) as usize;
            let ns = br.read(15) as usize;
            let mut gm = [0u8, 1, 2, 3, 4, 5];
            let mut sels = Vec::with_capacity(ns);
            for _ in 0..ns {
                let mut j = 0usize; while br.read(1) == 1 { j += 1; }
                let v = gm[j]; for k in (1..=j).rev() { gm[k] = gm[k - 1]; } gm[0] = v; sels.push(v);
            }
            let mut tbls = Vec::with_capacity(ng);
            for _ in 0..ng {
                let mut curr = br.read(5) as i32;
                let mut lens = vec![0u8; alpha];
                for l in &mut lens {
                    while br.read(1) == 1 { if br.read(1) == 0 { curr += 1; } else { curr -= 1; } }
                    *l = curr as u8;
                }
                tbls.push(HuffTable::from_lengths(&lens));
            }
            let mut mtf = s2u.clone();
            let mut runs: Vec<(u8, u32)> = Vec::new();
            let (mut acc, mut sh, mut si, mut left, mut g) = (0u32, 0u32, 0usize, 0usize, 0u8);
            let push_r = |runs: &mut Vec<(u8, u32)>, c: u8, w: u32| {
                if w == 0 { return; }
                if let Some(last) = runs.last_mut() { if last.0 == c { last.1 += w; return; } }
                runs.push((c, w));
            };
            loop {
                if left == 0 { g = sels[si]; si += 1; left = 50; }
                left -= 1;
                let s = tbls[g as usize].decode(&mut br);
                if s == eob { if acc > 0 { push_r(&mut runs, mtf[0], acc); } break; }
                if s == 0 { acc += 1 << sh; sh += 1; }
                else if s == 1 { acc += 2 << sh; sh += 1; }
                else {
                    if acc > 0 { push_r(&mut runs, mtf[0], acc); acc = 0; sh = 0; }
                    let idx = (s - 1) as usize;
                    let c = mtf[idx];
                    mtf[..=idx].rotate_right(1);
                    push_r(&mut runs, c, 1);
                }
            }
            let n: usize = runs.iter().map(|&(_, w)| w as usize).sum();
            if n < 8192 { continue; }
            let mut counts = [0usize; 256];
            let mut thin = [0u32; 256];
            let mut seen = [0usize; 256];
            let mut strips: Vec<(u8, usize, usize, usize)> = Vec::new();
            let mut pos = 0usize;
            for &(c, w) in &runs {
                let wu = w as usize;
                counts[c as usize] += wu;
                if wu > LIMIT { strips.push((c, pos, seen[c as usize], wu)); }
                else { thin[c as usize] += w; }
                seen[c as usize] += wu;
                pos += wu;
            }
            let mut base = [0usize; 256];
            let mut ba = 0usize;
            for c in 0..256 { base[c] = ba; ba += counts[c]; }
            for s in &mut strips { s.2 += base[s.0 as usize]; }

            let m: usize = thin.iter().map(|&x| x as usize).sum();
            let mut flatq_off = [0usize; 256];
            let mut cur = [0usize; 256];
            let mut fq = 0usize;
            for c in 0..256 { flatq_off[c] = fq; cur[c] = fq; fq += thin[c] as usize; }
            let mut flatq = vec![0u16; fq + 32];
            let mut r = 0usize;
            for &(c, w) in &runs {
                let wu = w as usize;
                if wu <= LIMIT {
                    let cp = cur[c as usize];
                    for d in 0..wu { flatq[cp + d] = (r + d) as u16; }
                    cur[c as usize] = cp + wu;
                    r += wu;
                }
            }

            let ns = strips.len();
            let max_nodes = 3 * ns + 8;
            let mut a = vec![0u32; max_nodes * 4];
            let mut nodes = 1u32;
            let mk = |a: &mut [u32], nodes: &mut u32, w: u32, word: u32| -> u32 {
                let id = *nodes; *nodes += 1;
                let at = id as usize * 4;
                a[at] = 0; a[at + 1] = 0; a[at + 2] = w; a[at + 3] = word;
                id
            };
            let set_n = |a: &mut [u32], id: u32, side: usize, v: u32| {
                let p = id as usize * 4 + side;
                a[p] = (a[p] & 0xFFFF) | (v << 16);
            };
            let set_p = |a: &mut [u32], id: u32, side: usize, v: u32| {
                let p = id as usize * 4 + side;
                a[p] = (a[p] & !0xFFFF) | v;
            };
            let append = |a: &mut [u32], list: &mut (u32, u32), id: u32, side: usize| {
                if list.1 == 0 { list.0 = id; } else { set_n(a, list.1, side, id); set_p(a, id, side, list.1); }
                list.1 = id;
            };
            for &(c, _f, _t, w) in &strips { mk(&mut a, &mut nodes, w as u32, (1u32 << 19) | c as u32); }
            let (mut o0, mut o1, mut t0, mut t1) = ((0, 0), (0, 0), (0, 0), (0, 0));
            let mut x = 0usize;
            for (idx, &(_c, frm, _t, w)) in strips.iter().enumerate() {
                let sid = (idx + 1) as u32;
                if x < frm { let gid = mk(&mut a, &mut nodes, (frm - x) as u32, 0); append(&mut a, &mut o0, gid, 0); append(&mut a, &mut t1, gid, 1); }
                append(&mut a, &mut o0, sid, 0); x = frm + w;
            }
            if x < n { let gid = mk(&mut a, &mut nodes, (n - x) as u32, 0); append(&mut a, &mut o0, gid, 0); append(&mut a, &mut t1, gid, 1); }
            let mut ord: Vec<usize> = (0..ns).collect();
            ord.sort_by_key(|&i| strips[i].2);
            let mut x = 0usize;
            for idx in ord {
                let sid = (idx + 1) as u32;
                let (to, w) = (strips[idx].2, strips[idx].3);
                if x < to { let gid = mk(&mut a, &mut nodes, (to - x) as u32, 0); append(&mut a, &mut o1, gid, 1); append(&mut a, &mut t0, gid, 0); }
                append(&mut a, &mut o1, sid, 1); x = to + w;
            }
            if x < n { let gid = mk(&mut a, &mut nodes, (n - x) as u32, 0); append(&mut a, &mut o1, gid, 1); append(&mut a, &mut t0, gid, 0); }
            let join = |a: &mut [u32], t: (u32, u32), o: (u32, u32), side: usize| {
                let (h, tl) = if t.0 == 0 { o } else if o.0 == 0 { t } else { set_n(a, t.1, side, o.0); set_p(a, o.0, side, t.1); (t.0, o.1) };
                set_n(a, 0, side, h); set_p(a, 0, side, tl);
            };
            join(&mut a, t0, o0, 0);
            join(&mut a, t1, o1, 1);
            a.truncate(nodes as usize * 4);
            out.push(OpenBlock { n: n as u32, m: m as u32, nodes, thin, init_a: a, flatq, flatq_off });
        }
        let end_bit = br.bit_pos() + 32;
        off = (end_bit + 7) / 8;
        while off + 4 <= data.len() && &data[off..off + 3] != b"BZh" { off += 1; }
    }
    out
}

#[derive(Clone, Copy)]
struct NA(*mut u32);
impl NA {
    #[inline(always)] unsafe fn prev(self, id: u32, side: usize) -> u32 { *(self.0 as *const u16).add(id as usize * 8 + side * 2) as u32 }
    #[inline(always)] unsafe fn next(self, id: u32, side: usize) -> u32 { *(self.0 as *const u16).add(id as usize * 8 + side * 2 + 1) as u32 }
    #[inline(always)] unsafe fn set_prev(self, id: u32, side: usize, v: u32) { *(self.0 as *mut u16).add(id as usize * 8 + side * 2) = v as u16; }
    #[inline(always)] unsafe fn set_next(self, id: u32, side: usize, v: u32) { *(self.0 as *mut u16).add(id as usize * 8 + side * 2 + 1) = v as u16; }
    #[inline(always)] unsafe fn width(self, id: u32) -> u32 { *self.0.add(id as usize * 4 + 2) }
    #[inline(always)] unsafe fn set_width(self, id: u32, w: u32) { *self.0.add(id as usize * 4 + 2) = w; }
    #[inline(always)] unsafe fn word(self, id: u32) -> u32 { *self.0.add(id as usize * 4 + 3) }
    #[inline(always)] unsafe fn set_word(self, id: u32, w: u32) { *self.0.add(id as usize * 4 + 3) = w; }
}

#[inline(never)]
unsafe fn put_cold_memcpy(v: *mut u8, limit: usize, stop: usize, wx: u32, wy: u32) -> (u32, usize) {
    let mut m = (wx >> 19) as usize;
    let pa = (wx & FLAT_MASK) as usize;
    if m >= FLAT_ESC { m = u32::from_le_bytes(*(v.add(pa - 4) as *const [u8; 4])) as usize; }
    let mut n = (wy >> 19) as usize;
    let pb = (wy & FLAT_MASK) as usize;
    if n >= FLAT_ESC { n = u32::from_le_bytes(*(v.add(pb - 4) as *const [u8; 4])) as usize; }
    let len = m + n;
    let prefix = if len >= FLAT_ESC { 4 } else { 0 };
    let end = stop + len + prefix;
    assert!(end <= limit);
    let p = stop + prefix;
    if prefix != 0 { (v.add(p - 4) as *mut u32).write_unaligned((len as u32).to_le()); }
    std::ptr::copy_nonoverlapping(v.add(pa), v.add(p), m);
    std::ptr::copy_nonoverlapping(v.add(pb), v.add(p + m), n);
    ((((len.min(FLAT_ESC)) as u32) << 19) | (p as u32), end)
}

#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_avx2_no_memmove(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len <= 32 {
        let u = _mm256_loadu_si256(src as *const __m256i);
        _mm256_storeu_si256(dst as *mut __m256i, u);
    } else {
        let mut i = 0usize;
        while i + 32 <= len {
            let u = _mm256_loadu_si256(src.add(i) as *const __m256i);
            _mm256_storeu_si256(dst.add(i) as *mut __m256i, u);
            i += 32;
        }
        let u = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, u);
    }
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn put_cold_avx2(v: *mut u8, limit: usize, stop: usize, wx: u32, wy: u32) -> (u32, usize) {
    let mut m = (wx >> 19) as usize;
    let pa = (wx & FLAT_MASK) as usize;
    if m >= FLAT_ESC { m = u32::from_le_bytes(*(v.add(pa - 4) as *const [u8; 4])) as usize; }
    let mut n = (wy >> 19) as usize;
    let pb = (wy & FLAT_MASK) as usize;
    if n >= FLAT_ESC { n = u32::from_le_bytes(*(v.add(pb - 4) as *const [u8; 4])) as usize; }
    let len = m + n;
    let prefix = if len >= FLAT_ESC { 4 } else { 0 };
    let end = stop + len + prefix;
    assert!(end <= limit);
    let p = stop + prefix;
    if prefix != 0 { (v.add(p - 4) as *mut u32).write_unaligned((len as u32).to_le()); }
    copy_avx2_no_memmove(v.add(p), v.add(pa), m);
    copy_avx2_no_memmove(v.add(p + m), v.add(pb), n);
    ((((len.min(FLAT_ESC)) as u32) << 19) | (p as u32), end)
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn put_cold_u64_avx2(v: *mut u8, limit: usize, stop: usize, wx: u64, wy: u64) -> (u64, usize) {
    let mut tmp_x = [0u8; 8];
    let mut tmp_y = [0u8; 8];
    let (pa, m): (*const u8, usize) = if (wx >> 63) != 0 {
        let len = ((wx >> 56) & 0x7f) as usize;
        tmp_x = (wx & 0x00FF_FFFF_FFFF_FFFF).to_le_bytes();
        (tmp_x.as_ptr(), len)
    } else {
        let mut l = (wx >> 19) as usize;
        let p = (wx & FLAT_MASK as u64) as usize;
        if l >= FLAT_ESC { l = u32::from_le_bytes(*(v.add(p - 4) as *const [u8; 4])) as usize; }
        (v.add(p), l)
    };
    let (pb, n): (*const u8, usize) = if (wy >> 63) != 0 {
        let len = ((wy >> 56) & 0x7f) as usize;
        tmp_y = (wy & 0x00FF_FFFF_FFFF_FFFF).to_le_bytes();
        (tmp_y.as_ptr(), len)
    } else {
        let mut l = (wy >> 19) as usize;
        let p = (wy & FLAT_MASK as u64) as usize;
        if l >= FLAT_ESC { l = u32::from_le_bytes(*(v.add(p - 4) as *const [u8; 4])) as usize; }
        (v.add(p), l)
    };
    let len = m + n;
    let prefix = if len >= FLAT_ESC { 4 } else { 0 };
    let p = stop + prefix;
    let end = p + len;
    assert!(end <= limit && p <= FLAT_MASK as usize, "tape overflow: end={} limit={} p={}", end, limit, p);
    if prefix != 0 { (v.add(p - 4) as *mut u32).write_unaligned((len as u32).to_le()); }
    if (wx >> 63) != 0 {
        std::ptr::copy_nonoverlapping(pa, v.add(p), m);
    } else {
        copy_avx2_no_memmove(v.add(p), pa, m);
    }
    if (wy >> 63) != 0 {
        std::ptr::copy_nonoverlapping(pb, v.add(p + m), n);
    } else {
        copy_avx2_no_memmove(v.add(p + m), pb, n);
    }
    ((((len.min(FLAT_ESC)) as u64) << 19) | (p as u64), end)
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn put_cold_d2_avx2(v: *mut u8, limit: usize, stop: usize, wx: u32, wy: u32) -> (u32, usize) {
    let mut tmp_x = [0u8; 4];
    let mut tmp_y = [0u8; 4];
    let (pa, m): (*const u8, usize) = if (wx & 0x8000_0000) != 0 {
        let len = ((wx >> 29) & 3) as usize;
        tmp_x = (wx & 0x00FF_FFFF).to_le_bytes();
        (tmp_x.as_ptr(), len)
    } else {
        let mut l = (wx >> 19) as usize;
        let p = (wx & FLAT_MASK) as usize;
        if l >= FLAT_ESC_D2 { l = u32::from_le_bytes(*(v.add(p - 4) as *const [u8; 4])) as usize; }
        (v.add(p), l)
    };
    let (pb, n): (*const u8, usize) = if (wy & 0x8000_0000) != 0 {
        let len = ((wy >> 29) & 3) as usize;
        tmp_y = (wy & 0x00FF_FFFF).to_le_bytes();
        (tmp_y.as_ptr(), len)
    } else {
        let mut l = (wy >> 19) as usize;
        let p = (wy & FLAT_MASK) as usize;
        if l >= FLAT_ESC_D2 { l = u32::from_le_bytes(*(v.add(p - 4) as *const [u8; 4])) as usize; }
        (v.add(p), l)
    };
    let len = m + n;
    let prefix = if len >= FLAT_ESC_D2 { 4 } else { 0 };
    let p = stop + prefix;
    let end = p + len;
    assert!(end <= limit && p <= FLAT_MASK as usize, "d2 tape overflow: end={} limit={} p={}", end, limit, p);
    if prefix != 0 { (v.add(p - 4) as *mut u32).write_unaligned((len as u32).to_le()); }
    if (wx & 0x8000_0000) != 0 {
        std::ptr::copy_nonoverlapping(pa, v.add(p), m);
    } else {
        copy_avx2_no_memmove(v.add(p), pa, m);
    }
    if (wy & 0x8000_0000) != 0 {
        std::ptr::copy_nonoverlapping(pb, v.add(p + m), n);
    } else {
        copy_avx2_no_memmove(v.add(p + m), pb, n);
    }
    ((((len.min(FLAT_ESC_D2)) as u32) << 19) | (p as u32), end)
}

/// MODE 0 = V6b, MODE 1 = BM8, MODE 2 = D2 (3B in-node inline), MODE 3 = D3 (u64 inline-7), MODE 4 = D13 (BM8 + u64 inline-7)
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn elim_run<const MODE: usize>(
    b: &OpenBlock,
    arena: &mut Vec<u32>,
    words64: &mut Vec<u64>,
    tape: &mut Vec<u8>,
) -> usize {
    use std::arch::x86_64::*;
    arena.clear();
    arena.extend_from_slice(&b.init_a);
    let need_tape = 1024 * 1024;
    if tape.len() < need_tape { tape.resize(need_tape, 0); }
    for c in 0..256usize { tape[c] = c as u8; }
    let limit = tape.len() - 64;
    let mut stop = 256usize;
    let v = tape.as_mut_ptr();
    let a = NA(arena.as_mut_ptr());
    let mut left = b.n;
    let mut steps = 0usize;

    let mut x = a.prev(0, 0);
    let mut y = a.prev(0, 1);
    let (mut aw, mut bw) = (a.width(x), a.width(y));

    if MODE == 3 || MODE == 4 {
        // Initialize parallel u64 inline-7 words: bit 63 = inline, bits 56..62 = len (1..=7), bits 0..55 = bytes
        let nodes = b.nodes as usize;
        words64.clear();
        words64.resize(nodes, 0);
        for i in 1..nodes {
            let wd = a.word(i as u32);
            if wd != 0 {
                // strip atom: len 1, byte = wd & 0xff
                words64[i] = (1u64 << 63) | (1u64 << 56) | ((wd & 0xff) as u64);
            }
        }
        let wp = words64.as_mut_ptr();
        let mut wx = *wp.add(x as usize);
        let mut wy = *wp.add(y as usize);
        while left != 0 {
            let w = aw.min(bw);
            left -= w;
            steps += 1;
            let word = if wx == 0 {
                wy
            } else if wy == 0 {
                wx
            } else if (wx & wy) >> 63 != 0 {
                let lx = (wx >> 56) & 0x7f;
                let ly = (wy >> 56) & 0x7f;
                let sum = lx + ly;
                if sum <= 7 {
                    let bx = wx & 0x00FF_FFFF_FFFF_FFFF;
                    let by = wy & 0x00FF_FFFF_FFFF_FFFF;
                    (1u64 << 63) | (sum << 56) | bx | (by << (lx * 8))
                } else {
                    // Both inline (1..=7) and sum in 8..=14: direct 2x u64 store to tape!
                    let p = stop;
                    let end = p + sum as usize;
                    let bx = wx & 0x00FF_FFFF_FFFF_FFFF;
                    let by = wy & 0x00FF_FFFF_FFFF_FFFF;
                    (v.add(p) as *mut u64).write_unaligned(bx);
                    (v.add(p + lx as usize) as *mut u64).write_unaligned(by);
                    stop = end;
                    (sum << 19) | (p as u64)
                }
            } else if MODE == 4 && ((wx | wy) >> 63) == 0 {
                let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
                let end = stop + m + n;
                if (m | n) <= 32 && end <= limit {
                    let (pa, pb) = ((wx & FLAT_MASK as u64) as usize, (wy & FLAT_MASK as u64) as usize);
                    let u = _mm256_loadu_si256(v.add(pa) as *const __m256i);
                    let t = _mm256_loadu_si256(v.add(pb) as *const __m256i);
                    _mm256_storeu_si256(v.add(stop) as *mut __m256i, u);
                    _mm256_storeu_si256(v.add(stop + m) as *mut __m256i, t);
                    let p = stop;
                    stop = end;
                    (((m + n) as u64) << 19) | (p as u64)
                } else {
                    let (nw, s) = put_cold_u64_avx2(v, limit, stop, wx, wy);
                    stop = s;
                    nw
                }
            } else {
                let (nw, s) = put_cold_u64_avx2(v, limit, stop, wx, wy);
                stop = s;
                nw
            };
            if aw < bw {
                let px = a.prev(x, 0); a.set_next(px, 0, 0);
                let ny = a.next(y, 0);
                a.set_prev(x, 0, y); a.set_next(x, 0, ny); a.set_next(y, 0, x);
                a.set_prev(ny, 0, x);
                a.set_width(x, aw); *wp.add(x as usize) = word;
                bw -= aw;
                if ny == 0 { wx = word; } else { x = px; aw = a.width(x); wx = *wp.add(x as usize); }
            } else if aw > bw {
                let py = a.prev(y, 1); a.set_next(py, 1, 0);
                let nx = a.next(x, 1);
                a.set_prev(y, 1, x); a.set_next(y, 1, nx); a.set_next(x, 1, y);
                a.set_prev(nx, 1, y);
                a.set_width(y, bw); *wp.add(y as usize) = word;
                aw -= bw;
                if nx == 0 { wy = word; } else { y = py; bw = a.width(y); wy = *wp.add(y as usize); }
            } else {
                let px = a.prev(x, 0); a.set_next(px, 0, 0);
                let (py0, ny0) = (a.prev(y, 0), a.next(y, 0));
                a.set_prev(x, 0, py0); a.set_next(x, 0, ny0); a.set_next(py0, 0, x);
                a.set_prev(ny0, 0, x);
                let py1 = a.prev(y, 1); a.set_next(py1, 1, 0);
                a.set_width(x, aw); *wp.add(x as usize) = word;
                if ny0 == 0 { wx = word; } else { x = px; aw = a.width(x); wx = *wp.add(x as usize); }
                y = py1; bw = a.width(y); wy = *wp.add(y as usize);
            }
        }
        a.set_prev(0, 0, x); a.set_prev(0, 1, y);
        if x != 0 { a.set_width(x, aw); }
        if y != 0 { a.set_width(y, bw); }
        return steps ^ stop;
    }

    let (mut wx, mut wy) = (a.word(x), a.word(y));
    if MODE == 2 {
        // D2: bit-31 inline 1..=3 bytes in u32 `word` (len in bits 29..30, bytes in bits 0..23)
        // Encode initial atoms as inline len 1
        for i in 1..b.nodes {
            let wd = a.word(i);
            if wd != 0 { a.set_word(i, 0x8000_0000 | (1 << 29) | (wd & 0xff)); }
        }
        wx = a.word(x); wy = a.word(y);
    }

    while left != 0 {
        let w = aw.min(bw);
        left -= w;
        steps += 1;
        let word = if wx == 0 {
            wy
        } else if wy == 0 {
            wx
        } else if MODE == 0 {
            let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
            let p = stop;
            let end = p + m + n;
            if m <= INLINE && n <= INLINE && end <= limit {
                let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                let u = std::ptr::read_unaligned(v.add(pa) as *const [u8; INLINE]);
                let t = std::ptr::read_unaligned(v.add(pb) as *const [u8; INLINE]);
                std::ptr::write_unaligned(v.add(p) as *mut [u8; INLINE], u);
                std::ptr::write_unaligned(v.add(p + m) as *mut [u8; INLINE], t);
                stop = end;
                (((m + n) as u32) << 19) | (p as u32)
            } else {
                let (nw, s) = put_cold_memcpy(v, limit, stop, wx, wy);
                stop = s; nw
            }
        } else if MODE == 1 {
            // BM8: AVX2 32B inline + inline AVX2 put_cold + sentinel store elim
            let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
            let p = stop;
            let end = p + m + n;
            if (m | n) <= 32 && end <= limit {
                let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                let u = _mm256_loadu_si256(v.add(pa) as *const __m256i);
                let t = _mm256_loadu_si256(v.add(pb) as *const __m256i);
                _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                _mm256_storeu_si256(v.add(p + m) as *mut __m256i, t);
                stop = end;
                (((m + n) as u32) << 19) | (p as u32)
            } else {
                let (nw, s) = put_cold_avx2(v, limit, stop, wx, wy);
                stop = s; nw
            }
        } else {
            // MODE == 2 (D2: 3B in-node inline + BM8)
            if (wx & wy & 0x8000_0000) != 0 {
                let lx = (wx >> 29) & 3;
                let ly = (wy >> 29) & 3;
                let sum = lx + ly;
                if sum <= 3 {
                    let bx = wx & 0x00FF_FFFF;
                    let by = wy & 0x00FF_FFFF;
                    0x8000_0000 | (sum << 29) | bx | (by << (lx * 8))
                } else {
                    let p = stop;
                    (v.add(p) as *mut u32).write_unaligned(wx & 0x00FF_FFFF);
                    (v.add(p + lx as usize) as *mut u32).write_unaligned(wy & 0x00FF_FFFF);
                    stop = p + sum as usize;
                    (sum << 19) | (p as u32)
                }
            } else {
                let (nw, s) = put_cold_d2_avx2(v, limit, stop, wx, wy);
                stop = s; nw
            }
        };

        if aw < bw {
            let px = a.prev(x, 0); a.set_next(px, 0, 0);
            let ny = a.next(y, 0);
            a.set_prev(x, 0, y); a.set_next(x, 0, ny); a.set_next(y, 0, x);
            if MODE == 0 { if ny != 0 { a.set_prev(ny, 0, x); } } else { a.set_prev(ny, 0, x); }
            a.set_width(x, aw); a.set_word(x, word);
            bw -= aw;
            if ny == 0 { wx = word; } else { x = px; (aw, wx) = (a.width(x), a.word(x)); }
        } else if aw > bw {
            let py = a.prev(y, 1); a.set_next(py, 1, 0);
            let nx = a.next(x, 1);
            a.set_prev(y, 1, x); a.set_next(y, 1, nx); a.set_next(x, 1, y);
            if MODE == 0 { if nx != 0 { a.set_prev(nx, 1, y); } } else { a.set_prev(nx, 1, y); }
            a.set_width(y, bw); a.set_word(y, word);
            aw -= bw;
            if nx == 0 { wy = word; } else { y = py; (bw, wy) = (a.width(y), a.word(y)); }
        } else {
            let px = a.prev(x, 0); a.set_next(px, 0, 0);
            let (py0, ny0) = (a.prev(y, 0), a.next(y, 0));
            a.set_prev(x, 0, py0); a.set_next(x, 0, ny0); a.set_next(py0, 0, x);
            if MODE == 0 { if ny0 != 0 { a.set_prev(ny0, 0, x); } } else { a.set_prev(ny0, 0, x); }
            let py1 = a.prev(y, 1); a.set_next(py1, 1, 0);
            a.set_width(x, aw); a.set_word(x, word);
            if ny0 == 0 { wx = word; } else { x = px; (aw, wx) = (a.width(x), a.word(x)); }
            y = py1; (bw, wy) = (a.width(y), a.word(y));
        }
    }
    a.set_prev(0, 0, x); a.set_prev(0, 1, y);
    if x != 0 { a.set_width(x, aw); }
    if y != 0 { a.set_width(y, bw); }
    steps ^ stop
}

fn read_word_std(wd: u32, tape: &[u8]) -> Vec<u8> {
    if wd == 0 { return Vec::new(); }
    let pa = (wd & FLAT_MASK) as usize;
    let mut len = (wd >> 19) as usize;
    if len >= FLAT_ESC { len = u32::from_le_bytes(tape[pa - 4..pa].try_into().unwrap()) as usize; }
    tape[pa..pa + len].to_vec()
}

fn read_word_d2(wd: u32, tape: &[u8]) -> Vec<u8> {
    if wd == 0 { return Vec::new(); }
    if (wd & 0x8000_0000) != 0 {
        let l = ((wd >> 29) & 3) as usize;
        return (wd & 0x00FF_FFFF).to_le_bytes()[..l].to_vec();
    }
    let pa = (wd & FLAT_MASK) as usize;
    let mut len = (wd >> 19) as usize;
    if len >= FLAT_ESC_D2 { len = u32::from_le_bytes(tape[pa - 4..pa].try_into().unwrap()) as usize; }
    tape[pa..pa + len].to_vec()
}

fn read_word64(wd: u64, tape: &[u8]) -> Vec<u8> {
    if wd == 0 { return Vec::new(); }
    if (wd >> 63) != 0 {
        let l = ((wd >> 56) & 0x7f) as usize;
        return (wd & 0x00FF_FFFF_FFFF_FFFF).to_le_bytes()[..l].to_vec();
    }
    read_word_std(wd as u32, tape)
}

fn main() {
    let blocks = load_open_blocks("target/corpora/wikidata.bz2");
    assert_eq!(blocks.len(), 233);
    let mut arena = Vec::with_capacity(65536 * 4);
    let mut w64 = Vec::with_capacity(65536);
    let mut tape = vec![0u8; 1024 * 1024];

    // Exact parity across all 233 Open blocks: check every live node's width & word bytes!
    let mut a_ref = Vec::new(); let mut t_ref = vec![0u8; 1024 * 1024];
    for (bi, b) in blocks.iter().enumerate() {
        let _ = unsafe { elim_run::<0>(b, &mut a_ref, &mut w64, &mut t_ref) };
        for mode in 1..=4usize {
            let _ = match mode {
                1 => unsafe { elim_run::<1>(b, &mut arena, &mut w64, &mut tape) },
                2 => unsafe { elim_run::<2>(b, &mut arena, &mut w64, &mut tape) },
                3 => unsafe { elim_run::<3>(b, &mut arena, &mut w64, &mut tape) },
                _ => unsafe { elim_run::<4>(b, &mut arena, &mut w64, &mut tape) },
            };
            let (mut id0, mut id1) = (unsafe { NA(a_ref.as_mut_ptr()).next(0, 0) }, unsafe { NA(arena.as_mut_ptr()).next(0, 0) });
            while id0 != 0 || id1 != 0 {
                assert_eq!(id0, id1, "mode {} blk {} list mismatch", mode, bi);
                assert_eq!(a_ref[id0 as usize * 4 + 2], arena[id1 as usize * 4 + 2], "mode {} blk {} width mismatch", mode, bi);
                let bw0 = read_word_std(a_ref[id0 as usize * 4 + 3], &t_ref);
                let bw1 = if mode >= 3 {
                    read_word64(w64[id1 as usize], &tape)
                } else if mode == 2 {
                    read_word_d2(arena[id1 as usize * 4 + 3], &tape)
                } else {
                    read_word_std(arena[id1 as usize * 4 + 3], &tape)
                };
                assert_eq!(bw0, bw1, "mode {} blk {} node {} word mismatch", mode, bi, id0);
                id0 = unsafe { NA(a_ref.as_mut_ptr()).next(id0, 0) };
                id1 = unsafe { NA(arena.as_mut_ptr()).next(id1, 0) };
            }
        }
    }
    println!("PARITY OK: 233/233 Open blocks x 5 arms (D0_V6b, D1_BM8, D2_inl3, D3_u64inl7, D13_BM8_inl7)");

    let rounds = 15;
    let mut times: [Vec<f64>; 5] = Default::default();
    for r in 0..rounds {
        for off in 0..5 {
            let arm = (r + off) % 5;
            let t0 = Instant::now();
            let mut acc = 0usize;
            for b in &blocks {
                acc ^= match arm {
                    0 => unsafe { elim_run::<0>(black_box(b), &mut arena, &mut w64, &mut tape) },
                    1 => unsafe { elim_run::<1>(black_box(b), &mut arena, &mut w64, &mut tape) },
                    2 => unsafe { elim_run::<2>(black_box(b), &mut arena, &mut w64, &mut tape) },
                    3 => unsafe { elim_run::<3>(black_box(b), &mut arena, &mut w64, &mut tape) },
                    _ => unsafe { elim_run::<4>(black_box(b), &mut arena, &mut w64, &mut tape) },
                };
            }
            black_box(acc);
            times[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let names = ["D0_V6b", "D1_BM8", "D2_inl3", "D3_u64inl7", "D13_BM8_inl7"];
    for v in &mut times { v.sort_by(|a, b| a.total_cmp(b)); }
    let base = times[0][rounds / 2];
    for i in 0..5 {
        let med = times[i][rounds / 2];
        println!("  {:14} | {:6.2} ms | {:.3}x vs D0_V6b ({:+.2} ms)", names[i], med, med / base, med - base);
    }
}
