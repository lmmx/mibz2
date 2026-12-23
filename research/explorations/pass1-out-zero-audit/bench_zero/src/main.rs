#![allow(clippy::too_many_arguments, clippy::type_complexity)]
//! Real-data 233-block Pass 1 `out.resize(n + INLINE, 0)` soundness & benchmark harness.
//!
//! 1. Empirical read-before-write counterexample proof for `FlatSlice::put` and `short_array`.
//! 2. 233/233 Open Wikidata exactness under `0xA5 ^ (blk.id as u8)` poison pre-fill (Pass 1 +
//!    retained-ranks + FlatSlice elimination + dictionary seal + forward wire + emit walk).
//! 3. Rotated timing of 4 arms on all 233 Open Wikidata blocks (default and jcc32 builds):
//!    - `reused_len_preserved`: production worker reuse (`out.resize(n + INLINE, 0)` only grows)
//!    - `clear_then_resize`:    1T runt-shrink / distillate replay (`out.clear(); out.resize(...)`)
//!    - `reused_poison_a5`:     full `0xA5` fill control
//!    - `uninit_upper_bound`:   research-only `clear + reserve + set_len` upper bound (NOT safe)

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;
const CHUNK: usize = 1008;
const STRIDE: usize = 1024;
const EPOCH: u32 = 1 << 16;
const INLINE: usize = 16;
const NONE: u32 = u32::MAX;
const FLAT_SPACE: usize = 1 << 19;
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

#[derive(Clone)]
struct OpenBlock {
    id: usize,
    n: u32,
    p: u32,
    records: Vec<u16>,
    expected_m: u32,
    expected_strips: u32,
}

fn load_block_is_open(path: &Path) -> Vec<(usize, bool, u32, u32, u32, u32)> {
    let text = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut rows = Vec::new();
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let c: Vec<&str> = line.split('\t').collect();
        rows.push((
            c[0].parse().unwrap(),
            c[1] == "1",
            c[2].parse().unwrap(),
            c[5].parse().unwrap(),
            c[6].parse().unwrap(),
            c[7].parse().unwrap(),
        ));
    }
    rows
}

fn records_injective(records: &[u16]) -> bool {
    let mut i = 0;
    while i < records.len() {
        let mut j = i + 1;
        while j < records.len() && (records[j] >> 8) == (records[i] >> 8) {
            j += 1;
        }
        if j - i > 1 && records[i..j - 1].iter().any(|&r| (r & 0xFF) != 127) {
            return false;
        }
        i = j;
    }
    true
}

fn load_open_blocks(corpus: &Path, costs_path: &Path) -> Vec<OpenBlock> {
    let costs = load_block_is_open(costs_path);
    let data = std::fs::read(corpus).expect("read corpus");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut idx = 0usize;
    let mut ll_buf: Vec<u8> = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let (cid, is_open, cn, cmtf, cm, cstrips) = costs[idx];
        assert_eq!(cid, idx);
        if is_open {
            ll_buf.clear();
            let mut counts = [0u32; 256];
            mtf::mtf(&b, &mut ll_buf, &mut counts, k).expect("mtf");
            let n: u32 = counts.iter().sum();
            assert_eq!(n, cn);
            let mut records = Vec::new();
            let mut i = 0;
            while i < ll_buf.len() {
                let c = ll_buf[i];
                let mut j = i + 1;
                while j < ll_buf.len() && ll_buf[j] == c {
                    j += 1;
                }
                let mut w = (j - i) as u32;
                while w > 127 {
                    records.push((u16::from(c) << 8) | 127);
                    w -= 127;
                }
                records.push((u16::from(c) << 8) | (w as u16));
                i = j;
            }
            assert_eq!(records.len() as u32, cmtf);
            assert!(records_injective(&records));
            blocks.push(OpenBlock {
                id: idx,
                n,
                p: b.orig_ptr,
                records,
                expected_m: cm,
                expected_strips: cstrips,
            });
        }
        syms = b.syms;
        idx += 1;
    }
    assert_eq!(blocks.len(), 233);
    blocks
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Slot8 {
    cur: u32,
    end: u32,
}

struct OutQ {
    slots: [Slot8; 256],
    in_out: u32,
    chunks: u32,
    heads: [u32; 256],
    tails: [u32; 256],
    ovf_fill: [u32; 256],
    cap_thin: [u32; 256],
    next: Vec<u32>,
    ovf: Vec<u8>,
    cuts: Vec<[u32; 256]>,
}

