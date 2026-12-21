#![allow(clippy::too_many_arguments, clippy::type_complexity)]
//! 233-block Open Wikidata census and bulk-operation primitive calibration harness.
//!
//! Measures anchors (matching shipped Pass 1 Slot8 AVX2/scalar, #3812 rank_nodes_from_edges,
//! classic 3-pass arena construction, sequential L1/L2 read) alongside every missing bulk
//! and explicit fused primitive on the real 233 Open Wikidata blocks, with full output
//! equivalence verification on 233/233 blocks before timing.

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;
const CHUNK: usize = 1008;
const STRIDE: usize = 1024;
const EPOCH: u32 = 1 << 16;
const INLINE: usize = 16;
const NONE: u32 = u32::MAX;
const NIL: u32 = u32::MAX;

#[derive(Clone)]
struct OpenBlock {
    id: usize,
    n: u32,
    p: u32,
    records: Vec<u16>,
    runs: Vec<(u8, u32)>,
    expected_m: u32,
    expected_strips: u32,
    expected_steps: u32,
    expected_init_nodes: u32,
    expected_bands: u32,
    expected_bands_long: u32,
    expected_bot_wins: u32,
    expected_top_wins: u32,
    expected_equal: u32,
    expected_self_close: u32,
}

struct BlockCostRow {
    id: usize,
    is_open: bool,
    n: u32,
    mtf_runs: u32,
    m: u32,
    strips: u32,
    init_nodes: u32,
    steps: u32,
    self_close: u32,
    bot_wins: u32,
    top_wins: u32,
    equal: u32,
    bands: u32,
    bands_long: u32,
}

fn load_block_costs(path: &Path) -> Vec<BlockCostRow> {
    let text = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut rows = Vec::new();
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let c: Vec<&str> = line.split('\t').collect();
        rows.push(BlockCostRow {
            id: c[0].parse().unwrap(),
            is_open: c[1] == "1",
            n: c[2].parse().unwrap(),
            mtf_runs: c[5].parse().unwrap(),
            m: c[6].parse().unwrap(),
            strips: c[7].parse().unwrap(),
            init_nodes: c[8].parse().unwrap(),
            steps: c[10].parse().unwrap(),
            self_close: c[11].parse().unwrap(),
            bot_wins: c[12].parse().unwrap(),
            top_wins: c[13].parse().unwrap(),
            equal: c[14].parse().unwrap(),
            bands: c[23].parse().unwrap(),
            bands_long: c[25].parse().unwrap(),
        });
    }
    rows
}

fn records_to_maximal_runs(records: &[u16]) -> Vec<(u8, u32)> {
    let mut out: Vec<(u8, u32)> = Vec::with_capacity(records.len());
    for &rec in records {
        let c = (rec >> 8) as u8;
        let w = u32::from(rec & 0xFF);
        if let Some(last) = out.last_mut() {
            if last.0 == c {
                last.1 += w;
                continue;
            }
        }
        out.push((c, w));
    }
    out
}

fn records_injective(records: &[u16]) -> bool {
    let mut bad = false;
    for (&a, &b) in records.iter().zip(&records[records.len().min(1)..]) {
        bad |= ((a ^ b) < 0x100) & ((a & 0xFF) != 127);
    }
    !bad
}

fn load_open_blocks(corpus: &Path, costs_path: &Path) -> Vec<OpenBlock> {
    let costs = load_block_costs(costs_path);
    let data = std::fs::read(corpus).expect("read corpus");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut idx = 0usize;
    let mut ll_buf: Vec<u8> = Vec::new();

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let row = &costs[idx];
        assert_eq!(row.id, idx);
        if row.is_open {
            ll_buf.clear();
            let mut counts = [0u32; 256];
            mtf::mtf(&b, &mut ll_buf, &mut counts, k).expect("mtf");
            let n: u32 = counts.iter().sum();
            assert_eq!(n, row.n, "block {idx} n mismatch");
            let mut runs: Vec<(u8, u32)> = Vec::new();
            let mut records: Vec<u16> = Vec::new();
            let mut i = 0usize;
            while i < ll_buf.len() {
                let c = ll_buf[i];
                let mut j = i + 1;
                while j < ll_buf.len() && ll_buf[j] == c {
                    j += 1;
                }
                let mut w = (j - i) as u32;
                runs.push((c, w));
                while w > 127 {
                    records.push((u16::from(c) << 8) | 127);
                    w -= 127;
                }
                records.push((u16::from(c) << 8) | (w as u16));
                i = j;
            }
            assert_eq!(records.len() as u32, row.mtf_runs, "block {idx} mtf_runs mismatch");
            assert!(records_injective(&records), "block {idx} not injective");
            blocks.push(OpenBlock {
                id: idx,
                n,
                p: b.orig_ptr,
                records,
                runs,
                expected_m: row.m,
                expected_strips: row.strips,
                expected_steps: row.steps,
                expected_init_nodes: row.init_nodes,
                expected_bands: row.bands,
                expected_bands_long: row.bands_long,
                expected_bot_wins: row.bot_wins,
                expected_top_wins: row.top_wins,
                expected_equal: row.equal,
                expected_self_close: row.self_close,
            });
        }
        syms = b.syms;
        idx += 1;
    }
    assert_eq!(blocks.len(), 233, "expected 233 Open blocks");
    blocks
}

#[inline(always)]
fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0u32;
    counts.map(|w| {
        let s = total;
        total += w;
        s
    })
}

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    (1u32 << 20) | u32::from(c)
}

// ---------- Minimal faithful OutQ16 mirror (matches src/open/outq.rs CHUNK=1008 STRIDE=1024) ----------

#[derive(Clone, Copy, Default)]
struct Slot8 {
    cur: u32,
    end: u32,
}

#[derive(Clone, Copy)]
struct EpochSpan {
    off: u32,
    len: u16,
    hi: u16,
}

struct OutQ {
    slots: [Slot8; 256],
    head: [u32; 256],
    cur_off: [u32; 256],
    written: [u32; 256],
    epoch: [u32; 256],
    next_chunk: u32,
    chunks_limit: u32,
    // Link storage for next chunk per chunk index (0 = none)
    chunk_next: Vec<u32>,
    // For exact epoch reconstruction on blocks with m >= 65536 (matches OutQ)
    spans: Vec<EpochSpan>,
    over: bool,
}

impl OutQ {
    fn new(out_len: usize) -> Self {
        let chunks_limit = (out_len / (2 * STRIDE)) as u32;
        Self {
            slots: [Slot8::default(); 256],
            head: [NONE; 256],
            cur_off: [NONE; 256],
            written: [0; 256],
            epoch: [0; 256],
            next_chunk: 0,
            chunks_limit,
            chunk_next: Vec::with_capacity(chunks_limit as usize + 1),
            spans: Vec::with_capacity(256),
            over: false,
        }
    }

    #[inline(always)]
    fn reset(&mut self, out_len: usize) {
        self.slots = [Slot8::default(); 256];
        self.head = [NONE; 256];
        self.cur_off = [NONE; 256];
        self.written = [0; 256];
        self.epoch = [0; 256];
        self.next_chunk = 0;
        self.chunks_limit = (out_len / (2 * STRIDE)) as u32;
        self.chunk_next.clear();
        self.spans.clear();
        self.over = false;
    }

