//! Round 5 micro-kernel for Family N (B4-Hybrid: Flat-32 BM8 + Lazy-Long-DAG):
//!   - D1_bm8:          PR #3814 atlas-elim-bm8 + D5-style tape-side seal (whole Induction+Seal span)
//!   - N1_hybrid32_dag: Exact BM8 32B inline fast path for m<=32 && n<=32; lazy DAG node for m>32 || n>32
//!   - N2_hybrid16_dag: Same with threshold 16 (checks whether deferring 17..=32B helps or hurts)
//!
//! Exact 233/233 Open Wikidata band-by-band decoded byte parity verified before timing.

use std::fs;
use std::hint::black_box;
use std::time::Instant;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const END_MAGIC: u64 = 0x1772_4538_5090;
const FLAT_SPACE: usize = 1 << 19; // 512 KiB for D1
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const DAG_BIT: u32 = 1 << 18; // bit 18 in N1/N2
const DAG_MASK: u32 = DAG_BIT - 1; // 262_144 max flat offset & max DAG nodes
const FLAT_ESC: usize = (1 << 13) - 1; // 8191
const INLINE: usize = 16;
const LIMIT: usize = 16;
const LONG: u8 = 255;

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    bits: u32,
}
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
    thin: [u32; 256],
    init_a: Vec<u32>,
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
            out.push(OpenBlock { n: n as u32, thin, init_a: a });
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

#[inline(always)]
fn long_hash(bytes: &[u8]) -> u64 {
    let n = bytes.len();
    let h0 = u64::from_le_bytes(bytes[..8].try_into().unwrap());
    let h1 = u64::from_le_bytes(bytes[n - 8..].try_into().unwrap());
    let h2 = u64::from_le_bytes(bytes[n / 2 - 4..n / 2 + 4].try_into().unwrap());
    let mut h = (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= h0.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = h.rotate_left(31) ^ h1.wrapping_mul(0x94d0_49bb_1331_11eb);
    h = h.rotate_left(27) ^ h2;
    h ^ (h >> 30)
}

#[inline(always)]
fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut b = [0u8; INLINE];
    b[0..4].copy_from_slice(&start.to_le_bytes());
    b[4..8].copy_from_slice(&end.to_le_bytes());
    b
}

#[inline(always)]
fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let s = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let e = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[s..e]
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
unsafe fn put_cold_bm8(v: *mut u8, limit: usize, stop: usize, wx: u32, wy: u32) -> (u32, usize) {
    let mut m = (wx >> 19) as usize;
    let pa = (wx & FLAT_MASK) as usize;
    if m >= FLAT_ESC { m = u32::from_le_bytes(*(v.add(pa - 4) as *const [u8; 4])) as usize; }
    let mut n = (wy >> 19) as usize;
    let pb = (wy & FLAT_MASK) as usize;
    if n >= FLAT_ESC { n = u32::from_le_bytes(*(v.add(pb - 4) as *const [u8; 4])) as usize; }
    let len = m + n;
    let prefix = if len >= FLAT_ESC { 4 } else { 0 };
    let p = stop + prefix;
    let end = p + len;
    assert!(end <= limit && p <= FLAT_MASK as usize);
    if prefix != 0 { (v.add(p - 4) as *mut u32).write_unaligned((len as u32).to_le()); }
    copy_avx2_no_memmove(v.add(p), v.add(pa), m);
    copy_avx2_no_memmove(v.add(p + m), v.add(pb), n);
    ((((len.min(FLAT_ESC)) as u32) << 19) | (p as u32), end)
}

#[inline(never)]
fn push_dag(dag: &mut Vec<(u32, u32, u32)>, v: &[u8], wx: u32, wy: u32) -> u32 {
    let len_of = |w: u32| -> u32 {
        if (w & DAG_BIT) != 0 {
            dag[(w & DAG_MASK) as usize].2
        } else {
            let l = w >> 19;
            if l as usize >= FLAT_ESC {
                let p = (w & DAG_MASK) as usize;
                u32::from_le_bytes(v[p - 4..p].try_into().unwrap())
            } else {
                l
            }
        }
    };
    let len = len_of(wx) + len_of(wy);
    let idx = dag.len() as u32;
    assert!((idx as usize) < DAG_BIT as usize, "dag overflow");
    dag.push((wx, wy, len));
    ((len.min(FLAT_ESC as u32)) << 19) | DAG_BIT | idx
}