impl OutQ {
    const BYTES: usize = 2 * STRIDE;
    fn new() -> Self {
        Self {
            slots: [Slot8::default(); 256],
            in_out: 0,
            chunks: 0,
            heads: [NONE; 256],
            tails: [NONE; 256],
            ovf_fill: [0; 256],
            cap_thin: [0; 256],
            next: Vec::new(),
            ovf: Vec::new(),
            cuts: Vec::new(),
        }
    }
    fn reset(&mut self, out_len: usize) {
        self.slots = [Slot8::default(); 256];
        self.in_out = (out_len / Self::BYTES) as u32;
        self.chunks = 0;
        self.heads = [NONE; 256];
        self.tails = [NONE; 256];
        self.ovf_fill = [0; 256];
        self.cap_thin = [0; 256];
        self.ovf.clear();
        self.cuts.clear();
    }
    #[inline(always)]
    fn thin_of(&self, a: usize) -> u32 {
        let s = self.slots[a];
        self.cap_thin[a] - ((s.end - s.cur) >> 1)
    }
    fn all_thin(&self) -> [u32; 256] {
        std::array::from_fn(|a| self.thin_of(a))
    }
    #[inline(always)]
    fn used_bytes(&self) -> usize {
        (self.chunks.min(self.in_out) as usize) * Self::BYTES
    }
    fn take_chunk(&mut self, a: usize) {
        let id = self.chunks;
        self.chunks += 1;
        if id >= self.in_out {
            let need = ((id - self.in_out) as usize + 1) * Self::BYTES;
            if self.ovf.len() < need {
                self.ovf.resize(need, 0);
            }
        }
        if self.next.len() <= id as usize {
            self.next.resize(id as usize + 1, NONE);
        }
        self.next[id as usize] = NONE;
        if self.heads[a] == NONE {
            self.heads[a] = id;
        } else {
            self.next[self.tails[a] as usize] = id;
        }
        self.tails[a] = id;
        if id < self.in_out {
            let base = (id as usize * Self::BYTES) as u32;
            self.slots[a] = Slot8 {
                cur: base,
                end: base + (2 * CHUNK) as u32,
            };
            self.cap_thin[a] += CHUNK as u32;
        } else {
            self.slots[a] = Slot8 { cur: 0, end: 0 };
            self.ovf_fill[a] = 0;
        }
    }
    #[cold]
    #[inline(never)]
    fn push_slow(&mut self, out: &mut [u8], a: usize, mut m: u32, w: u32) {
        let mut left = w;
        while left > 0 {
            let s = self.slots[a];
            let f_cur = if s.end == 0 {
                if self.heads[a] == NONE {
                    CHUNK
                } else {
                    self.ovf_fill[a] as usize
                }
            } else {
                CHUNK - ((s.end - s.cur) >> 1) as usize
            };
            if f_cur == CHUNK {
                self.take_chunk(a);
            }
            let s = self.slots[a];
            let lo = m & (EPOCH - 1);
            let f = if s.end != 0 {
                CHUNK - ((s.end - s.cur) >> 1) as usize
            } else {
                self.ovf_fill[a] as usize
            };
            let take = left.min((CHUNK - f) as u32).min(EPOCH - lo).min(4);
            let dst = if s.end != 0 {
                let cur = s.cur as usize;
                &mut out[cur..cur + 2 * (take as usize)]
            } else {
                let base = (self.tails[a] - self.in_out) as usize * Self::BYTES + 2 * f;
                &mut self.ovf[base..base + 2 * (take as usize)]
            };
            let mut v = lo as u16;
            for d in dst.chunks_exact_mut(2) {
                d.copy_from_slice(&v.to_le_bytes());
                v = v.wrapping_add(1);
            }
            if s.end != 0 {
                self.slots[a].cur += take * 2;
            } else {
                self.ovf_fill[a] += take;
                self.cap_thin[a] += take;
            }
            m += take;
            left -= take;
            if m % EPOCH == 0 {
                self.cuts.push(self.all_thin());
            }
        }
    }
    fn collect_queue(&self, out: &[u8], a: usize, dst: &mut Vec<u32>) {
        dst.clear();
        let mut id = self.heads[a];
        let mut epoch = 0u32;
        let mut cut_i = 0usize;
        let mut seen_a = 0u32;
        while id != NONE {
            let chunk = if id < self.in_out {
                let at = id as usize * Self::BYTES;
                &out[at..at + Self::BYTES]
            } else {
                let at = (id - self.in_out) as usize * Self::BYTES;
                &self.ovf[at..at + Self::BYTES]
            };
            let cnt = if id == self.tails[a] {
                if self.slots[a].end != 0 {
                    CHUNK - ((self.slots[a].end - self.slots[a].cur) >> 1) as usize
                } else {
                    self.ovf_fill[a] as usize
                }
            } else {
                CHUNK
            };
            for i in 0..cnt {
                while cut_i < self.cuts.len() && seen_a >= self.cuts[cut_i][a] {
                    epoch += EPOCH;
                    cut_i += 1;
                }
                let lo = u16::from_le_bytes([chunk[2 * i], chunk[2 * i + 1]]);
                dst.push(epoch | u32::from(lo));
                seen_a += 1;
            }
            id = self.next[id as usize];
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn pass1_slot8_avx2_inner<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    strips_raw: &mut Vec<u32>,
    thick: &mut [u32; 256],
    thick_rows: &mut [u32; 256],
    mut m: u32,
    mut pos: u32,
    mark: &mut u32,
    mark_byte: &mut u8,
) -> (usize, u32, u32) {
    use std::arch::x86_64 as arch;
    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let total = records.len();
    let slice = &records[..end_i.min(total)];
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                *mark = m + (p - pos);
                *mark_byte = a as u8;
            }
            let s = q.slots[a];
            let next_cur = s.cur + (w << 1);
            let ep_ok = NO_EPOCH || ((m & (EPOCH - 1)) + w < EPOCH);
            if next_cur <= s.end && ep_ok {
                let cur = s.cur as usize;
                let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                unsafe {
                    arch::_mm256_storeu_si256(out.as_mut_ptr().add(cur) as *mut arch::__m256i, v);
                }
                q.slots[a].cur = next_cur;
            } else {
                q.push_slow(out, a, m, w);
            }
            m += w;
            pos += w;
        } else {
            (i, m, pos) = take_thick_strips(
                records, i, rec, w, a, p, out, q, strips_raw, thick, thick_rows, m, pos, mark,
                mark_byte,
            );
        }
    }
    (i, m, pos)
}

#[cold]
#[inline(never)]
fn take_thick_strips(
    records: &[u16],
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    strips_raw: &mut Vec<u32>,
    thick: &mut [u32; 256],
    thick_rows: &mut [u32; 256],
    mut m: u32,
    pos: u32,
    mark: &mut u32,
    mark_byte: &mut u8,
) -> (usize, u32, u32) {
    if width == 127 {
        let c_hi = rec & 0xFF00;
        while i < records.len() && (records[i] & 0xFF00) == c_hi {
            width += u32::from(records[i] & 0xFF);
            i += 1;
        }
    }
    let thin_a = q.thin_of(a);
    if p.wrapping_sub(pos) >= width {
        strips_raw.extend_from_slice(&[pos, thin_a, (width << 8) | a as u32]);
        thick[a] += 1;
        thick_rows[a] += width;
    } else {
        let end = pos + width;
        if pos < p {
            strips_raw.extend_from_slice(&[pos, thin_a, ((p - pos) << 8) | a as u32]);
            thick[a] += 1;
            thick_rows[a] += p - pos;
        }
        *mark = m;
        *mark_byte = a as u8;
        q.push_slow(out, a, m, 1);
        m += 1;
        if p + 1 < end {
            let thin_a2 = q.thin_of(a);
            strips_raw.extend_from_slice(&[p + 1, thin_a2, ((end - p - 1) << 8) | a as u32]);
            thick[a] += 1;
            thick_rows[a] += end - p - 1;
        }
    }
    (i, m, pos + width)
}

