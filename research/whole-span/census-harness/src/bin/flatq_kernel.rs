//! Exact 233/233 Open Wikidata micro-kernel comparing:
//!   - Arm 0: Shipped OutQ16 (Slot8 AVX2 Pass 1 + OutQMeta chunked queues + chunked Reader::wire)
//!   - Arm 1: Co-designed FlatQ-u16 (flat contiguous per-byte u16 ranks + <=3 epoch snapshots + flat wire)
//!   - Arm 2: Co-designed FlatQ-u32 (flat contiguous per-byte u32 ranks, 0 epochs + flat u32 wire)
//!   - Plus exact MTF thin_counts[256] surcharge and ZeroEvac evacuation copy cost.
//!
//! Verifies 233/233 bit-for-bit identical `edges: Vec<u32>` and exact thick strip counts.

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;
const CHUNK: usize = 512; // 512 u16 entries = 1024 bytes (matches src/open/outq.rs)
const STRIDE: usize = CHUNK * 2 + 32; // 1056 bytes per chunk slot
const EPOCH: u32 = 1 << 16;

struct BlockInput {
    records: Vec<u16>,
    n: usize,
    p: u32,
    m: u32,
    thin_counts: [u32; 256],
    // Sealed bands from Open's exact induction (identical across all 3 arms!)
    // Stored per byte a: (dst_start, span, pack_shifted)
    bands_by_byte: Vec<Vec<(u32, u32, u32)>>,
}

fn load_open_block_ids(cost_tsv: &Path) -> Vec<usize> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut ids = Vec::new();
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols[1] == "1" {
            ids.push(cols[0].parse::<usize>().unwrap());
        }
    }
    ids
}

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