struct Work {
    arena: Vec<u32>,
    tape: Vec<u8>,
    dag: Vec<(u32, u32, u32)>,
    stack: Vec<u32>,
    long_table: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
    band_codes: Vec<u32>,
}

impl Work {
    fn new() -> Self {
        Self {
            arena: Vec::with_capacity(65536),
            tape: vec![0u8; 512 * 1024 + 64],
            dag: Vec::with_capacity(32768),
            stack: Vec::with_capacity(1024),
            long_table: vec![0u32; 1024],
            inline16: Vec::with_capacity(16384),
            lens: Vec::with_capacity(16384),
            spelling: Vec::with_capacity(256 * 1024),
            band_codes: Vec::with_capacity(16384),
        }
    }
    fn reset_dict(&mut self) {
        self.long_table.fill(0);
        self.inline16.clear();
        self.lens.clear();
        for c in 0..=255u8 {
            let mut slot = [0u8; INLINE];
            slot[0] = c;
            self.inline16.push(slot);
            self.lens.push(1);
        }
        self.spelling.clear();
        self.band_codes.clear();
    }
}

#[derive(Default, Clone, Copy)]
struct Stats {
    tape_bytes_written: u64,
    max_tape_stop: usize,
    dag_nodes_created: u64,
    max_dag_nodes: usize,
    dag_roots_flattened: u64,
    dag_leaves_copied: u64,
    dag_node_splits: u64,
    spelling_bytes_written: u64,
}

#[inline(never)]
fn seal_long_flat(
    base: &[u8],
    ab: u8,
    long_table: &mut [u32],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let wlen = base.len();
    let mut tmp_h = {
        let mut h = ((wlen + 1) as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let h0 = u64::from_le_bytes(base[..8].try_into().unwrap());
        let h1 = (u64::from_le_bytes(base[wlen - 8..].try_into().unwrap()) >> 8) | ((ab as u64) << 56);
        let h2 = u64::from_le_bytes(base[(wlen + 1) / 2 - 4..(wlen + 1) / 2 + 4].try_into().unwrap());
        h ^= h0.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = h.rotate_left(31) ^ h1.wrapping_mul(0x94d0_49bb_1331_11eb);
        h = h.rotate_left(27) ^ h2;
        h ^ (h >> 30)
    };
    let idx = tmp_h as usize & (long_table.len() - 1);
    let _ = &mut tmp_h;
    let old = long_table[idx] as usize;
    if old != 0 && lens[old] == LONG {
        let ow = long_word(&inline16[old], spelling);
        if ow.len() == wlen + 1 && ow[wlen] == ab && &ow[..wlen] == base {
            return old as u32;
        }
    }
    let start = spelling.len();
    spelling.extend_from_slice(base);
    spelling.push(ab);
    let code = lens.len() as u32;
    inline16.push(long_slot(start as u32, spelling.len() as u32));
    lens.push(LONG);
    long_table[idx] = code;
    code
}

#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn seal_long_dag(
    word: u32,
    ab: u8,
    v: *const u8,
    dag: &[(u32, u32, u32)],
    stack: &mut Vec<u32>,
    long_table: &mut [u32],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
    stats: Option<&mut Stats>,
) -> u32 {
    use std::arch::x86_64::*;
    let wlen = dag[(word & DAG_MASK) as usize].2 as usize;
    let start = spelling.len();
    spelling.reserve(wlen + 1 + 64);
    let sp_base = spelling.as_mut_ptr().add(start);
    let mut pos = 0usize;
    let mut leaves = 0u64;
    stack.clear();
    stack.push(word);
    while let Some(h) = stack.pop() {
        if (h & DAG_BIT) == 0 {
            let l = (h >> 19) as usize;
            let p = (h & DAG_MASK) as usize;
            let u0 = _mm256_loadu_si256(v.add(p) as *const __m256i);
            _mm256_storeu_si256(sp_base.add(pos) as *mut __m256i, u0);
            if l > 32 {
                let u1 = _mm256_loadu_si256(v.add(p + 32) as *const __m256i);
                _mm256_storeu_si256(sp_base.add(pos + 32) as *mut __m256i, u1);
            }
            pos += l;
            leaves += 1;
        } else {
            let (l, r, _) = *dag.get_unchecked((h & DAG_MASK) as usize);
            stack.push(r);
            stack.push(l);
        }
    }
    debug_assert_eq!(pos, wlen);
    *sp_base.add(wlen) = ab;
    let full = std::slice::from_raw_parts(sp_base, wlen + 1);
    let idx = long_hash(full) as usize & (long_table.len() - 1);
    if let Some(st) = stats {
        st.dag_roots_flattened += 1;
        st.dag_leaves_copied += leaves;
    }
    let old = long_table[idx] as usize;
    if old != 0 && lens[old] == LONG {
        let ow = long_word(&inline16[old], spelling);
        if ow == full {
            return old as u32;
        }
    }
    spelling.set_len(start + wlen + 1);
    let code = lens.len() as u32;
    inline16.push(long_slot(start as u32, (start + wlen + 1) as u32));
    lens.push(LONG);
    long_table[idx] = code;
    code
}