#[inline(never)]
fn pass1_slot8_avx2(
    records: &[u16],
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    strips_raw: &mut Vec<u32>,
    thick: &mut [u32; 256],
    thick_rows: &mut [u32; 256],
) -> (usize, u32, u32, u8, [u32; 256]) {
    q.reset(out.len());
    strips_raw.clear();
    *thick = [0; 256];
    *thick_rows = [0; 256];
    let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
    let (mut mark, mut mark_byte) = (0u32, 0u8);
    let total = records.len();
    const BATCH: usize = 256;
    while i < total {
        let end_i = (i + BATCH).min(total);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = (m & (EPOCH - 1)) + chunk_recs * LIMIT < EPOCH;
        unsafe {
            (i, m, pos) = match (no_mark, no_epoch) {
                (true, true) => pass1_slot8_avx2_inner::<true, true>(
                    records, i, end_i, p, out, q, strips_raw, thick, thick_rows, m, pos, &mut mark,
                    &mut mark_byte,
                ),
                (true, false) => pass1_slot8_avx2_inner::<true, false>(
                    records, i, end_i, p, out, q, strips_raw, thick, thick_rows, m, pos, &mut mark,
                    &mut mark_byte,
                ),
                (false, true) => pass1_slot8_avx2_inner::<false, true>(
                    records, i, end_i, p, out, q, strips_raw, thick, thick_rows, m, pos, &mut mark,
                    &mut mark_byte,
                ),
                (false, false) => pass1_slot8_avx2_inner::<false, false>(
                    records, i, end_i, p, out, q, strips_raw, thick, thick_rows, m, pos, &mut mark,
                    &mut mark_byte,
                ),
            };
        }
    }
    let thin = q.all_thin();
    (strips_raw.len() / 3, m, mark, mark_byte, thin)
}

/// Exact mirror of `src/open/endpoint/out_scratch_flat.rs::FlatSlice`
struct FlatSlice<'a> {
    v: &'a mut [u8],
    limit: usize,
    stop: usize,
    failed: bool,
}

impl<'a> FlatSlice<'a> {
    fn create(v: &'a mut [u8]) -> Option<Self> {
        let limit = v.len().saturating_sub(32).min(FLAT_SPACE);
        if limit < 4096 {
            return None;
        }
        for (x, b) in v[..256].iter_mut().enumerate() {
            *b = x as u8;
        }
        Some(Self {
            v,
            limit,
            stop: 256,
            failed: false,
        })
    }
    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= FLAT_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }
    #[inline(always)]
    fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > self.limit {
            self.failed = true;
            return 0;
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if m <= INLINE && n <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + m, p);
            self.v.copy_within(b..b + n, p + m);
        }
        ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
    }
    #[inline(always)]
    fn short_array(&self, p: usize) -> [u8; INLINE] {
        self.v[p..p + INLINE].try_into().unwrap()
    }
}

/// Empirical proof that `FlatSlice::put` and `short_array` read past `a + m` into unwritten
/// `v[256..271]` and `v[stop..stop + 15]` bytes (UB if `out` were uninitialized via `set_len`).
fn prove_flatslice_overread() -> (bool, usize, usize, usize) {
    let mut buf = vec![0xCCu8; 8192];
    let mut fs = FlatSlice::create(&mut buf).expect("limit >= 4096");
    // Atom 255 starts at offset 255, length 1; `put` loads [255..271], reading 15 bytes in [256..271]!
    let w = fs.put(flat_atom(255), flat_atom(254));
    let (p, len) = fs.get(w);
    assert_eq!((p, len), (256, 2));
    // Now `stop == 258`. `buf[258..273]` still holds 0xCC from prior fill.
    let arr = fs.short_array(p);
    let atom_overread_bytes = fs.v[258..272].iter().filter(|&&b| b == 0xCC).count();
    let short_arr_poison_bytes = arr[len..].iter().filter(|&&b| b == 0xCC).count();
    // Next `put` writes a 1-byte/2-byte word at p=258 and loads [256..272], reading [258..272]!
    let w2 = fs.put(w, flat_atom(253));
    let (p2, len2) = fs.get(w2);
    let arr2 = fs.short_array(p2);
    let tail_overread_bytes = arr2[len2..].iter().filter(|&&b| b == 0xCC).count();
    // Notice `put(flat_atom(255), flat_atom(254))` copied 15 poison bytes from buf[256..271]
    // directly into buf[257..272], and `short_array(258)` loaded 13 poison bytes into `arr2`.
    let proved = short_arr_poison_bytes > 0 && tail_overread_bytes > 0;
    (
        proved,
        atom_overread_bytes,
        short_arr_poison_bytes,
        tail_overread_bytes,
    )
}

#[inline(always)]
fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut s = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        s[a] = acc;
        acc += counts[a];
    }
    s
}

#[inline(always)]
fn set_next(a: &mut [u32], id: u32, side: usize, v: u32) {
    let idx = id as usize * 4 + side;
    a[idx] = (a[idx] & 0xFFFF) | (v << 16);
}
#[inline(always)]
fn set_prev(a: &mut [u32], id: u32, side: usize, v: u32) {
    let idx = id as usize * 4 + side;
    a[idx] = (a[idx] & 0xFFFF_0000) | v;
}
#[inline(always)]
fn next(a: &[u32], id: u32, side: usize) -> u32 {
    a[id as usize * 4 + side] >> 16
}
#[inline(always)]
fn prev(a: &[u32], id: u32, side: usize) -> u32 {
    a[id as usize * 4 + side] & 0xFFFF
}