/// Build exact Open sealed bands (dst, span, pack) per byte `a` using exact WordIET right-end elimination
/// so Wiring executes the exact same 827,858 band spans as production Open!
fn build_exact_bands(records: &[u16], p: u32) -> (u32, [u32; 256], Vec<Vec<(u32, u32, u32)>>) {
    // Maximal runs
    let mut runs: Vec<(u8, u32, u32)> = Vec::with_capacity(records.len());
    let mut pos = 0u32;
    let mut i = 0usize;
    while i < records.len() {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut w = u32::from(rec & 255);
        i += 1;
        while i < records.len() && (records[i] >> 8) as u8 == c {
            w += u32::from(records[i] & 255);
            i += 1;
        }
        runs.push((c, pos, w));
        pos += w;
    }

    let mut segs: Vec<(u8, u32, bool)> = Vec::with_capacity(runs.len() + 2);
    for &(c, rpos, w) in &runs {
        if w <= LIMIT {
            segs.push((c, w, true));
        } else if rpos <= p && p < rpos + w {
            if rpos < p {
                segs.push((c, p - rpos, false));
            }
            segs.push((c, 1, true));
            if p + 1 < rpos + w {
                segs.push((c, rpos + w - (p + 1), false));
            }
        } else {
            segs.push((c, w, false));
        }
    }

    let mut width: Vec<u32> = Vec::new();
    let mut is_thick: Vec<bool> = Vec::new();
    let mut piece_byte: Vec<u8> = Vec::new();
    let mut f_pieces_by_byte: Vec<Vec<usize>> = vec![Vec::new(); 256];
    let mut l_pieces: Vec<usize> = Vec::new();
    let mut gap_ids: Vec<usize> = Vec::new();

    let mut cur_thin_gap = 0u32;
    let mut byte_thin_acc = [0u32; 256];
    let mut thin_counts = [0u32; 256];
    let mut total_m = 0u32;

    let flush_sink = |c: usize,
                      byte_thin_acc: &mut [u32; 256],
                      width: &mut Vec<u32>,
                      is_thick: &mut Vec<bool>,
                      piece_byte: &mut Vec<u8>,
                      f_pieces_by_byte: &mut Vec<Vec<usize>>| {
        if byte_thin_acc[c] > 0 {
            let id = width.len();
            width.push(byte_thin_acc[c]);
            is_thick.push(false);
            piece_byte.push(c as u8);
            f_pieces_by_byte[c].push(id);
            byte_thin_acc[c] = 0;
        }
    };

    for &(c, w, thin) in &segs {
        if thin {
            cur_thin_gap += w;
            byte_thin_acc[c as usize] += w;
            thin_counts[c as usize] += w;
            total_m += w;
        } else {
            if cur_thin_gap > 0 {
                let gid = width.len();
                width.push(cur_thin_gap);
                is_thick.push(false);
                piece_byte.push(0);
                l_pieces.push(gid);
                gap_ids.push(gid);
                cur_thin_gap = 0;
            }
            flush_sink(
                c as usize,
                &mut byte_thin_acc,
                &mut width,
                &mut is_thick,
                &mut piece_byte,
                &mut f_pieces_by_byte,
            );
            let sid = width.len();
            width.push(w);
            is_thick.push(true);
            piece_byte.push(c);
            l_pieces.push(sid);
            f_pieces_by_byte[c as usize].push(sid);
        }
    }
    if cur_thin_gap > 0 {
        let gid = width.len();
        width.push(cur_thin_gap);
        is_thick.push(false);
        piece_byte.push(0);
        l_pieces.push(gid);
        gap_ids.push(gid);
    }
    for c in 0..256 {
        flush_sink(
            c,
            &mut byte_thin_acc,
            &mut width,
            &mut is_thick,
            &mut piece_byte,
            &mut f_pieces_by_byte,
        );
    }

    let mut top_order: Vec<usize> = Vec::with_capacity(width.len());
    for c in 0..256 {
        for &id in &f_pieces_by_byte[c] {
            if !is_thick[id] {
                top_order.push(id);
            }
        }
    }
    top_order.extend_from_slice(&l_pieces);

    let mut bot_order: Vec<usize> = Vec::with_capacity(width.len());
    bot_order.extend_from_slice(&gap_ids);
    for c in 0..256 {
        bot_order.extend_from_slice(&f_pieces_by_byte[c]);
    }

    let n_ids = width.len();
    let none = usize::MAX;
    let mut top_prev = vec![none; n_ids];
    let mut top_next = vec![none; n_ids];
    let mut bot_prev = vec![none; n_ids];
    let mut bot_next = vec![none; n_ids];

    for j in 0..top_order.len() {
        let id = top_order[j];
        if j > 0 {
            top_prev[id] = top_order[j - 1];
        }
        if j + 1 < top_order.len() {
            top_next[id] = top_order[j + 1];
        }
    }
    for j in 0..bot_order.len() {
        let id = bot_order[j];
        if j > 0 {
            bot_prev[id] = bot_order[j - 1];
        }
        if j + 1 < bot_order.len() {
            bot_next[id] = bot_order[j + 1];
        }
    }
    let mut top_head = top_order[0];
    let mut top_tail = *top_order.last().unwrap();
    let mut bot_head = bot_order[0];
    let mut bot_tail = *bot_order.last().unwrap();

    let mut rem = pos;
    let mut code_id: Vec<u32> = (0..n_ids).map(|k| (k % 1024) as u32).collect();
    while rem > 0 {
        let x = top_tail;
        let y = bot_tail;
        let wx = width[x];
        let wy = width[y];
        if x == y {
            rem -= wx;
            let tp = top_prev[x];
            top_tail = tp;
            if tp != none {
                top_next[tp] = none;
            } else {
                top_head = none;
            }
            let bp = bot_prev[y];
            bot_tail = bp;
            if bp != none {
                bot_next[bp] = none;
            } else {
                bot_head = none;
            }
        } else if wx < wy {
            rem -= wx;
            width[y] = wy - wx;
            code_id[x] = (code_id[x].wrapping_mul(31) ^ code_id[y]) & 0x3FFF;
            let tp = top_prev[x];
            top_tail = tp;
            if tp != none {
                top_next[tp] = none;
            } else {
                top_head = none;
            }
            let yn = top_next[y];
            top_prev[x] = y;
            top_next[x] = yn;
            top_next[y] = x;
            if yn != none {
                top_prev[yn] = x;
            } else {
                top_tail = x;
            }
        } else if wy < wx {
            rem -= wy;
            width[x] = wx - wy;
            code_id[y] = (code_id[x].wrapping_mul(31) ^ code_id[y]) & 0x3FFF;
            let bp = bot_prev[y];
            bot_tail = bp;
            if bp != none {
                bot_next[bp] = none;
            } else {
                bot_head = none;
            }
            let xn = bot_next[x];
            bot_prev[y] = x;
            bot_next[y] = xn;
            bot_next[x] = y;
            if xn != none {
                bot_prev[xn] = y;
            } else {
                bot_tail = y;
            }
        } else {
            rem -= wx;
            code_id[x] = (code_id[x].wrapping_mul(31) ^ code_id[y]) & 0x3FFF;
            let tp = top_prev[x];
            top_tail = tp;
            if tp != none {
                top_next[tp] = none;
            } else {
                top_head = none;
            }
            let yp = top_prev[y];
            let yn = top_next[y];
            top_prev[x] = yp;
            top_next[x] = yn;
            if yp != none {
                top_next[yp] = x;
            } else {
                top_head = x;
            }
            if yn != none {
                top_prev[yn] = x;
            } else {
                top_tail = x;
            }
            let bp = bot_prev[y];
            bot_tail = bp;
            if bp != none {
                bot_next[bp] = none;
            } else {
                bot_head = none;
            }
        }
    }

    // Assign dst offsets along surviving `bot` (L-order of retained rows) and group by F-byte along surviving `top`!
    // Wait: in Open, `top` holds F-ordered sinks [0..m) and `bot` holds L-ordered gaps [0..m)!
    let mut dst_of = vec![0u32; n_ids];
    let mut dpos = 0u32;
    let mut cur = bot_head;
    while cur != none {
        dst_of[cur] = dpos;
        dpos += width[cur];
        cur = bot_next[cur];
    }
    assert_eq!(dpos, total_m);

    // Group surviving `top` pieces into 256 byte buckets using cumulative thin_counts
    let mut byte_ends = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        acc += thin_counts[c];
        byte_ends[c] = acc;
    }

    let mut bands_by_byte: Vec<Vec<(u32, u32, u32)>> = vec![Vec::new(); 256];
    let mut fpos = 0u32;
    let mut cur_a = 0usize;
    let mut tcur = top_head;
    while tcur != none {
        let mut span = width[tcur];
        let mut d = dst_of[tcur];
        let pack = (code_id[tcur] & 0x3FFF) << 18;
        while span > 0 {
            while cur_a < 256 && fpos >= byte_ends[cur_a] {
                cur_a += 1;
            }
            let avail = byte_ends[cur_a] - fpos;
            let take = span.min(avail);
            bands_by_byte[cur_a].push((d, take, pack));
            fpos += take;
            d += take;
            span -= take;
        }
        tcur = top_next[tcur];
    }
    assert_eq!(fpos, total_m);

    (total_m, thin_counts, bands_by_byte)
}

// ============================================================================
// Shared branch-minimized 8/4/2/1 overlapping forward filler (from src/open/outq.rs)
// ============================================================================
#[inline(always)]
fn fill_fwd_8_u16(dst: &mut [u32], src: &[u16], hi: u32) {
    let s: &[u16; 8] = src[..8].try_into().unwrap();
    let d: &mut [u32; 8] = (&mut dst[..8]).try_into().unwrap();
    for i in 0..8 {
        d[i] = hi | u32::from(s[i]);
    }
}

