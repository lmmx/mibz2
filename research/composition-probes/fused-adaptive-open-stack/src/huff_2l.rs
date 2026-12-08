#![deny(unsafe_op_in_unsafe_fn)]
//! Per-block adaptive two-lane `u32` BMI2 Huffman decoder streaming directly into paired
//! 4 KiB L1d `u8` `ChunkSink`s (`adaptive-2lane-chunk-huff`, zero `Vec<u16>`, `0 vzeroupper`).
//!
//! When two adjacent blocks (located by `SafeF4` magic scanning) have combined active Huffman
//! tables fitting 32 KiB L1d (`used_tables_a + used_tables_b <= t_max`, or both blocks are
//! `!multi` uniform tables when enabled), both bitstreams decode interleaved in a 10-register
//! zero-spill BMI2 loop (`drive_pair_chunk_u32_bmi2`), flushing 4 KiB `u8` chunks directly to
//! `sink_a` and `sink_b`. Dense 6-table pairs (e.g., `text`: 12 tables = 48 KiB > 32 KiB L1d)
//! automatically fall back to solo 1-lane decoding with zero L1d thrashing.

use fused_scan_mtf::fused_huff::{ChunkSink, Reg, CHUNK_LEN};
use mibz2::block::{BLOCK_MAGIC, END_MAGIC};
use mibz2::ErrorKind;

#[derive(Clone, Copy, Debug)]
pub struct TwoLaneMeta {
    pub crc: u32,
    pub orig_ptr: u32,
    pub end_bit: u64,
}

struct Patches2L {
    pos: [u16; CHUNK_LEN],
    len: usize,
}

impl Default for Patches2L {
    fn default() -> Self {
        Self {
            pos: [0; CHUNK_LEN],
            len: 0,
        }
    }
}

impl Patches2L {
    #[inline(always)]
    fn clear(&mut self) {
        self.len = 0;
    }

    #[inline(always)]
    fn push(&mut self, at: usize) {
        if let Some(slot) = self.pos.get_mut(self.len) {
            *slot = at as u16;
            self.len += 1;
        }
    }

    #[inline(always)]
    fn slice(&self) -> &[u16] {
        &self.pos[..self.len]
    }
}

const MAX_ALPHA: usize = 258;
const MAX_GROUPS: usize = 6;
const MAX_SELECTORS: usize = 18_002;
const MAX_CODE_LEN: usize = 23;
const GROUP: usize = 50;
const PAIR_GATE_SEL: usize = 64;
const TRIPLE_GATE_SEL: usize = 1024;

const LUT_BITS: u32 = 10;
const LUT_LEN: usize = 1 << LUT_BITS;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

const SYM256: u32 = 1 << 26;
const SUB_PTR: u32 = 1 << 27;
const BAD: u32 = 1 << 28;
const EOB_FAST: u32 = 1 << 29;
const SYM1: u32 = 6;
const SYM2: u32 = 14;
const SYM3: u32 = 22;
const CNT_SH: u32 = 30;

/// Flush threshold matching `fused_scan_mtf::fused_huff` (`CHUNK_LEN = 4224`, leaving > 160 B slack).
const CHUNK_STOP: usize = 4064;
const BATCH_SYMS: usize = 12; // 4 steps x up to 3 symbols/step

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TwoLaneGate {
    /// Maximum combined active tables (`used_a + used_b <= t_max`) for 2-lane interleaving.
    pub t_max: u32,
    /// Allow 2-lane interleaving when both blocks have `!any_multi` (uniform corpora like `random`/`records`).
    pub allow_uniform: bool,
}

impl TwoLaneGate {
    pub const OFF: Self = Self {
        t_max: 0,
        allow_uniform: false,
    };
    pub const T8_UNIFORM: Self = Self {
        t_max: 8,
        allow_uniform: true,
    };
    pub const T8_STRICT: Self = Self {
        t_max: 8,
        allow_uniform: false,
    };
    pub const T6_UNIFORM: Self = Self {
        t_max: 6,
        allow_uniform: true,
    };
    pub const T12_ALL: Self = Self {
        t_max: 12,
        allow_uniform: true,
    };
}

#[repr(align(64))]
struct AlignedChunk([u8; CHUNK_LEN]);

impl Default for AlignedChunk {
    fn default() -> Self {
        Self([0u8; CHUNK_LEN])
    }
}

pub struct Huff2L {
    lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    multi: bool,
    alpha: i32,
    eob: u16,
}

impl Default for Huff2L {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 256],
            min_len: 1,
            multi: false,
            alpha: 0,
            eob: 0,
        }
    }
}