    #[inline(always)]
    fn thin_of(&self, a: usize) -> u32 {
        let s = self.slots[a];
        if s.end == 0 {
            0
        } else {
            let used = ((s.cur - (s.end - (2 * CHUNK as u32))) >> 1);
            self.written[a] + used
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow(&mut self, out: &mut [u8], a: usize, m: u32, w: u32) {
        let mut rem = w;
        let mut cur_m = m;
        while rem > 0 {
            let mut s = self.slots[a];
            if s.cur == s.end {
                if self.next_chunk >= self.chunks_limit {
                    self.over = true;
                    return;
                }
                let ci = self.next_chunk;
                self.next_chunk += 1;
                if self.chunk_next.len() <= ci as usize {
                    self.chunk_next.push(NONE);
                } else {
                    self.chunk_next[ci as usize] = NONE;
                }
                let base = ci * (2 * STRIDE as u32);
                if self.cur_off[a] != NONE {
                    let prev_ci = self.cur_off[a] / (2 * STRIDE as u32);
                    let used = ((s.cur - (s.end - (2 * CHUNK as u32))) >> 1);
                    self.written[a] += used;
                    self.chunk_next[prev_ci as usize] = ci;
                } else {
                    self.head[a] = ci;
                }
                self.cur_off[a] = base;
                s = Slot8 {
                    cur: base,
                    end: base + (2 * CHUNK as u32),
                };
                self.slots[a] = s;
            }
            let space = (s.end - s.cur) >> 1;
            let take = rem.min(space);
            let ep = cur_m >> 16;
            if ep != self.epoch[a] {
                self.epoch[a] = ep;
                self.spans.push(EpochSpan {
                    off: s.cur,
                    len: take as u16,
                    hi: ep as u16,
                });
            }
            let mut off = s.cur as usize;
            for k in 0..take {
                let v = ((cur_m + k) as u16).to_le_bytes();
                out[off] = v[0];
                out[off + 1] = v[1];
                off += 2;
            }
            self.slots[a].cur = off as u32;
            cur_m += take;
            rem -= take;
        }
    }

    #[inline(always)]
    fn all_thin(&self) -> [u32; 256] {
        std::array::from_fn(|a| self.thin_of(a))
    }

    fn total_bytes_written(&self) -> usize {
        self.all_thin().iter().sum::<u32>() as usize * 2
    }

    fn checksum_thin_queues(&self, out: &[u8]) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for a in 0..256 {
            let cnt = self.thin_of(a);
            if cnt == 0 {
                continue;
            }
            h = h.wrapping_mul(0x100_0000_01b3).wrapping_add(a as u64);
            h = h.wrapping_mul(0x100_0000_01b3).wrapping_add(cnt as u64);
            let mut ci = self.head[a];
            let mut left = cnt;
            while ci != NONE && left > 0 {
                let take = left.min(CHUNK as u32) as usize;
                let base = ci as usize * (2 * STRIDE);
                for k in 0..take {
                    let v = u16::from_le_bytes([out[base + 2 * k], out[base + 2 * k + 1]]);
                    h = h.wrapping_mul(0x100_0000_01b3).wrapping_add(v as u64);
                }
                left -= take as u32;
                ci = self.chunk_next.get(ci as usize).copied().unwrap_or(NONE);
            }
        }
        h
    }
}

#[inline(never)]
fn pass1_slot8_scalar(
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
        while i < end_i {
            let rec = records[i];
            let w = u32::from(rec & 0xFF);
            let a = usize::from(rec >> 8);
            i += 1;
            if w <= LIMIT {
                if !no_mark && p.wrapping_sub(pos) < w {
                    mark = m + (p - pos);
                    mark_byte = a as u8;
                }
                let s = q.slots[a];
                let next_cur = s.cur + (w << 1);
                let ep_ok = no_epoch || ((m & (EPOCH - 1)) + w < EPOCH);
                if next_cur <= s.end && ep_ok {
                    let mut cur = s.cur as usize;
                    for k in 0..w {
                        let v = ((m + k) as u16).to_le_bytes();
                        out[cur] = v[0];
                        out[cur + 1] = v[1];
                        cur += 2;
                    }
                    q.slots[a].cur = next_cur;
                } else {
                    q.push_slow(out, a, m, w);
                }
                m += w;
                pos += w;
            } else {
                let mut width = w;
                if width == 127 {
                    let c_hi = rec & 0xFF00;
                    while i < total && (records[i] & 0xFF00) == c_hi {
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
                    mark = m;
                    mark_byte = a as u8;
                    q.push_slow(out, a, m, 1);
                    m += 1;
                    if p + 1 < end {
                        let thin_a2 = q.thin_of(a);
                        strips_raw.extend_from_slice(&[
                            p + 1,
                            thin_a2,
                            ((end - p - 1) << 8) | a as u32,
                        ]);
                        thick[a] += 1;
                        thick_rows[a] += end - p - 1;
                    }
                }
                pos += width;
            }
        }
    }
    let thin = q.all_thin();
    (strips_raw.len() / 3, m, mark, mark_byte, thin)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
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

#[cfg(target_arch = "x86_64")]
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

// ---------- Anchor 2: rank_nodes_from_edges (exact mirror of src/open/endpoint/out_scratch_flat/retained.rs) ----------

#[inline(never)]
fn rank_nodes_from_edges(
    ns: usize,
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips_raw: &[u32],
    image: &mut [u32],
    a: &mut [u32],
) -> (u32, u32) {
    let most = 3 * ns + 3;
    let image = &mut image[..2 * ns];
    let base = starts(*thin);
    let mut write = starts(*thick);
    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let (mut x, mut widest) = (0u32, 0u32);
    a[..4].fill(0);
    macro_rules! bottom {
        ($id:expr) => {{
            let next = $id;
            a[4 * tail as usize + 1] = prev | (next << 16);
            prev = tail;
            tail = next;
        }};
    }
    macro_rules! emit {
        ($w:expr, $word:expr) => {{
            let w = $w;
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off..off + 4].copy_from_slice(&[top, 0, w, $word]);
            widest = widest.max(w);
            last = id;
        }};
    }
    for sw in strips_raw.chunks_exact(3) {
        let from = sw[0];
        let thin_before = sw[1];
        let wb = sw[2];
        let c = (wb & 255) as usize;
        let w = wb >> 8;
        if x < from {
            emit!(from - x, 0);
            bottom!(last);
        }
        emit!(w, flat_atom(c as u8));
        let k = 2 * write[c] as usize;
        image[k..k + 2].copy_from_slice(&[base[c] + thin_before, last]);
        write[c] += 1;
        x = from + w;
    }
    if x < n {
        emit!(n - x, 0);
        bottom!(last);
    }
    let domain_end = last;
    x = 0;
    for pair in image.chunks_exact(2) {
        let rank = pair[0];
        if x < rank {
            emit!(rank - x, 0);
            bottom!(last);
        }
        bottom!(pair[1]);
        x = rank;
    }
    if x < m {
        emit!(m - x, 0);
        bottom!(last);
    }
    debug_assert!((last as usize) < most);
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prev;
    a[1] |= tail;
    (last + 1, widest)
}

// ---------- Anchor 3: classic finish_with + 3-pass arena construction ----------

#[inline(never)]
fn classic_3pass_arena(
    ns: usize,
    n: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    thick_rows: &[u32; 256],
    strips_abs: &mut [u32],
    image_order: &mut [u32],
    a: &mut [u32],
) -> (u32, u32) {
    let all = std::array::from_fn(|c| thin[c] + thick_rows[c]);
    let first = starts(all);
    let mut write = starts(*thick);
    let mut thick_seen = [0u32; 256];
    for i in 0..ns {
        let sw = &mut strips_abs[3 * i..3 * i + 3];
        let c = (sw[2] & 255) as usize;
        let w = sw[2] >> 8;
        sw[1] += first[c] + thick_seen[c];
        thick_seen[c] += w;
        image_order[write[c] as usize] = i as u32;
        write[c] += 1;
    }
    let mut nodes = 0u32;
    let add_node = |a: &mut [u32], w: u32, word: u32, nodes: &mut u32| -> u32 {
        let id = *nodes;
        let off = 4 * id as usize;
        a[off..off + 4].copy_from_slice(&[0, 0, w, word]);
        *nodes += 1;
        id
    };
    let set_link = |a: &mut [u32], side: usize, from: u32, to: u32| {
        a[4 * from as usize + side] = (a[4 * from as usize + side] & 0xffff) | (to << 16);
        a[4 * to as usize + side] = (a[4 * to as usize + side] & !0xffff) | from;
    };
    add_node(a, 0, 0, &mut nodes);
    let mut widest = 0u32;
    for i in 0..ns {
        let sw = &strips_abs[3 * i..3 * i + 3];
        let w = sw[2] >> 8;
        let c = (sw[2] & 255) as u8;
        add_node(a, w, flat_atom(c), &mut nodes);
        widest = widest.max(w);
    }
    let (mut t0, mut t1) = ((0u32, 0u32), (0u32, 0u32));
    let (mut o0, mut o1) = ((0u32, 0u32), (0u32, 0u32));
    let mut x = 0u32;
    for i in 0..ns {
        let sw = &strips_abs[3 * i..3 * i + 3];
        let from = sw[0];
        let w = sw[2] >> 8;
        if x < from {
            widest = widest.max(from - x);
            let id = add_node(a, from - x, 0, &mut nodes);
            if o0.0 == 0 { o0.0 = id; } else { set_link(a, 0, o0.1, id); } o0.1 = id;
            if t1.0 == 0 { t1.0 = id; } else { set_link(a, 1, t1.1, id); } t1.1 = id;
        }
        let sid = i as u32 + 1;
        if o0.0 == 0 { o0.0 = sid; } else { set_link(a, 0, o0.1, sid); } o0.1 = sid;
        x = from + w;
    }
    if x < n {
        widest = widest.max(n - x);
        let id = add_node(a, n - x, 0, &mut nodes);
        if o0.0 == 0 { o0.0 = id; } else { set_link(a, 0, o0.1, id); } o0.1 = id;
        if t1.0 == 0 { t1.0 = id; } else { set_link(a, 1, t1.1, id); } t1.1 = id;
    }
    x = 0;
    for &idx in &image_order[..ns] {
        let sw = &strips_abs[3 * idx as usize..3 * idx as usize + 3];
        let to = sw[1];
        let w = sw[2] >> 8;
        if x < to {
            widest = widest.max(to - x);
            let id = add_node(a, to - x, 0, &mut nodes);
            if o1.0 == 0 { o1.0 = id; } else { set_link(a, 1, o1.1, id); } o1.1 = id;
            if t0.0 == 0 { t0.0 = id; } else { set_link(a, 0, t0.1, id); } t0.1 = id;
        }
        let sid = idx + 1;
        if o1.0 == 0 { o1.0 = sid; } else { set_link(a, 1, o1.1, sid); } o1.1 = sid;
        x = to + w;
    }
    if x < n {
        widest = widest.max(n - x);
        let id = add_node(a, n - x, 0, &mut nodes);
        if o1.0 == 0 { o1.0 = id; } else { set_link(a, 1, o1.1, id); } o1.1 = id;
        if t0.0 == 0 { t0.0 = id; } else { set_link(a, 0, t0.1, id); } t0.1 = id;
    }
    // Close side 0: sentinel -> t0 -> o0 -> sentinel
    set_link(a, 0, 0, t0.0);
    set_link(a, 0, t0.1, o0.0);
    set_link(a, 0, o0.1, 0);
    // Close side 1: sentinel -> t1 -> o1 -> sentinel
    set_link(a, 1, 0, t1.0);
    set_link(a, 1, t1.1, o1.0);
    set_link(a, 1, o1.1, 0);
    (nodes, widest)
}

// ---------- New fused single-traversal candidates (exact AVX2 thin-run hot loop!) ----------

struct DomEmitState<'a> {
    a: &'a mut [u32],
    last: u32,
    prev: u32,
    tail: u32,
    x: u32,
    widest: u32,
    thick: [u32; 256],
    mark: u32,
    mark_byte: u8,
}

impl<'a> DomEmitState<'a> {
    #[inline(always)]
    fn emit_dom_strip(&mut self, c: u8, from: u32, w: u32) -> u32 {
        if self.x < from {
            let gw = from - self.x;
            let id = self.last + 1;
            let off = 4 * id as usize;
            let top = self.last | ((id + 1) << 16);
            self.a[off..off + 4].copy_from_slice(&[top, 0, gw, 0]);
            self.widest = self.widest.max(gw);
            self.last = id;
            self.a[4 * self.tail as usize + 1] = self.prev | (id << 16);
            self.prev = self.tail;
            self.tail = id;
        }
        let id = self.last + 1;
        let off = 4 * id as usize;
        let top = self.last | ((id + 1) << 16);
        self.a[off..off + 4].copy_from_slice(&[top, 0, w, flat_atom(c)]);
        self.widest = self.widest.max(w);
        self.last = id;
        self.x = from + w;
        self.thick[usize::from(c)] += 1;
        id
    }

    #[inline(always)]
    fn finish_domain(&mut self, n: u32) -> u32 {
        if self.x < n {
            let gw = n - self.x;
            let id = self.last + 1;
            let off = 4 * id as usize;
            let top = self.last | ((id + 1) << 16);
            self.a[off..off + 4].copy_from_slice(&[top, 0, gw, 0]);
            self.widest = self.widest.max(gw);
            self.last = id;
            self.a[4 * self.tail as usize + 1] = self.prev | (id << 16);
            self.prev = self.tail;
            self.tail = id;
        }
        self.last
    }
}

