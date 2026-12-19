#![forbid(unsafe_code)]
//! Micro-kernel test of Zero-Chain 4-Byte/Row Monotonic-Stream F-Bucket 1-Hop Skip
//! across all 233 Open Wikidata blocks (Zorich rule).
//!
//! Produces a 100% STANDARD Open `Program` (4 B/row `u32` edges + `inline16` + `lens` + `spelling`,
//! ZERO speller loop changes, ZERO hashing, ZERO chain-walking, ZERO 456 KiB `new_id[0..m]` array!):
//!   - Choose top-K retained F-buckets `B_elim` (excluding `mark`'s bucket).
//!   - Pass 1 (wire B): copy `q_ranks` & `bcode` of bands landing in `B_elim` into compact `edges_b[0..m_b]`.
//!   - Pass 2 (linear scan of `edges_b`, ZERO random reads!):
//!       * If `bi` is a literal (`c0 < 256`) whose `next` lands in `A = !B_elim`:
//!           mark as 1-hop skippable: `b_exit[bi] = (b_idx << 24) | compacted_a(next)`!
//!       * Otherwise (`bi` is a thick band OR `next` lands in `B`):
//!           assign `bi` a slot `esc_id = m_a + esc_cnt` in `escape_B` at the tail of `edges_a`,
//!           and set `b_exit[bi] = ESC_FLAG | esc_id`!
//!   - Pass 2b (linear scan of `escape_B` only): fill `edges_a[esc_id]` (if its `next` was 1-hop skipped
//!       and `esc_code < 256`, fold into a 2-byte static literal too; else point to `compacted_a` or `esc_id`!).
//!   - Pass 3 (wire A using super-interval cursor — only K+1 boundaries, 1 compare per row!):
//!       * `src_j` in `q_ranks[bucket a]` is STRICTLY INCREASING, so `seg` cursor advances monotonically
//!         across at most `2*K + 1` alternating A/B super-intervals!
//!       * If `src_j` is in an A super-interval: `edges_a[dst] = pack(bcode) | (src_j - cur_a_sub)`!
//!       * If `src_j` is in a B bucket: read `ex = b_exit[src_j - cur_b_sub]` (FORWARD STREAM!):
//!           - If 1-hop skippable AND `bcode < 256` (literal):
//!               `edges_a[dst] = pack(static_2b_code(bcode, b_idx)) | exit_a` (ELIMINATED ROW!)
//!           - If 1-hop skippable AND `bcode >= 256` (thick band):
//!               push 1 escape node `pack(lit_b) | exit_a` at tail of `edges_a` (rare ~5%), link band to it.
//!           - If `ESC_FLAG`: `edges_a[dst] = pack(bcode) | esc_id`.
//!
//! Verifies 233/233 byte-exact FNV-1a hash and measures 11 interleaved rounds of:
//!   - `wire` (baseline vs F-bucket 1-hop skip)
//!   - `8-lane chase` (baseline vs compacted `edges_a`)
//!   - `1-lane spell` (baseline vs compacted `edges_a`, using identical `inline16` speller!)

#[path = "../open_core.rs"]
mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    long_word, maximal, open_cap, starts, Band, Cap, First, OpenCore, Pass, Queues, Spill, INLINE,
    LONG, PROD_LIMIT,
};
use std::fs::File;
use std::hint::black_box;
use std::io::Write;
use std::time::Instant;