impl Huff2L {
    pub fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let n = alpha.min(256);
        self.sym_len[..n].copy_from_slice(&lens[..n]);
        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            if lu < min_l {
                min_l = lu;
            }
            if lu > max_l {
                max_l = lu;
            }
        }
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0u16; MAX_CODE_LEN];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as u16;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            let idx = pos[lu] as usize;
            self.perm[idx] = j as u16;
            pos[lu] = (idx + 1) as u16;
        }
        let mut limit = [0i32; MAX_CODE_LEN];
        let mut vec = 0i32;
        for i in min_l..=max_l {
            vec += counts[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in min_l + 1..=max_l {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        self.limit = limit;
        self.base = base;
        self.min_len = min_l as u32;
        self.alpha = alpha as i32;
        self.eob = eob;

        let mut lut = [0u32; LUT_LEN];
        let mut s1_entries: [(u32, u32); MAX_ALPHA] = [(0, 0); MAX_ALPHA];
        let mut n_s1 = 0usize;
        let mut code = 0usize;
        let mut next_prefix = 0usize;
        for len in min_l..=max_l.min(LUT_BITS as usize) {
            let c = counts[len] as usize;
            let shift = LUT_BITS as usize - len;
            let span = 1usize << shift;
            let base_idx = pos[len] as usize - c;
            for k in 0..c {
                let sym = self.perm[base_idx + k];
                let entry = if sym == eob {
                    EOB_FAST | (len as u32)
                } else if sym == 256 {
                    SYM256 | (len as u32)
                } else {
                    let e = (1u32 << CNT_SH) | ((sym as u32) << SYM1) | (len as u32);
                    s1_entries[n_s1] = (sym as u32, len as u32);
                    n_s1 += 1;
                    e
                };
                let start = code << shift;
                lut[start..start + span].fill(entry);
                next_prefix = start + span;
                code += 1;
            }
            code <<= 1;
        }
        // Build SubLut for 11..=20-bit codes
        let mut sub_used = 0usize;
        if max_l > LUT_BITS as usize {
            let mut prefix = next_prefix;
            let mut sub_code = code;
            let mut rem_by_len = [0usize; MAX_CODE_LEN];
            for l in (LUT_BITS as usize + 1)..=max_l {
                rem_by_len[l] = counts[l] as usize;
            }
            // Populate sub_lut per 10-bit prefix using exact canonical table walk.
            // Determine for each prefix > next_prefix what max_len exists under it.
            let mut sub_starts = [0usize; MAX_CODE_LEN];
            for l in (LUT_BITS as usize + 1)..=max_l {
                sub_starts[l] = pos[l] as usize - counts[l] as usize;
            }
            // Assign canonical codes to all symbols of length > LUT_BITS
            let mut syms_long: [(u32, u8, u16); MAX_ALPHA] = [(0, 0, 0); MAX_ALPHA];
            let mut n_long = 0usize;
            for l in (LUT_BITS as usize + 1)..=max_l {
                let c = counts[l] as usize;
                let st = sub_starts[l];
                for k in 0..c {
                    syms_long[n_long] = (sub_code as u32, l as u8, self.perm[st + k]);
                    n_long += 1;
                    sub_code += 1;
                }
                sub_code <<= 1;
            }
            let mut li = 0usize;
            while prefix < LUT_LEN {
                let mut max_sub_d = 0usize;
                let mut end_li = li;
                while end_li < n_long {
                    let (sc, l, _) = syms_long[end_li];
                    let pfx = (sc >> (l as u32 - LUT_BITS)) as usize;
                    if pfx != prefix {
                        break;
                    }
                    let d = l as usize - LUT_BITS as usize;
                    if d > max_sub_d {
                        max_sub_d = d;
                    }
                    end_li += 1;
                }
                if end_li == li {
                    lut[prefix] = BAD;
                } else if max_sub_d <= 6 && sub_used + (1usize << max_sub_d) <= SUB_CAP {
                    let d_w = max_sub_d;
                    let size = 1usize << d_w;
                    let off = sub_used;
                    self.sub_lut[off..off + size].fill(SUB_BAD_U16);
                    for &(sc, l, sym) in &syms_long[li..end_li] {
                        let d = l as usize - LUT_BITS as usize;
                        let rem_bits = sc & ((1u32 << d) - 1);
                        let fill_shift = d_w - d;
                        let fill_start = off + ((rem_bits as usize) << fill_shift);
                        let fill_span = 1usize << fill_shift;
                        let entry = (sym << 6) | (l as u16);
                        self.sub_lut[fill_start..fill_start + fill_span].fill(entry);
                    }
                    lut[prefix] = SUB_PTR | ((d_w as u32) << 16) | (off as u32);
                    sub_used += size;
                } else {
                    lut[prefix] = 0; // slow canonical fallback
                }
                li = end_li;
                prefix += 1;
            }
        } else {
            lut[next_prefix..LUT_LEN].fill(BAD);
        }

        // Pair & triple template-clone expansion (matches `src/huff.rs` / `fused_huff.rs`)
        let do_pairs = build_pairs && 2 * min_l <= LUT_BITS as usize && n_s1 > 0;
        self.multi = do_pairs;
        if do_pairs {
            let mut lut1 = lut;
            let mut p_code = 0usize;
            for len1 in min_l..=(LUT_BITS as usize - min_l) {
                let c1 = counts[len1] as usize;
                let shift1 = LUT_BITS as usize - len1;
                let base1 = pos[len1] as usize - c1;
                for k1 in 0..c1 {
                    let sym1 = self.perm[base1 + k1];
                    let start1 = p_code << shift1;
                    if sym1 < 256 && sym1 != eob {
                        let span1 = 1usize << shift1;
                        let max_l2 = LUT_BITS as usize - len1;
                        for off2 in 0..span1 {
                            let e2 = lut1[off2 << len1];
                            let cnt2 = e2 >> CNT_SH;
                            if cnt2 == 1 {
                                let len2 = (e2 & 15) as usize;
                                if len2 <= max_l2 {
                                    let sym2 = (e2 >> SYM1) & 0xff;
                                    lut[start1 + off2] = (2u32 << CNT_SH)
                                        | (sym2 << SYM2)
                                        | ((sym1 as u32) << SYM1)
                                        | ((len1 + len2) as u32);
                                }
                            }
                        }
                    }
                    p_code += 1;
                }
                p_code <<= 1;
            }
            if build_triples && 3 * min_l <= LUT_BITS as usize {
                let lut2 = lut;
                let mut t_code = 0usize;
                for len1 in min_l..=(LUT_BITS as usize - 2 * min_l) {
                    let c1 = counts[len1] as usize;
                    let shift1 = LUT_BITS as usize - len1;
                    let base1 = pos[len1] as usize - c1;
                    for k1 in 0..c1 {
                        let sym1 = self.perm[base1 + k1];
                        let start1 = t_code << shift1;
                        if sym1 < 256 && sym1 != eob {
                            let span1 = 1usize << shift1;
                            let max_rem = LUT_BITS as usize - len1;
                            for off2 in 0..span1 {
                                let e2 = lut2[off2 << len1];
                                let cnt2 = e2 >> CNT_SH;
                                if cnt2 == 2 {
                                    let len23 = (e2 & 15) as usize;
                                    if len23 <= max_rem {
                                        let sym2 = (e2 >> SYM1) & 0xff;
                                        let sym3 = (e2 >> SYM2) & 0xff;
                                        lut[start1 + off2] = (3u32 << CNT_SH)
                                            | (sym3 << SYM3)
                                            | (sym2 << SYM2)
                                            | ((sym1 as u32) << SYM1)
                                            | ((len1 + len23) as u32);
                                    }
                                }
                            }
                        }
                        t_code += 1;
                    }
                    t_code <<= 1;
                }
            }
            let _ = &mut lut1;
        }
        self.lut = lut;
    }

    #[cold]
    #[inline(never)]
    fn decode_slow(&self, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        r.refill(data);
        let mut zn = self.min_len as usize;
        let mut zvec = r.peek_live(zn as u32) as i32;
        r.skip_short(zn as u32);
        while zvec > self.limit[zn] {
            zn += 1;
            if zn > 20 {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            if r.live == 0 {
                r.refill(data);
            }
            let bit = (r.buf >> 63) as i32;
            r.buf <<= 1;
            r.live = r.live.saturating_sub(1);
            zvec = (zvec << 1) | bit;
        }
        let idx = zvec - self.base[zn];
        if idx < 0 || idx >= self.alpha {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        (Ok(self.perm[idx as usize]), r)
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if (e & EOB_FAST) != 0 {
            r.skip_short(e & 63);
            return (Ok(self.eob), r);
        }
        if (e & BAD) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        if (e & SUB_PTR) != 0 {
            r.refill(data);
            let d_w = (e >> 16) & 15;
            let off = (e & 0xffff) as usize;
            let sub_idx = ((r.buf << LUT_BITS) >> (64 - d_w)) as usize;
            let se = self.sub_lut[off + sub_idx];
            if se == SUB_BAD_U16 {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            r.skip_short((se & 63) as u32);
            return (Ok(se >> 6), r);
        }
        self.decode_slow(r, data)
    }
}

pub struct ParsedHeader {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub n_in_use: usize,
    pub max_len: usize,
    pub n_sel: usize,
    pub n_runs: usize,
    pub used_tables: u32,
    pub any_multi: bool,
    pub r: Reg,
}

pub struct LaneScratch {
    runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[Huff2L; MAX_GROUPS]>,
    chunk: Box<AlignedChunk>,
    patches: Box<Patches2L>,
}

impl Default for LaneScratch {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| Huff2L::default())),
            chunk: Box::default(),
            patches: Box::default(),
        }
    }
}