#[cold]
#[inline(never)]
fn take_thick_dom_compact(
    records: &[u16],
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    st: &mut DomEmitState<'_>,
    compact: &mut Vec<u32>,
    mut m: u32,
    pos: u32,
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
        let nid = st.emit_dom_strip(a as u8, pos, width);
        compact.push(thin_a);
        compact.push(((a as u32) << 16) | nid);
    } else {
        let end = pos + width;
        if pos < p {
            let nid = st.emit_dom_strip(a as u8, pos, p - pos);
            compact.push(thin_a);
            compact.push(((a as u32) << 16) | nid);
        }
        st.mark = m;
        st.mark_byte = a as u8;
        q.push_slow(out, a, m, 1);
        m += 1;
        if p + 1 < end {
            let thin_a2 = q.thin_of(a);
            let nid = st.emit_dom_strip(a as u8, p + 1, end - p - 1);
            compact.push(thin_a2);
            compact.push(((a as u32) << 16) | nid);
        }
    }
    (i, m, pos + width)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn fused_dom_compact_avx2_inner<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    st: &mut DomEmitState<'_>,
    compact: &mut Vec<u32>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    use std::arch::x86_64 as arch;
    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let slice = &records[..end_i.min(records.len())];
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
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
            (i, m, pos) = take_thick_dom_compact(records, i, rec, w, a, p, out, q, st, compact, m, pos);
        }
    }
    (i, m, pos)
}

#[cfg(target_arch = "x86_64")]
#[inline(never)]
fn fused_dom_compact_and_outq_avx2(
    records: &[u16],
    n: u32,
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    arena: &mut [u32],
    compact: &mut Vec<u32>,
) -> (usize, u32, u32, u32, u32, u32, u32, u8, [u32; 256], [u32; 256]) {
    q.reset(out.len());
    compact.clear();
    arena[..4].fill(0);
    let mut st = DomEmitState {
        a: arena,
        last: 0,
        prev: 0,
        tail: 0,
        x: 0,
        widest: 0,
        thick: [0; 256],
        mark: 0,
        mark_byte: 0,
    };
    let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
    let total = records.len();
    const BATCH: usize = 256;
    while i < total {
        let end_i = (i + BATCH).min(total);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = (m & (EPOCH - 1)) + chunk_recs * LIMIT < EPOCH;
        unsafe {
            (i, m, pos) = match (no_mark, no_epoch) {
                (true, true) => fused_dom_compact_avx2_inner::<true, true>(
                    records, i, end_i, p, out, q, &mut st, compact, m, pos,
                ),
                (true, false) => fused_dom_compact_avx2_inner::<true, false>(
                    records, i, end_i, p, out, q, &mut st, compact, m, pos,
                ),
                (false, true) => fused_dom_compact_avx2_inner::<false, true>(
                    records, i, end_i, p, out, q, &mut st, compact, m, pos,
                ),
                (false, false) => fused_dom_compact_avx2_inner::<false, false>(
                    records, i, end_i, p, out, q, &mut st, compact, m, pos,
                ),
            };
        }
    }
    let domain_end = st.finish_domain(n);
    let ns = compact.len() / 2;
    let thin = q.all_thin();
    (ns, m, domain_end, st.prev, st.tail, st.widest, st.mark, st.mark_byte, thin, st.thick)
}

#[inline(never)]
fn close_arena_from_compact(
    ns: usize,
    m: u32,
    domain_end: u32,
    mut prev: u32,
    mut tail: u32,
    mut widest: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    compact: &[u32],
    image: &mut [u32],
    a: &mut [u32],
) -> (u32, u32) {
    let base = starts(*thin);
    let mut write = starts(*thick);
    let image = &mut image[..2 * ns];
    for pair in compact.chunks_exact(2) {
        let thin_before = pair[0];
        let packed = pair[1];
        let c = (packed >> 16) as usize;
        let nid = packed & 0xffff;
        let k = 2 * write[c] as usize;
        image[k] = base[c] + thin_before;
        image[k + 1] = nid;
        write[c] += 1;
    }
    let mut last = domain_end;
    let mut x = 0u32;
    for pair in image.chunks_exact(2) {
        let rank = pair[0];
        if x < rank {
            let gw = rank - x;
            let id = last + 1;
            let off = 4 * id as usize;
            let top = last | ((id + 1) << 16);
            a[off..off + 4].copy_from_slice(&[top, 0, gw, 0]);
            widest = widest.max(gw);
            last = id;
            a[4 * tail as usize + 1] = prev | (id << 16);
            prev = tail;
            tail = id;
        }
        let sid = pair[1];
        a[4 * tail as usize + 1] = prev | (sid << 16);
        prev = tail;
        tail = sid;
        x = rank;
    }
    if x < m {
        let gw = m - x;
        let id = last + 1;
        let off = 4 * id as usize;
        let top = last | ((id + 1) << 16);
        a[off..off + 4].copy_from_slice(&[top, 0, gw, 0]);
        widest = widest.max(gw);
        last = id;
        a[4 * tail as usize + 1] = prev | (id << 16);
        prev = tail;
        tail = id;
    }
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prev;
    a[1] |= tail;
    (last + 1, widest)
}

// Per-byte intrusive FIFO strip buckets: ZERO thick[256] prefix sum, ZERO image[2*ns] scatter!
struct BucketState {
    head: [u32; 256],
    tail: [u32; 256],
    // 2 u32s per strip: [thin_before, (node_id << 16) | next_idx_1based (0 = end)]
    nodes: Vec<u32>,
}

impl BucketState {
    fn new() -> Self {
        Self {
            head: [0; 256],
            tail: [0; 256],
            nodes: Vec::with_capacity(16384),
        }
    }
    #[inline(always)]
    fn reset(&mut self) {
        self.head = [0; 256];
        self.tail = [0; 256];
        self.nodes.clear();
    }
    #[inline(always)]
    fn push(&mut self, a: usize, thin_before: u32, nid: u32) {
        let idx1 = (self.nodes.len() / 2) as u32 + 1;
        self.nodes.push(thin_before);
        self.nodes.push(nid << 16);
        let t = self.tail[a];
        if t == 0 {
            self.head[a] = idx1;
        } else {
            self.nodes[(t as usize - 1) * 2 + 1] |= idx1;
        }
        self.tail[a] = idx1;
    }
}

#[cold]
#[inline(never)]
fn take_thick_dom_buckets(
    records: &[u16],
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    st: &mut DomEmitState<'_>,
    buckets: &mut BucketState,
    mut m: u32,
    pos: u32,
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
        let nid = st.emit_dom_strip(a as u8, pos, width);
        buckets.push(a, thin_a, nid);
    } else {
        let end = pos + width;
        if pos < p {
            let nid = st.emit_dom_strip(a as u8, pos, p - pos);
            buckets.push(a, thin_a, nid);
        }
        st.mark = m;
        st.mark_byte = a as u8;
        q.push_slow(out, a, m, 1);
        m += 1;
        if p + 1 < end {
            let thin_a2 = q.thin_of(a);
            let nid = st.emit_dom_strip(a as u8, p + 1, end - p - 1);
            buckets.push(a, thin_a2, nid);
        }
    }
    (i, m, pos + width)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn fused_dom_buckets_avx2_inner<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    st: &mut DomEmitState<'_>,
    buckets: &mut BucketState,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
    use std::arch::x86_64 as arch;
    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let slice = &records[..end_i.min(records.len())];
    while i < slice.len() {
        let rec = slice[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if !NO_MARK && p.wrapping_sub(pos) < w {
                st.mark = m + (p - pos);
                st.mark_byte = a as u8;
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
            (i, m, pos) = take_thick_dom_buckets(records, i, rec, w, a, p, out, q, st, buckets, m, pos);
        }
    }
    (i, m, pos)
}

#[cfg(target_arch = "x86_64")]
#[inline(never)]
fn fused_dom_buckets_and_outq_avx2(
    records: &[u16],
    n: u32,
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    arena: &mut [u32],
    buckets: &mut BucketState,
) -> (usize, u32, u32, u32, u32, u32, u32, u8, [u32; 256]) {
    q.reset(out.len());
    buckets.reset();
    arena[..4].fill(0);
    let mut st = DomEmitState {
        a: arena,
        last: 0,
        prev: 0,
        tail: 0,
        x: 0,
        widest: 0,
        thick: [0; 256],
        mark: 0,
        mark_byte: 0,
    };
    let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
    let total = records.len();
    const BATCH: usize = 256;
    while i < total {
        let end_i = (i + BATCH).min(total);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = (m & (EPOCH - 1)) + chunk_recs * LIMIT < EPOCH;
        unsafe {
            (i, m, pos) = match (no_mark, no_epoch) {
                (true, true) => fused_dom_buckets_avx2_inner::<true, true>(
                    records, i, end_i, p, out, q, &mut st, buckets, m, pos,
                ),
                (true, false) => fused_dom_buckets_avx2_inner::<true, false>(
                    records, i, end_i, p, out, q, &mut st, buckets, m, pos,
                ),
                (false, true) => fused_dom_buckets_avx2_inner::<false, true>(
                    records, i, end_i, p, out, q, &mut st, buckets, m, pos,
                ),
                (false, false) => fused_dom_buckets_avx2_inner::<false, false>(
                    records, i, end_i, p, out, q, &mut st, buckets, m, pos,
                ),
            };
        }
    }
    let domain_end = st.finish_domain(n);
    let ns = buckets.nodes.len() / 2;
    let thin = q.all_thin();
    (ns, m, domain_end, st.prev, st.tail, st.widest, st.mark, st.mark_byte, thin)
}