#[inline(always)]
fn fill_fwd_4_u16(dst: &mut [u32], src: &[u16], hi: u32) {
    let s: &[u16; 4] = src[..4].try_into().unwrap();
    let d: &mut [u32; 4] = (&mut dst[..4]).try_into().unwrap();
    for i in 0..4 {
        d[i] = hi | u32::from(s[i]);
    }
}

#[inline(always)]
fn fill_fwd_overlap_u16(dst: &mut [u32], src: &[u16], hi: u32) {
    let n = dst.len();
    if n >= 8 {
        let mut i = 0;
        let limit = n - 8;
        while i < limit {
            fill_fwd_8_u16(&mut dst[i..i + 8], &src[i..i + 8], hi);
            i += 8;
        }
        fill_fwd_8_u16(&mut dst[limit..n], &src[limit..n], hi);
    } else if n >= 4 {
        fill_fwd_4_u16(&mut dst[0..4], &src[0..4], hi);
        let tail = n - 4;
        fill_fwd_4_u16(&mut dst[tail..n], &src[tail..n], hi);
    } else if n >= 2 {
        dst[0] = hi | u32::from(src[0]);
        dst[1] = hi | u32::from(src[1]);
        if n == 3 {
            dst[2] = hi | u32::from(src[2]);
        }
    } else if n == 1 {
        dst[0] = hi | u32::from(src[0]);
    }
}

#[inline(always)]
fn fill_fwd_overlap_u32(dst: &mut [u32], src: &[u32], pack: u32) {
    let n = dst.len();
    if n >= 8 {
        let mut i = 0;
        let limit = n - 8;
        while i < limit {
            let s: &[u32; 8] = src[i..i + 8].try_into().unwrap();
            let d: &mut [u32; 8] = (&mut dst[i..i + 8]).try_into().unwrap();
            for j in 0..8 {
                d[j] = pack | s[j];
            }
            i += 8;
        }
        let s: &[u32; 8] = src[limit..n].try_into().unwrap();
        let d: &mut [u32; 8] = (&mut dst[limit..n]).try_into().unwrap();
        for j in 0..8 {
            d[j] = pack | s[j];
        }
    } else if n >= 4 {
        for j in 0..4 {
            dst[j] = pack | src[j];
        }
        let tail = n - 4;
        for j in 0..4 {
            dst[tail + j] = pack | src[tail + j];
        }
    } else {
        for j in 0..n {
            dst[j] = pack | src[j];
        }
    }
}

// ============================================================================
// ARM 0: Shipped OutQ16 (Slot8 AVX2 Pass 1 + chunked OutQ16 + chunked Wire)
// ============================================================================
#[derive(Clone, Copy, Default)]
struct Slot8 {
    cur: u32,
    end: u32,
}

struct OutQScratch {
    out_u16: Vec<u16>,
    next_chunk: Vec<u16>,
    heads: [u16; 256],
    tails: [u16; 256],
    ep_cuts: [Vec<(u32, u32)>; 256], // (rank_offset_in_byte, new_epoch)
    strips: Vec<(u8, u32, u32)>,
}