/// MODE 0 = D1_bm8, MODE 1 = N1_hybrid32_dag, MODE 2 = N2_hybrid16_dag
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn run_block<const MODE: usize>(
    b: &OpenBlock,
    w: &mut Work,
    mut stats: Option<&mut Stats>,
) -> usize {
    use std::arch::x86_64::*;
    w.arena.clear();
    w.arena.extend_from_slice(&b.init_a);
    w.dag.clear();
    w.reset_dict();
    let limit = if MODE == 0 { FLAT_SPACE - 64 } else { DAG_BIT as usize - 64 };
    for c in 0..256usize { w.tape[c] = c as u8; }
    let mut stop = 256usize;
    let v = w.tape.as_mut_ptr();
    let a = NA(w.arena.as_mut_ptr());
    let mut left = b.n;

    let mut x = a.prev(0, 0);
    let mut y = a.prev(0, 1);
    let (mut aw, mut bw) = (a.width(x), a.width(y));
    let (mut wx, mut wy) = (a.word(x), a.word(y));

    while left != 0 {
        let step_w = aw.min(bw);
        left -= step_w;
        if x == y {
            let (px, py) = (a.prev(x, 0), a.prev(x, 1));
            a.set_next(px, 0, 0);
            a.set_next(py, 1, 0);
            (x, y) = (px, py);
            (aw, bw) = (a.width(x), a.width(y));
            (wx, wy) = (a.word(x), a.word(y));
            continue;
        }
        let word = if wx == 0 {
            wy
        } else if wy == 0 {
            wx
        } else if MODE == 0 {
            let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
            let p = stop;
            let end = p + m + n;
            if m <= 32 && n <= 32 && end <= limit {
                let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                let u = _mm256_loadu_si256(v.add(pa) as *const __m256i);
                let t = _mm256_loadu_si256(v.add(pb) as *const __m256i);
                _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                _mm256_storeu_si256(v.add(p + m) as *mut __m256i, t);
                stop = end;
                (((m + n) as u32) << 19) | (p as u32)
            } else {
                let (nw, s) = put_cold_bm8(v, limit, stop, wx, wy);
                stop = s;
                nw
            }
        } else {
            let thr = if MODE == 1 { 32 } else { 16 };
            let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
            let p = stop;
            let end = p + m + n;
            if m <= thr && n <= thr && end <= limit {
                let (pa, pb) = ((wx & DAG_MASK) as usize, (wy & DAG_MASK) as usize);
                if MODE == 1 {
                    let u = _mm256_loadu_si256(v.add(pa) as *const __m256i);
                    let t = _mm256_loadu_si256(v.add(pb) as *const __m256i);
                    _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                    _mm256_storeu_si256(v.add(p + m) as *mut __m256i, t);
                } else {
                    let u = std::ptr::read_unaligned(v.add(pa) as *const [u8; 16]);
                    let t = std::ptr::read_unaligned(v.add(pb) as *const [u8; 16]);
                    std::ptr::write_unaligned(v.add(p) as *mut [u8; 16], u);
                    std::ptr::write_unaligned(v.add(p + m) as *mut [u8; 16], t);
                }
                stop = end;
                (((m + n) as u32) << 19) | (p as u32)
            } else {
                push_dag(&mut w.dag, &w.tape, wx, wy)
            }
        };
        if aw < bw {
            let px = a.prev(x, 0);
            a.set_next(px, 0, 0);
            let ny = a.next(y, 0);
            a.set_prev(x, 0, y);
            a.set_next(x, 0, ny);
            a.set_next(y, 0, x);
            a.set_prev(ny, 0, x);
            a.set_width(x, aw);
            a.set_word(x, word);
            bw -= aw;
            if ny == 0 { wx = word; }
            else { x = px; (aw, wx) = (a.width(x), a.word(x)); }
        } else if aw > bw {
            let py = a.prev(y, 1);
            a.set_next(py, 1, 0);
            let nx = a.next(x, 1);
            a.set_prev(y, 1, x);
            a.set_next(y, 1, nx);
            a.set_next(x, 1, y);
            a.set_prev(nx, 1, y);
            a.set_width(y, bw);
            a.set_word(y, word);
            aw -= bw;
            if nx == 0 { wy = word; }
            else { y = py; (bw, wy) = (a.width(y), a.word(y)); }
        } else {
            let px = a.prev(x, 0);
            a.set_next(px, 0, 0);
            let (py0, ny0) = (a.prev(y, 0), a.next(y, 0));
            a.set_prev(x, 0, py0);
            a.set_next(x, 0, ny0);
            a.set_next(py0, 0, x);
            a.set_prev(ny0, 0, x);
            let py1 = a.prev(y, 1);
            a.set_next(py1, 1, 0);
            a.set_width(x, aw);
            a.set_word(x, word);
            if ny0 == 0 { wx = word; }
            else { x = px; (aw, wx) = (a.width(x), a.word(x)); }
            y = py1;
            (bw, wy) = (a.width(y), a.word(y));
        }
    }
    a.set_prev(0, 0, x);
    a.set_prev(0, 1, y);
    if x != 0 { a.set_width(x, aw); }
    if y != 0 { a.set_width(y, bw); }

    if let Some(st) = stats.as_deref_mut() {
        st.tape_bytes_written += (stop - 256) as u64;
        st.max_tape_stop = st.max_tape_stop.max(stop);
        st.dag_nodes_created += w.dag.len() as u64;
        st.max_dag_nodes = st.max_dag_nodes.max(w.dag.len());
    }

    // Seal all surviving bands into (inline16, lens, spelling)
    let mut id = a.next(0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    let mut last_dag_id = u32::MAX;
    for (ab_u, &tc) in b.thin.iter().enumerate() {
        if tc == 0 { continue; }
        let ab = ab_u as u8;
        let end = k + tc;
        while k < end {
            let nw = a.width(id);
            let nw_word = a.word(id);
            let width = (end - k).min(nw - in_node);
            let code = if nw_word == 0 {
                ab as u32
            } else if MODE != 0 && (nw_word & DAG_BIT) != 0 {
                if id == last_dag_id {
                    if let Some(st) = stats.as_deref_mut() { st.dag_node_splits += 1; }
                }
                last_dag_id = id;
                seal_long_dag(
                    nw_word, ab, v, &w.dag, &mut w.stack,
                    &mut w.long_table, &mut w.inline16, &mut w.lens, &mut w.spelling,
                    stats.as_deref_mut(),
                )
            } else {
                let mask = if MODE == 0 { FLAT_MASK } else { DAG_MASK };
                let p = (nw_word & mask) as usize;
                let mut wl = (nw_word >> 19) as usize;
                if wl >= FLAT_ESC {
                    wl = u32::from_le_bytes(*(v.add(p - 4) as *const [u8; 4])) as usize;
                }
                if wl == 0 {
                    ab as u32
                } else if wl < INLINE {
                    let mut arr = std::ptr::read_unaligned(v.add(p) as *const [u8; INLINE]);
                    arr[wl] = ab;
                    let c = w.lens.len() as u32;
                    w.inline16.push(arr);
                    w.lens.push((wl + 1) as u8);
                    c
                } else {
                    let base = std::slice::from_raw_parts(v.add(p), wl);
                    seal_long_flat(base, ab, &mut w.long_table, &mut w.inline16, &mut w.lens, &mut w.spelling)
                }
            };
            w.band_codes.push(code);
            in_node += width;
            k += width;
            if in_node == nw {
                id = a.next(id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    if let Some(st) = stats {
        st.spelling_bytes_written += w.spelling.len() as u64;
    }
    w.band_codes.len()
}

fn decode_band_bytes(w: &Work, code: u32, out: &mut Vec<u8>) {
    let ci = code as usize;
    let l = w.lens[ci];
    if l == LONG {
        out.extend_from_slice(long_word(&w.inline16[ci], &w.spelling));
    } else {
        out.extend_from_slice(&w.inline16[ci][..l as usize]);
    }
}

fn main() {
    let blocks = load_open_blocks("target/corpora/wikidata.bz2");
    assert_eq!(blocks.len(), 233);
    let mut w0 = Work::new();
    let mut w1 = Work::new();
    let mut s = [Stats::default(); 3];
    let mut b0 = Vec::new();
    let mut b1 = Vec::new();

    for (bi, blk) in blocks.iter().enumerate() {
        let nb0 = unsafe { run_block::<0>(blk, &mut w0, Some(&mut s[0])) };
        for mode in 1..=2usize {
            let nb1 = unsafe {
                match mode {
                    1 => run_block::<1>(blk, &mut w1, Some(&mut s[1])),
                    _ => run_block::<2>(blk, &mut w1, Some(&mut s[2])),
                }
            };
            assert_eq!(nb0, nb1, "blk {bi} mode {mode} nbands mismatch");
            for j in 0..nb0 {
                b0.clear(); b1.clear();
                decode_band_bytes(&w0, w0.band_codes[j], &mut b0);
                decode_band_bytes(&w1, w1.band_codes[j], &mut b1);
                assert_eq!(b0, b1, "blk {bi} mode {mode} band {j} byte mismatch");
            }
        }
    }
    let names = ["D1_bm8", "N1_hybrid32_dag", "N2_hybrid16_dag"];
    println!("=== B4-Hybrid 233/233 PARITY OK ===");
    for i in 0..3 {
        let st = s[i];
        println!("  {:16} | tape={:>10} B (max {:>6}) | dag_nodes={:>8} (max {:>5}) | roots={:>7} leaves={:>9} splits={:>5} | spell={:>10} B | long_tot={:>10} B",
            names[i], st.tape_bytes_written, st.max_tape_stop,
            st.dag_nodes_created, st.max_dag_nodes,
            st.dag_roots_flattened, st.dag_leaves_copied, st.dag_node_splits,
            st.spelling_bytes_written, st.tape_bytes_written + st.spelling_bytes_written);
    }

    let rounds = 15;
    let mut times: [Vec<f64>; 3] = Default::default();
    for rd in 0..rounds {
        for off in 0..3 {
            let arm = (rd + off) % 3;
            let t0 = Instant::now();
            let mut acc = 0usize;
            for blk in &blocks {
                acc ^= unsafe {
                    match arm {
                        0 => run_block::<0>(blk, &mut w0, None),
                        1 => run_block::<1>(blk, &mut w0, None),
                        _ => run_block::<2>(blk, &mut w0, None),
                    }
                };
            }
            black_box(acc);
            times[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for v in &mut times { v.sort_by(|x, y| x.total_cmp(y)); }
    let base = times[0][rounds / 2];
    println!("\n=== TIMING ({} rounds, CPU 0 pinned, full Induction + Seal) ===", rounds);
    for i in 0..3 {
        let med = times[i][rounds / 2];
        let d1 = med - base;
        let d4 = 4.0 * d1;
        // plan.py scaling: alpha=0.1641, kappa=0.104 (regressions unattenuated)
        let adj_wall = if d4 < 0.0 { d4 * 0.104 * (1.0 - 0.1641) } else { d4 * 0.104 };
        println!("  {:16} | {:6.2} ms | {:.3}x vs D1 ({:+.2} ms) | dCPU x4 {:+6.2} ms | adj dWall {:+5.2} ms",
            names[i], med, med / base, d1, d4, adj_wall);
    }
}