#[inline(never)]
fn close_arena_from_buckets(
    m: u32,
    domain_end: u32,
    mut prev: u32,
    mut tail: u32,
    mut widest: u32,
    thin: &[u32; 256],
    buckets: &BucketState,
    a: &mut [u32],
) -> (u32, u32) {
    let base = starts(*thin);
    let mut last = domain_end;
    let mut x = 0u32;
    for c in 0..256 {
        let mut idx1 = buckets.head[c];
        if idx1 == 0 {
            continue;
        }
        let bc = base[c];
        while idx1 != 0 {
            let off_b = (idx1 as usize - 1) * 2;
            let rank = bc + buckets.nodes[off_b];
            let packed = buckets.nodes[off_b + 1];
            let sid = packed >> 16;
            idx1 = packed & 0xffff;
            if x < rank {
                let gw = rank - x;
                let id = last + 1;
                let off = 4 * id as usize;
                let top = last | ((id + 1) << 16);
                a[off..off + 4].copy_from_slice(&[top, 0, gw, 0]);
                widest = widest.max(gw);
                last = id;
                a[4 * tail as usize + 1] = prev | (id << 16);
                prev = tail;
                tail = id;
            }
            a[4 * tail as usize + 1] = prev | (sid << 16);
            prev = tail;
            tail = sid;
            x = rank;
        }
    }
    if x < m {
        let gw = m - x;
        let id = last + 1;
        let off = 4 * id as usize;
        let top = last | ((id + 1) << 16);
        a[off..off + 4].copy_from_slice(&[top, 0, gw, 0]);
        widest = widest.max(gw);
        last = id;
        a[4 * tail as usize + 1] = prev | (id << 16);
        prev = tail;
        tail = id;
    }
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prev;
    a[1] |= tail;
    (last + 1, widest)
}

// ---------- Unfused & intermediate fused bulk primitives ----------

#[inline(never)]
fn prim_rle_decode(runs: &[(u8, u32)], out: &mut Vec<u8>) {
    out.clear();
    for &(c, w) in runs {
        out.resize(out.len() + w as usize, c);
    }
}

#[inline(never)]
fn prim_rle_encode(l: &[u8], out: &mut Vec<(u8, u32)>) {
    out.clear();
    if l.is_empty() {
        return;
    }
    let mut c = l[0];
    let mut w = 1u32;
    for &b in &l[1..] {
        if b == c {
            w += 1;
        } else {
            out.push((c, w));
            c = b;
            w = 1;
        }
    }
    out.push((c, w));
}

#[inline(never)]
fn prim_split_primary(runs: &[(u8, u32)], p: u32, pieces: &mut Vec<(u32, u8, u32, bool)>) {
    pieces.clear();
    let mut pos = 0u32;
    for &(c, w) in runs {
        if w <= LIMIT {
            pieces.push((pos, c, w, true));
        } else if p.wrapping_sub(pos) < w {
            if pos < p {
                pieces.push((pos, c, p - pos, false));
            }
            pieces.push((p, c, 1, true));
            if p + 1 < pos + w {
                pieces.push((p + 1, c, pos + w - p - 1, false));
            }
        } else {
            pieces.push((pos, c, w, false));
        }
        pos += w;
    }
}

#[inline(never)]
fn prim_hist_256(pieces: &[(u32, u8, u32, bool)]) -> ([u32; 256], [u32; 256], [u32; 256]) {
    let mut thin = [0u32; 256];
    let mut thick = [0u32; 256];
    let mut thick_rows = [0u32; 256];
    for &(_, c, w, keep) in pieces {
        let a = usize::from(c);
        if keep {
            thin[a] += w;
        } else {
            thick[a] += 1;
            thick_rows[a] += w;
        }
    }
    (thin, thick, thick_rows)
}

#[inline(never)]
fn prim_prefix_sum_256(counts: [u32; 256]) -> [u32; 256] {
    starts(counts)
}

#[inline(never)]
fn prim_filter_thin_runs(pieces: &[(u32, u8, u32, bool)], out: &mut Vec<(u8, u32)>) {
    out.clear();
    for &(_, c, w, keep) in pieces {
        if keep {
            out.push((c, w));
        }
    }
}

#[inline(never)]
fn prim_filter_strips(pieces: &[(u32, u8, u32, bool)], out: &mut Vec<u32>) {
    out.clear();
    let mut thin = [0u32; 256];
    for &(pos, c, w, keep) in pieces {
        let a = usize::from(c);
        if keep {
            thin[a] += w;
        } else {
            out.extend_from_slice(&[pos, thin[a], (w << 8) | a as u32]);
        }
    }
}

#[inline(never)]
fn prim_seg_scan_dom_gaps(n: u32, strips_raw: &[u32], gaps: &mut Vec<u32>) {
    gaps.clear();
    let mut x = 0u32;
    for sw in strips_raw.chunks_exact(3) {
        let from = sw[0];
        let w = sw[2] >> 8;
        gaps.push(from - x);
        x = from + w;
    }
    gaps.push(n - x);
}

#[inline(never)]
fn prim_counting_sort_strips_rank(
    thin: &[u32; 256],
    thick: &[u32; 256],
    strips_raw: &[u32],
    image: &mut [u32],
) {
    let base = starts(*thin);
    let mut write = starts(*thick);
    for (i, sw) in strips_raw.chunks_exact(3).enumerate() {
        let thin_before = sw[1];
        let c = (sw[2] & 255) as usize;
        let k = 2 * write[c] as usize;
        image[k] = base[c] + thin_before;
        image[k + 1] = i as u32 + 1;
        write[c] += 1;
    }
}

#[inline(never)]
fn prim_seg_scan_img_gaps_rank(m: u32, image: &[u32], gaps: &mut Vec<u32>) {
    gaps.clear();
    let mut x = 0u32;
    for pair in image.chunks_exact(2) {
        let rank = pair[0];
        gaps.push(rank - x);
        x = rank;
    }
    gaps.push(m - x);
}

#[inline(never)]
fn prim_gather_img_gaps_abs(
    n: u32,
    strips_abs: &[u32],
    image_order: &[u32],
    gaps: &mut Vec<u32>,
) {
    gaps.clear();
    let mut x = 0u32;
    for &idx in image_order {
        let sw = &strips_abs[3 * idx as usize..3 * idx as usize + 3];
        let to = sw[1];
        let w = sw[2] >> 8;
        gaps.push(to - x);
        x = to + w;
    }
    gaps.push(n - x);
}

#[inline(never)]
fn prim_scatter_flatq(
    thin_runs: &[(u8, u32)],
    thin: &[u32; 256],
    flatq: &mut [u16],
) -> u32 {
    let mut write = starts(*thin);
    let mut m = 0u32;
    for &(c, w) in thin_runs {
        let a = usize::from(c);
        let mut dst = write[a] as usize;
        for k in 0..w {
            flatq[dst + k as usize] = (m + k) as u16;
        }
        write[a] += w;
        m += w;
    }
    m
}

#[inline(never)]
fn prim_scatter_outq_only(
    pieces: &[(u32, u8, u32, bool)],
    out: &mut [u8],
    q: &mut OutQ,
) -> (u32, [u32; 256]) {
    q.reset(out.len());
    let mut m = 0u32;
    for &(_, c, w, keep) in pieces {
        if keep {
            let a = usize::from(c);
            let s = q.slots[a];
            let next_cur = s.cur + (w << 1);
            if next_cur <= s.end && ((m & (EPOCH - 1)) + w < EPOCH) {
                let mut cur = s.cur as usize;
                for k in 0..w {
                    let v = ((m + k) as u16).to_le_bytes();
                    out[cur] = v[0];
                    out[cur + 1] = v[1];
                    cur += 2;
                }
                q.slots[a].cur = next_cur;
            } else {
                q.push_slow(out, a, m, w);
            }
            m += w;
        }
    }
    (m, q.all_thin())
}

#[inline(never)]
fn prim_fused_traverse_gap_profile(
    records: &[u16],
    n: u32,
    p: u32,
    strips_raw: &mut Vec<u32>,
    dom_gaps: &mut Vec<u32>,
) -> (u32, [u32; 256], [u32; 256], u32, u8) {
    strips_raw.clear();
    dom_gaps.clear();
    let mut thin = [0u32; 256];
    let mut thick = [0u32; 256];
    let (mut i, mut m, mut pos, mut cur_gap) = (0usize, 0u32, 0u32, 0u32);
    let (mut mark, mut mark_byte) = (0u32, 0u8);
    let total = records.len();
    while i < total {
        let rec = records[i];
        let mut w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if p.wrapping_sub(pos) < w {
                mark = m + (p - pos);
                mark_byte = a as u8;
            }
            thin[a] += w;
            m += w;
            cur_gap += w;
            pos += w;
        } else {
            if w == 127 {
                let c_hi = rec & 0xFF00;
                while i < total && (records[i] & 0xFF00) == c_hi {
                    w += u32::from(records[i] & 0xFF);
                    i += 1;
                }
            }
            if p.wrapping_sub(pos) >= w {
                dom_gaps.push(cur_gap);
                cur_gap = 0;
                strips_raw.extend_from_slice(&[pos, thin[a], (w << 8) | a as u32]);
                thick[a] += 1;
            } else {
                let end = pos + w;
                if pos < p {
                    dom_gaps.push(cur_gap);
                    cur_gap = 0;
                    strips_raw.extend_from_slice(&[pos, thin[a], ((p - pos) << 8) | a as u32]);
                    thick[a] += 1;
                }
                mark = m;
                mark_byte = a as u8;
                thin[a] += 1;
                m += 1;
                cur_gap += 1;
                if p + 1 < end {
                    dom_gaps.push(cur_gap);
                    cur_gap = 0;
                    strips_raw.extend_from_slice(&[
                        p + 1,
                        thin[a],
                        ((end - p - 1) << 8) | a as u32,
                    ]);
                    thick[a] += 1;
                }
            }
            pos += w;
        }
    }
    dom_gaps.push(cur_gap);
    debug_assert_eq!(pos, n);
    (m, thin, thick, mark, mark_byte)
}