struct PreparedBlock {
    n: usize,
    m: usize,
    mark: u32,
    f_thin: [u32; 256],
    f_thin_starts: [u32; 256],
    q_ranks: Vec<u32>,
    bands: Vec<Band>,
    cursors: [usize; 256],
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
    top_thin_order: [u8; 256],
    ref_hash: u64,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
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

fn load_prepared_blocks(path: &str) -> Vec<PreparedBlock> {
    let data = std::fs::read(path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut probe_out = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_edges = Vec::new();
    let mut core = OpenCore::default();
    let mut out = Vec::new();
    let mut tmp_out = Vec::new();

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            let (_ta, _tb, f, _qs, cursors) =
                core.run_a6a_flat_q_a6b(&records, n as u32, p, PROD_LIMIT);
            let m = f.m as usize;
            let (bits, wide) = core.wire_forward_flat_q(m, &cursors);
            let mask = (1u32 << bits) - 1;
            tmp_out.clear();
            tmp_out.reserve(n + INLINE);
            let mut cur = f.mark;
            for _ in 0..m {
                let e = core.edges[cur as usize];
                let code = if wide {
                    core.extra[cur as usize] as usize
                } else {
                    (e >> bits) as usize
                };
                let len = core.lens[code];
                if len == LONG {
                    tmp_out.extend_from_slice(long_word(&core.inline16[code], &core.spelling));
                } else {
                    tmp_out.extend_from_slice(&core.inline16[code][..len as usize]);
                }
                cur = e & mask;
            }
            assert_eq!(tmp_out.len(), n);
            let ref_hash = fnv1a(&tmp_out);

            let f_thin_starts = starts(f.thin);
            let mut top_thin_order: [u8; 256] = std::array::from_fn(|i| i as u8);
            top_thin_order.sort_by(|&a, &b| f.thin[b as usize].cmp(&f.thin[a as usize]));

            out.push(PreparedBlock {
                n,
                m,
                mark: f.mark,
                f_thin: f.thin,
                f_thin_starts,
                q_ranks: core.q_ranks[..m].to_vec(),
                bands: core.bands.clone(),
                cursors,
                inline16: core.inline16.clone(),
                lens: core.lens.clone(),
                spelling: core.spelling.clone(),
                top_thin_order,
                ref_hash,
            });
        }
        syms = b.syms;
    }
    out
}

struct SetAssocLru<const SETS: usize, const WAYS: usize> {
    tags: Vec<[u32; WAYS]>,
}
impl<const SETS: usize, const WAYS: usize> SetAssocLru<SETS, WAYS> {
    fn new() -> Self {
        Self {
            tags: vec![[u32::MAX; WAYS]; SETS],
        }
    }
    fn reset(&mut self) {
        for s in &mut self.tags {
            *s = [u32::MAX; WAYS];
        }
    }
    #[inline(always)]
    fn access(&mut self, line: u32) -> bool {
        let set = (line as usize) & (SETS - 1);
        let tag = line / (SETS as u32);
        let ways = &mut self.tags[set];
        for i in 0..WAYS {
            if ways[i] == tag {
                for j in (1..=i).rev() {
                    ways[j] = ways[j - 1];
                }
                ways[0] = tag;
                return true;
            }
        }
        for j in (1..WAYS).rev() {
            ways[j] = ways[j - 1];
        }
        ways[0] = tag;
        false
    }
}

fn sim_8lane(
    edges: &[u32],
    mask: u32,
    start: u32,
    l1: &mut SetAssocLru<64, 8>,
    l2: &mut SetAssocLru<1024, 4>,
) -> (u64, u64) {
    let m = edges.len();
    if m == 0 {
        return (0, 0);
    }
    let mut lane_starts = [start; 8];
    let stride = (m / 8).max(1);
    let mut cur = start;
    for step in 0..m {
        if step % stride == 0 {
            let lane = step / stride;
            if lane < 8 {
                lane_starts[lane] = cur;
            }
        }
        cur = edges[cur as usize] & mask;
    }
    let mut rem = [stride; 8];
    rem[7] = m.saturating_sub(7 * stride);
    l1.reset();
    l2.reset();
    let mut pos = lane_starts;
    let mut m1 = 0u64;
    let mut m2 = 0u64;
    loop {
        let mut any = false;
        for l in 0..8 {
            if rem[l] > 0 {
                any = true;
                let idx = pos[l];
                let line = idx >> 4;
                if !l1.access(line) {
                    m1 += 1;
                    if !l2.access(line) {
                        m2 += 1;
                    }
                }
                pos[l] = edges[idx as usize] & mask;
                rem[l] -= 1;
            }
        }
        if !any {
            break;
        }
    }
    (m1, m2)
}

#[derive(Clone, Copy)]
struct Seg {
    hi: u32,      // exclusive end in raw F-order [lo..hi)
    sub: u32,     // wrapping offset: compacted = u.wrapping_sub(sub)
    is_b: bool,   // true if this segment is a skipped B bucket
}

const ESC_FLAG: u32 = 1u32 << 31;

struct SkipWs {
    edges_b_next: Vec<u32>,
    edges_b_code: Vec<u32>,
    b_exit: Vec<u32>,       // if ESC_FLAG: esc_id in low 31 bits; else: (b_idx << 24) | compacted_a
    esc_bi: Vec<u32>,       // indices in edges_b assigned to escape_B
    edges_out: Vec<u32>,
    extra_out: Vec<u32>,
    inline_ext: Vec<[u8; INLINE]>,
    lens_ext: Vec<u8>,
}