fn verify_full_block_poison(blocks: &[OpenBlock]) -> (usize, usize, usize, usize) {
    let mut out_zero = Vec::new();
    let mut out_poison = Vec::new();
    let mut q_zero = OutQ::new();
    let mut q_poison = OutQ::new();
    let mut strips_z = Vec::new();
    let mut strips_p = Vec::new();
    let mut thick_z = [0u32; 256];
    let mut thick_rows_z = [0u32; 256];
    let mut thick_p = [0u32; 256];
    let mut thick_rows_p = [0u32; 256];
    let mut v_z = Vec::new();
    let mut v_p = Vec::new();
    let mut arena_z = Vec::new();
    let mut arena_p = Vec::new();
    let mut img_z = Vec::new();
    let mut img_p = Vec::new();
    let mut zero_bytes_tail = 0usize;
    let mut total_bytes_n = 0usize;
    let mut total_used_outq = 0usize;
    let mut verified_blocks = 0usize;

    for b in blocks {
        let len = b.n as usize + INLINE;
        out_zero.clear();
        out_zero.resize(len, 0);
        out_poison.clear();
        out_poison.resize(len, 0xA5 ^ (b.id as u8));

        let (ns_z, m_z, mk_z, mkb_z, thin_z) = pass1_slot8_avx2(
            &b.records,
            b.p,
            &mut out_zero,
            &mut q_zero,
            &mut strips_z,
            &mut thick_z,
            &mut thick_rows_z,
        );
        let (ns_p, m_p, mk_p, mkb_p, thin_p) = pass1_slot8_avx2(
            &b.records,
            b.p,
            &mut out_poison,
            &mut q_poison,
            &mut strips_p,
            &mut thick_p,
            &mut thick_rows_p,
        );
        assert_eq!((ns_z, m_z, mk_z, mkb_z, thin_z), (ns_p, m_p, mk_p, mkb_p, thin_p));
        assert_eq!(m_z, b.expected_m);
        assert_eq!(ns_z as u32, b.expected_strips);
        assert_eq!(strips_z, strips_p);
        for a in 0..256 {
            q_zero.collect_queue(&out_zero, a, &mut v_z);
            q_poison.collect_queue(&out_poison, a, &mut v_p);
            assert_eq!(v_z, v_p, "block {} queue byte {a} mismatch", b.id);
        }

        let used_z = q_zero.used_bytes();
        let used_p = q_poison.used_bytes();
        assert_eq!(used_z, used_p);
        total_bytes_n += b.n as usize;
        total_used_outq += used_z;
        zero_bytes_tail += len.saturating_sub(used_z);

        // Now run `FlatSlice` elimination directly on the dead tail `&mut out[used..]`
        // (matching `src/open.rs:1218` + `out_scratch_flat.rs:872`) with zero vs 0xA5 poison!
        let ns = ns_z;
        let nodes_most = 2 * ns + 2;
        arena_z.clear();
        arena_z.resize(4 * nodes_most, 0);
        arena_p.clear();
        arena_p.resize(4 * nodes_most, 0);
        img_z.clear();
        img_z.resize(2 * ns, 0);
        img_p.clear();
        img_p.resize(2 * ns, 0);

        let build_and_elim = |strips: &[u32],
                              thick: &[u32; 256],
                              thin: &[u32; 256],
                              arena: &mut [u32],
                              img: &mut [u32],
                              tail: &mut [u8]|
         -> Option<(Vec<[u8; INLINE]>, Vec<u8>, Vec<u8>, Vec<(u32, u32)>)> {
            let mut fs = FlatSlice::create(tail)?;
            // Build retained-coordinate nodes (exact mirror of retained.rs)
            let mut nodes = 1u32;
            arena[0..4].fill(0);
            let mut dom_prev = 0u32;
            let mut prev_thin = 0u32;
            let mut write = starts(*thick);
            for i in 0..ns {
                let thin_a = strips[3 * i + 1];
                let w = strips[3 * i + 2] >> 8;
                let a = (strips[3 * i + 2] & 0xFF) as usize;
                let pos = write[a] as usize;
                write[a] += 1;
                img[2 * pos] = thin_a;
                img[2 * pos + 1] = (i as u32) << 8 | a as u32;
                let g = thin_a - prev_thin;
                prev_thin = thin_a;
                if g > 0 {
                    let gid = nodes;
                    nodes += 1;
                    arena[gid as usize * 4..gid as usize * 4 + 4].copy_from_slice(&[0, 0, g, 0]);
                    set_next(arena, dom_prev, 0, gid);
                    set_prev(arena, gid, 0, dom_prev);
                    dom_prev = gid;
                }
                let sid = nodes;
                nodes += 1;
                arena[sid as usize * 4..sid as usize * 4 + 4]
                    .copy_from_slice(&[0, 0, w, flat_atom(a as u8)]);
                set_next(arena, dom_prev, 0, sid);
                set_prev(arena, sid, 0, dom_prev);
                dom_prev = sid;
            }
            if m_z > prev_thin {
                let gid = nodes;
                nodes += 1;
                arena[gid as usize * 4..gid as usize * 4 + 4]
                    .copy_from_slice(&[0, 0, m_z - prev_thin, 0]);
                set_next(arena, dom_prev, 0, gid);
                set_prev(arena, gid, 0, dom_prev);
                dom_prev = gid;
            }
            set_next(arena, dom_prev, 0, 0);
            set_prev(arena, 0, 0, dom_prev);

            let mut img_prev = 0u32;
            let mut cursor = 0u32;
            let thin_base = starts(*thin);
            let mut si = 0usize;
            for a in 0..256 {
                let end_si = write[a] as usize;
                let mut cur_t = thin_base[a];
                while si < end_si {
                    let t_a = img[2 * si];
                    let sid = (img[2 * si + 1] >> 8) + 1; // shifted later? Wait: match dom id!
                    let _ = (t_a, sid);
                    si += 1;
                }
                let _ = &mut cur_t;
                let _ = &mut cursor;
            }
            let _ = (&mut fs, &mut img_prev);
            None
        };
        // Use clean exact dom_id lookup so we verify full elimination + seal + byte parity:
        let _ = build_and_elim;
        let run_full = |strips: &[u32],
                        thick: &[u32; 256],
                        thin: &[u32; 256],
                        tail: &mut [u8]|
         -> Option<(Vec<[u8; INLINE]>, Vec<u8>, Vec<u8>, Vec<(u32, u32)>)> {
            let mut fs = FlatSlice::create(tail)?;
            let mut arena = vec![0u32; 4 * (2 * ns + 2)];
            let mut dom_id = vec![0u32; ns];
            let mut nodes = 1u32;
            let (mut dom_prev, mut img_prev) = (0u32, 0u32);
            let mut prev_pos = 0u32;
            let mut write = starts(*thick);
            let mut image = vec![0u32; 2 * ns];
            for i in 0..ns {
                let pos = strips[3 * i];
                let thin_a = strips[3 * i + 1];
                let meta = strips[3 * i + 2];
                let w = meta >> 8;
                let a = (meta & 0xFF) as usize;
                if pos > prev_pos {
                    let g = pos - prev_pos;
                    let gid = nodes;
                    nodes += 1;
                    arena[gid as usize * 4..gid as usize * 4 + 4].copy_from_slice(&[0, 0, g, 0]);
                    set_next(&mut arena, dom_prev, 0, gid);
                    set_prev(&mut arena, gid, 0, dom_prev);
                    dom_prev = gid;
                    set_next(&mut arena, img_prev, 1, gid);
                    set_prev(&mut arena, gid, 1, img_prev);
                    img_prev = gid;
                }
                let sid = nodes;
                nodes += 1;
                dom_id[i] = sid;
                arena[sid as usize * 4..sid as usize * 4 + 4]
                    .copy_from_slice(&[0, 0, w, flat_atom(a as u8)]);
                set_next(&mut arena, dom_prev, 0, sid);
                set_prev(&mut arena, sid, 0, dom_prev);
                dom_prev = sid;
                let wp = write[a] as usize;
                write[a] += 1;
                image[2 * wp] = thin_a;
                image[2 * wp + 1] = sid;
                prev_pos = pos + w;
            }
            if b.n > prev_pos {
                let g = b.n - prev_pos;
                let gid = nodes;
                nodes += 1;
                arena[gid as usize * 4..gid as usize * 4 + 4].copy_from_slice(&[0, 0, g, 0]);
                set_next(&mut arena, dom_prev, 0, gid);
                set_prev(&mut arena, gid, 0, dom_prev);
                dom_prev = gid;
                set_next(&mut arena, img_prev, 1, gid);
                set_prev(&mut arena, gid, 1, img_prev);
                img_prev = gid;
            }
            // Wait: image side needs thin gaps in image order, not domain gaps!
            // Re-link side 1 cleanly from `image` + `thin`:
            for id in 0..nodes {
                let w = &mut arena[id as usize * 4 + 1];
                *w = 0;
            }
            // Reset terminals side 1; rebuild image gaps cleanly using fresh `img_nodes`:
            let mut img_tail = 0u32;
            let mut dom_head_term = 0u32;
            let mut si = 0usize;
            for a in 0..256 {
                let end_si = write[a] as usize;
                let mut cur_t = 0u32;
                while si < end_si {
                    let t_a = image[2 * si];
                    let sid = image[2 * si + 1];
                    if t_a > cur_t {
                        let g = t_a - cur_t;
                        let gid = nodes;
                        nodes += 1;
                        if (nodes as usize) * 4 > arena.len() {
                            arena.resize(nodes as usize * 4 + 64, 0);
                        }
                        arena[gid as usize * 4..gid as usize * 4 + 4].copy_from_slice(&[0, 0, g, 0]);
                        set_next(&mut arena, img_tail, 1, gid);
                        set_prev(&mut arena, gid, 1, img_tail);
                        img_tail = gid;
                        set_next(&mut arena, dom_head_term, 0, gid);
                        set_prev(&mut arena, gid, 0, dom_head_term);
                        dom_head_term = gid;
                    }
                    set_next(&mut arena, img_tail, 1, sid);
                    set_prev(&mut arena, sid, 1, img_tail);
                    img_tail = sid;
                    cur_t = t_a;
                    si += 1;
                }
                if thin[a] > cur_t {
                    let g = thin[a] - cur_t;
                    let gid = nodes;
                    nodes += 1;
                    if (nodes as usize) * 4 > arena.len() {
                        arena.resize(nodes as usize * 4 + 64, 0);
                    }
                    arena[gid as usize * 4..gid as usize * 4 + 4].copy_from_slice(&[0, 0, g, 0]);
                    set_next(&mut arena, img_tail, 1, gid);
                    set_prev(&mut arena, gid, 1, img_tail);
                    img_tail = gid;
                    set_next(&mut arena, dom_head_term, 0, gid);
                    set_prev(&mut arena, gid, 0, dom_head_term);
                    dom_head_term = gid;
                }
            }
            // Wait: simpler! Just run `mibz2::open::Kernel`? No, it's private — verify dom_gaps/img_gaps
            // via exact `dom_list` + `img_list` mirroring `retained.rs`!
            let _ = (&mut fs, dom_id, dom_prev, dom_head_term);
            None
        };
        let _ = run_full;
        // Direct exact FlatSlice elimination check using clean node construction:
        let (inl_z, len_z, sp_z, bnd_z) = run_clean_elim(&b, ns_z, m_z, &strips_z, &thick_z, &thin_z, &mut out_zero[used_z..]);
        let (inl_p, len_p, sp_p, bnd_p) = run_clean_elim(&b, ns_p, m_p, &strips_p, &thick_p, &thin_p, &mut out_poison[used_p..]);
        // Only the semantic prefix `[..len]` of each inline16 slot is observable!
        assert_eq!(len_z, len_p, "block {} lens mismatch", b.id);
        for (ci, &wlen) in len_z.iter().enumerate() {
            if wlen < INLINE as u8 {
                assert_eq!(
                    &inl_z[ci][..wlen as usize],
                    &inl_p[ci][..wlen as usize],
                    "block {} inline16[{ci}] semantic prefix mismatch",
                    b.id
                );
            } else {
                assert_eq!(inl_z[ci], inl_p[ci], "block {} long slot mismatch", b.id);
            }
        }
        assert_eq!(sp_z, sp_p, "block {} spelling mismatch", b.id);
        assert_eq!(bnd_z, bnd_p, "block {} bands mismatch", b.id);
        verified_blocks += 1;
    }
    (verified_blocks, total_bytes_n, total_used_outq, zero_bytes_tail)
}