#[inline(never)]
fn prim_fused_traverse_gap_and_thin_runs(
    records: &[u16],
    n: u32,
    p: u32,
    strips_raw: &mut Vec<u32>,
    dom_gaps: &mut Vec<u32>,
    thin_runs: &mut Vec<u16>,
) -> (u32, [u32; 256], [u32; 256], u32, u8) {
    strips_raw.clear();
    dom_gaps.clear();
    thin_runs.clear();
    let mut thin = [0u32; 256];
    let mut thick = [0u32; 256];
    let (mut i, mut m, mut pos, mut cur_gap) = (0usize, 0u32, 0u32, 0u32);
    let (mut mark, mut mark_byte) = (0u32, 0u8);
    let total = records.len();
    while i < total {
        let rec = records[i];
        let mut w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if p.wrapping_sub(pos) < w {
                mark = m + (p - pos);
                mark_byte = a as u8;
            }
            thin_runs.push(rec);
            thin[a] += w;
            m += w;
            cur_gap += w;
            pos += w;
        } else {
            if w == 127 {
                let c_hi = rec & 0xFF00;
                while i < total && (records[i] & 0xFF00) == c_hi {
                    w += u32::from(records[i] & 0xFF);
                    i += 1;
                }
            }
            if p.wrapping_sub(pos) >= w {
                dom_gaps.push(cur_gap);
                cur_gap = 0;
                strips_raw.extend_from_slice(&[pos, thin[a], (w << 8) | a as u32]);
                thick[a] += 1;
            } else {
                let end = pos + w;
                if pos < p {
                    dom_gaps.push(cur_gap);
                    cur_gap = 0;
                    strips_raw.extend_from_slice(&[pos, thin[a], ((p - pos) << 8) | a as u32]);
                    thick[a] += 1;
                }
                mark = m;
                mark_byte = a as u8;
                thin_runs.push(((a as u16) << 8) | 1);
                thin[a] += 1;
                m += 1;
                cur_gap += 1;
                if p + 1 < end {
                    dom_gaps.push(cur_gap);
                    cur_gap = 0;
                    strips_raw.extend_from_slice(&[
                        p + 1,
                        thin[a],
                        ((end - p - 1) << 8) | a as u32,
                    ]);
                    thick[a] += 1;
                }
            }
            pos += w;
        }
    }
    dom_gaps.push(cur_gap);
    debug_assert_eq!(pos, n);
    (m, thin, thick, mark, mark_byte)
}

#[inline(never)]
fn prim_fused_traverse_gap_and_outq(
    records: &[u16],
    p: u32,
    out: &mut [u8],
    q: &mut OutQ,
    strips_raw: &mut Vec<u32>,
    dom_gaps: &mut Vec<u32>,
    thick: &mut [u32; 256],
) -> (u32, u32, u8, [u32; 256]) {
    q.reset(out.len());
    strips_raw.clear();
    dom_gaps.clear();
    *thick = [0; 256];
    let (mut i, mut m, mut pos, mut cur_gap) = (0usize, 0u32, 0u32, 0u32);
    let (mut mark, mut mark_byte) = (0u32, 0u8);
    let total = records.len();
    while i < total {
        let rec = records[i];
        let mut w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        i += 1;
        if w <= LIMIT {
            if p.wrapping_sub(pos) < w {
                mark = m + (p - pos);
                mark_byte = a as u8;
            }
            let s = q.slots[a];
            let next_cur = s.cur + (w << 1);
            if next_cur <= s.end && ((m & (EPOCH - 1)) + w < EPOCH) {
                let mut cur = s.cur as usize;
                for k in 0..w {
                    let v = ((m + k) as u16).to_le_bytes();
                    out[cur] = v[0];
                    out[cur + 1] = v[1];
                    cur += 2;
                }
                q.slots[a].cur = next_cur;
            } else {
                q.push_slow(out, a, m, w);
            }
            m += w;
            cur_gap += w;
            pos += w;
        } else {
            if w == 127 {
                let c_hi = rec & 0xFF00;
                while i < total && (records[i] & 0xFF00) == c_hi {
                    w += u32::from(records[i] & 0xFF);
                    i += 1;
                }
            }
            let thin_a = q.thin_of(a);
            if p.wrapping_sub(pos) >= w {
                dom_gaps.push(cur_gap);
                cur_gap = 0;
                strips_raw.extend_from_slice(&[pos, thin_a, (w << 8) | a as u32]);
                thick[a] += 1;
            } else {
                let end = pos + w;
                if pos < p {
                    dom_gaps.push(cur_gap);
                    cur_gap = 0;
                    strips_raw.extend_from_slice(&[pos, thin_a, ((p - pos) << 8) | a as u32]);
                    thick[a] += 1;
                }
                mark = m;
                mark_byte = a as u8;
                q.push_slow(out, a, m, 1);
                m += 1;
                cur_gap += 1;
                if p + 1 < end {
                    let thin_a2 = q.thin_of(a);
                    dom_gaps.push(cur_gap);
                    cur_gap = 0;
                    strips_raw.extend_from_slice(&[
                        p + 1,
                        thin_a2,
                        ((end - p - 1) << 8) | a as u32,
                    ]);
                    thick[a] += 1;
                }
            }
            pos += w;
        }
    }
    dom_gaps.push(cur_gap);
    (m, mark, mark_byte, q.all_thin())
}

#[inline(never)]
fn prim_build_lf_counting_sort(l: &[u8], lf: &mut [u32]) -> u64 {
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut cur = starts(counts);
    for (i, &b) in l.iter().enumerate() {
        let a = usize::from(b);
        lf[i] = cur[a];
        cur[a] += 1;
    }
    lf.len() as u64
}

#[inline(never)]
fn prim_seq_read_l1l2(data: &[u16]) -> u64 {
    let mut acc = 0u64;
    for &v in data {
        acc = acc.wrapping_add(u64::from(v));
    }
    acc
}

// ---------- Census mode ----------

fn run_census(blocks: &[OpenBlock], out_tsv: &Path, out_json: &Path, sample_out: Option<&Path>) {
    let mut tsv = BufWriter::new(File::create(out_tsv).expect("create census tsv"));
    writeln!(
        tsv,
        "block\tn\tcap127_recs\tmaximal_runs\tthin_runs\tthin_w1\tthin_w2\tthin_w3_8\tthin_w9_16\tm\tstrips\tdom_gaps_nz\timg_gaps_nz\tinit_nodes\tsteps\tbot_wins\ttop_wins\tequal\tself_close\tbands\tbands_long\tmax_strips_per_byte"
    )
    .unwrap();

    let mut tot_n = 0u64;
    let mut tot_cap = 0u64;
    let mut tot_max_runs = 0u64;
    let mut tot_thin_runs = 0u64;
    let mut tot_thin_w = [0u64; 17];
    let mut tot_m = 0u64;
    let mut tot_strips = 0u64;
    let mut tot_dom_nz = 0u64;
    let mut tot_img_nz = 0u64;
    let mut tot_init_nodes = 0u64;
    let mut tot_steps = 0u64;
    let mut tot_bw = 0u64;
    let mut tot_tw = 0u64;
    let mut tot_eq = 0u64;
    let mut tot_sc = 0u64;
    let mut tot_bands = 0u64;
    let mut tot_bands_long = 0u64;
    let mut max_strips_per_byte_global = 0u32;

    let mut out_buf = Vec::new();
    let mut strips_raw = Vec::new();
    let mut image = Vec::new();
    let mut arena = Vec::new();
    let mut dom_gaps = Vec::new();
    let mut img_gaps = Vec::new();
    let mut q = OutQ::new(1024 * 1024);

    let mut block_stats: Vec<(usize, u32, u32, u32)> = Vec::new();

    for b in blocks {
        let mut thin_runs = 0u64;
        let mut bw = [0u64; 17];
        let mut pos = 0u32;
        for &(c, w) in &b.runs {
            let _ = c;
            if w <= LIMIT {
                thin_runs += 1;
                bw[w as usize] += 1;
            } else if b.p.wrapping_sub(pos) < w {
                // primary splits thick run into retained 1-row piece
                thin_runs += 1;
                bw[1] += 1;
            }
            pos += w;
        }
        assert_eq!(pos, b.n);

        out_buf.resize(b.n as usize + INLINE, 0);
        let mut thick = [0u32; 256];
        let mut thick_rows = [0u32; 256];
        let (ns, m, _mark, _mb, thin) = pass1_slot8_scalar(
            &b.records,
            b.p,
            &mut out_buf,
            &mut q,
            &mut strips_raw,
            &mut thick,
            &mut thick_rows,
        );
        assert_eq!(m, b.expected_m, "block {} m mismatch", b.id);
        assert_eq!(ns as u32, b.expected_strips, "block {} strips mismatch", b.id);
        let max_spb = *thick.iter().max().unwrap();
        max_strips_per_byte_global = max_strips_per_byte_global.max(max_spb);

        image.resize(2 * ns, 0);
        arena.resize(4 * (3 * ns + 3), 0);
        let (nodes, _widest) =
            rank_nodes_from_edges(ns, b.n, m, &thin, &thick, &strips_raw, &mut image, &mut arena);
        let init_nodes = nodes - 1;
        assert_eq!(init_nodes, b.expected_init_nodes, "block {} init_nodes mismatch", b.id);

        prim_seg_scan_dom_gaps(b.n, &strips_raw, &mut dom_gaps);
        prim_seg_scan_img_gaps_rank(m, &image[..2 * ns], &mut img_gaps);
        let dom_nz = dom_gaps.iter().filter(|&&g| g > 0).count() as u64;
        let img_nz = img_gaps.iter().filter(|&&g| g > 0).count() as u64;
        assert_eq!(dom_nz + img_nz + ns as u64, init_nodes as u64);

        let tw3_8: u64 = bw[3..=8].iter().sum();
        let tw9_16: u64 = bw[9..=16].iter().sum();
        writeln!(
            tsv,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.id,
            b.n,
            b.records.len(),
            b.runs.len(),
            thin_runs,
            bw[1],
            bw[2],
            tw3_8,
            tw9_16,
            m,
            ns,
            dom_nz,
            img_nz,
            init_nodes,
            b.expected_steps,
            b.expected_bot_wins,
            b.expected_top_wins,
            b.expected_equal,
            b.expected_self_close,
            b.expected_bands,
            b.expected_bands_long,
            max_spb
        )
        .unwrap();

        tot_n += b.n as u64;
        tot_cap += b.records.len() as u64;
        tot_max_runs += b.runs.len() as u64;
        tot_thin_runs += thin_runs;
        for w in 1..=16 {
            tot_thin_w[w] += bw[w];
        }
        tot_m += m as u64;
        tot_strips += ns as u64;
        tot_dom_nz += dom_nz;
        tot_img_nz += img_nz;
        tot_init_nodes += init_nodes as u64;
        tot_steps += b.expected_steps as u64;
        tot_bw += b.expected_bot_wins as u64;
        tot_tw += b.expected_top_wins as u64;
        tot_eq += b.expected_equal as u64;
        tot_sc += b.expected_self_close as u64;
        tot_bands += b.expected_bands as u64;
        tot_bands_long += b.expected_bands_long as u64;
        block_stats.push((b.id, m, ns as u32, b.runs.len() as u32));
    }
    tsv.flush().unwrap();

    // Exact reconciliation assertions against i9-prices.json["counts_x1"]
    assert_eq!(tot_n, 209_697_662);
    assert_eq!(tot_cap, 16_320_934);
    assert_eq!(tot_m, 26_567_581);
    assert_eq!(tot_strips, 755_021);
    assert_eq!(tot_init_nodes, 1_802_974);
    assert_eq!(tot_steps, 2_668_970);
    assert_eq!(tot_bands, 827_858);

    let json = format!(
        "{{\n\
  \"blocks_open\": 233,\n\
  \"n\": {tot_n},\n\
  \"cap127_recs\": {tot_cap},\n\
  \"maximal_runs\": {tot_max_runs},\n\
  \"w127_continuations\": {},\n\
  \"thin_runs\": {tot_thin_runs},\n\
  \"thin_w1\": {},\n\
  \"thin_w2\": {},\n\
  \"thin_w3_8\": {},\n\
  \"thin_w9_16\": {},\n\
  \"m\": {tot_m},\n\
  \"strips\": {tot_strips},\n\
  \"dom_gaps_nz\": {tot_dom_nz},\n\
  \"img_gaps_nz\": {tot_img_nz},\n\
  \"dom_gap_slots\": {},\n\
  \"img_gap_slots\": {},\n\
  \"init_nodes\": {tot_init_nodes},\n\
  \"steps\": {tot_steps},\n\
  \"bot_wins\": {tot_bw},\n\
  \"top_wins\": {tot_tw},\n\
  \"equal\": {tot_eq},\n\
  \"self_close\": {tot_sc},\n\
  \"bands\": {tot_bands},\n\
  \"bands_long\": {tot_bands_long},\n\
  \"max_strips_per_byte\": {max_strips_per_byte_global}\n\
}}\n",
        tot_cap - tot_max_runs,
        tot_thin_w[1],
        tot_thin_w[2],
        tot_thin_w[3..=8].iter().sum::<u64>(),
        tot_thin_w[9..=16].iter().sum::<u64>(),
        tot_strips + 233,
        tot_strips + 233,
    );
    std::fs::write(out_json, json).expect("write census json");
    eprintln!(
        "CENSUS OK (0 residual vs block-costs.tsv): n={tot_n} cap={tot_cap} max_runs={tot_max_runs} thin_runs={tot_thin_runs} m={tot_m} strips={tot_strips} dom_nz={tot_dom_nz} img_nz={tot_img_nz} init_nodes={tot_init_nodes} steps={tot_steps} bands={tot_bands}"
    );

    if let Some(spath) = sample_out {
        // Export 20 stratified Open blocks sorted by m (compact binary-friendly JSON of runs)
        let mut order: Vec<usize> = (0..blocks.len()).collect();
        order.sort_by_key(|&i| blocks[i].expected_m);
        let mut chosen = Vec::new();
        for k in 0..20 {
            let idx = (k * (order.len() - 1)) / 19;
            chosen.push(order[idx]);
        }
        let mut sf = BufWriter::new(File::create(spath).expect("create sample file"));
        write!(sf, "[").unwrap();
        for (si, &bi) in chosen.iter().enumerate() {
            let b = &blocks[bi];
            if si > 0 {
                write!(sf, ",").unwrap();
            }
            write!(
                sf,
                "{{\"id\":{},\"n\":{},\"p\":{},\"m\":{},\"strips\":{},\"runs\":[",
                b.id, b.n, b.p, b.expected_m, b.expected_strips
            )
            .unwrap();
            for (ri, &(c, w)) in b.runs.iter().enumerate() {
                if ri > 0 {
                    write!(sf, ",").unwrap();
                }
                write!(sf, "[{c},{w}]").unwrap();
            }
            write!(sf, "]}}").unwrap();
        }
        write!(sf, "]").unwrap();
        sf.flush().unwrap();
        eprintln!("Wrote 20 stratified real Open blocks to {}", spath.display());
    }
}