impl SkipWs {
    fn new() -> Self {
        Self {
            edges_b_next: Vec::new(),
            edges_b_code: Vec::new(),
            b_exit: Vec::new(),
            esc_bi: Vec::new(),
            edges_out: Vec::new(),
            extra_out: Vec::new(),
            inline_ext: Vec::new(),
            lens_ext: Vec::new(),
        }
    }
}

#[inline(always)]
fn fb_of_segs(u: u32, segs: &[Seg]) -> usize {
    // Tiny binary/linear search over <= 2*K+1 segments (<= 33 entries, fits in 2 cache lines!)
    let mut lo = 0usize;
    let mut hi = segs.len();
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if segs[mid].hi <= u {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

fn wire_baseline(blk: &PreparedBlock, edges: &mut Vec<u32>, extra: &mut Vec<u32>) -> (u32, bool) {
    let m = blk.m;
    let bits = (u32::BITS - (m.saturating_sub(1) as u32).leading_zeros()).max(1);
    let wide = blk.lens.len() - 1 > (u32::MAX >> bits) as usize;
    if edges.len() < m {
        edges.resize(m, 0);
    }
    if wide && extra.len() < m {
        extra.resize(m, 0);
    }
    let mut k = 0usize;
    for a in 0..256 {
        let end = blk.cursors.get(a + 1).copied().unwrap_or(blk.bands.len());
        for &b in &blk.bands[blk.cursors[a]..end] {
            let bend = b.end() as usize;
            let span = bend - k;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            let q = &blk.q_ranks[k..bend];
            let e = &mut edges[dst..dst + span];
            for (dst_e, &src_j) in e.iter_mut().zip(q.iter()) {
                *dst_e = pack | src_j;
            }
            k = bend;
        }
    }
    (bits, wide)
}

/// Zero-chain 1-hop F-bucket skip wiring into a 100% standard Open `edges_out` + `inline_ext`/`lens_ext`.
fn wire_fbucket_1hop(
    blk: &PreparedBlock,
    k_bytes: usize,
    ws: &mut SkipWs,
) -> (usize, u32, u32, bool) {
    // 1. Pick top `k_bytes` retained F-buckets (excluding `mark`'s bucket)
    let mut mark_fb = 0usize;
    while mark_fb + 1 < 256 && blk.f_thin_starts[mark_fb + 1] <= blk.mark {
        mark_fb += 1;
    }
    let mut b_idx_of = [0xFFu8; 256];
    let mut b_byte_of = [0u8; 32];
    let mut chosen = 0usize;
    for &byte in &blk.top_thin_order {
        let b = byte as usize;
        if b == mark_fb || blk.f_thin[b] == 0 {
            continue;
        }
        b_idx_of[b] = chosen as u8;
        b_byte_of[chosen] = byte;
        chosen += 1;
        if chosen == k_bytes {
            break;
        }
    }

    // 2. Build merged A/B super-intervals (`segs`, length <= 2*K + 1)
    let mut segs: Vec<Seg> = Vec::with_capacity(2 * chosen + 2);
    let mut cur_a = 0u32;
    let mut cur_b = 0u32;
    let mut mark_a = 0u32;
    let mut c = 0usize;
    while c < 256 {
        let w = blk.f_thin[c];
        if w == 0 {
            c += 1;
            continue;
        }
        if b_idx_of[c] != 0xFF {
            let st = blk.f_thin_starts[c];
            let sub = st.wrapping_sub(cur_b);
            cur_b += w;
            segs.push(Seg {
                hi: st + w,
                sub,
                is_b: true,
            });
            c += 1;
        } else {
            // Merge consecutive A buckets into ONE single super-interval!
            let st = blk.f_thin_starts[c];
            let sub = st.wrapping_sub(cur_a);
            let mut end = st;
            while c < 256 && (blk.f_thin[c] == 0 || b_idx_of[c] == 0xFF) {
                if c == mark_fb {
                    mark_a = blk.mark.wrapping_sub(sub);
                }
                end += blk.f_thin[c];
                cur_a += blk.f_thin[c];
                c += 1;
            }
            segs.push(Seg {
                hi: end,
                sub,
                is_b: false,
            });
        }
    }
    let m_a = cur_a as usize;
    let m_b = cur_b as usize;

    ws.edges_b_next.resize(m_b, 0);
    ws.edges_b_code.resize(m_b, 0);
    ws.b_exit.resize(m_b, 0);
    ws.esc_bi.clear();

    // 3. Pass 1: wire bands whose dst lands in B into `edges_b[0..m_b]`
    let mut k = 0usize;
    for a in 0..256 {
        let end = blk.cursors.get(a + 1).copied().unwrap_or(blk.bands.len());
        for &b in &blk.bands[blk.cursors[a]..end] {
            let bend = b.end() as usize;
            let span = bend - k;
            let dst = b.dst();
            let bcode = b.code();
            let s0 = fb_of_segs(dst, &segs);
            let seg = segs[s0];
            if dst + span as u32 <= seg.hi {
                if seg.is_b {
                    let base = dst.wrapping_sub(seg.sub) as usize;
                    ws.edges_b_next[base..base + span].copy_from_slice(&blk.q_ranks[k..bend]);
                    ws.edges_b_code[base..base + span].fill(bcode);
                }
            } else {
                let mut si = s0;
                for off in 0..span {
                    let u = dst + off as u32;
                    while u >= segs[si].hi {
                        si += 1;
                    }
                    if segs[si].is_b {
                        let bi = u.wrapping_sub(segs[si].sub) as usize;
                        ws.edges_b_next[bi] = blk.q_ranks[k + off];
                        ws.edges_b_code[bi] = bcode;
                    }
                }
            }
            k = bend;
        }
    }

    // 4. Pass 2a (LINEAR scan of `edges_b[0..m_b]`, ZERO random reads!):
    //    Classify every B-row as 1-hop skippable (literal -> A) or escape_B (band OR B -> B).
    let mut esc_id = m_a as u32;
    for bi in 0..m_b {
        let nxt = ws.edges_b_next[bi];
        let c0 = ws.edges_b_code[bi];
        let si = fb_of_segs(nxt, &segs);
        let seg = segs[si];
        let bidx = if c0 < 256 { b_idx_of[c0 as usize] } else { 0xFF };
        if !seg.is_b && bidx != 0xFF {
            let comp_a = nxt.wrapping_sub(seg.sub);
            ws.b_exit[bi] = (u32::from(bidx) << 24) | comp_a;
        } else {
            ws.b_exit[bi] = ESC_FLAG | esc_id;
            ws.esc_bi.push(bi as u32);
            esc_id += 1;
        }
    }

    // Allocate final `edges_out` capacity: m_a + esc_bi.len() + upper bound for band-to-B escapes.
    // To keep `bits` exact before Pass 3, use `blk.m` bits (or `m_a + m_b` worst-case; wait: `m_new <= blk.m` always!).
    // Actually we want tight `bits` based on `m_est = (m_a + esc_bi.len() + m_b / 4).min(blk.m)`:
    let m_bound = (m_a + ws.esc_bi.len() + (m_b >> 1)).min(blk.m);
    let bits = (u32::BITS - (m_bound.saturating_sub(1) as u32).leading_zeros()).max(1);
    let orig_codes = blk.lens.len();
    let static_2b_base = orig_codes as u32;
    let total_codes = orig_codes + 256 * chosen;
    let wide = total_codes - 1 > (u32::MAX >> bits) as usize;

    // Build extended inline16 + lens (append 256 * chosen 2-byte static literal codes — only ~4-8 KiB!)
    ws.inline_ext.clear();
    ws.inline_ext.reserve(total_codes);
    ws.inline_ext.extend_from_slice(&blk.inline16);
    ws.lens_ext.clear();
    ws.lens_ext.reserve(total_codes);
    ws.lens_ext.extend_from_slice(&blk.lens);
    for a in 0..256u16 {
        for j in 0..chosen {
            let mut slot = [0u8; INLINE];
            slot[0] = a as u8;
            slot[1] = b_byte_of[j];
            ws.inline_ext.push(slot);
            ws.lens_ext.push(2);
        }
    }

    let m_init = esc_id as usize;
    ws.edges_out.clear();
    ws.edges_out.resize(m_init, 0);
    if wide {
        ws.extra_out.clear();
        ws.extra_out.resize(m_init, 0);
    }

    // 5. Pass 2b: populate `escape_B` rows (`m_a..m_init`)
    for (ei, &bi_u32) in ws.esc_bi.iter().enumerate() {
        let bi = bi_u32 as usize;
        let out_idx = m_a + ei;
        let nxt = ws.edges_b_next[bi];
        let c0 = ws.edges_b_code[bi];
        let si = fb_of_segs(nxt, &segs);
        let seg = segs[si];
        let (final_code, final_nxt) = if !seg.is_b {
            (c0, nxt.wrapping_sub(seg.sub))
        } else {
            let bi2 = nxt.wrapping_sub(seg.sub) as usize;
            let ex2 = ws.b_exit[bi2];
            if (ex2 & ESC_FLAG) != 0 {
                (c0, ex2 & !ESC_FLAG)
            } else if c0 < 256 {
                let bidx = ex2 >> 24;
                let comp_a = ex2 & 0x00FF_FFFF;
                (static_2b_base + c0 * (chosen as u32) + bidx, comp_a)
            } else {
                // Thick band in B jumping to a 1-hop skipped literal in B: push 1 escape node
                let bidx = (ex2 >> 24) as usize;
                let comp_a = ex2 & 0x00FF_FFFF;
                let lit_code = u32::from(b_byte_of[bidx]);
                let new_esc = ws.edges_out.len() as u32;
                if wide {
                    ws.edges_out.push(comp_a);
                    ws.extra_out.push(lit_code);
                } else {
                    ws.edges_out.push((lit_code << bits) | comp_a);
                }
                (c0, new_esc)
            }
        };
        if wide {
            ws.edges_out[out_idx] = final_nxt;
            ws.extra_out[out_idx] = final_code;
        } else {
            ws.edges_out[out_idx] = (final_code << bits) | final_nxt;
        }
    }

    // 6. Pass 3: wire A buckets into `edges_out[0..m_a]` with super-interval monotonic cursor!
    //    For 99.9% of rows in A, this is ONE branch `src_j >= cur_hi` + ONE `src_j - cur_sub`!
    let k_u32 = chosen as u32;
    k = 0;
    for a in 0..256 {
        let end = blk.cursors.get(a + 1).copied().unwrap_or(blk.bands.len());
        let mut s_src = 0usize;
        let mut cur_hi = segs[0].hi;
        let mut cur_sub = segs[0].sub;
        let mut cur_is_b = segs[0].is_b;

        for &b in &blk.bands[blk.cursors[a]..end] {
            let bend = b.end() as usize;
            let span = bend - k;
            let dst = b.dst();
            let bcode = b.code();
            let s0 = fb_of_segs(dst, &segs);
            let seg_dst = segs[s0];
            if dst + span as u32 <= seg_dst.hi {
                if seg_dst.is_b {
                    k = bend;
                    continue;
                }
                let base = dst.wrapping_sub(seg_dst.sub) as usize;
                let q = &blk.q_ranks[k..bend];
                let pack = if wide { 0 } else { bcode << bits };
                let is_lit = bcode < 256;
                let lit_2b_row = static_2b_base + bcode * k_u32;

                if wide {
                    ws.extra_out[base..base + span].fill(bcode);
                }
                for i in 0..span {
                    let src_j = q[i];
                    if src_j >= cur_hi {
                        while src_j >= segs[s_src].hi {
                            s_src += 1;
                        }
                        cur_hi = segs[s_src].hi;
                        cur_sub = segs[s_src].sub;
                        cur_is_b = segs[s_src].is_b;
                    }
                    if !cur_is_b {
                        ws.edges_out[base + i] = pack | src_j.wrapping_sub(cur_sub);
                    } else {
                        let bi = src_j.wrapping_sub(cur_sub) as usize;
                        let ex = ws.b_exit[bi];
                        if (ex & ESC_FLAG) != 0 {
                            ws.edges_out[base + i] = pack | (ex & !ESC_FLAG);
                        } else if is_lit {
                            let bidx = ex >> 24;
                            let comp_a = ex & 0x00FF_FFFF;
                            let c2 = lit_2b_row + bidx;
                            if wide {
                                ws.edges_out[base + i] = comp_a;
                                ws.extra_out[base + i] = c2;
                            } else {
                                ws.edges_out[base + i] = (c2 << bits) | comp_a;
                            }
                        } else {
                            let bidx = (ex >> 24) as usize;
                            let comp_a = ex & 0x00FF_FFFF;
                            let lit_code = u32::from(b_byte_of[bidx]);
                            let new_esc = ws.edges_out.len() as u32;
                            if wide {
                                ws.edges_out.push(comp_a);
                                ws.extra_out.push(lit_code);
                                ws.edges_out[base + i] = new_esc;
                            } else {
                                ws.edges_out.push((lit_code << bits) | comp_a);
                                ws.edges_out[base + i] = pack | new_esc;
                            }
                        }
                    }
                }
            } else {
                // Rare boundary-crossing band
                let mut si = s0;
                let pack = if wide { 0 } else { bcode << bits };
                let is_lit = bcode < 256;
                let lit_2b_row = static_2b_base + bcode * k_u32;
                for off in 0..span {
                    let u = dst + off as u32;
                    while u >= segs[si].hi {
                        si += 1;
                    }
                    let src_j = blk.q_ranks[k + off];
                    if src_j >= cur_hi {
                        while src_j >= segs[s_src].hi {
                            s_src += 1;
                        }
                        cur_hi = segs[s_src].hi;
                        cur_sub = segs[s_src].sub;
                        cur_is_b = segs[s_src].is_b;
                    }
                    if !segs[si].is_b {
                        let ai = u.wrapping_sub(segs[si].sub) as usize;
                        if wide {
                            ws.extra_out[ai] = bcode;
                        }
                        if !cur_is_b {
                            ws.edges_out[ai] = pack | src_j.wrapping_sub(cur_sub);
                        } else {
                            let bi = src_j.wrapping_sub(cur_sub) as usize;
                            let ex = ws.b_exit[bi];
                            if (ex & ESC_FLAG) != 0 {
                                ws.edges_out[ai] = pack | (ex & !ESC_FLAG);
                            } else if is_lit {
                                let bidx = ex >> 24;
                                let comp_a = ex & 0x00FF_FFFF;
                                let c2 = lit_2b_row + bidx;
                                if wide {
                                    ws.edges_out[ai] = comp_a;
                                    ws.extra_out[ai] = c2;
                                } else {
                                    ws.edges_out[ai] = (c2 << bits) | comp_a;
                                }
                            } else {
                                let bidx = (ex >> 24) as usize;
                                let comp_a = ex & 0x00FF_FFFF;
                                let lit_code = u32::from(b_byte_of[bidx]);
                                let new_esc = ws.edges_out.len() as u32;
                                if wide {
                                    ws.edges_out.push(comp_a);
                                    ws.extra_out.push(lit_code);
                                    ws.edges_out[ai] = new_esc;
                                } else {
                                    ws.edges_out.push((lit_code << bits) | comp_a);
                                    ws.edges_out[ai] = pack | new_esc;
                                }
                            }
                        }
                    }
                }
            }
            k = bend;
        }
    }

    let m_new = ws.edges_out.len();
    assert!(m_new <= m_bound, "m_new={m_new} exceeded m_bound={m_bound}");
    (m_new, mark_a, bits, wide)
}

fn spell_standard(
    edges: &[u32],
    extra: &[u32],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
    mark: u32,
    bits: u32,
    wide: bool,
    out: &mut [u8],
) -> usize {
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let mut cur = mark;
    let mut w = 0usize;
    for _ in 0..m {
        let e = edges[cur as usize];
        let code = if wide {
            extra[cur as usize] as usize
        } else {
            (e >> bits) as usize
        };
        let len = lens[code];
        if len == LONG {
            let word = long_word(&inline16[code], spelling);
            out[w..w + word.len()].copy_from_slice(word);
            w += word.len();
        } else {
            out[w..w + INLINE].copy_from_slice(&inline16[code]);
            w += len as usize;
        }
        cur = e & mask;
    }
    debug_assert_eq!(cur, mark);
    w
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("corpora/wikidata.bz2");
    let out_dir = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("research/atlas-pricing/results");

    eprintln!("Loading 233 Open Wikidata blocks from {corpus}...");
    let blocks = load_prepared_blocks(corpus);
    assert_eq!(blocks.len(), 233);
    let total_m: u64 = blocks.iter().map(|b| b.m as u64).sum();
    let max_n = blocks.iter().map(|b| b.n).max().unwrap();
    let mut out_buf = vec![0u8; max_n + INLINE + 64];

    // Prebuild baseline wired edges + measure baseline wire, 8-lane chase, and spell
    let mut base_edges_all: Vec<(Vec<u32>, Vec<u32>, u32, u32, bool)> = Vec::with_capacity(233);
    let mut tmp_e = Vec::new();
    let mut tmp_x = Vec::new();
    let mut base_wire_rs = Vec::new();
    for r in 0..9 {
        let t0 = Instant::now();
        let mut sink = 0u64;
        if r == 0 {
            base_edges_all.clear();
        }
        for blk in &blocks {
            let (bits, wide) = wire_baseline(blk, &mut tmp_e, &mut tmp_x);
            sink ^= u64::from(tmp_e[blk.mark as usize]);
            if r == 0 {
                let ex = if wide { tmp_x[..blk.m].to_vec() } else { Vec::new() };
                base_edges_all.push((tmp_e[..blk.m].to_vec(), ex, blk.mark, bits, wide));
            }
        }
        black_box(sink);
        base_wire_rs.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    base_wire_rs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let base_wire_ms = base_wire_rs[4];

    let bench_8lane = |graphs: &[(Vec<u32>, u32, u32)]| -> f64 {
        let mut rs = Vec::new();
        let mut sink = 0u64;
        for _ in 0..9 {
            let t0 = Instant::now();
            for (edges, start, mask) in graphs {
                let m = edges.len();
                if m < 16 {
                    continue;
                }
                let stride = m / 8;
                let mut p0 = *start;
                let mut p1 = (p0 + stride as u32) % (m as u32);
                let mut p2 = (p1 + stride as u32) % (m as u32);
                let mut p3 = (p2 + stride as u32) % (m as u32);
                let mut p4 = (p3 + stride as u32) % (m as u32);
                let mut p5 = (p4 + stride as u32) % (m as u32);
                let mut p6 = (p5 + stride as u32) % (m as u32);
                let mut p7 = (p6 + stride as u32) % (m as u32);
                let mk = *mask;
                for _ in 0..stride {
                    p0 = edges[p0 as usize] & mk;
                    p1 = edges[p1 as usize] & mk;
                    p2 = edges[p2 as usize] & mk;
                    p3 = edges[p3 as usize] & mk;
                    p4 = edges[p4 as usize] & mk;
                    p5 = edges[p5 as usize] & mk;
                    p6 = edges[p6 as usize] & mk;
                    p7 = edges[p7 as usize] & mk;
                }
                sink ^= u64::from(p0 ^ p1 ^ p2 ^ p3 ^ p4 ^ p5 ^ p6 ^ p7);
            }
            rs.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        black_box(sink);
        rs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        rs[4]
    };

    let base_chase_in: Vec<(Vec<u32>, u32, u32)> = base_edges_all
        .iter()
        .map(|(e, _, mk, bits, _)| (e.clone(), *mk, (1u32 << *bits) - 1))
        .collect();
    let base_chase_ms = bench_8lane(&base_chase_in);

    // Measure baseline 1-lane chase+spell
    let mut base_spell_rs = Vec::new();
    for _ in 0..5 {
        let t0 = Instant::now();
        let mut sink = 0usize;
        for (bi, blk) in blocks.iter().enumerate() {
            let (ref e, ref ex, mk, bits, wide) = base_edges_all[bi];
            sink += spell_standard(e, ex, &blk.inline16, &blk.lens, &blk.spelling, mk, bits, wide, &mut out_buf);
        }
        black_box(sink);
        base_spell_rs.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    base_spell_rs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let base_spell_ms = base_spell_rs[2];

    eprintln!(
        "BASELINE VM medians: wire={base_wire_ms:.2} ms, 8L-chase={base_chase_ms:.2} ms, 1L-chase+spell={base_spell_ms:.2} ms"
    );

    let mut f_out = File::create(format!("{out_dir}/fbucket-1hop-233.tsv")).unwrap();
    writeln!(
        f_out,
        "k_bytes\tm_new\tdelta_m_pct\tl1_miss_8l\tl2_miss_8l\twide_blks\tvm_base_wire_ms\tvm_skip_wire_ms\tvm_extra_wire_ms\tvm_base_chase_ms\tvm_skip_chase_ms\tvm_base_cs_ms\tvm_skip_cs_ms\texact_ok"
    )
    .unwrap();

    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();
    let mut ws = SkipWs::new();

    for &k_bytes in &[1usize, 2, 4, 6, 8, 10, 12, 16, 20, 24] {
        let mut wire_rs = Vec::new();
        let mut built: Vec<(Vec<u32>, Vec<u32>, Vec<[u8; INLINE]>, Vec<u8>, u32, u32, bool)> =
            Vec::with_capacity(233);
        let mut m_new_tot = 0u64;
        let mut l1_tot = 0u64;
        let mut l2_tot = 0u64;
        let mut wide_blks = 0usize;
        let mut exact_ok = 0usize;

        for r in 0..9 {
            let t0 = Instant::now();
            let mut sink = 0u64;
            if r == 0 {
                built.clear();
            }
            for blk in &blocks {
                let (m_new, mark_a, bits, wide) = wire_fbucket_1hop(blk, k_bytes, &mut ws);
                sink ^= u64::from(ws.edges_out[mark_a as usize]);
                if r == 0 {
                    let wlen = spell_standard(
                        &ws.edges_out,
                        &ws.extra_out,
                        &ws.inline_ext,
                        &ws.lens_ext,
                        &blk.spelling,
                        mark_a,
                        bits,
                        wide,
                        &mut out_buf,
                    );
                    if wlen == blk.n && fnv1a(&out_buf[..wlen]) == blk.ref_hash {
                        exact_ok += 1;
                    }
                    let mask = (1u32 << bits) - 1;
                    let (m1, m2) = sim_8lane(&ws.edges_out, mask, mark_a, &mut l1, &mut l2);
                    m_new_tot += m_new as u64;
                    l1_tot += m1;
                    l2_tot += m2;
                    if wide {
                        wide_blks += 1;
                    }
                    built.push((
                        ws.edges_out.clone(),
                        if wide { ws.extra_out.clone() } else { Vec::new() },
                        ws.inline_ext.clone(),
                        ws.lens_ext.clone(),
                        mark_a,
                        bits,
                        wide,
                    ));
                }
            }
            black_box(sink);
            wire_rs.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        wire_rs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let skip_wire_ms = wire_rs[4];

        let chase_in: Vec<(Vec<u32>, u32, u32)> = built
            .iter()
            .map(|(e, _, _, _, mk, bits, _)| (e.clone(), *mk, (1u32 << *bits) - 1))
            .collect();
        let skip_chase_ms = bench_8lane(&chase_in);

        let mut spell_rs = Vec::new();
        for _ in 0..5 {
            let t0 = Instant::now();
            let mut sink = 0usize;
            for (bi, blk) in blocks.iter().enumerate() {
                let (ref e, ref ex, ref inl, ref lns, mk, bits, wide) = built[bi];
                sink += spell_standard(e, ex, inl, lns, &blk.spelling, mk, bits, wide, &mut out_buf);
            }
            black_box(sink);
            spell_rs.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        spell_rs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let skip_spell_ms = spell_rs[2];

        let dm_pct = 100.0 * (m_new_tot as f64 / total_m as f64 - 1.0);
        let l1r = l1_tot as f64 / m_new_tot as f64;
        let l2r = l2_tot as f64 / m_new_tot as f64;
        let extra_wire = skip_wire_ms - base_wire_ms;
        eprintln!(
            "K={k_bytes:2} m={:10} ({:+5.1}%) L2={:4.1}% wide={:3} wire={:5.1}->{:6.1} (+{:5.1}ms) 8L={:5.1}->{:5.1}ms 1L_cs={:5.1}->{:5.1}ms exact={}/233",
            m_new_tot, dm_pct, l2r * 100.0, wide_blks, base_wire_ms, skip_wire_ms, extra_wire,
            base_chase_ms, skip_chase_ms, base_spell_ms, skip_spell_ms, exact_ok
        );
        writeln!(
            f_out,
            "{k_bytes}\t{m_new_tot}\t{dm_pct:.3}\t{l1r:.6}\t{l2r:.6}\t{wide_blks}\t{base_wire_ms:.2}\t{skip_wire_ms:.2}\t{extra_wire:.2}\t{base_chase_ms:.2}\t{skip_chase_ms:.2}\t{base_spell_ms:.2}\t{skip_spell_ms:.2}\t{exact_ok}"
        )
        .unwrap();
    }
    eprintln!("Done! Wrote fbucket-1hop-233.tsv.");
}