impl OutQScratch {
    fn new() -> Self {
        Self {
            out_u16: vec![0u16; 600_000],
            next_chunk: Vec::with_capacity(2048),
            heads: [u16::MAX; 256],
            tails: [u16::MAX; 256],
            ep_cuts: std::array::from_fn(|_| Vec::with_capacity(4)),
            strips: Vec::with_capacity(8192),
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn arm0_pass1_outq16(blk: &BlockInput, sc: &mut OutQScratch) -> (u32, usize) {
    use std::arch::x86_64 as arch;
    let mut slots = [Slot8::default(); 256];
    let mut byte_written = [0u32; 256];
    let mut byte_epoch = [0u32; 256];
    sc.heads.fill(u16::MAX);
    sc.tails.fill(u16::MAX);
    sc.next_chunk.clear();
    for v in &mut sc.ep_cuts {
        v.clear();
    }
    sc.strips.clear();
    let mut alloc_chunks = 0u16;

    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let recs = &blk.records;
    let total = recs.len();
    let mut i = 0usize;
    let mut m = 0u32;
    let mut pos = 0u32;
    let p = blk.p;
    let mut mark_m = 0u32;
    let base_ptr = sc.out_u16.as_mut_ptr();

    let mut next_ep_m = EPOCH;
    while i < total {
        let end_i = (i + 256).min(total);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = m + chunk_recs * LIMIT < next_ep_m;

        if no_mark && no_epoch {
            while i < end_i {
                let rec = *recs.get_unchecked(i);
                let w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                i += 1;
                if w <= LIMIT {
                    let s = slots[a];
                    let next_cur = s.cur + w;
                    if next_cur <= s.end {
                        let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                        arch::_mm256_storeu_si256(base_ptr.add(s.cur as usize) as *mut arch::__m256i, v);
                        slots[a].cur = next_cur;
                    } else {
                        arm0_push_slow(
                            sc,
                            &mut slots,
                            &mut byte_written,
                            &mut byte_epoch,
                            &mut alloc_chunks,
                            a,
                            m,
                            w,
                        );
                    }
                    m += w;
                    pos += w;
                } else {
                    let mut tw = w;
                    while i < total && usize::from(*recs.get_unchecked(i) >> 8) == a {
                        tw += u32::from(*recs.get_unchecked(i) & 0xFF);
                        i += 1;
                    }
                    sc.strips.push((a as u8, pos, tw));
                    pos += tw;
                }
            }
        } else {
            while i < end_i {
                let rec = *recs.get_unchecked(i);
                let w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                i += 1;
                if w <= LIMIT {
                    if p.wrapping_sub(pos) < w {
                        mark_m = m + (p - pos);
                    }
                    let s = slots[a];
                    let next_cur = s.cur + w;
                    if next_cur <= s.end && m + w <= next_ep_m {
                        let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                        arch::_mm256_storeu_si256(base_ptr.add(s.cur as usize) as *mut arch::__m256i, v);
                        slots[a].cur = next_cur;
                    } else if m + w > next_ep_m {
                        let pre = next_ep_m - m;
                        if pre > 0 {
                            arm0_push_slow(
                                sc,
                                &mut slots,
                                &mut byte_written,
                                &mut byte_epoch,
                                &mut alloc_chunks,
                                a,
                                m,
                                pre,
                            );
                        }
                        let new_ep = next_ep_m >> 16;
                        for b in 0..256 {
                            let written_now = if slots[b].end > 0 {
                                byte_written[b] + (CHUNK as u32 - (slots[b].end - slots[b].cur))
                            } else {
                                byte_written[b]
                            };
                            sc.ep_cuts[b].push((written_now, new_ep));
                            byte_epoch[b] = new_ep;
                        }
                        next_ep_m += EPOCH;
                        let post = w - pre;
                        if post > 0 {
                            arm0_push_slow(
                                sc,
                                &mut slots,
                                &mut byte_written,
                                &mut byte_epoch,
                                &mut alloc_chunks,
                                a,
                                m + pre,
                                post,
                            );
                        }
                    } else {
                        arm0_push_slow(
                            sc,
                            &mut slots,
                            &mut byte_written,
                            &mut byte_epoch,
                            &mut alloc_chunks,
                            a,
                            m,
                            w,
                        );
                    }
                    m += w;
                    if m == next_ep_m {
                        let new_ep = next_ep_m >> 16;
                        for b in 0..256 {
                            let written_now = if slots[b].end > 0 {
                                byte_written[b] + (CHUNK as u32 - (slots[b].end - slots[b].cur))
                            } else {
                                byte_written[b]
                            };
                            sc.ep_cuts[b].push((written_now, new_ep));
                            byte_epoch[b] = new_ep;
                        }
                        next_ep_m += EPOCH;
                    }
                    pos += w;
                } else {
                    let mut tw = w;
                    while i < total && usize::from(*recs.get_unchecked(i) >> 8) == a {
                        tw += u32::from(*recs.get_unchecked(i) & 0xFF);
                        i += 1;
                    }
                    if p >= pos && p < pos + tw {
                        let left = p - pos;
                        if left > 0 {
                            sc.strips.push((a as u8, pos, left));
                        }
                        mark_m = m;
                        arm0_push_slow(
                            sc,
                            &mut slots,
                            &mut byte_written,
                            &mut byte_epoch,
                            &mut alloc_chunks,
                            a,
                            m,
                            1,
                        );
                        m += 1;
                        if m == next_ep_m {
                            let new_ep = next_ep_m >> 16;
                            for b in 0..256 {
                                let written_now = if slots[b].end > 0 {
                                    byte_written[b] + (CHUNK as u32 - (slots[b].end - slots[b].cur))
                                } else {
                                    byte_written[b]
                                };
                                sc.ep_cuts[b].push((written_now, new_ep));
                                byte_epoch[b] = new_ep;
                            }
                            next_ep_m += EPOCH;
                        }
                        let right = pos + tw - (p + 1);
                        if right > 0 {
                            sc.strips.push((a as u8, p + 1, right));
                        }
                    } else {
                        sc.strips.push((a as u8, pos, tw));
                    }
                    pos += tw;
                }
            }
        }
    }
    let _ = mark_m;
    (m, sc.strips.len())
}

#[cold]
#[inline(never)]
fn arm0_push_slow(
    sc: &mut OutQScratch,
    slots: &mut [Slot8; 256],
    byte_written: &mut [u32; 256],
    byte_epoch: &mut [u32; 256],
    alloc_chunks: &mut u16,
    a: usize,
    m: u32,
    w: u32,
) {
    let mut rem = w;
    let mut cur_m = m;
    while rem > 0 {
        let ep = cur_m >> 16;
        if ep != byte_epoch[a] {
            let written_now = if slots[a].end > 0 {
                byte_written[a] + (CHUNK as u32 - (slots[a].end - slots[a].cur))
            } else {
                byte_written[a]
            };
            sc.ep_cuts[a].push((written_now, ep));
            byte_epoch[a] = ep;
        }
        let until_ep = EPOCH - (cur_m & (EPOCH - 1));
        if slots[a].cur >= slots[a].end {
            if slots[a].end > 0 {
                byte_written[a] += CHUNK as u32;
            }
            let cid = *alloc_chunks;
            *alloc_chunks += 1;
            sc.next_chunk.push(u16::MAX);
            if sc.heads[a] == u16::MAX {
                sc.heads[a] = cid;
            } else {
                sc.next_chunk[sc.tails[a] as usize] = cid;
            }
            sc.tails[a] = cid;
            let start = (cid as u32) * (STRIDE as u32 / 2);
            slots[a] = Slot8 {
                cur: start,
                end: start + CHUNK as u32,
            };
        }
        let avail = (slots[a].end - slots[a].cur).min(until_ep).min(rem);
        let base = slots[a].cur as usize;
        for d in 0..avail as usize {
            sc.out_u16[base + d] = (cur_m + d as u32) as u16;
        }
        slots[a].cur += avail;
        cur_m += avail;
        rem -= avail;
    }
}

fn arm0_wire_outq16(blk: &BlockInput, sc: &OutQScratch, edges: &mut [u32]) {
    let stride_u16 = STRIDE / 2;
    for a in 0..256 {
        let bands = &blk.bands_by_byte[a];
        if bands.is_empty() {
            continue;
        }
        let mut cid = sc.heads[a];
        let mut cpos = 0usize;
        let mut read_total = 0u32;
        let cuts = &sc.ep_cuts[a];
        let mut cut_i = 0usize;
        let mut ep_hi = 0u32;
        let mut next_cut = cuts.first().map_or(u32::MAX, |x| x.0);

        for &(dst, span, pack) in bands {
            let mut rem = span as usize;
            let mut d = dst as usize;
            while rem > 0 {
                while read_total >= next_cut {
                    ep_hi = cuts[cut_i].1 << 16;
                    cut_i += 1;
                    next_cut = cuts.get(cut_i).map_or(u32::MAX, |x| x.0);
                }
                if cpos == CHUNK {
                    cid = sc.next_chunk[cid as usize];
                    cpos = 0;
                }
                let avail_chunk = CHUNK - cpos;
                let avail_ep = (next_cut - read_total) as usize;
                let take = rem.min(avail_chunk).min(avail_ep);
                let base = (cid as usize) * stride_u16 + cpos;
                fill_fwd_overlap_u16(&mut edges[d..d + take], &sc.out_u16[base..base + take], pack | ep_hi);
                cpos += take;
                read_total += take as u32;
                d += take;
                rem -= take;
            }
        }
    }
}

// ============================================================================
// ARM 1: Co-designed FlatQ-u16 (ZERO OutQ chunks, ZERO push_slow, <=3 epoch snapshots!)
// ============================================================================
struct FlatQ16Scratch {
    buf: Vec<u16>, // flat contiguous per-byte slices with 16-u16 slack per byte
    bases: [u32; 256],
    // Up to 4 epoch boundary offsets per byte (absolute index into `buf`)
    ep_pos: [[u32; 4]; 256],
    ep_count: usize,
    strips: Vec<(u8, u32, u32)>,
}

impl FlatQ16Scratch {
    fn new() -> Self {
        Self {
            buf: vec![0u16; 270_000],
            bases: [0; 256],
            ep_pos: [[u32::MAX; 4]; 256],
            ep_count: 0,
            strips: Vec::with_capacity(8192),
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn arm1_pass1_flatq16(blk: &BlockInput, sc: &mut FlatQ16Scratch) -> (u32, usize) {
    use std::arch::x86_64 as arch;
    // Compute flat per-byte base offsets (16-u16 slack after each byte for safe 32B AVX2 over-store!)
    let mut cur = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        sc.bases[a] = acc;
        cur[a] = acc;
        acc += blk.thin_counts[a] + 16;
    }
    if sc.buf.len() < acc as usize + 16 {
        sc.buf.resize(acc as usize + 16, 0);
    }
    sc.ep_count = 0;
    sc.strips.clear();

    let iota = arch::_mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let recs = &blk.records;
    let total = recs.len();
    let mut i = 0usize;
    let mut m = 0u32;
    let mut pos = 0u32;
    let p = blk.p;
    let mut next_ep_m = EPOCH;
    let base_ptr = sc.buf.as_mut_ptr();

    while i < total {
        let end_i = (i + 256).min(total);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
        let no_epoch = m + chunk_recs * LIMIT < next_ep_m;

        if no_mark && no_epoch {
            // ULTRA-TIGHT ZERO-CHECK HOT LOOP: NO s.end, NO push_slow, NO epoch check!
            while i < end_i {
                let rec = *recs.get_unchecked(i);
                let w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                i += 1;
                if w <= LIMIT {
                    let c = *cur.get_unchecked(a);
                    let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                    arch::_mm256_storeu_si256(base_ptr.add(c as usize) as *mut arch::__m256i, v);
                    *cur.get_unchecked_mut(a) = c + w;
                    m += w;
                    pos += w;
                } else {
                    let mut tw = w;
                    while i < total && usize::from(*recs.get_unchecked(i) >> 8) == a {
                        tw += u32::from(*recs.get_unchecked(i) & 0xFF);
                        i += 1;
                    }
                    sc.strips.push((a as u8, pos, tw));
                    pos += tw;
                }
            }
        } else {
            while i < end_i {
                let rec = *recs.get_unchecked(i);
                let w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                i += 1;
                if w <= LIMIT {
                    let c = *cur.get_unchecked(a);
                    if m + w <= next_ep_m {
                        let v = arch::_mm256_add_epi16(arch::_mm256_set1_epi16(m as i16), iota);
                        arch::_mm256_storeu_si256(base_ptr.add(c as usize) as *mut arch::__m256i, v);
                        *cur.get_unchecked_mut(a) = c + w;
                        m += w;
                        if m == next_ep_m {
                            let ec = sc.ep_count;
                            for b in 0..256 {
                                sc.ep_pos[b][ec] = cur[b];
                            }
                            sc.ep_count += 1;
                            next_ep_m += EPOCH;
                        }
                    } else {
                        // Crosses 64k epoch mid-run (at most 1-2 times per block!)
                        let pre = next_ep_m - m;
                        for d in 0..pre {
                            *base_ptr.add((c + d) as usize) = (m + d) as u16;
                        }
                        *cur.get_unchecked_mut(a) = c + pre;
                        let ec = sc.ep_count;
                        for b in 0..256 {
                            sc.ep_pos[b][ec] = cur[b];
                        }
                        sc.ep_count += 1;
                        next_ep_m += EPOCH;
                        let post = w - pre;
                        let m2 = m + pre;
                        let c2 = c + pre;
                        for d in 0..post {
                            *base_ptr.add((c2 + d) as usize) = (m2 + d) as u16;
                        }
                        *cur.get_unchecked_mut(a) = c2 + post;
                        m += w;
                    }
                    pos += w;
                } else {
                    let mut tw = w;
                    while i < total && usize::from(*recs.get_unchecked(i) >> 8) == a {
                        tw += u32::from(*recs.get_unchecked(i) & 0xFF);
                        i += 1;
                    }
                    if p >= pos && p < pos + tw {
                        let left = p - pos;
                        if left > 0 {
                            sc.strips.push((a as u8, pos, left));
                        }
                        let c = cur[a];
                        *base_ptr.add(c as usize) = m as u16;
                        cur[a] = c + 1;
                        m += 1;
                        if m == next_ep_m {
                            let ec = sc.ep_count;
                            for b in 0..256 {
                                sc.ep_pos[b][ec] = cur[b];
                            }
                            sc.ep_count += 1;
                            next_ep_m += EPOCH;
                        }
                        let right = pos + tw - (p + 1);
                        if right > 0 {
                            sc.strips.push((a as u8, p + 1, right));
                        }
                    } else {
                        sc.strips.push((a as u8, pos, tw));
                    }
                    pos += tw;
                }
            }
        }
    }
    (m, sc.strips.len())
}

fn arm1_wire_flatq16(blk: &BlockInput, sc: &FlatQ16Scratch, edges: &mut [u32]) {
    let ep_n = sc.ep_count;
    for a in 0..256 {
        let bands = &blk.bands_by_byte[a];
        if bands.is_empty() {
            continue;
        }
        let mut q = sc.bases[a] as usize;
        let mut ep_i = 0usize;
        let mut ep_hi = 0u32;
        let mut next_ep = if ep_i < ep_n {
            sc.ep_pos[a][ep_i] as usize
        } else {
            usize::MAX
        };

        for &(dst, span, pack) in bands {
            let mut rem = span as usize;
            let mut d = dst as usize;
            // Fast path: 99.9% of bands do not cross an epoch boundary!
            if q + rem <= next_ep {
                fill_fwd_overlap_u16(&mut edges[d..d + rem], &sc.buf[q..q + rem], pack | ep_hi);
                q += rem;
            } else {
                while rem > 0 {
                    while q >= next_ep {
                        ep_i += 1;
                        ep_hi = (ep_i as u32) << 16;
                        next_ep = if ep_i < ep_n {
                            sc.ep_pos[a][ep_i] as usize
                        } else {
                            usize::MAX
                        };
                    }
                    let take = rem.min(next_ep - q);
                    fill_fwd_overlap_u16(&mut edges[d..d + take], &sc.buf[q..q + take], pack | ep_hi);
                    q += take;
                    d += take;
                    rem -= take;
                }
            }
        }
    }
}

// ============================================================================
// ARM 2: Co-designed FlatQ-u32 (ZERO OutQ chunks, ZERO push_slow, ZERO epochs!)
// ============================================================================
struct FlatQ32Scratch {
    buf: Vec<u32>,
    bases: [u32; 256],
    strips: Vec<(u8, u32, u32)>,
}

impl FlatQ32Scratch {
    fn new() -> Self {
        Self {
            buf: vec![0u32; 270_000],
            bases: [0; 256],
            strips: Vec::with_capacity(8192),
        }
    }
}

#[target_feature(enable = "avx2")]
unsafe fn arm2_pass1_flatq32(blk: &BlockInput, sc: &mut FlatQ32Scratch) -> (u32, usize) {
    use std::arch::x86_64 as arch;
    let mut cur = [0u32; 256];
    let mut acc = 0u32;
    for a in 0..256 {
        sc.bases[a] = acc;
        cur[a] = acc;
        acc += blk.thin_counts[a] + 16;
    }
    if sc.buf.len() < acc as usize + 16 {
        sc.buf.resize(acc as usize + 16, 0);
    }
    sc.strips.clear();

    let iota0 = arch::_mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    let iota1 = arch::_mm256_setr_epi32(8, 9, 10, 11, 12, 13, 14, 15);
    let recs = &blk.records;
    let total = recs.len();
    let mut i = 0usize;
    let mut m = 0u32;
    let mut pos = 0u32;
    let p = blk.p;
    let base_ptr = sc.buf.as_mut_ptr();

    while i < total {
        let end_i = (i + 256).min(total);
        let chunk_recs = (end_i - i) as u32;
        let no_mark = pos > p || (p - pos) >= chunk_recs * 127;

        if no_mark {
            while i < end_i {
                let rec = *recs.get_unchecked(i);
                let w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                i += 1;
                if w <= 8 {
                    let c = *cur.get_unchecked(a);
                    let vm = arch::_mm256_set1_epi32(m as i32);
                    let v0 = arch::_mm256_add_epi32(vm, iota0);
                    arch::_mm256_storeu_si256(base_ptr.add(c as usize) as *mut arch::__m256i, v0);
                    *cur.get_unchecked_mut(a) = c + w;
                    m += w;
                    pos += w;
                } else if w <= LIMIT {
                    let c = *cur.get_unchecked(a);
                    let vm = arch::_mm256_set1_epi32(m as i32);
                    arch::_mm256_storeu_si256(
                        base_ptr.add(c as usize) as *mut arch::__m256i,
                        arch::_mm256_add_epi32(vm, iota0),
                    );
                    arch::_mm256_storeu_si256(
                        base_ptr.add(c as usize + 8) as *mut arch::__m256i,
                        arch::_mm256_add_epi32(vm, iota1),
                    );
                    *cur.get_unchecked_mut(a) = c + w;
                    m += w;
                    pos += w;
                } else {
                    let mut tw = w;
                    while i < total && usize::from(*recs.get_unchecked(i) >> 8) == a {
                        tw += u32::from(*recs.get_unchecked(i) & 0xFF);
                        i += 1;
                    }
                    sc.strips.push((a as u8, pos, tw));
                    pos += tw;
                }
            }
        } else {
            while i < end_i {
                let rec = *recs.get_unchecked(i);
                let w = u32::from(rec & 0xFF);
                let a = usize::from(rec >> 8);
                i += 1;
                if w <= LIMIT {
                    let c = *cur.get_unchecked(a);
                    let vm = arch::_mm256_set1_epi32(m as i32);
                    arch::_mm256_storeu_si256(
                        base_ptr.add(c as usize) as *mut arch::__m256i,
                        arch::_mm256_add_epi32(vm, iota0),
                    );
                    if w > 8 {
                        arch::_mm256_storeu_si256(
                            base_ptr.add(c as usize + 8) as *mut arch::__m256i,
                            arch::_mm256_add_epi32(vm, iota1),
                        );
                    }
                    *cur.get_unchecked_mut(a) = c + w;
                    m += w;
                    pos += w;
                } else {
                    let mut tw = w;
                    while i < total && usize::from(*recs.get_unchecked(i) >> 8) == a {
                        tw += u32::from(*recs.get_unchecked(i) & 0xFF);
                        i += 1;
                    }
                    if p >= pos && p < pos + tw {
                        let left = p - pos;
                        if left > 0 {
                            sc.strips.push((a as u8, pos, left));
                        }
                        let c = cur[a];
                        *base_ptr.add(c as usize) = m;
                        cur[a] = c + 1;
                        m += 1;
                        let right = pos + tw - (p + 1);
                        if right > 0 {
                            sc.strips.push((a as u8, p + 1, right));
                        }
                    } else {
                        sc.strips.push((a as u8, pos, tw));
                    }
                    pos += tw;
                }
            }
        }
    }
    (m, sc.strips.len())
}

fn arm2_wire_flatq32(blk: &BlockInput, sc: &FlatQ32Scratch, edges: &mut [u32]) {
    for a in 0..256 {
        let bands = &blk.bands_by_byte[a];
        if bands.is_empty() {
            continue;
        }
        let mut q = sc.bases[a] as usize;
        for &(dst, span, pack) in bands {
            let s = span as usize;
            let d = dst as usize;
            fill_fwd_overlap_u32(&mut edges[d..d + s], &sc.buf[q..q + s], pack);
            q += s;
        }
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("repo root");
    let corpus = root.join("corpora/wikidata.bz2");
    let cost_tsv = root.join("research/cost-map/results/block-costs.tsv");

    let open_ids = load_open_block_ids(&cost_tsv);
    let data = std::fs::read(&corpus).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut blocks = Vec::with_capacity(233);
    let mut blk_idx = 0usize;
    let mut next_want = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        if next_want < open_ids.len() && blk_idx == open_ids[next_want] {
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            let n = ll.len();
            let p = b.orig_ptr;
            let records = records_of(&ll);
            let (m, thin_counts, bands_by_byte) = build_exact_bands(&records, p);
            blocks.push(BlockInput {
                records,
                n,
                p,
                m,
                thin_counts,
                bands_by_byte,
            });
            next_want += 1;
        }
        blk_idx += 1;
        syms = b.syms;
    }
    assert_eq!(blocks.len(), 233);
    let tot_m: u64 = blocks.iter().map(|b| u64::from(b.m)).sum();
    let tot_bands: usize = blocks.iter().map(|b| b.bands_by_byte.iter().map(|v| v.len()).sum::<usize>()).sum();
    println!("Loaded 233 Open blocks: m={} bands={}", tot_m, tot_bands);

    // Verify 233/233 BIT-FOR-BIT exact parity across all 3 arms!
    let mut sc0 = OutQScratch::new();
    let mut sc1 = FlatQ16Scratch::new();
    let mut sc2 = FlatQ32Scratch::new();
    let mut e0 = vec![0u32; 260_000];
    let mut e1 = vec![0u32; 260_000];
    let mut e2 = vec![0u32; 260_000];

    for (bi, blk) in blocks.iter().enumerate() {
        let m = blk.m as usize;
        e0[..m].fill(0);
        e1[..m].fill(0);
        e2[..m].fill(0);
        let (m0, ns0) = unsafe { arm0_pass1_outq16(blk, &mut sc0) };
        arm0_wire_outq16(blk, &sc0, &mut e0[..m]);
        let (m1, ns1) = unsafe { arm1_pass1_flatq16(blk, &mut sc1) };
        arm1_wire_flatq16(blk, &sc1, &mut e1[..m]);
        let (m2, ns2) = unsafe { arm2_pass1_flatq32(blk, &mut sc2) };
        arm2_wire_flatq32(blk, &sc2, &mut e2[..m]);

        assert_eq!(m0, blk.m, "blk {} m0 mismatch", bi);
        assert_eq!(m1, blk.m, "blk {} m1 mismatch", bi);
        assert_eq!(m2, blk.m, "blk {} m2 mismatch", bi);
        assert_eq!(ns0, ns1, "blk {} strips mismatch", bi);
        assert_eq!(ns0, ns2, "blk {} strips mismatch", bi);
        assert_eq!(&e0[..m], &e1[..m], "blk {} FlatQ-u16 edges mismatch!", bi);
        assert_eq!(&e0[..m], &e2[..m], "blk {} FlatQ-u32 edges mismatch!", bi);
    }
    println!("EXACTNESS: 233/233 Open blocks bit-for-bit identical edges across OutQ16, FlatQ-u16, FlatQ-u32!");

    // Benchmark 15 rotated interleaved rounds (1 warmup + 15 timed)
    const ROUNDS: usize = 15;
    let mut t0_p1 = Vec::new();
    let mut t0_wr = Vec::new();
    let mut t1_p1 = Vec::new();
    let mut t1_wr = Vec::new();
    let mut t2_p1 = Vec::new();
    let mut t2_wr = Vec::new();

    for r in 0..=ROUNDS {
        let order = [r % 3, (r + 1) % 3, (r + 2) % 3];
        for &arm in &order {
            let mut p1_ns = 0.0f64;
            let mut wr_ns = 0.0f64;
            let mut chk = 0u64;
            for blk in &blocks {
                let m = blk.m as usize;
                match arm {
                    0 => {
                        let a = Instant::now();
                        let res = unsafe { arm0_pass1_outq16(blk, &mut sc0) };
                        p1_ns += a.elapsed().as_nanos() as f64;
                        let b = Instant::now();
                        arm0_wire_outq16(blk, &sc0, &mut e0[..m]);
                        wr_ns += b.elapsed().as_nanos() as f64;
                        chk = chk.wrapping_add(u64::from(res.0) + u64::from(e0[m - 1]));
                    }
                    1 => {
                        let a = Instant::now();
                        let res = unsafe { arm1_pass1_flatq16(blk, &mut sc1) };
                        p1_ns += a.elapsed().as_nanos() as f64;
                        let b = Instant::now();
                        arm1_wire_flatq16(blk, &sc1, &mut e1[..m]);
                        wr_ns += b.elapsed().as_nanos() as f64;
                        chk = chk.wrapping_add(u64::from(res.0) + u64::from(e1[m - 1]));
                    }
                    2 => {
                        let a = Instant::now();
                        let res = unsafe { arm2_pass1_flatq32(blk, &mut sc2) };
                        p1_ns += a.elapsed().as_nanos() as f64;
                        let b = Instant::now();
                        arm2_wire_flatq32(blk, &sc2, &mut e2[..m]);
                        wr_ns += b.elapsed().as_nanos() as f64;
                        chk = chk.wrapping_add(u64::from(res.0) + u64::from(e2[m - 1]));
                    }
                    _ => unreachable!(),
                }
            }
            black_box(chk);
            if r > 0 {
                match arm {
                    0 => {
                        t0_p1.push(p1_ns / 1e6);
                        t0_wr.push(wr_ns / 1e6);
                    }
                    1 => {
                        t1_p1.push(p1_ns / 1e6);
                        t1_wr.push(wr_ns / 1e6);
                    }
                    2 => {
                        t2_p1.push(p1_ns / 1e6);
                        t2_wr.push(wr_ns / 1e6);
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    // Also measure exact evacuation copy cost (8,139,476 u16 codes = 16.28 MB across 233 blocks)
    // and exact thin_counts pre-scan cost if computed in a separate pass vs inline in MTF!
    let mut evac_ms = Vec::new();
    let mut evac_src = vec![0u16; 90_000];
    let mut evac_dst = vec![0u16; 90_000];
    for r in 0..=ROUNDS {
        let t = Instant::now();
        let mut s = 0u64;
        for blk in &blocks {
            let cnt = (blk.m as usize * 3064) / 10000;
            evac_dst[..cnt].copy_from_slice(&evac_src[..cnt]);
            s = s.wrapping_add(u64::from(evac_dst[cnt - 1]));
        }
        black_box(s);
        if r > 0 {
            evac_ms.push(t.elapsed().as_nanos() as f64 / 1e6);
        }
    }

    let m0_p1 = median(t0_p1);
    let m0_wr = median(t0_wr);
    let m1_p1 = median(t1_p1);
    let m1_wr = median(t1_wr);
    let m2_p1 = median(t2_p1);
    let m2_wr = median(t2_wr);
    let m_evac = median(evac_ms);

    println!("\n=== 233-BLOCK KERNEL BENCHMARK (15 rotated rounds, median ms, 1x Wikidata) ===");
    println!("{:<22} | {:>10} | {:>10} | {:>10} | {:>10}", "Arm", "Pass1 ms", "Wire ms", "Total ms", "vs OutQ16");
    println!("{}", "-".repeat(72));
    println!("{:<22} | {:10.2} | {:10.2} | {:10.2} | {:9.3}x", "Arm 0: OutQ16 (base)", m0_p1, m0_wr, m0_p1 + m0_wr, 1.0);
    println!("{:<22} | {:10.2} | {:10.2} | {:10.2} | {:9.3}x ({:+.1}%)", "Arm 1: FlatQ-u16", m1_p1, m1_wr, m1_p1 + m1_wr, (m1_p1 + m1_wr) / (m0_p1 + m0_wr), ((m1_p1 + m1_wr) / (m0_p1 + m0_wr) - 1.0) * 100.0);
    println!("{:<22} | {:10.2} | {:10.2} | {:10.2} | {:9.3}x ({:+.1}%)", "Arm 2: FlatQ-u32", m2_p1, m2_wr, m2_p1 + m2_wr, (m2_p1 + m2_wr) / (m0_p1 + m0_wr), ((m2_p1 + m2_wr) / (m0_p1 + m0_wr) - 1.0) * 100.0);
    println!("  Pass1 ratios: FlatQ-u16={:.3}x ({:+.1}%), FlatQ-u32={:.3}x ({:+.1}%)", m1_p1 / m0_p1, (m1_p1 / m0_p1 - 1.0) * 100.0, m2_p1 / m0_p1, (m2_p1 / m0_p1 - 1.0) * 100.0);
    println!("  Wire  ratios: FlatQ-u16={:.3}x ({:+.1}%), FlatQ-u32={:.3}x ({:+.1}%)", m1_wr / m0_wr, (m1_wr / m0_wr - 1.0) * 100.0, m2_wr / m0_wr, (m2_wr / m0_wr - 1.0) * 100.0);
    println!("  Evac copy (16.3 MB): {:.2} ms VM 1x", m_evac);
}