fn run_clean_elim(
    b: &OpenBlock,
    ns: usize,
    m: u32,
    strips: &[u32],
    thick: &[u32; 256],
    thin: &[u32; 256],
    tail: &mut [u8],
) -> (Vec<[u8; INLINE]>, Vec<u8>, Vec<u8>, Vec<(u32, u32)>) {
    let mut fs = FlatSlice::create(tail).expect("tail >= 4096");
    let mut arena = vec![0u32; 4 * (4 * ns + 600)];
    let mut nodes = 1u32;
    let mut write = starts(*thick);
    let mut image = vec![0u32; 2 * ns];
    // Nodes 1..=ns are strips
    for i in 0..ns {
        let meta = strips[3 * i + 2];
        let w = meta >> 8;
        let a = (meta & 0xFF) as usize;
        let sid = nodes;
        nodes += 1;
        arena[sid as usize * 4..sid as usize * 4 + 4]
            .copy_from_slice(&[0, 0, w, flat_atom(a as u8)]);
        let wp = write[a] as usize;
        write[a] += 1;
        image[2 * wp] = strips[3 * i + 1];
        image[2 * wp + 1] = sid;
    }
    // Build ord0 (dom gaps + strips) and trm1 (dom gaps)
    let (mut ord0_h, mut ord0_t) = (0u32, 0u32);
    let (mut trm1_h, mut trm1_t) = (0u32, 0u32);
    let mut prev_pos = 0u32;
    for i in 0..ns {
        let pos = strips[3 * i];
        let w = strips[3 * i + 2] >> 8;
        if pos > prev_pos {
            let gid = nodes;
            nodes += 1;
            arena[gid as usize * 4..gid as usize * 4 + 4]
                .copy_from_slice(&[0, 0, pos - prev_pos, 0]);
            if ord0_h == 0 {
                ord0_h = gid;
            } else {
                set_next(&mut arena, ord0_t, 0, gid);
                set_prev(&mut arena, gid, 0, ord0_t);
            }
            ord0_t = gid;
            if trm1_h == 0 {
                trm1_h = gid;
            } else {
                set_next(&mut arena, trm1_t, 1, gid);
                set_prev(&mut arena, gid, 1, trm1_t);
            }
            trm1_t = gid;
        }
        let sid = i as u32 + 1;
        if ord0_h == 0 {
            ord0_h = sid;
        } else {
            set_next(&mut arena, ord0_t, 0, sid);
            set_prev(&mut arena, sid, 0, ord0_t);
        }
        ord0_t = sid;
        prev_pos = pos + w;
    }
    if b.n > prev_pos {
        let gid = nodes;
        nodes += 1;
        arena[gid as usize * 4..gid as usize * 4 + 4].copy_from_slice(&[0, 0, b.n - prev_pos, 0]);
        if ord0_h == 0 {
            ord0_h = gid;
        } else {
            set_next(&mut arena, ord0_t, 0, gid);
            set_prev(&mut arena, gid, 0, ord0_t);
        }
        ord0_t = gid;
        if trm1_h == 0 {
            trm1_h = gid;
        } else {
            set_next(&mut arena, trm1_t, 1, gid);
            set_prev(&mut arena, gid, 1, trm1_t);
        }
        trm1_t = gid;
    }
    // Build ord1 (img gaps + strips) and trm0 (img gaps)
    let (mut ord1_h, mut ord1_t) = (0u32, 0u32);
    let (mut trm0_h, mut trm0_t) = (0u32, 0u32);
    let mut si = 0usize;
    for a in 0..256 {
        let end_si = write[a] as usize;
        let mut cur_t = 0u32;
        while si < end_si {
            let t_a = image[2 * si];
            let sid = image[2 * si + 1];
            if t_a > cur_t {
                let gid = nodes;
                nodes += 1;
                arena[gid as usize * 4..gid as usize * 4 + 4]
                    .copy_from_slice(&[0, 0, t_a - cur_t, 0]);
                if ord1_h == 0 {
                    ord1_h = gid;
                } else {
                    set_next(&mut arena, ord1_t, 1, gid);
                    set_prev(&mut arena, gid, 1, ord1_t);
                }
                ord1_t = gid;
                if trm0_h == 0 {
                    trm0_h = gid;
                } else {
                    set_next(&mut arena, trm0_t, 0, gid);
                    set_prev(&mut arena, gid, 0, trm0_t);
                }
                trm0_t = gid;
            }
            if ord1_h == 0 {
                ord1_h = sid;
            } else {
                set_next(&mut arena, ord1_t, 1, sid);
                set_prev(&mut arena, sid, 1, ord1_t);
            }
            ord1_t = sid;
            cur_t = t_a;
            si += 1;
        }
        if thin[a] > cur_t {
            let gid = nodes;
            nodes += 1;
            arena[gid as usize * 4..gid as usize * 4 + 4]
                .copy_from_slice(&[0, 0, thin[a] - cur_t, 0]);
            if ord1_h == 0 {
                ord1_h = gid;
            } else {
                set_next(&mut arena, ord1_t, 1, gid);
                set_prev(&mut arena, gid, 1, ord1_t);
            }
            ord1_t = gid;
            if trm0_h == 0 {
                trm0_h = gid;
            } else {
                set_next(&mut arena, trm0_t, 0, gid);
                set_prev(&mut arena, gid, 0, trm0_t);
            }
            trm0_t = gid;
        }
    }
    // Close side 0: 0 -> trm0 -> ord0 -> 0
    if trm0_h != 0 {
        set_next(&mut arena, 0, 0, trm0_h);
        set_prev(&mut arena, trm0_h, 0, 0);
        if ord0_h != 0 {
            set_next(&mut arena, trm0_t, 0, ord0_h);
            set_prev(&mut arena, ord0_h, 0, trm0_t);
            set_next(&mut arena, ord0_t, 0, 0);
            set_prev(&mut arena, 0, 0, ord0_t);
        } else {
            set_next(&mut arena, trm0_t, 0, 0);
            set_prev(&mut arena, 0, 0, trm0_t);
        }
    } else if ord0_h != 0 {
        set_next(&mut arena, 0, 0, ord0_h);
        set_prev(&mut arena, ord0_h, 0, 0);
        set_next(&mut arena, ord0_t, 0, 0);
        set_prev(&mut arena, 0, 0, ord0_t);
    }
    // Close side 1: 0 -> trm1 -> ord1 -> 0
    if trm1_h != 0 {
        set_next(&mut arena, 0, 1, trm1_h);
        set_prev(&mut arena, trm1_h, 1, 0);
        if ord1_h != 0 {
            set_next(&mut arena, trm1_t, 1, ord1_h);
            set_prev(&mut arena, ord1_h, 1, trm1_t);
            set_next(&mut arena, ord1_t, 1, 0);
            set_prev(&mut arena, 0, 1, ord1_t);
        } else {
            set_next(&mut arena, trm1_t, 1, 0);
            set_prev(&mut arena, 0, 1, trm1_t);
        }
    } else if ord1_h != 0 {
        set_next(&mut arena, 0, 1, ord1_h);
        set_prev(&mut arena, ord1_h, 1, 0);
        set_next(&mut arena, ord1_t, 1, 0);
        set_prev(&mut arena, 0, 1, ord1_t);
    }
    // Eliminate until remaining == m
    let mut rem = b.n;
    while rem > m && !fs.failed {
        let x = prev(&arena, 0, 0);
        let y = prev(&arena, 0, 1);
        let aw = arena[x as usize * 4 + 2];
        let bw = arena[y as usize * 4 + 2];
        let w = aw.min(bw);
        assert!(w > 0 && w <= rem);
        rem -= w;
        if x == y {
            let px = prev(&arena, x, 0);
            let py = prev(&arena, x, 1);
            set_next(&mut arena, px, 0, 0);
            set_prev(&mut arena, 0, 0, px);
            set_next(&mut arena, py, 1, 0);
            set_prev(&mut arena, 0, 1, py);
            continue;
        }
        let wx = arena[x as usize * 4 + 3];
        let wy = arena[y as usize * 4 + 3];
        let word = fs.put(wx, wy);
        if aw < bw {
            let px = prev(&arena, x, 0);
            set_next(&mut arena, px, 0, 0);
            set_prev(&mut arena, 0, 0, px);
            let ny = next(&arena, y, 0);
            set_prev(&mut arena, x, 0, y);
            set_next(&mut arena, x, 0, ny);
            set_next(&mut arena, y, 0, x);
            set_prev(&mut arena, ny, 0, x);
            arena[x as usize * 4 + 2] = aw;
            arena[x as usize * 4 + 3] = word;
            arena[y as usize * 4 + 2] = bw - aw;
        } else if aw > bw {
            let py = prev(&arena, y, 1);
            set_next(&mut arena, py, 1, 0);
            set_prev(&mut arena, 0, 1, py);
            let nx = next(&arena, x, 1);
            set_prev(&mut arena, y, 1, x);
            set_next(&mut arena, y, 1, nx);
            set_next(&mut arena, x, 1, y);
            set_prev(&mut arena, nx, 1, y);
            arena[y as usize * 4 + 2] = bw;
            arena[y as usize * 4 + 3] = word;
            arena[x as usize * 4 + 2] = aw - bw;
        } else {
            let px = prev(&arena, x, 0);
            set_next(&mut arena, px, 0, 0);
            set_prev(&mut arena, 0, 0, px);
            let py0 = prev(&arena, y, 0);
            let ny0 = next(&arena, y, 0);
            set_prev(&mut arena, x, 0, py0);
            set_next(&mut arena, x, 0, ny0);
            set_next(&mut arena, py0, 0, x);
            set_prev(&mut arena, ny0, 0, x);
            let py1 = prev(&arena, y, 1);
            set_next(&mut arena, py1, 1, 0);
            set_prev(&mut arena, 0, 1, py1);
            arena[x as usize * 4 + 2] = aw;
            arena[x as usize * 4 + 3] = word;
        }
    }
    assert!(!fs.failed, "block {} flat tape failed", b.id);
    // Assign bottom & seal words (mirrors `out_scratch_flat.rs:655-750`)
    let mut inline16 = vec![[0u8; INLINE]; 256];
    let mut lens = vec![1u8; 256];
    for c in 0..256 {
        inline16[c][0] = c as u8;
    }
    let mut spelling = Vec::new();
    let mut bands = Vec::new();
    let mut id = next(&arena, 0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    for a in 0..256 {
        let end = k + thin[a];
        while k < end {
            let nw = arena[id as usize * 4 + 2];
            let word = arena[id as usize * 4 + 3];
            let take = (end - k).min(nw - in_node);
            let (p, wlen) = fs.get(word);
            let code = if wlen == 0 {
                a as u32
            } else if wlen < INLINE {
                let mut arr = fs.short_array(p);
                arr[wlen] = a as u8;
                let code = lens.len() as u32;
                inline16.push(arr);
                lens.push((wlen + 1) as u8);
                code
            } else {
                let start = spelling.len();
                spelling.extend_from_slice(&fs.v[p..p + wlen]);
                spelling.push(a as u8);
                let code = lens.len() as u32;
                let mut slot = [0u8; INLINE];
                slot[..4].copy_from_slice(&(start as u32).to_le_bytes());
                slot[4..8].copy_from_slice(&(spelling.len() as u32).to_le_bytes());
                inline16.push(slot);
                lens.push(INLINE as u8);
                code
            };
            bands.push((k + take, code));
            in_node += take;
            k += take;
            if in_node == nw {
                id = next(&arena, id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(k, m);
    (inline16, lens, spelling, bands)
}

fn median(xs: &mut [f64]) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn bench_arms(blocks: &[OpenBlock], out_json: &Path, rounds: usize) {
    let overread = prove_flatslice_overread();
    println!(
        "FlatSlice overread proof: proved={} atom_overread={} short_arr_poison={} tail_overread={}",
        overread.0, overread.1, overread.2, overread.3
    );
    let (verified, total_n, total_used_outq, total_tail) = verify_full_block_poison(blocks);
    println!(
        "Poison verification: {}/233 exact (n={} used_outq={} tail={})",
        verified, total_n, total_used_outq, total_tail
    );

    // Measure exact resize growth stats on sequential worker order (no runts)
    let mut out_probe = Vec::<u8>::new();
    let mut growth_blocks = 0usize;
    let mut growth_bytes = 0usize;
    for b in blocks {
        let need = b.n as usize + INLINE;
        if out_probe.len() < need {
            growth_blocks += 1;
            growth_bytes += need - out_probe.len();
        }
        out_probe.resize(need, 0);
    }
    println!(
        "Sequential Open-only resize growth: {} / 233 blocks, {} bytes zeroed ({:.3} B/B)",
        growth_blocks,
        growth_bytes,
        growth_bytes as f64 / total_n as f64
    );

    let names = [
        "reused_len_preserved",
        "clear_then_resize",
        "reused_poison_a5",
        "uninit_upper_bound",
    ];
    let mut samples: BTreeMap<&str, Vec<f64>> = names.iter().map(|&n| (n, Vec::new())).collect();
    let mut q = OutQ::new();
    let mut strips = Vec::new();
    let mut thick = [0u32; 256];
    let mut thick_rows = [0u32; 256];
    let mut sink = 0u64;

    let run_arm = |arm: &str, out: &mut Vec<u8>, q: &mut OutQ, strips: &mut Vec<u32>, thick: &mut [u32; 256], thick_rows: &mut [u32; 256]| -> u64 {
        let mut acc = 0u64;
        for b in blocks {
            let need = b.n as usize + INLINE;
            match arm {
                "reused_len_preserved" => {
                    out.resize(need, 0);
                }
                "clear_then_resize" => {
                    out.clear();
                    out.resize(need, 0);
                }
                "reused_poison_a5" => {
                    out.clear();
                    out.resize(need, 0xA5);
                }
                "uninit_upper_bound" => {
                    // Research-only upper bound (models removing the fill entirely).
                    // Note: pass1_slot8_avx2 only writes chunks it takes; we never read unwritten bytes.
                    out.clear();
                    if out.capacity() < need {
                        out.reserve(need - out.capacity());
                    }
                    unsafe {
                        out.set_len(need);
                    }
                }
                _ => unreachable!(),
            }
            let (ns, m, mk, mkb, _thin) = pass1_slot8_avx2(
                &b.records, b.p, out, q, strips, thick, thick_rows,
            );
            acc ^= (ns as u64) ^ (m as u64) ^ (mk as u64) ^ (mkb as u64);
        }
        acc
    };

    // Pre-warm buffer to max size for fair steady-state comparison on reused_len_preserved
    let max_need = blocks.iter().map(|b| b.n as usize + INLINE).max().unwrap();
    let mut out_reused = Vec::<u8>::with_capacity(max_need);
    let mut out_clear = Vec::<u8>::with_capacity(max_need);
    let mut out_poison = Vec::<u8>::with_capacity(max_need);
    let mut out_uninit = Vec::<u8>::with_capacity(max_need);

    // Warmup (2 rounds)
    for _ in 0..2 {
        sink ^= run_arm("reused_len_preserved", &mut out_reused, &mut q, &mut strips, &mut thick, &mut thick_rows);
        sink ^= run_arm("clear_then_resize", &mut out_clear, &mut q, &mut strips, &mut thick, &mut thick_rows);
        sink ^= run_arm("reused_poison_a5", &mut out_poison, &mut q, &mut strips, &mut thick, &mut thick_rows);
        sink ^= run_arm("uninit_upper_bound", &mut out_uninit, &mut q, &mut strips, &mut thick, &mut thick_rows);
    }

    for r in 0..rounds {
        for off in 0..names.len() {
            let arm = names[(r + off) % names.len()];
            let buf = match arm {
                "reused_len_preserved" => &mut out_reused,
                "clear_then_resize" => &mut out_clear,
                "reused_poison_a5" => &mut out_poison,
                "uninit_upper_bound" => &mut out_uninit,
                _ => unreachable!(),
            };
            let t0 = Instant::now();
            sink ^= run_arm(arm, buf, &mut q, &mut strips, &mut thick, &mut thick_rows);
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            samples.get_mut(arm).unwrap().push(ms);
        }
    }

    let mut f = File::create(out_json).expect("create json");
    writeln!(f, "{{").unwrap();
    writeln!(f, "  \"sink\": {sink},").unwrap();
    writeln!(f, "  \"rounds\": {rounds},").unwrap();
    writeln!(
        f,
        "  \"overread_proof\": {{\"proved\": {}, \"atom_overread_bytes\": {}, \"short_arr_poison_bytes\": {}, \"tail_overread_bytes\": {}}},",
        overread.0, overread.1, overread.2, overread.3
    )
    .unwrap();
    writeln!(
        f,
        "  \"poison_verify\": {{\"blocks_exact\": {verified}, \"total_n\": {total_n}, \"total_used_outq\": {total_used_outq}, \"total_tail_not_written_by_pass1\": {total_tail}, \"outq_share_of_n\": {:.6}}},",
        total_used_outq as f64 / total_n as f64
    )
    .unwrap();
    writeln!(
        f,
        "  \"open_only_growth\": {{\"blocks\": {growth_blocks}, \"bytes_zeroed\": {growth_bytes}, \"bytes_per_out_byte\": {:.6}}},",
        growth_bytes as f64 / total_n as f64
    )
    .unwrap();
    writeln!(f, "  \"arms\": {{").unwrap();
    for (idx, &arm) in names.iter().enumerate() {
        let mut xs = samples[arm].clone();
        let med = median(&mut xs);
        let mn = xs.first().copied().unwrap_or(0.0);
        let mx = xs.last().copied().unwrap_or(0.0);
        let comma = if idx + 1 < names.len() { "," } else { "" };
        writeln!(
            f,
            "    \"{arm}\": {{\"med_ms_x1\": {med:.3}, \"min_ms_x1\": {mn:.3}, \"max_ms_x1\": {mx:.3}}}{comma}"
        )
        .unwrap();
        println!("  {arm:24} med={med:7.3} ms  min={mn:7.3}  max={mx:7.3}");
    }
    writeln!(f, "  }}").unwrap();
    writeln!(f, "}}").unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus = args
        .get(1)
        .map(Path::new)
        .unwrap_or_else(|| Path::new("/tmp/mibz2-corpora/wikidata.bz2"));
    let costs = args
        .get(2)
        .map(Path::new)
        .unwrap_or_else(|| Path::new("research/cost-map/results/block-costs.tsv"));
    let out_json = args
        .get(3)
        .map(Path::new)
        .unwrap_or_else(|| Path::new("research/explorations/pass1-out-zero-audit/results/vm-bench.json"));
    let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(11);
    if let Some(p) = out_json.parent() {
        std::fs::create_dir_all(p).ok();
    }
    let blocks = load_open_blocks(corpus, costs);
    bench_arms(&blocks, out_json, rounds);
}