// ---------- Benchmark mode ----------

fn median(xs: &mut [f64]) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn bench_mode(blocks: &[OpenBlock], out_json: &Path, rounds: usize) {
    let max_n = blocks.iter().map(|b| b.n as usize).max().unwrap();
    let max_ns = blocks.iter().map(|b| b.expected_strips as usize).max().unwrap();
    let max_m = blocks.iter().map(|b| b.expected_m as usize).max().unwrap();
    let max_most = 3 * max_ns + 3;

    // Pre-allocated shared scratch buffers (matching worker recycling)
    let mut out = vec![0u8; max_n + INLINE];
    let mut q = OutQ::new(max_n + INLINE);
    let mut strips_raw = Vec::with_capacity(3 * max_ns);
    let mut strips_abs = Vec::with_capacity(3 * max_ns);
    let mut image = vec![0u32; 2 * max_ns];
    let mut image_order = vec![0u32; max_ns];
    let mut arena_ref = vec![0u32; 4 * max_most];
    let mut arena_cand = vec![0u32; 4 * max_most];
    let mut compact = Vec::with_capacity(2 * max_ns);
    let mut buckets = BucketState::new();
    let mut dom_gaps = Vec::with_capacity(max_ns + 1);
    let mut img_gaps = Vec::with_capacity(max_ns + 1);
    let mut l_buf = Vec::with_capacity(max_n);
    let mut runs_buf = Vec::with_capacity(200_000);
    let mut pieces = Vec::with_capacity(200_000);
    let mut thin_runs_buf = Vec::with_capacity(200_000);
    let mut thin_u16_buf = Vec::with_capacity(200_000);
    let mut flatq = vec![0u16; max_m];
    let mut lf = vec![0u32; max_n];

    // Exactness check across ALL 233 Open blocks before ANY timing!
    let mut total_bytes_thin_q = 0u64;
    let mut total_pieces = 0u64;
    let mut total_thin_runs = 0u64;
    let mut total_strips = 0u64;
    let mut total_n = 0u64;
    let mut total_cap = 0u64;
    let mut total_m = 0u64;
    let mut total_rec_bytes = 0u64;

    for b in blocks {
        let out_slice = &mut out[..b.n as usize + INLINE];
        let mut thick_r = [0u32; 256];
        let mut thick_rows_r = [0u32; 256];
        let (ns_r, m_r, mark_r, mb_r, thin_r) = pass1_slot8_scalar(
            &b.records, b.p, out_slice, &mut q, &mut strips_raw, &mut thick_r, &mut thick_rows_r,
        );
        let q_hash_r = q.checksum_thin_queues(out_slice);
        total_bytes_thin_q += q.total_bytes_written() as u64;
        let (nodes_r, widest_r) = rank_nodes_from_edges(
            ns_r, b.n, m_r, &thin_r, &thick_r, &strips_raw, &mut image, &mut arena_ref,
        );
        let ref_arena = &arena_ref[..4 * nodes_r as usize];

        // Check AVX2 Pass 1 anchor matches scalar exactly
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("avx2") {
            let mut sr2 = Vec::with_capacity(3 * ns_r);
            let mut th2 = [0u32; 256];
            let mut tr2 = [0u32; 256];
            let (ns2, m2, mk2, mb2, tn2) = pass1_slot8_avx2(
                &b.records, b.p, out_slice, &mut q, &mut sr2, &mut th2, &mut tr2,
            );
            assert_eq!((ns2, m2, mk2, mb2, tn2), (ns_r, m_r, mark_r, mb_r, thin_r), "avx2 p1 block {}", b.id);
            assert_eq!(sr2, strips_raw, "avx2 strips block {}", b.id);
            assert_eq!(q.checksum_thin_queues(out_slice), q_hash_r, "avx2 outq block {}", b.id);

            // Check fused_dom_compact_and_outq_avx2 + close_arena_from_compact
            let (ns_c, m_c, de_c, pv_c, tl_c, wd_c, mk_c, mb_c, tn_c, th_c) =
                fused_dom_compact_and_outq_avx2(&b.records, b.n, b.p, out_slice, &mut q, &mut arena_cand, &mut compact);
            assert_eq!((ns_c, m_c, mk_c, mb_c, tn_c, th_c), (ns_r, m_r, mark_r, mb_r, thin_r, thick_r));
            assert_eq!(q.checksum_thin_queues(out_slice), q_hash_r, "compact outq block {}", b.id);
            let (nodes_c, widest_c) = close_arena_from_compact(
                ns_c, m_c, de_c, pv_c, tl_c, wd_c, &tn_c, &th_c, &compact, &mut image, &mut arena_cand,
            );
            assert_eq!((nodes_c, widest_c), (nodes_r, widest_r), "compact nodes block {}", b.id);
            assert_eq!(&arena_cand[..4 * nodes_c as usize], ref_arena, "compact arena EXACT mismatch block {}", b.id);

            // Check fused_dom_buckets_and_outq_avx2 + close_arena_from_buckets
            let (ns_b, m_b, de_b, pv_b, tl_b, wd_b, mk_b, mb_b, tn_b) =
                fused_dom_buckets_and_outq_avx2(&b.records, b.n, b.p, out_slice, &mut q, &mut arena_cand, &mut buckets);
            assert_eq!((ns_b, m_b, mk_b, mb_b, tn_b), (ns_r, m_r, mark_r, mb_r, thin_r));
            assert_eq!(q.checksum_thin_queues(out_slice), q_hash_r, "buckets outq block {}", b.id);
            let (nodes_b, widest_b) = close_arena_from_buckets(
                m_b, de_b, pv_b, tl_b, wd_b, &tn_b, &buckets, &mut arena_cand,
            );
            assert_eq!((nodes_b, widest_b), (nodes_r, widest_r), "buckets nodes block {}", b.id);
            assert_eq!(&arena_cand[..4 * nodes_b as usize], ref_arena, "buckets arena EXACT mismatch block {}", b.id);
        }

        // Verify classic 3-pass builds identical node count & widest
        strips_abs.clear();
        strips_abs.extend_from_slice(&strips_raw);
        let (nodes_cl, widest_cl) = classic_3pass_arena(
            ns_r, b.n, &thin_r, &thick_r, &thick_rows_r, &mut strips_abs, &mut image_order, &mut arena_cand,
        );
        assert_eq!((nodes_cl, widest_cl), (nodes_r, widest_r), "classic nodes block {}", b.id);

        // Verify fused_traverse_gap_profile and gap_and_thin_runs
        prim_seg_scan_dom_gaps(b.n, &strips_raw, &mut dom_gaps);
        let mut sr_g = Vec::with_capacity(3 * ns_r);
        let mut dg_g = Vec::with_capacity(ns_r + 1);
        let (m_g, tn_g, th_g, mk_g, mb_g) = prim_fused_traverse_gap_profile(&b.records, b.n, b.p, &mut sr_g, &mut dg_g);
        assert_eq!((m_g, tn_g, th_g, mk_g, mb_g), (m_r, thin_r, thick_r, mark_r, mb_r));
        assert_eq!(sr_g, strips_raw);
        assert_eq!(dg_g, dom_gaps);

        let (m_gt, tn_gt, th_gt, mk_gt, mb_gt) =
            prim_fused_traverse_gap_and_thin_runs(&b.records, b.n, b.p, &mut sr_g, &mut dg_g, &mut thin_u16_buf);
        assert_eq!((m_gt, tn_gt, th_gt, mk_gt, mb_gt), (m_r, thin_r, thick_r, mark_r, mb_r));
        assert_eq!(dg_g, dom_gaps);
        assert_eq!(thin_u16_buf.iter().map(|&r| u32::from(r & 0xff)).sum::<u32>(), m_r);

        // Verify fused_traverse_gap_and_outq
        let mut th_go = [0u32; 256];
        let (m_go, mk_go, mb_go, tn_go) =
            prim_fused_traverse_gap_and_outq(&b.records, b.p, out_slice, &mut q, &mut sr_g, &mut dg_g, &mut th_go);
        assert_eq!((m_go, mk_go, mb_go, tn_go, th_go), (m_r, mark_r, mb_r, thin_r, thick_r));
        assert_eq!(dg_g, dom_gaps);
        assert_eq!(q.checksum_thin_queues(out_slice), q_hash_r);

        // Verify unfused pieces chain counts
        prim_split_primary(&b.runs, b.p, &mut pieces);
        prim_filter_thin_runs(&pieces, &mut thin_runs_buf);
        total_pieces += pieces.len() as u64;
        total_thin_runs += thin_runs_buf.len() as u64;
        total_strips += ns_r as u64;
        total_n += b.n as u64;
        total_cap += b.records.len() as u64;
        total_m += m_r as u64;
        total_rec_bytes += b.records.len() as u64 * 2;
    }
    eprintln!("EXACTNESS OK across 233/233 Open blocks (including bit-identical arena equality for both new fused candidates)!");

    // Precompute per-block intermediate arrays so isolated bulk ops measure only their own pass
    let all_pieces: Vec<Vec<(u32, u8, u32, bool)>> = blocks
        .iter()
        .map(|b| {
            let mut v = Vec::new();
            prim_split_primary(&b.runs, b.p, &mut v);
            v
        })
        .collect();
    let all_thin_runs: Vec<Vec<(u8, u32)>> = all_pieces
        .iter()
        .map(|ps| {
            let mut v = Vec::new();
            prim_filter_thin_runs(ps, &mut v);
            v
        })
        .collect();
    let all_strips_raw: Vec<(Vec<u32>, [u32; 256], [u32; 256], [u32; 256], u32)> = blocks
        .iter()
        .map(|b| {
            let out_slice = &mut out[..b.n as usize + INLINE];
            let mut sr = Vec::new();
            let mut th = [0u32; 256];
            let mut thr = [0u32; 256];
            let (_ns, m, _mk, _mb, tn) = pass1_slot8_scalar(&b.records, b.p, out_slice, &mut q, &mut sr, &mut th, &mut thr);
            (sr, tn, th, thr, m)
        })
        .collect();
    let all_strips_abs_and_order: Vec<(Vec<u32>, Vec<u32>)> = all_strips_raw
        .iter()
        .map(|(sr, tn, th, thr, _m)| {
            let ns = sr.len() / 3;
            let mut sa = sr.clone();
            let mut io = vec![0u32; ns];
            let all = std::array::from_fn(|c| tn[c] + thr[c]);
            let first = starts(all);
            let mut write = starts(*th);
            let mut thick_seen = [0u32; 256];
            for i in 0..ns {
                let c = (sa[3 * i + 2] & 255) as usize;
                let w = sa[3 * i + 2] >> 8;
                sa[3 * i + 1] += first[c] + thick_seen[c];
                thick_seen[c] += w;
                io[write[c] as usize] = i as u32;
                write[c] += 1;
            }
            (sa, io)
        })
        .collect();
    let all_images: Vec<Vec<u32>> = all_strips_raw
        .iter()
        .map(|(sr, tn, th, _thr, _m)| {
            let ns = sr.len() / 3;
            let mut img = vec![0u32; 2 * ns];
            prim_counting_sort_strips_rank(tn, th, sr, &mut img);
            img
        })
        .collect();
    let all_dom_states: Vec<(Vec<u32>, u32, u32, u32, u32, u32, [u32; 256], [u32; 256])> = blocks
        .iter()
        .map(|b| {
            let out_slice = &mut out[..b.n as usize + INLINE];
            let mut c = Vec::new();
            let mut a = vec![0u32; 4 * (3 * b.expected_strips as usize + 3)];
            let (ns, m, de, pv, tl, wd, _mk, _mb, tn, th) =
                fused_dom_compact_and_outq_avx2(&b.records, b.n, b.p, out_slice, &mut q, &mut a, &mut c);
            let _ = ns;
            (c, m, de, pv, tl, wd, tn, th)
        })
        .collect();
    let all_bucket_states: Vec<(BucketState, u32, u32, u32, u32, u32, [u32; 256])> = blocks
        .iter()
        .map(|b| {
            let out_slice = &mut out[..b.n as usize + INLINE];
            let mut bs = BucketState::new();
            let mut a = vec![0u32; 4 * (3 * b.expected_strips as usize + 3)];
            let (_ns, m, de, pv, tl, wd, _mk, _mb, tn) =
                fused_dom_buckets_and_outq_avx2(&b.records, b.n, b.p, out_slice, &mut q, &mut a, &mut bs);
            (bs, m, de, pv, tl, wd, tn)
        })
        .collect();

    // Pre-decode L for a stratified 16-block subset for very slow byte-level ops (rle_decode/encode/lf)
    let mut order_n: Vec<usize> = (0..blocks.len()).collect();
    order_n.sort_by_key(|&i| blocks[i].n);
    let sample_byte_blocks: Vec<usize> = (0..16).map(|k| (k * (order_n.len() - 1)) / 15).map(|x| order_n[x]).collect();
    let sample_l_vecs: Vec<Vec<u8>> = sample_byte_blocks
        .iter()
        .map(|&bi| {
            let mut v = Vec::with_capacity(blocks[bi].n as usize);
            prim_rle_decode(&blocks[bi].runs, &mut v);
            v
        })
        .collect();
    let sample_total_n: u64 = sample_byte_blocks.iter().map(|&bi| blocks[bi].n as u64).sum();

    let mut samples: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let prim_names: Vec<&str> = vec![
        "anchor_seq_read_recs",
        "anchor_pass1_slot8_scalar",
        "anchor_pass1_slot8_avx2",
        "anchor_rank_nodes",
        "anchor_classic_3pass",
        "prim_rle_decode_16",
        "prim_rle_encode_16",
        "prim_build_lf_16",
        "prim_split_primary",
        "prim_hist_256",
        "prim_prefix_sum_256",
        "prim_filter_thin_runs",
        "prim_filter_strips",
        "prim_seg_scan_dom_gaps",
        "prim_counting_sort_strips_rank",
        "prim_seg_scan_img_gaps_rank",
        "prim_gather_img_gaps_abs",
        "prim_scatter_flatq",
        "prim_scatter_outq_only",
        "prim_fused_traverse_gap_profile",
        "prim_fused_traverse_gap_and_thin_runs",
        "prim_fused_traverse_gap_and_outq",
        "prim_fused_dom_compact_and_outq_avx2",
        "prim_close_arena_from_compact",
        "prim_fused_dom_buckets_and_outq_avx2",
        "prim_close_arena_from_buckets",
    ];
    for &name in &prim_names {
        samples.insert(name.to_string(), Vec::with_capacity(rounds));
    }

    let mut sink = 0u64;
    let total_rounds = rounds + 2; // 2 warmup
    for r in 0..total_rounds {
        let rev = r % 2 == 1;
        let names: Vec<&str> = if rev {
            prim_names.iter().copied().rev().collect()
        } else {
            prim_names.clone()
        };
        for name in names {
            let t0 = Instant::now();
            match name {
                "anchor_seq_read_recs" => {
                    for b in blocks {
                        sink = sink.wrapping_add(prim_seq_read_l1l2(&b.records));
                    }
                }
                "anchor_pass1_slot8_scalar" => {
                    for b in blocks {
                        let mut th = [0u32; 256];
                        let mut thr = [0u32; 256];
                        let (ns, m, mk, _, _) = pass1_slot8_scalar(
                            &b.records, b.p, &mut out[..b.n as usize + INLINE], &mut q, &mut strips_raw, &mut th, &mut thr,
                        );
                        sink = sink.wrapping_add(ns as u64 ^ m as u64 ^ mk as u64);
                    }
                }
                "anchor_pass1_slot8_avx2" => {
                    for b in blocks {
                        let mut th = [0u32; 256];
                        let mut thr = [0u32; 256];
                        let (ns, m, mk, _, _) = pass1_slot8_avx2(
                            &b.records, b.p, &mut out[..b.n as usize + INLINE], &mut q, &mut strips_raw, &mut th, &mut thr,
                        );
                        sink = sink.wrapping_add(ns as u64 ^ m as u64 ^ mk as u64);
                    }
                }
                "anchor_rank_nodes" => {
                    for (bi, b) in blocks.iter().enumerate() {
                        let (sr, tn, th, _thr, m) = &all_strips_raw[bi];
                        let ns = sr.len() / 3;
                        let (nd, wd) = rank_nodes_from_edges(ns, b.n, *m, tn, th, sr, &mut image, &mut arena_cand);
                        sink = sink.wrapping_add(nd as u64 ^ wd as u64);
                    }
                }
                "anchor_classic_3pass" => {
                    for (bi, b) in blocks.iter().enumerate() {
                        let (sr, tn, th, thr, _m) = &all_strips_raw[bi];
                        let ns = sr.len() / 3;
                        strips_abs.clear();
                        strips_abs.extend_from_slice(sr);
                        let (nd, wd) = classic_3pass_arena(
                            ns, b.n, tn, th, thr, &mut strips_abs, &mut image_order, &mut arena_cand,
                        );
                        sink = sink.wrapping_add(nd as u64 ^ wd as u64);
                    }
                }
                "prim_rle_decode_16" => {
                    for &bi in &sample_byte_blocks {
                        prim_rle_decode(&blocks[bi].runs, &mut l_buf);
                        sink = sink.wrapping_add(l_buf.len() as u64);
                    }
                }
                "prim_rle_encode_16" => {
                    for lv in &sample_l_vecs {
                        prim_rle_encode(lv, &mut runs_buf);
                        sink = sink.wrapping_add(runs_buf.len() as u64);
                    }
                }
                "prim_build_lf_16" => {
                    for lv in &sample_l_vecs {
                        sink = sink.wrapping_add(prim_build_lf_counting_sort(lv, &mut lf[..lv.len()]));
                    }
                }
                "prim_split_primary" => {
                    for b in blocks {
                        prim_split_primary(&b.runs, b.p, &mut pieces);
                        sink = sink.wrapping_add(pieces.len() as u64);
                    }
                }
                "prim_hist_256" => {
                    for ps in &all_pieces {
                        let (tn, th, thr) = prim_hist_256(ps);
                        sink = sink.wrapping_add(tn[0] as u64 ^ th[0] as u64 ^ thr[0] as u64);
                    }
                }
                "prim_prefix_sum_256" => {
                    for (_, tn, _, _, _) in &all_strips_raw {
                        let p = prim_prefix_sum_256(*tn);
                        sink = sink.wrapping_add(p[255] as u64);
                    }
                }
                "prim_filter_thin_runs" => {
                    for ps in &all_pieces {
                        prim_filter_thin_runs(ps, &mut thin_runs_buf);
                        sink = sink.wrapping_add(thin_runs_buf.len() as u64);
                    }
                }
                "prim_filter_strips" => {
                    for ps in &all_pieces {
                        prim_filter_strips(ps, &mut strips_raw);
                        sink = sink.wrapping_add(strips_raw.len() as u64);
                    }
                }
                "prim_seg_scan_dom_gaps" => {
                    for (bi, b) in blocks.iter().enumerate() {
                        let (sr, _, _, _, _) = &all_strips_raw[bi];
                        prim_seg_scan_dom_gaps(b.n, sr, &mut dom_gaps);
                        sink = sink.wrapping_add(dom_gaps.len() as u64);
                    }
                }
                "prim_counting_sort_strips_rank" => {
                    for (sr, tn, th, _, _) in &all_strips_raw {
                        let ns = sr.len() / 3;
                        prim_counting_sort_strips_rank(tn, th, sr, &mut image[..2 * ns]);
                        sink = sink.wrapping_add(image[0] as u64);
                    }
                }
                "prim_seg_scan_img_gaps_rank" => {
                    for (bi, img) in all_images.iter().enumerate() {
                        let m = all_strips_raw[bi].4;
                        prim_seg_scan_img_gaps_rank(m, img, &mut img_gaps);
                        sink = sink.wrapping_add(img_gaps.len() as u64);
                    }
                }
                "prim_gather_img_gaps_abs" => {
                    for (bi, b) in blocks.iter().enumerate() {
                        let (sa, io) = &all_strips_abs_and_order[bi];
                        prim_gather_img_gaps_abs(b.n, sa, io, &mut img_gaps);
                        sink = sink.wrapping_add(img_gaps.len() as u64);
                    }
                }
                "prim_scatter_flatq" => {
                    for (bi, tr) in all_thin_runs.iter().enumerate() {
                        let tn = &all_strips_raw[bi].1;
                        let m = all_strips_raw[bi].4;
                        let got = prim_scatter_flatq(tr, tn, &mut flatq[..m as usize]);
                        sink = sink.wrapping_add(got as u64);
                    }
                }
                "prim_scatter_outq_only" => {
                    for (bi, ps) in all_pieces.iter().enumerate() {
                        let n = blocks[bi].n as usize;
                        let (m, tn) = prim_scatter_outq_only(ps, &mut out[..n + INLINE], &mut q);
                        sink = sink.wrapping_add(m as u64 ^ tn[0] as u64);
                    }
                }
                "prim_fused_traverse_gap_profile" => {
                    for b in blocks {
                        let (m, tn, th, mk, _) =
                            prim_fused_traverse_gap_profile(&b.records, b.n, b.p, &mut strips_raw, &mut dom_gaps);
                        sink = sink.wrapping_add(m as u64 ^ tn[0] as u64 ^ th[0] as u64 ^ mk as u64);
                    }
                }
                "prim_fused_traverse_gap_and_thin_runs" => {
                    for b in blocks {
                        let (m, tn, th, mk, _) = prim_fused_traverse_gap_and_thin_runs(
                            &b.records, b.n, b.p, &mut strips_raw, &mut dom_gaps, &mut thin_u16_buf,
                        );
                        sink = sink.wrapping_add(m as u64 ^ tn[0] as u64 ^ th[0] as u64 ^ mk as u64);
                    }
                }
                "prim_fused_traverse_gap_and_outq" => {
                    for b in blocks {
                        let mut th = [0u32; 256];
                        let (m, mk, _, tn) = prim_fused_traverse_gap_and_outq(
                            &b.records, b.p, &mut out[..b.n as usize + INLINE], &mut q, &mut strips_raw, &mut dom_gaps, &mut th,
                        );
                        sink = sink.wrapping_add(m as u64 ^ mk as u64 ^ tn[0] as u64);
                    }
                }
                "prim_fused_dom_compact_and_outq_avx2" => {
                    for b in blocks {
                        let (ns, m, de, _pv, _tl, _wd, mk, _, _, _) = fused_dom_compact_and_outq_avx2(
                            &b.records, b.n, b.p, &mut out[..b.n as usize + INLINE], &mut q, &mut arena_cand, &mut compact,
                        );
                        sink = sink.wrapping_add(ns as u64 ^ m as u64 ^ de as u64 ^ mk as u64);
                    }
                }
                "prim_close_arena_from_compact" => {
                    for (c, m, de, pv, tl, wd, tn, th) in &all_dom_states {
                        let ns = c.len() / 2;
                        let (nd, wd2) = close_arena_from_compact(
                            ns, *m, *de, *pv, *tl, *wd, tn, th, c, &mut image, &mut arena_cand,
                        );
                        sink = sink.wrapping_add(nd as u64 ^ wd2 as u64);
                    }
                }
                "prim_fused_dom_buckets_and_outq_avx2" => {
                    for b in blocks {
                        let (ns, m, de, _pv, _tl, _wd, mk, _, _) = fused_dom_buckets_and_outq_avx2(
                            &b.records, b.n, b.p, &mut out[..b.n as usize + INLINE], &mut q, &mut arena_cand, &mut buckets,
                        );
                        sink = sink.wrapping_add(ns as u64 ^ m as u64 ^ de as u64 ^ mk as u64);
                    }
                }
                "prim_close_arena_from_buckets" => {
                    for (bs, m, de, pv, tl, wd, tn) in &all_bucket_states {
                        let (nd, wd2) = close_arena_from_buckets(*m, *de, *pv, *tl, *wd, tn, bs, &mut arena_cand);
                        sink = sink.wrapping_add(nd as u64 ^ wd2 as u64);
                    }
                }
                _ => unreachable!(),
            }
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            if r >= 2 {
                samples.get_mut(name).unwrap().push(ms);
            }
        }
    }

    std::hint::black_box(sink);

    let mut json = String::new();
    json.push_str("{\n");
    json.push_str(&format!("  \"rounds\": {rounds},\n"));
    json.push_str(&format!("  \"totals_x1\": {{\n"));
    json.push_str(&format!("    \"n\": {total_n},\n"));
    json.push_str(&format!("    \"cap127_recs\": {total_cap},\n"));
    json.push_str(&format!("    \"rec_bytes\": {total_rec_bytes},\n"));
    json.push_str(&format!("    \"pieces\": {total_pieces},\n"));
    json.push_str(&format!("    \"thin_runs\": {total_thin_runs},\n"));
    json.push_str(&format!("    \"strips\": {total_strips},\n"));
    json.push_str(&format!("    \"m\": {total_m},\n"));
    json.push_str(&format!("    \"thin_queue_bytes\": {total_bytes_thin_q},\n"));
    json.push_str(&format!("    \"sample16_n\": {sample_total_n}\n"));
    json.push_str("  },\n  \"primitives\": {\n");
    for (pi, &name) in prim_names.iter().enumerate() {
        let mut xs = samples[name].clone();
        let med = median(&mut xs);
        let mn = xs[0];
        let mx = xs[xs.len() - 1];
        let comma = if pi + 1 < prim_names.len() { "," } else { "" };
        json.push_str(&format!(
            "    \"{name}\": {{\"med_ms_x1\": {med:.4}, \"min_ms_x1\": {mn:.4}, \"max_ms_x1\": {mx:.4}}}{comma}\n"
        ));
        eprintln!("{name:40}  med={med:8.3} ms  [{mn:7.3}, {mx:7.3}]");
    }
    json.push_str("  }\n}\n");
    std::fs::write(out_json, json).expect("write bench json");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("");
    let mut corpus = String::from("/tmp/mibz2-corpora/wikidata.bz2");
    let mut costs = String::from("research/cost-map/results/block-costs.tsv");
    let mut out_tsv = String::from("research/explorations/bulk-operation-synthesis/results/census-233.tsv");
    let mut out_json = String::from("research/explorations/bulk-operation-synthesis/results/census-233.json");
    let mut sample_out: Option<String> = None;
    let mut rounds = 11usize;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--corpus" => { corpus = args[i + 1].clone(); i += 2; }
            "--block-costs" => { costs = args[i + 1].clone(); i += 2; }
            "--out-tsv" => { out_tsv = args[i + 1].clone(); i += 2; }
            "--out-json" => { out_json = args[i + 1].clone(); i += 2; }
            "--sample-out" => { sample_out = Some(args[i + 1].clone()); i += 2; }
            "--rounds" => { rounds = args[i + 1].parse().unwrap(); i += 2; }
            other => panic!("unknown arg {other}"),
        }
    }

    let blocks = load_open_blocks(Path::new(&corpus), Path::new(&costs));
    match mode {
        "--census" => run_census(
            &blocks,
            Path::new(&out_tsv),
            Path::new(&out_json),
            sample_out.as_deref().map(Path::new),
        ),
        "--bench" => bench_mode(&blocks, Path::new(&out_json), rounds),
        _ => panic!("usage: bulk-op-bench-primitives <--census|--bench> [options]"),
    }
}