#[derive(Default)]
pub struct TwoLaneScratch {
    pub a: LaneScratch,
    pub b: LaneScratch,
    pub pairs_interleaved: usize,
    pub blocks_solo: usize,
}

fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, u8), ErrorKind> {
    let mut mtf_pos = [0u8; MAX_GROUPS];
    for (i, slot) in mtf_pos.iter_mut().enumerate().take(n_groups) {
        *slot = i as u8;
    }
    let mut n_runs = 0usize;
    let mut used = 0u8;
    let mut prev_g = u8::MAX;
    for _ in 0..n_sel {
        let mut j = 0usize;
        while r.bit(data) {
            j += 1;
            if j >= n_groups {
                return Err(ErrorKind::BadSelector);
            }
        }
        let g = mtf_pos[j];
        while j > 0 {
            mtf_pos[j] = mtf_pos[j - 1];
            j -= 1;
        }
        mtf_pos[0] = g;
        used |= 1u8 << g;
        if g == prev_g {
            runs[n_runs - 1].1 += 1;
        } else {
            runs[n_runs] = (g, 1);
            n_runs += 1;
            prev_g = g;
        }
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    Ok((n_runs, used))
}

fn read_lengths(r: &mut Reg, data: &[u8], lens: &mut [u8]) -> Result<(), ErrorKind> {
    let mut curr = r.bits(data, 5) as i32;
    for slot in lens.iter_mut() {
        loop {
            if !(1..=20).contains(&curr) {
                return Err(ErrorKind::BadCodeLength);
            }
            if !r.bit(data) {
                break;
            }
            if r.bit(data) {
                curr -= 1;
            } else {
                curr += 1;
            }
            if r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
        }
        *slot = curr as u8;
    }
    Ok(())
}

pub fn parse_block_header_2l(
    data: &[u8],
    start_bit: u64,
    level: u32,
    sc: &mut LaneScratch,
) -> Result<ParsedHeader, ErrorKind> {
    let mut r = Reg::at(data, start_bit);
    let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    if magic == END_MAGIC || magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let crc = r.bits(data, 32);
    if r.bit(data) {
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = r.bits(data, 24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return Err(ErrorKind::BadOrigPtr);
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    if n_in_use == 0 {
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        return Err(ErrorKind::BadSelectors);
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    let (n_runs, used_groups) = read_selectors(&mut r, data, n_groups, n_sel, &mut sc.runs)?;
    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    let mut any_multi = false;
    for g in 0..n_groups {
        read_lengths(&mut r, data, &mut lens[..alpha])?;
        // An oversubscribed code (Kraft sum > 1, as only a corrupt block has) would overflow
        // `build_into`'s canonical LUT fill. Shipped decoding tolerates such tables as libbzip2
        // does, so decline the 2-lane route here: the caller's solo fallback then decodes the
        // block with shipped semantics (2026-12-06 fuzz finding; REVIEW-2026-12-06.md).
        let kraft: u64 = lens[..alpha].iter().map(|&l| 1u64 << (20 - l as u32)).sum();
        if kraft > 1 << 20 {
            return Err(ErrorKind::BadHuffmanCode);
        }
        if (used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);
            any_multi |= sc.tables[g].multi;
        }
    }
    if r.overran(data) {
        return Err(ErrorKind::Truncated);
    }
    Ok(ParsedHeader {
        crc,
        orig_ptr,
        seq_to_unseq,
        n_in_use,
        max_len,
        n_sel,
        n_runs,
        used_tables: used_groups.count_ones(),
        any_multi,
        r,
    })
}

#[inline(always)]
unsafe fn refill_ptr_unchecked(p: &mut *const u8, buf: &mut u64, live: &mut u32) {
    // SAFETY: Caller ensures `p + 8 <= data.as_ptr() + data.len()`.
    let v = u64::from_be(unsafe { (*p as *const u64).read_unaligned() });
    *buf |= v >> *live;
    let take = (63 - *live) >> 3;
    *p = unsafe { p.add(take as usize) };
    *live += take * 8;
}

/// Cold out-of-line SubLut resolver keeping `drive_pair_chunk_u32_bmi2` at 10 zero-spill GPRs.
#[cold]
#[inline(never)]
unsafe fn try_inline_sub_u32(
    sub_lut: &[u16; SUB_CAP],
    eob: u16,
    e: u32,
    mut in_p: *const u8,
    mut buf: u64,
    mut live: u32,
    out_p: *mut u8,
) -> Option<(*const u8, u64, u32, *mut u8)> {
    if (e & SUB_PTR) == 0 {
        return None;
    }
    let d_w = (e >> 16) & 15;
    let off = (e & 0xffff) as usize;
    let sub_idx = ((buf << LUT_BITS) >> (64 - d_w)) as usize;
    let se = sub_lut[off + sub_idx];
    if se == SUB_BAD_U16 {
        return None;
    }
    let sym = se >> 6;
    if sym == eob || sym > 255 {
        return None;
    }
    let nb = (se & 63) as u32;
    buf <<= nb;
    live -= nb;
    unsafe {
        *out_p = sym as u8;
        refill_ptr_unchecked(&mut in_p, &mut buf, &mut live);
        Some((in_p, buf, live, out_p.add(1)))
    }
}

struct ActiveLane<'a, S: ChunkSink> {
    sc: &'a mut LaneScratch,
    sink: &'a mut S,
    r: Reg,
    run_idx: usize,
    run_rem: usize,
    cur_group: usize,
    slice_rem_syms: usize,
    check_overran: bool,
    ck: usize,
    n_runs: usize,
    active: bool,
    finished: bool,
}

impl<'a, S: ChunkSink> ActiveLane<'a, S> {
    fn new(sc: &'a mut LaneScratch, sink: &'a mut S, hdr: &ParsedHeader) -> Self {
        sc.patches.clear();
        Self {
            sc,
            sink,
            r: hdr.r,
            run_idx: 0,
            run_rem: 0,
            cur_group: 0,
            slice_rem_syms: 0,
            check_overran: false,
            ck: 0,
            n_runs: hdr.n_runs,
            active: true,
            finished: false,
        }
    }

    #[cold]
    #[inline(never)]
    fn flush_if_needed(&mut self) -> Result<(), ErrorKind> {
        if self.ck >= CHUNK_STOP {
            self.sink.flush_chunk(
                &self.sc.chunk.0,
                self.ck,
                self.sc.patches.slice(),
                false,
            )?;
            self.sc.patches.clear();
            self.ck = 0;
        }
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn flush_final(&mut self) -> Result<(), ErrorKind> {
        self.sink
            .flush_chunk(&self.sc.chunk.0, self.ck, self.sc.patches.slice(), true)?;
        self.sc.patches.clear();
        self.ck = 0;
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn advance_slice(&mut self, data: &[u8]) -> Result<(), ErrorKind> {
        if self.check_overran && self.r.pos > data.len() && self.r.overran(data) {
            return Err(ErrorKind::Truncated);
        }
        while self.run_rem == 0 {
            if self.run_idx >= self.n_runs {
                return Err(ErrorKind::SelectorOverrun);
            }
            let (g, n) = self.sc.runs[self.run_idx];
            self.run_idx += 1;
            self.cur_group = g as usize;
            self.run_rem = n as usize;
        }
        self.r.refill(data);
        let data_len = data.len();
        let rem = self.run_rem;
        let need = rem * 125 + 16;
        let (take, check) = if self.r.pos.saturating_add(need) <= data_len {
            (rem, false)
        } else {
            let safe_m = data_len.saturating_sub(self.r.pos.saturating_add(16)) / 125;
            if safe_m >= 1 {
                (safe_m, false)
            } else {
                (1, true)
            }
        };
        self.run_rem -= take;
        self.slice_rem_syms = take * GROUP;
        self.check_overran = check;
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn resolve_slow(&mut self, e: u32, data: &[u8]) -> Result<bool, ErrorKind> {
        if (e & SYM256) != 0 {
            self.r.skip_short(e & 63);
            self.sc.patches.push(self.ck);
            self.sc.chunk.0[self.ck] = 0;
            self.ck += 1;
            self.flush_if_needed()?;
            return Ok(false);
        }
        let tbl = &self.sc.tables[self.cur_group];
        let (s, after) = tbl.decode_entry_slow(e, self.r, data);
        self.r = after;
        let s = s?;
        if s == tbl.eob {
            self.flush_final()?;
            return Ok(true);
        }
        if s > 255 {
            self.sc.patches.push(self.ck);
        }
        self.sc.chunk.0[self.ck] = s as u8;
        self.ck += 1;
        self.flush_if_needed()?;
        Ok(false)
    }
}

/// Safe fallback single-lane decoder (for non-x86_64 or safe-boundary runs).
fn decode_lane_tail<S: ChunkSink>(
    lane: &mut ActiveLane<'_, S>,
    data: &[u8],
) -> Result<(), ErrorKind> {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        return unsafe { decode_lane_solo_bmi2(lane, data) };
    }
    decode_lane_solo_scalar(lane, data)
}

fn decode_lane_solo_scalar<S: ChunkSink>(
    lane: &mut ActiveLane<'_, S>,
    data: &[u8],
) -> Result<(), ErrorKind> {
    while lane.active {
        if lane.slice_rem_syms == 0 {
            lane.advance_slice(data)?;
        }
        while lane.slice_rem_syms > 0 {
            lane.r.refill(data);
            let g = lane.cur_group;
            let e = lane.sc.tables[g].lut[(lane.r.buf >> (64 - LUT_BITS)) as usize];
            let cnt = (e >> CNT_SH) as usize;
            if cnt != 0 && cnt <= lane.slice_rem_syms {
                lane.r.skip_short(e & 15);
                let w = e >> SYM1;
                let dst = &mut lane.sc.chunk.0[lane.ck..lane.ck + 4];
                dst.copy_from_slice(&w.to_le_bytes());
                lane.ck += cnt;
                lane.slice_rem_syms -= cnt;
                if lane.ck >= CHUNK_STOP {
                    lane.flush_if_needed()?;
                }
            } else if cnt != 0 {
                let s = ((e >> SYM1) & 0xff) as u8;
                let nb = lane.sc.tables[g].sym_len[s as usize] as u32;
                lane.r.skip_short(nb);
                lane.sc.chunk.0[lane.ck] = s;
                lane.ck += 1;
                lane.slice_rem_syms -= 1;
                if lane.ck >= CHUNK_STOP {
                    lane.flush_if_needed()?;
                }
            } else {
                let eob = lane.resolve_slow(e, data)?;
                lane.slice_rem_syms -= 1;
                if eob {
                    lane.finished = true;
                    lane.active = false;
                    return Ok(());
                }
                break;
            }
        }
    }
    Ok(())
}

/// Fast single-lane BMI2 decoder for finishing an unpaired block or remaining tail of a pair.
///
/// # Safety
/// Caller guarantees BMI2.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_lane_solo_bmi2<S: ChunkSink>(
    lane: &mut ActiveLane<'_, S>,
    data: &[u8],
) -> Result<(), ErrorKind> {
    let data_base = data.as_ptr();
    while lane.active {
        if lane.slice_rem_syms == 0 {
            lane.advance_slice(data)?;
        }
        if lane.check_overran {
            while lane.slice_rem_syms > 0 {
                lane.r.refill(data);
                let g = lane.cur_group;
                let e = lane.sc.tables[g].lut[(lane.r.buf >> (64 - LUT_BITS)) as usize];
                let cnt = (e >> CNT_SH) as usize;
                if cnt != 0 && cnt <= lane.slice_rem_syms {
                    lane.r.skip_short(e & 15);
                    let w = e >> SYM1;
                    lane.sc.chunk.0[lane.ck..lane.ck + 4].copy_from_slice(&w.to_le_bytes());
                    lane.ck += cnt;
                    lane.slice_rem_syms -= cnt;
                    if lane.ck >= CHUNK_STOP {
                        lane.flush_if_needed()?;
                    }
                } else if cnt != 0 {
                    let s = ((e >> SYM1) & 0xff) as u8;
                    let nb = lane.sc.tables[g].sym_len[s as usize] as u32;
                    lane.r.skip_short(nb);
                    lane.sc.chunk.0[lane.ck] = s;
                    lane.ck += 1;
                    lane.slice_rem_syms -= 1;
                    if lane.ck >= CHUNK_STOP {
                        lane.flush_if_needed()?;
                    }
                } else {
                    let eob = lane.resolve_slow(e, data)?;
                    lane.slice_rem_syms -= 1;
                    if eob {
                        lane.finished = true;
                        lane.active = false;
                        return Ok(());
                    }
                }
            }
            continue;
        }

        // Fast unchecked refill span (`pos + rem*125 + 16 <= data.len()`).
        lane.r.refill(data);
        debug_assert!(lane.r.pos <= data.len());
        let mut in_p = unsafe { data_base.add(lane.r.pos) };
        let mut buf = lane.r.buf;
        let mut live = lane.r.live;
        let la = lane.sc.tables[lane.cur_group].lut.as_ptr();
        let eob_sym = lane.sc.tables[lane.cur_group].eob;

        let max_ck_step = CHUNK_STOP.saturating_sub(lane.ck);
        let avail = lane.slice_rem_syms.min(max_ck_step);
        if avail >= BATCH_SYMS {
            let out0 = unsafe { lane.sc.chunk.0.as_mut_ptr().add(lane.ck) };
            let mut out = out0;
            let stop = unsafe { out0.add(avail - BATCH_SYMS) };
            let mut slow_e: Option<u32> = None;
            'solo: while out <= stop {
                macro_rules! sstep {
                    ($refill:expr) => {{
                        let e = unsafe { *la.add((buf >> (64 - LUT_BITS)) as usize) };
                        if $refill {
                            unsafe { refill_ptr_unchecked(&mut in_p, &mut buf, &mut live) };
                        }
                        let c = (e >> CNT_SH) as usize;
                        if c != 0 {
                            buf = buf.wrapping_shl(e);
                            live -= e & 15;
                            unsafe {
                                (out as *mut u32).write_unaligned((e >> SYM1).to_le());
                                out = out.add(c);
                            }
                        } else if let Some((ni, nb, nl, no)) = unsafe {
                            try_inline_sub_u32(
                                &lane.sc.tables[lane.cur_group].sub_lut,
                                eob_sym,
                                e,
                                in_p,
                                buf,
                                live,
                                out,
                            )
                        } {
                            in_p = ni;
                            buf = nb;
                            live = nl;
                            out = no;
                        } else {
                            slow_e = Some(e);
                            break 'solo;
                        }
                    }};
                }
                sstep!(false);
                sstep!(false);
                sstep!(false);
                sstep!(true);
            }
            let wrote = unsafe { out.offset_from(out0) as usize };
            lane.ck += wrote;
            lane.slice_rem_syms -= wrote;
            lane.r = Reg {
                pos: unsafe { in_p.offset_from(data_base) as usize },
                buf,
                live,
            };
            if let Some(e) = slow_e {
                let eob = lane.resolve_slow(e, data)?;
                lane.slice_rem_syms -= 1;
                if eob {
                    lane.finished = true;
                    lane.active = false;
                    return Ok(());
                }
            }
            if lane.ck >= CHUNK_STOP {
                lane.flush_if_needed()?;
            }
            continue;
        }

        // Short tail (< BATCH_SYMS) before slice end or chunk flush
        if lane.ck >= CHUNK_STOP {
            lane.flush_if_needed()?;
            continue;
        }
        let t = &lane.sc.tables[lane.cur_group];
        let e = t.lut[(lane.r.buf >> (64 - LUT_BITS)) as usize];
        let cnt = (e >> CNT_SH) as usize;
        if cnt != 0 && cnt <= lane.slice_rem_syms {
            lane.r.skip_short(e & 15);
            let w = e >> SYM1;
            lane.sc.chunk.0[lane.ck..lane.ck + 4].copy_from_slice(&w.to_le_bytes());
            lane.ck += cnt;
            lane.slice_rem_syms -= cnt;
        } else if cnt != 0 {
            let s = ((e >> SYM1) & 0xff) as u8;
            lane.r.skip_short(t.sym_len[s as usize] as u32);
            lane.sc.chunk.0[lane.ck] = s;
            lane.ck += 1;
            lane.slice_rem_syms -= 1;
        } else {
            let eob = lane.resolve_slow(e, data)?;
            lane.slice_rem_syms -= 1;
            if eob {
                lane.finished = true;
                lane.active = false;
                return Ok(());
            }
        }
        if lane.ck >= CHUNK_STOP {
            lane.flush_if_needed()?;
        }
    }
    Ok(())
}

/// Zero-selector-boundary 10-register zero-spill BMI2 two-lane interleaved Huffman decoder
/// streaming directly into paired 4 KiB L1d `ChunkSink`s (`0 vzeroupper`).
///
/// # Safety
/// Caller guarantees BMI2.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn drive_pair_chunk_u32_bmi2<SA: ChunkSink, SB: ChunkSink>(
    a: &mut ActiveLane<'_, SA>,
    b: &mut ActiveLane<'_, SB>,
    data: &[u8],
) -> Result<(), ErrorKind> {
    let data_base = data.as_ptr();
    a.advance_slice(data)?;
    b.advance_slice(data)?;

    // A lane in check mode (`check_overran`) may have `r.pos > data.len()`: `Reg::refill`
    // pads virtual zero bytes past the end. Forming `data_base.add(pos)` there would be
    // out-of-bounds pointer arithmetic (UB even if never dereferenced; flag
    // 2026-12-07-pair-entry-oob-pointer). Such a lane keeps `r` as its state of record and
    // never gets a pointer: the loop breaks to solo before using it, and the exit does not
    // reconstruct `r` from a pointer it never formed. Outside check mode `advance_slice`
    // guarantees `pos + 16 <= data.len()`.
    let mut a_in_reg = a.check_overran;
    let mut b_in_reg = b.check_overran;
    let mut in_a = if a_in_reg {
        data_base
    } else {
        debug_assert!(a.r.pos <= data.len());
        unsafe { data_base.add(a.r.pos) }
    };
    let mut abuf = a.r.buf;
    let mut alive = a.r.live;
    let mut in_b = if b_in_reg {
        data_base
    } else {
        debug_assert!(b.r.pos <= data.len());
        unsafe { data_base.add(b.r.pos) }
    };
    let mut bbuf = b.r.buf;
    let mut blive = b.r.live;

    while a.active && b.active {
        if a.slice_rem_syms == 0 {
            a.r = Reg {
                pos: unsafe { in_a.offset_from(data_base) as usize },
                buf: abuf,
                live: alive,
            };
            a.advance_slice(data)?;
            if a.check_overran {
                // State of record stays in `a.r`; the check below breaks to solo.
                a_in_reg = true;
            } else {
                debug_assert!(a.r.pos <= data.len());
                in_a = unsafe { data_base.add(a.r.pos) };
                abuf = a.r.buf;
                alive = a.r.live;
            }
        }
        if b.slice_rem_syms == 0 {
            b.r = Reg {
                pos: unsafe { in_b.offset_from(data_base) as usize },
                buf: bbuf,
                live: blive,
            };
            b.advance_slice(data)?;
            if b.check_overran {
                // State of record stays in `b.r`; the check below breaks to solo.
                b_in_reg = true;
            } else {
                debug_assert!(b.r.pos <= data.len());
                in_b = unsafe { data_base.add(b.r.pos) };
                bbuf = b.r.buf;
                blive = b.r.live;
            }
        }
        if a.ck >= CHUNK_STOP {
            a.flush_if_needed()?;
        }
        if b.ck >= CHUNK_STOP {
            b.flush_if_needed()?;
        }

        // If either lane is near EOF (`check_overran`), exit pair loop and finish safely solo.
        if a.check_overran || b.check_overran {
            break;
        }

        let avail_a = a.slice_rem_syms.min(CHUNK_STOP - a.ck);
        let avail_b = b.slice_rem_syms.min(CHUNK_STOP - b.ck);

        if avail_a < BATCH_SYMS || avail_b < BATCH_SYMS {
            // Drain whichever lane has < BATCH_SYMS left in its slice/chunk safely.
            if avail_a < BATCH_SYMS {
                a.r = Reg {
                    pos: unsafe { in_a.offset_from(data_base) as usize },
                    buf: abuf,
                    live: alive,
                };
                a.r.refill(data);
                let t = &a.sc.tables[a.cur_group];
                let e = t.lut[(a.r.buf >> (64 - LUT_BITS)) as usize];
                let cnt = (e >> CNT_SH) as usize;
                if cnt != 0 && cnt <= a.slice_rem_syms {
                    a.r.skip_short(e & 15);
                    let w = e >> SYM1;
                    a.sc.chunk.0[a.ck..a.ck + 4].copy_from_slice(&w.to_le_bytes());
                    a.ck += cnt;
                    a.slice_rem_syms -= cnt;
                } else if cnt != 0 {
                    let s = ((e >> SYM1) & 0xff) as u8;
                    a.r.skip_short(t.sym_len[s as usize] as u32);
                    a.sc.chunk.0[a.ck] = s;
                    a.ck += 1;
                    a.slice_rem_syms -= 1;
                } else {
                    let eob = a.resolve_slow(e, data)?;
                    a.slice_rem_syms -= 1;
                    if eob {
                        a.finished = true;
                        a.active = false;
                        break;
                    }
                }
                a.r.refill(data);
                debug_assert!(a.r.pos <= data.len());
                in_a = unsafe { data_base.add(a.r.pos) };
                abuf = a.r.buf;
                alive = a.r.live;
            }
            if avail_b < BATCH_SYMS && b.active {
                b.r = Reg {
                    pos: unsafe { in_b.offset_from(data_base) as usize },
                    buf: bbuf,
                    live: blive,
                };
                b.r.refill(data);
                let t = &b.sc.tables[b.cur_group];
                let e = t.lut[(b.r.buf >> (64 - LUT_BITS)) as usize];
                let cnt = (e >> CNT_SH) as usize;
                if cnt != 0 && cnt <= b.slice_rem_syms {
                    b.r.skip_short(e & 15);
                    let w = e >> SYM1;
                    b.sc.chunk.0[b.ck..b.ck + 4].copy_from_slice(&w.to_le_bytes());
                    b.ck += cnt;
                    b.slice_rem_syms -= cnt;
                } else if cnt != 0 {
                    let s = ((e >> SYM1) & 0xff) as u8;
                    b.r.skip_short(t.sym_len[s as usize] as u32);
                    b.sc.chunk.0[b.ck] = s;
                    b.ck += 1;
                    b.slice_rem_syms -= 1;
                } else {
                    let eob = b.resolve_slow(e, data)?;
                    b.slice_rem_syms -= 1;
                    if eob {
                        b.finished = true;
                        b.active = false;
                        break;
                    }
                }
                b.r.refill(data);
                debug_assert!(b.r.pos <= data.len());
                in_b = unsafe { data_base.add(b.r.pos) };
                bbuf = b.r.buf;
                blive = b.r.live;
            }
            continue;
        }

        // Hot 10-register zero-spill interleaved 4-step span.
        let ta_ref = &a.sc.tables[a.cur_group];
        let tb_ref = &b.sc.tables[b.cur_group];
        let la = ta_ref.lut.as_ptr();
        let lb = tb_ref.lut.as_ptr();
        let out_a0 = unsafe { a.sc.chunk.0.as_mut_ptr().add(a.ck) };
        let out_b0 = unsafe { b.sc.chunk.0.as_mut_ptr().add(b.ck) };
        let mut out_a = out_a0;
        let mut out_b = out_b0;
        let stop_a = unsafe { out_a0.add(avail_a - BATCH_SYMS) };
        let stop_b = unsafe { out_b0.add(avail_b - BATCH_SYMS) };
        let mut slow_a: Option<u32> = None;
        let mut slow_b: Option<u32> = None;

        'pair: while out_a <= stop_a && out_b <= stop_b {
            macro_rules! mstep {
                ($refill:expr) => {{
                    let ea = unsafe { *la.add((abuf >> (64 - LUT_BITS)) as usize) };
                    let eb = unsafe { *lb.add((bbuf >> (64 - LUT_BITS)) as usize) };
                    if $refill {
                        unsafe {
                            refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive);
                            refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive);
                        }
                    }
                    let ca = (ea >> CNT_SH) as usize;
                    let cb = (eb >> CNT_SH) as usize;
                    if ca != 0 && cb != 0 {
                        abuf = abuf.wrapping_shl(ea);
                        bbuf = bbuf.wrapping_shl(eb);
                        alive -= ea & 15;
                        blive -= eb & 15;
                        unsafe {
                            (out_a as *mut u32).write_unaligned((ea >> SYM1).to_le());
                            (out_b as *mut u32).write_unaligned((eb >> SYM1).to_le());
                            out_a = out_a.add(ca);
                            out_b = out_b.add(cb);
                        }
                    } else {
                        if ca != 0 {
                            abuf = abuf.wrapping_shl(ea);
                            alive -= ea & 15;
                            unsafe {
                                (out_a as *mut u32).write_unaligned((ea >> SYM1).to_le());
                                out_a = out_a.add(ca);
                            }
                        } else if let Some((ni, nb, nl, no)) = unsafe {
                            try_inline_sub_u32(
                                &ta_ref.sub_lut,
                                ta_ref.eob,
                                ea,
                                in_a,
                                abuf,
                                alive,
                                out_a,
                            )
                        } {
                            in_a = ni;
                            abuf = nb;
                            alive = nl;
                            out_a = no;
                        } else {
                            slow_a = Some(ea);
                        }
                        if cb != 0 {
                            bbuf = bbuf.wrapping_shl(eb);
                            blive -= eb & 15;
                            unsafe {
                                (out_b as *mut u32).write_unaligned((eb >> SYM1).to_le());
                                out_b = out_b.add(cb);
                            }
                        } else if let Some((ni, nb, nl, no)) = unsafe {
                            try_inline_sub_u32(
                                &tb_ref.sub_lut,
                                tb_ref.eob,
                                eb,
                                in_b,
                                bbuf,
                                blive,
                                out_b,
                            )
                        } {
                            in_b = ni;
                            bbuf = nb;
                            blive = nl;
                            out_b = no;
                        } else {
                            slow_b = Some(eb);
                        }
                        if slow_a.is_some() || slow_b.is_some() {
                            break 'pair;
                        }
                    }
                }};
            }
            mstep!(false);
            mstep!(false);
            mstep!(false);
            mstep!(true);
        }

        let wrote_a = unsafe { out_a.offset_from(out_a0) as usize };
        let wrote_b = unsafe { out_b.offset_from(out_b0) as usize };
        a.ck += wrote_a;
        b.ck += wrote_b;
        a.slice_rem_syms -= wrote_a;
        b.slice_rem_syms -= wrote_b;

        if slow_a.is_some() || slow_b.is_some() {
            if let Some(ea) = slow_a {
                a.r = Reg {
                    pos: unsafe { in_a.offset_from(data_base) as usize },
                    buf: abuf,
                    live: alive,
                };
                let eob = a.resolve_slow(ea, data)?;
                a.slice_rem_syms -= 1;
                if eob {
                    a.finished = true;
                    a.active = false;
                } else {
                    a.r.refill(data);
                    debug_assert!(a.r.pos <= data.len());
                    in_a = unsafe { data_base.add(a.r.pos) };
                    abuf = a.r.buf;
                    alive = a.r.live;
                }
            } else {
                unsafe { refill_ptr_unchecked(&mut in_a, &mut abuf, &mut alive) };
            }
            if let Some(eb) = slow_b {
                b.r = Reg {
                    pos: unsafe { in_b.offset_from(data_base) as usize },
                    buf: bbuf,
                    live: blive,
                };
                let eob = b.resolve_slow(eb, data)?;
                b.slice_rem_syms -= 1;
                if eob {
                    b.finished = true;
                    b.active = false;
                } else {
                    b.r.refill(data);
                    debug_assert!(b.r.pos <= data.len());
                    in_b = unsafe { data_base.add(b.r.pos) };
                    bbuf = b.r.buf;
                    blive = b.r.live;
                }
            } else {
                unsafe { refill_ptr_unchecked(&mut in_b, &mut bbuf, &mut blive) };
            }
        }
    }

    if a.active && !a_in_reg {
        a.r = Reg {
            pos: unsafe { in_a.offset_from(data_base) as usize },
            buf: abuf,
            live: alive,
        };
    }
    if b.active && !b_in_reg {
        b.r = Reg {
            pos: unsafe { in_b.offset_from(data_base) as usize },
            buf: bbuf,
            live: blive,
        };
    }
    Ok(())
}

/// Decode two adjacent blocks starting at `start_bit_a` and `start_bit_b` into `sink_a` and
/// `sink_b`, adaptively choosing 2-lane interleaving vs solo 1-lane by `gate`.
#[allow(clippy::too_many_arguments)]
pub fn decode_pair_adaptive<SA: ChunkSink, SB: ChunkSink>(
    data: &[u8],
    start_bit_a: u64,
    start_bit_b: u64,
    level: u32,
    gate: TwoLaneGate,
    scratch: &mut TwoLaneScratch,
    sink_a: &mut SA,
    sink_b: &mut SB,
) -> Result<(TwoLaneMeta, TwoLaneMeta), ErrorKind> {
    let hdr_a = parse_block_header_2l(data, start_bit_a, level, &mut scratch.a)?;
    let hdr_b = parse_block_header_2l(data, start_bit_b, level, &mut scratch.b)?;

    let combined_tables = hdr_a.used_tables + hdr_b.used_tables;
    let use_2l = (gate.t_max > 0 && combined_tables <= gate.t_max)
        || (gate.allow_uniform && !hdr_a.any_multi && !hdr_b.any_multi);

    sink_a.begin_block(&hdr_a.seq_to_unseq, hdr_a.n_in_use, hdr_a.max_len, hdr_a.n_sel);
    sink_b.begin_block(&hdr_b.seq_to_unseq, hdr_b.n_in_use, hdr_b.max_len, hdr_b.n_sel);

    let mut lane_a = ActiveLane::new(&mut scratch.a, sink_a, &hdr_a);
    let mut lane_b = ActiveLane::new(&mut scratch.b, sink_b, &hdr_b);

    let mut did_2l = false;
    #[cfg(target_arch = "x86_64")]
    if use_2l && std::is_x86_feature_detected!("bmi2") {
        unsafe { drive_pair_chunk_u32_bmi2(&mut lane_a, &mut lane_b, data)? };
        did_2l = true;
    }

    if lane_a.active {
        decode_lane_tail(&mut lane_a, data)?;
    }
    if lane_b.active {
        decode_lane_tail(&mut lane_b, data)?;
    }

    if did_2l {
        scratch.pairs_interleaved += 1;
    } else {
        scratch.blocks_solo += 2;
    }

    Ok((
        TwoLaneMeta {
            crc: hdr_a.crc,
            orig_ptr: hdr_a.orig_ptr,
            end_bit: lane_a.r.bit_pos(),
        },
        TwoLaneMeta {
            crc: hdr_b.crc,
            orig_ptr: hdr_b.orig_ptr,
            end_bit: lane_b.r.bit_pos(),
        },
    ))
}
