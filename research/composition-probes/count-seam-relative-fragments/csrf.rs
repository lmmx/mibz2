#![forbid(unsafe_code)]

use crate::counts::CountCandidate;
use crate::crc_combine::{
    combine_state, extend_byte, extend_repeat, fold_contiguous, zero_crc, CarryFold,
};
use mibz2::Kernels;
use std::time::{Duration, Instant};

pub const OPEN_LIMIT: u32 = 16;
const STRIDE_ANCHORS: usize = 16;
const INLINE: usize = 16;
const LONG: u8 = 0xFF;
const PAGE: usize = 64;
const TERMINAL: u16 = 256;
const TAG: u32 = 1 << 31;

/// OpenCells two-tier admission constants matching `src/open.rs`.
const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M: u32 = 256_000;
const DENSE_M_RATIO: (u64, u64) = (27, 100);
const DENSE_STRIPS: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CsrfError {
    TruncatedRle1,
    CrcMismatch { expected: u32, got: u32 },
    InvalidCycle,
}

/// One piece inside a bounded segment (normally 1 piece per segment; extra micro-pieces ONLY
/// when a count candidate falls within the `ambig_limit` seam shadow at the start of a segment).
#[derive(Clone, Copy, Debug, Default)]
pub struct SegPiece {
    /// Byte offset inside the segment's buffer (`frag_bufs[buf_idx]`).
    pub buf_off: u32,
    /// Expanded byte length of this piece's body (already RLE1-expanded for deterministic counts!).
    pub body_len: u32,
    /// Raw pre-RLE1 byte span covered by this piece (including `first_byte` if `is_ambig_count`).
    pub raw_len: u32,
    /// Zero-initialized CRC of `frag_bufs[buf_idx][buf_off .. buf_off + body_len]`.
    pub body_crc: u32,
    /// True iff this piece begins at an ambiguous seam-shadow count candidate (`raw_pos < ambig_limit`).
    pub is_ambig_count: bool,
    pub rep_byte: u8,
    pub first_byte: u8,
    /// Last deterministically-accepted count position relative to the start of this piece's raw span
    /// (u32::MAX if no deterministic count was accepted inside this piece).
    pub last_det_acc_rel: u32,
    pub det_accepted: u32,
    pub det_suppressed: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SegmentDesc {
    pub next_seg: u32,
    pub buf_idx: u32,
    pub piece_start: u32,
    pub piece_count: u32,
    pub total_raw_len: u32,
    pub starts_at_count: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum DeliveryOp {
    Slice { buf_idx: u32, off: u32, len: u32 },
    Byte(u8),
    Fill { byte: u8, count: u8 },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BlockPhaseTimings {
    pub graph_build: Duration,
    pub frag_emit_and_crc: Duration,
    pub seam_settle: Duration,
    pub used_open: bool,
    pub num_segments: usize,
    pub num_pieces: usize,
    pub accepted_counts: usize,
    pub suppressed_counts: usize,
    pub ambig_seam_counts: usize,
    pub retained_rows: usize,
    pub thick_strips: usize,
}

#[derive(Clone, Copy)]
struct TagMeta {
    node: u32,
    /// Anchor segment id (0..num_segs), or u16::MAX if count-only.
    seg_id: u16,
    is_count: bool,
    rep_byte: u8,
}

/// Reusable per-worker segment buffer pool (at most 16 buffers!) and Open/Non-Open scratch.
#[derive(Default)]
pub struct CsrfWorker {
    /// Reusable per-segment buffers (<= 16 buffers total, ~900 KiB combined, L2/L3-hot).
    pub frag_bufs: Vec<Vec<u8>>,
    pub segments: Vec<SegmentDesc>,
    pub pieces: Vec<SegPiece>,
    pub ops: Vec<DeliveryOp>,
    // Open builder scratch
    strips: Vec<Strip>,
    image_order: Vec<u32>,
    tiles: Vec<Tile>,
    directory: Vec<u32>,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    offsets: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    // Non-Open forward Psi table scratch
    psi: Vec<u32>,
    // Anchor + count tag metadata (sorted by `node` for O(log |T|) lookup ONLY at tagged hits!)
    seg_start_nodes: Vec<u32>,
    seg_starts_at_count: Vec<bool>,
    seg_start_rep: Vec<u8>,
    tags_sorted: Vec<TagMeta>,
    // Contiguous delivery scratch
    pub contig_out: Vec<u8>,
}

#[derive(Clone, Copy)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

#[derive(Clone, Copy)]
struct Tile {
    end: u32,
    delta: u32,
    symbol: u16,
}

#[derive(Clone, Copy)]
struct Band {
    end: u32,
    dst: u32,
    code: u32,
}

#[derive(Clone, Copy)]
struct ForcedCut {
    row: u32,
    is_mark: bool,
    is_count: bool,
    rep_byte: u8,
}

#[inline]
fn open_cap(records_len: usize, n: usize, p: u32) -> Option<(u32, usize)> {
    if n < 4096 || n > 900_000 || p as usize >= n {
        return None;
    }
    if records_len * 64 >= n && records_len * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
        Some((u32::MAX, usize::MAX))
    } else if records_len * 64 >= n && records_len * OPEN_BAND.1 < n * OPEN_BAND.0 {
        let m_cap = DENSE_M.min((n as u64 * DENSE_M_RATIO.0 / DENSE_M_RATIO.1) as u32);
        Some((m_cap, DENSE_STRIPS))
    } else {
        None
    }
}

#[inline]
fn build_forced_cuts(p: u32, candidates: &[CountCandidate]) -> Vec<ForcedCut> {
    let mut forced = Vec::with_capacity(candidates.len() + 1);
    let mut inserted_p = false;
    for &c in candidates {
        if !inserted_p && p < c.row {
            forced.push(ForcedCut {
                row: p,
                is_mark: true,
                is_count: false,
                rep_byte: 0,
            });
            inserted_p = true;
        }
        if c.row == p {
            forced.push(ForcedCut {
                row: p,
                is_mark: true,
                is_count: true,
                rep_byte: c.rep_byte,
            });
            inserted_p = true;
        } else {
            forced.push(ForcedCut {
                row: c.row,
                is_mark: false,
                is_count: true,
                rep_byte: c.rep_byte,
            });
        }
    }
    if !inserted_p {
        forced.push(ForcedCut {
            row: p,
            is_mark: true,
            is_count: false,
            rep_byte: 0,
        });
    }
    forced
}

#[inline]
fn visit_split_runs(
    records: &[u16],
    forced: &[ForcedCut],
    limit: u32,
    mut visit: impl FnMut(u8, u32, u32, bool),
) {
    let mut pos = 0u32;
    let mut i = 0usize;
    let mut fi = 0usize;
    let rlen = records.len();
    let flen = forced.len();
    while i < rlen {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut w = u32::from(rec & 0xFF);
        i += 1;
        while i < rlen && (records[i] >> 8) as u8 == c {
            w += u32::from(records[i] & 0xFF);
            i += 1;
        }
        let end = pos + w;
        if w <= limit {
            while fi < flen && forced[fi].row < end {
                fi += 1;
            }
            visit(c, pos, w, true);
        } else if fi >= flen || forced[fi].row >= end {
            visit(c, pos, w, false);
        } else {
            let mut cur = pos;
            while fi < flen && forced[fi].row < end {
                let r = forced[fi].row;
                if cur < r {
                    visit(c, cur, r - cur, false);
                }
                visit(c, r, 1, true);
                cur = r + 1;
                fi += 1;
            }
            if cur < end {
                visit(c, cur, end - cur, false);
            }
        }
        pos = end;
    }
}

impl CsrfWorker {
    fn ensure_frag_bufs(&mut self, need: usize) {
        if self.frag_bufs.len() < need {
            self.frag_bufs.resize_with(need, Vec::new);
        }
    }

    #[inline]
    fn lookup_tag(&self, node: u32) -> TagMeta {
        let idx = self
            .tags_sorted
            .binary_search_by_key(&node, |t| t.node)
            .expect("tagged node must exist in tags_sorted");
        self.tags_sorted[idx]
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_from_runs(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        n: u32,
        orig_ptr: u32,
        expected_crc: u32,
        candidates: &[CountCandidate],
        k: Kernels,
        force_open: bool,
    ) -> Result<(usize, BlockPhaseTimings), CsrfError> {
        let mut timing = BlockPhaseTimings::default();
        if n == 0 {
            self.ops.clear();
            return Ok((0, timing));
        }

        let cap = if force_open && n <= 900_000 && orig_ptr < n {
            Some((u32::MAX, usize::MAX))
        } else {
            open_cap(records.len(), n as usize, orig_ptr)
        };

        let forced = build_forced_cuts(orig_ptr, candidates);

        if let Some((m_cap, strips_cap)) = cap {
            let t0 = Instant::now();
            if let Some((m, bits, wide)) =
                self.build_open_graph(records, counts, n, &forced, m_cap, strips_cap)
            {
                timing.graph_build = t0.elapsed();
                timing.used_open = true;
                timing.retained_rows = m as usize;
                timing.thick_strips = self.strips.len();
                timing.num_segments = self.seg_start_nodes.len();

                let t1 = Instant::now();
                self.emit_open_segments_v2(bits, wide, k);
                timing.frag_emit_and_crc = t1.elapsed();
                timing.num_pieces = self.pieces.len();

                let t2 = Instant::now();
                let (exp_len, acc, sup, amb) = self.settle_and_verify(n as usize, expected_crc)?;
                timing.seam_settle = t2.elapsed();
                timing.accepted_counts = acc;
                timing.suppressed_counts = sup;
                timing.ambig_seam_counts = amb;
                return Ok((exp_len, timing));
            }
        }

        let t0 = Instant::now();
        self.build_non_open_from_runs(records, counts, n, &forced);
        timing.graph_build = t0.elapsed();
        timing.used_open = false;
        timing.num_segments = self.seg_start_nodes.len();

        let t1 = Instant::now();
        self.emit_psi_segments_v2(n as usize, k);
        timing.frag_emit_and_crc = t1.elapsed();
        timing.num_pieces = self.pieces.len();

        let t2 = Instant::now();
        let (exp_len, acc, sup, amb) = self.settle_and_verify(n as usize, expected_crc)?;
        timing.seam_settle = t2.elapsed();
        timing.accepted_counts = acc;
        timing.suppressed_counts = sup;
        timing.ambig_seam_counts = amb;
        Ok((exp_len, timing))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn decode_from_column(
        &mut self,
        l: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        expected_crc: u32,
        candidates: &[CountCandidate],
        k: Kernels,
    ) -> Result<(usize, BlockPhaseTimings), CsrfError> {
        let mut timing = BlockPhaseTimings::default();
        let n = l.len() as u32;
        if n == 0 {
            self.ops.clear();
            return Ok((0, timing));
        }
        let forced = build_forced_cuts(orig_ptr, candidates);
        let t0 = Instant::now();
        self.build_non_open_from_column(l, counts, n, &forced);
        timing.graph_build = t0.elapsed();
        timing.used_open = false;
        timing.num_segments = self.seg_start_nodes.len();

        let t1 = Instant::now();
        self.emit_psi_segments_v2(n as usize, k);
        timing.frag_emit_and_crc = t1.elapsed();
        timing.num_pieces = self.pieces.len();

        let t2 = Instant::now();
        let (exp_len, acc, sup, amb) = self.settle_and_verify(n as usize, expected_crc)?;
        timing.seam_settle = t2.elapsed();
        timing.accepted_counts = acc;
        timing.suppressed_counts = sup;
        timing.ambig_seam_counts = amb;
        Ok((exp_len, timing))
    }

    #[inline]
    pub fn deliver_slice_fold(&self, init_acc: u64) -> u64 {
        let mut cf = CarryFold::new(init_acc);
        for &op in &self.ops {
            match op {
                DeliveryOp::Slice { buf_idx, off, len } => {
                    let b = &self.frag_bufs[buf_idx as usize];
                    let s = off as usize;
                    cf.push_slice(&b[s..s + len as usize]);
                }
                DeliveryOp::Byte(byte) => cf.push_slice(&[byte]),
                DeliveryOp::Fill { byte, count } => cf.push_repeat(byte, count as usize),
            }
        }
        cf.finish_block()
    }

    pub fn scatter_contiguous(&mut self, expanded_len: usize) {
        self.contig_out.resize(expanded_len, 0);
        let mut dst = 0usize;
        for &op in &self.ops {
            match op {
                DeliveryOp::Slice { buf_idx, off, len } => {
                    let s = off as usize;
                    let l = len as usize;
                    self.contig_out[dst..dst + l]
                        .copy_from_slice(&self.frag_bufs[buf_idx as usize][s..s + l]);
                    dst += l;
                }
                DeliveryOp::Byte(byte) => {
                    self.contig_out[dst] = byte;
                    dst += 1;
                }
                DeliveryOp::Fill { byte, count } => {
                    let c = count as usize;
                    self.contig_out[dst..dst + c].fill(byte);
                    dst += c;
                }
            }
        }
        debug_assert_eq!(dst, expanded_len);
    }

    #[inline]
    pub fn deliver_contig_fold(&self, init_acc: u64) -> u64 {
        fold_contiguous(init_acc, &self.contig_out)
    }

    /// Build Count-Seam-Aware Open retained graph directly from `Runs::records()` + `forced`.
    /// Segment 0 always starts at `mark_node`. Up to 15 additional stride anchors form segments
    /// 1..15, avoiding count-candidate nodes whenever possible.
    fn build_open_graph(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        n: u32,
        forced: &[ForcedCut],
        m_cap: u32,
        strips_cap: usize,
    ) -> Option<(u32, u32, bool)> {
        let mut first = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            first[a] = sum;
            sum += counts[a];
        }

        self.strips.clear();
        let mut thin = [0u32; 256];
        let mut thick_seen = [0u32; 256];
        let mut thick_cnt = [0u32; 256];
        let mut m = 0u32;
        let mut fi = 0usize;
        let mut mark_node = 0u32;
        let mut mark_is_count = false;
        let mut mark_rep = 0u8;
        self.tags_sorted.clear();

        let mut exceeded = false;
        visit_split_runs(records, forced, OPEN_LIMIT, |c, pos, w, keep| {
            if exceeded {
                return;
            }
            let a = usize::from(c);
            if keep {
                let end = pos + w;
                while fi < forced.len() && forced[fi].row < end {
                    let fc = forced[fi];
                    let node = m + (fc.row - pos);
                    if fc.is_mark {
                        mark_node = node;
                        mark_is_count = fc.is_count;
                        mark_rep = fc.rep_byte;
                        self.tags_sorted.push(TagMeta {
                            node,
                            seg_id: 0,
                            is_count: fc.is_count,
                            rep_byte: fc.rep_byte,
                        });
                    } else {
                        self.tags_sorted.push(TagMeta {
                            node,
                            seg_id: u16::MAX,
                            is_count: true,
                            rep_byte: fc.rep_byte,
                        });
                    }
                    fi += 1;
                }
                thin[a] += w;
                m += w;
                if m > m_cap {
                    exceeded = true;
                }
            } else {
                let to = first[a] + thin[a] + thick_seen[a];
                self.strips.push(Strip {
                    from: pos,
                    to,
                    width: w,
                    byte: c,
                });
                thick_seen[a] += w;
                thick_cnt[a] += 1;
                if self.strips.len() > strips_cap {
                    exceeded = true;
                }
            }
        });
        if exceeded || m == 0 {
            return None;
        }
        debug_assert_eq!(fi, forced.len());

        // Counting-sort strips into F-image order.
        let ns = self.strips.len();
        let mut write = [0u32; 256];
        let mut ssum = 0u32;
        for a in 0..256 {
            write[a] = ssum;
            ssum += thick_cnt[a];
        }
        self.image_order.resize(ns, 0);
        self.tiles.clear();
        let mut last_x = 0u32;
        let mut retained_x = 0u32;
        for (i, &s) in self.strips.iter().enumerate() {
            let a = usize::from(s.byte);
            self.image_order[write[a] as usize] = i as u32;
            write[a] += 1;
            if s.from > last_x {
                self.tiles.push(Tile {
                    end: s.from,
                    delta: retained_x.wrapping_sub(last_x),
                    symbol: TERMINAL,
                });
                retained_x += s.from - last_x;
            }
            last_x = s.from + s.width;
            self.tiles.push(Tile {
                end: last_x,
                delta: s.to.wrapping_sub(s.from),
                symbol: u16::from(s.byte),
            });
        }
        if last_x < n {
            self.tiles.push(Tile {
                end: n,
                delta: retained_x.wrapping_sub(last_x),
                symbol: TERMINAL,
            });
        }
        self.directory.clear();
        let mut ti = 0usize;
        for x in (0..n).step_by(PAGE) {
            while self.tiles[ti].end <= x {
                ti += 1;
            }
            self.directory.push(ti as u32);
        }

        // Trace bands across all 256 F-buckets.
        self.bands.clear();
        self.spelling.clear();
        self.offsets.clear();
        self.offsets.push(0);
        let mut cursors = [0usize; 256];
        let (mut k_acc, mut si) = (0u32, 0usize);
        for a in 0..256 {
            cursors[a] = self.bands.len();
            let mut x = first[a];
            let end_a = write[a] as usize;
            while si < end_a {
                let s = self.strips[self.image_order[si] as usize];
                self.trace_interval(x, s.to, a as u8, &mut k_acc);
                x = s.to + s.width;
                si += 1;
            }
            self.trace_interval(x, first[a] + counts[a], a as u8, &mut k_acc);
        }
        debug_assert_eq!(k_acc, m);

        // Build inline16 + lens table.
        let n_words = 256 + (self.offsets.len() - 1);
        self.inline16.clear();
        self.lens.clear();
        self.inline16.reserve(n_words);
        self.lens.reserve(n_words);
        for b in 0..256u16 {
            let mut w = [0u8; INLINE];
            w[0] = b as u8;
            self.inline16.push(w);
            self.lens.push(1);
        }
        for wi in 0..(self.offsets.len() - 1) {
            let s = self.offsets[wi] as usize;
            let e = self.offsets[wi + 1] as usize;
            let len = e - s;
            let mut w = [0u8; INLINE];
            if len <= INLINE {
                w[..len].copy_from_slice(&self.spelling[s..e]);
                self.inline16.push(w);
                self.lens.push(len as u8);
            } else {
                w[0..4].copy_from_slice(&(s as u32).to_le_bytes());
                w[4..8].copy_from_slice(&(len as u32).to_le_bytes());
                self.inline16.push(w);
                self.lens.push(LONG);
            }
        }

        // Wire forward edges.
        let bits = (u32::BITS - (m.saturating_sub(1)).leading_zeros()).max(1);
        let wide = n_words - 1 > ((u32::MAX >> 1) >> bits) as usize;
        self.edges.resize(m as usize, 0);
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        let mut stream = [0u32; 256];
        let mut tsum = 0u32;
        for a in 0..256 {
            stream[a] = tsum;
            tsum += thin[a];
        }
        let mut j = 0u32;
        visit_split_runs(records, forced, OPEN_LIMIT, |c, _, w, keep| {
            if !keep {
                return;
            }
            let a = usize::from(c);
            let mut z = stream[a];
            let end = z + w;
            while z < end {
                let ci = cursors[a];
                let b = self.bands[ci];
                let bstart = if ci == 0 { 0 } else { self.bands[ci - 1].end };
                let span = (end.min(b.end) - z) as usize;
                let dest = (b.dst + (z - bstart)) as usize;
                let bcode = b.code;
                if wide {
                    self.extra[dest..dest + span].fill(bcode);
                    let mut val = j;
                    for e in &mut self.edges[dest..dest + span] {
                        *e = val;
                        val += 1;
                    }
                } else {
                    let mut val = (bcode << bits) | j;
                    for e in &mut self.edges[dest..dest + span] {
                        *e = val;
                        val += 1;
                    }
                }
                j += span as u32;
                z += span as u32;
                if z == b.end {
                    cursors[a] += 1;
                }
            }
            stream[a] = end;
        });

        // Build segment anchor list (always <= 16 segments; segment 0 is mark_node).
        self.seg_start_nodes.clear();
        self.seg_starts_at_count.clear();
        self.seg_start_rep.clear();
        self.seg_start_nodes.push(mark_node);
        self.seg_starts_at_count.push(mark_is_count);
        self.seg_start_rep.push(mark_rep);

        // Sort tags so we can avoid colliding stride anchors with existing count tags.
        self.tags_sorted.sort_unstable_by_key(|t| t.node);
        if m >= 256 {
            for k_a in 1..STRIDE_ANCHORS {
                let mut cand = ((mark_node as u64
                    + (k_a as u64 * m as u64) / STRIDE_ANCHORS as u64)
                    % m as u64) as u32;
                // Nudge slightly if `cand` collides with an existing tag (so anchors rarely sit on counts).
                let mut found_clean = false;
                for _ in 0..8 {
                    if self
                        .tags_sorted
                        .binary_search_by_key(&cand, |t| t.node)
                        .is_err()
                    {
                        found_clean = true;
                        break;
                    }
                    cand = (cand + 1) % m;
                }
                if found_clean {
                    let sid = self.seg_start_nodes.len() as u16;
                    self.seg_start_nodes.push(cand);
                    self.seg_starts_at_count.push(false);
                    self.seg_start_rep.push(0);
                    self.tags_sorted.push(TagMeta {
                        node: cand,
                        seg_id: sid,
                        is_count: false,
                        rep_byte: 0,
                    });
                    self.tags_sorted.sort_unstable_by_key(|t| t.node);
                }
            }
        }

        // Tag every anchor AND count node with single bit 31 in `edges`.
        for t in &self.tags_sorted {
            self.edges[t.node as usize] |= TAG;
        }

        Some((m, bits, wide))
    }

    fn trace_interval(&mut self, mut x0: u32, end: u32, c: u8, k_acc: &mut u32) {
        while x0 < end {
            let mut width = end - x0;
            let mut x = x0;
            let start = self.spelling.len();
            let exit = loop {
                let mut q = self.directory[x as usize / PAGE] as usize;
                while x >= self.tiles[q].end {
                    q += 1;
                }
                let t = self.tiles[q];
                width = width.min(t.end - x);
                x = x.wrapping_add(t.delta);
                if t.symbol == TERMINAL {
                    break x;
                }
                self.spelling.push(t.symbol as u8);
            };
            let height = self.spelling.len() - start;
            let code = if height == 0 {
                u32::from(c)
            } else {
                self.spelling[start..].reverse();
                self.spelling.push(c);
                self.offsets.push(self.spelling.len() as u32);
                254 + self.offsets.len() as u32
            };
            self.bands.push(Band {
                end: *k_acc + width,
                dst: exit,
                code,
            });
            *k_acc += width;
            x0 += width;
        }
    }

    /// True 4-lane hardware MLP bounded-segment emission with in-place sparse RLE1 expansion
    /// and exact `ambig_limit` seam-shadow splitting (<= 16 segments per block, <= 16 buffers).
    fn emit_open_segments_v2(&mut self, bits: u32, wide: bool, k: Kernels) {
        let num_segs = self.seg_start_nodes.len();
        self.ensure_frag_bufs(num_segs);
        self.segments.resize(num_segs, SegmentDesc::default());
        self.pieces.clear();

        let mask = (1u32 << bits) - 1;

        struct LaneState {
            active: bool,
            sid: usize,
            node: u32,
            /// Preloaded `edges[node]` (with TAG bit intact for next-iteration check!).
            edge: u32,
            buf: Vec<u8>,
            pos: usize,
            /// Net byte delta `(expanded_pos - raw_pos)` applied in this segment so far;
            /// updated ONLY at sparse count hits so `raw_pos == (pos as isize - delta_exp) as usize`
            /// with ZERO per-step arithmetic in the 4-lane hot loop!
            delta_exp: isize,
            /// Uncertainty horizon: any count candidate with `raw_pos < ambig_limit` is split into
            /// a seam-resolved micro-piece; once `raw_pos >= ambig_limit`, counts expand in-place!
            ambig_limit: usize,
            next_det_elig: usize,
            // Current open piece state inside `buf`:
            piece_buf_off: usize,
            piece_raw_start: usize,
            piece_is_ambig: bool,
            piece_rep: u8,
            piece_first: u8,
            piece_last_det_rel: u32,
            piece_det_acc: u32,
            piece_det_sup: u32,
            pieces: Vec<SegPiece>,
        }

        let init_lane = |sid: usize,
                         buf: Vec<u8>,
                         start_node: u32,
                         starts_at_count: bool,
                         start_rep: u8,
                         edges: &[u32],
                         extra: &[u32],
                         inline16: &[[u8; INLINE]],
                         lens: &[u8],
                         spelling: &[u8],
                         bits: u32,
                         wide: bool,
                         mask: u32|
         -> LaneState {
            let mut b = buf;
            if b.len() < 65_536 {
                b.resize(65_536, 0);
            }
            let e_raw = edges[start_node as usize] & !TAG;
            let (code, nxt) = if wide {
                (extra[start_node as usize] as usize, e_raw)
            } else {
                ((e_raw >> bits) as usize, e_raw & mask)
            };
            let mut pos = 0usize;
            let mut first_byte = 0u8;
            let delta_exp = if starts_at_count {
                first_byte = first_byte_of_code(code, inline16, lens, spelling);
                let _ = append_word_skip1(&mut b, &mut pos, code, inline16, lens, spelling);
                -1isize // skipped 1 raw byte (first_byte)
            } else {
                append_word_fast(&mut b, &mut pos, code, inline16, lens, spelling);
                0isize
            };
            let next_edge = edges[nxt as usize];
            LaneState {
                active: true,
                sid,
                node: nxt,
                edge: next_edge,
                buf: b,
                pos,
                delta_exp,
                ambig_limit: if starts_at_count { 5 } else { 4 },
                next_det_elig: 4,
                piece_buf_off: 0,
                piece_raw_start: 0,
                piece_is_ambig: starts_at_count,
                piece_rep: start_rep,
                piece_first: first_byte,
                piece_last_det_rel: u32::MAX,
                piece_det_acc: 0,
                piece_det_sup: 0,
                pieces: Vec::with_capacity(4),
            }
        };

        let mut next_sid = 0usize;
        let mut lanes: Vec<LaneState> = Vec::with_capacity(4);
        for _ in 0..num_segs.min(4) {
            let sid = next_sid;
            next_sid += 1;
            let buf = std::mem::take(&mut self.frag_bufs[sid]);
            lanes.push(init_lane(
                sid,
                buf,
                self.seg_start_nodes[sid],
                self.seg_starts_at_count[sid],
                self.seg_start_rep[sid],
                &self.edges,
                &self.extra,
                &self.inline16,
                &self.lens,
                &self.spelling,
                bits,
                wide,
                mask,
            ));
        }

        let mut remaining = num_segs;
        while remaining > 0 {
            // 1. Handle any lane currently sitting on a tagged node (anchor or count candidate!).
            for lane in &mut lanes {
                if !lane.active {
                    continue;
                }
                while lane.active && (lane.edge & TAG) != 0 {
                    let cur_raw_pos = (lane.pos as isize - lane.delta_exp) as usize;
                    let tag = self.lookup_tag(lane.node);
                    if tag.seg_id != u16::MAX {
                        // Hit an ANCHOR: segment `lane.sid` is COMPLETE!
                        let body = &lane.buf[lane.piece_buf_off..lane.pos];
                        let body_crc = zero_crc(body, k);
                        lane.pieces.push(SegPiece {
                            buf_off: lane.piece_buf_off as u32,
                            body_len: body.len() as u32,
                            raw_len: (cur_raw_pos - lane.piece_raw_start) as u32,
                            body_crc,
                            is_ambig_count: lane.piece_is_ambig,
                            rep_byte: lane.piece_rep,
                            first_byte: lane.piece_first,
                            last_det_acc_rel: lane.piece_last_det_rel,
                            det_accepted: lane.piece_det_acc,
                            det_suppressed: lane.piece_det_sup,
                        });
                        let p_start = self.pieces.len() as u32;
                        self.pieces.extend_from_slice(&lane.pieces);
                        let p_cnt = lane.pieces.len() as u32;
                        let sid = lane.sid;
                        lane.buf.truncate(lane.pos);
                        self.frag_bufs[sid] = std::mem::take(&mut lane.buf);
                        self.segments[sid] = SegmentDesc {
                            next_seg: u32::from(tag.seg_id),
                            buf_idx: sid as u32,
                            piece_start: p_start,
                            piece_count: p_cnt,
                            total_raw_len: cur_raw_pos as u32,
                            starts_at_count: self.seg_starts_at_count[sid],
                        };
                        remaining -= 1;
                        if next_sid < num_segs {
                            let nsid = next_sid;
                            next_sid += 1;
                            let buf = std::mem::take(&mut self.frag_bufs[nsid]);
                            *lane = init_lane(
                                nsid,
                                buf,
                                self.seg_start_nodes[nsid],
                                self.seg_starts_at_count[nsid],
                                self.seg_start_rep[nsid],
                                &self.edges,
                                &self.extra,
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                                bits,
                                wide,
                                mask,
                            );
                        } else {
                            lane.active = false;
                        }
                    } else {
                        // Hit a COUNT-ONLY node inside this segment!
                        let e_clean = lane.edge & !TAG;
                        let (code, nxt) = if wide {
                            (self.extra[lane.node as usize] as usize, e_clean)
                        } else {
                            ((e_clean >> bits) as usize, e_clean & mask)
                        };
                        if cur_raw_pos < lane.ambig_limit {
                            // Rare seam-shadow count: close current piece and start new ambiguous piece!
                            let body = &lane.buf[lane.piece_buf_off..lane.pos];
                            let body_crc = zero_crc(body, k);
                            lane.pieces.push(SegPiece {
                                buf_off: lane.piece_buf_off as u32,
                                body_len: body.len() as u32,
                                raw_len: (cur_raw_pos - lane.piece_raw_start) as u32,
                                body_crc,
                                is_ambig_count: lane.piece_is_ambig,
                                rep_byte: lane.piece_rep,
                                first_byte: lane.piece_first,
                                last_det_acc_rel: lane.piece_last_det_rel,
                                det_accepted: lane.piece_det_acc,
                                det_suppressed: lane.piece_det_sup,
                            });
                            let fb = first_byte_of_code(
                                code,
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                            );
                            lane.piece_buf_off = lane.pos;
                            lane.piece_raw_start = cur_raw_pos;
                            lane.piece_is_ambig = true;
                            lane.piece_rep = tag.rep_byte;
                            lane.piece_first = fb;
                            lane.piece_last_det_rel = u32::MAX;
                            lane.piece_det_acc = 0;
                            lane.piece_det_sup = 0;
                            lane.ambig_limit = cur_raw_pos + 5;
                            lane.next_det_elig = cur_raw_pos + 5;
                            let _ = append_word_skip1(
                                &mut lane.buf,
                                &mut lane.pos,
                                code,
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                            );
                            lane.delta_exp -= 1;
                        } else if cur_raw_pos >= lane.next_det_elig {
                            // 99.98% FAST PATH: DETERMINISTICALLY ACCEPTED COUNT -> EXPAND IN PLACE!
                            let cnt = first_byte_of_code(
                                code,
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                            ) as usize;
                            if cnt > 0 {
                                let p = lane.pos;
                                if p + cnt + INLINE > lane.buf.len() {
                                    lane.buf.resize(
                                        (lane.buf.len() * 2).max(p + cnt + INLINE + 4096),
                                        0,
                                    );
                                }
                                lane.buf[p..p + cnt].fill(tag.rep_byte);
                                lane.pos = p + cnt;
                            }
                            let _ = append_word_skip1(
                                &mut lane.buf,
                                &mut lane.pos,
                                code,
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                            );
                            lane.delta_exp += cnt as isize - 1;
                            lane.piece_last_det_rel = (cur_raw_pos - lane.piece_raw_start) as u32;
                            lane.piece_det_acc += 1;
                            lane.next_det_elig = cur_raw_pos + 5;
                        } else {
                            // Deterministically SUPPRESSED overlap count -> emit normally!
                            append_word_fast(
                                &mut lane.buf,
                                &mut lane.pos,
                                code,
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                            );
                            lane.piece_det_sup += 1;
                        }
                        lane.node = nxt;
                        lane.edge = self.edges[nxt as usize];
                    }
                }
            }
            if remaining == 0 {
                break;
            }

            // 2. TRUE 4-LANE HARDWARE MLP HOT LOOP (zero TAG hits, zero extra loads, zero raw_pos math!).
            if !wide
                && lanes.len() == 4
                && lanes[0].active
                && lanes[1].active
                && lanes[2].active
                && lanes[3].active
            {
                let edges = &self.edges;
                let inline16 = &self.inline16;
                let lens = &self.lens;
                let spelling = &self.spelling;
                let (l01, l23) = lanes.split_at_mut(2);
                let (l0, l1) = l01.split_at_mut(1);
                let (l2, l3) = l23.split_at_mut(1);
                let (l0, l1, l2, l3) = (&mut l0[0], &mut l1[0], &mut l2[0], &mut l3[0]);

                let mut e0 = l0.edge;
                let mut e1 = l1.edge;
                let mut e2 = l2.edge;
                let mut e3 = l3.edge;

                loop {
                    let c0 = (e0 >> bits) as usize;
                    let n0 = e0 & mask;
                    let c1 = (e1 >> bits) as usize;
                    let n1 = e1 & mask;
                    let c2 = (e2 >> bits) as usize;
                    let n2 = e2 & mask;
                    let c3 = (e3 >> bits) as usize;
                    let n3 = e3 & mask;

                    // Issue all 4 next-edge random loads FIRST (true hardware MLP!).
                    let ne0 = edges[n0 as usize];
                    let ne1 = edges[n1 as usize];
                    let ne2 = edges[n2 as usize];
                    let ne3 = edges[n3 as usize];

                    append_word_fast(&mut l0.buf, &mut l0.pos, c0, inline16, lens, spelling);
                    append_word_fast(&mut l1.buf, &mut l1.pos, c1, inline16, lens, spelling);
                    append_word_fast(&mut l2.buf, &mut l2.pos, c2, inline16, lens, spelling);
                    append_word_fast(&mut l3.buf, &mut l3.pos, c3, inline16, lens, spelling);

                    e0 = ne0;
                    e1 = ne1;
                    e2 = ne2;
                    e3 = ne3;

                    if ((e0 | e1 | e2 | e3) & TAG) != 0 {
                        l0.node = n0;
                        l0.edge = e0;
                        l1.node = n1;
                        l1.edge = e1;
                        l2.node = n2;
                        l2.edge = e2;
                        l3.node = n3;
                        l3.edge = e3;
                        break;
                    }
                }
            } else {
                // Tail lanes (< 4 active) or wide-code fallback.
                for lane in &mut lanes {
                    if !lane.active {
                        continue;
                    }
                    while (lane.edge & TAG) == 0 {
                        let e = lane.edge;
                        let (code, nxt) = if wide {
                            (self.extra[lane.node as usize] as usize, e)
                        } else {
                            ((e >> bits) as usize, e & mask)
                        };
                        append_word_fast(
                            &mut lane.buf,
                            &mut lane.pos,
                            code,
                            &self.inline16,
                            &self.lens,
                            &self.spelling,
                        );
                        lane.node = nxt;
                        lane.edge = self.edges[nxt as usize];
                    }
                }
            }
        }
    }

    /// Build forward Psi table `psi[r] = (Psi(r) << 8) | F[r]` directly from `Runs::records()`.
    fn build_non_open_from_runs(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        n: u32,
        forced: &[ForcedCut],
    ) {
        let mut write = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            write[a] = sum;
            sum += counts[a];
        }
        self.psi.resize(n as usize, 0);
        let mut pos = 0u32;
        for &rec in records {
            let a = (rec >> 8) as usize;
            let w = u32::from(rec & 0xFF);
            let dst = write[a] as usize;
            let mut val = (pos << 8) | (a as u32);
            for slot in &mut self.psi[dst..dst + w as usize] {
                *slot = val;
                val += 256;
            }
            write[a] += w;
            pos += w;
        }
        self.setup_psi_segments(n, forced);
    }

    fn build_non_open_from_column(
        &mut self,
        l: &[u8],
        counts: &[u32; 256],
        n: u32,
        forced: &[ForcedCut],
    ) {
        let mut write = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            write[a] = sum;
            sum += counts[a];
        }
        self.psi.resize(n as usize, 0);
        for (pos, &b) in l.iter().enumerate() {
            let a = b as usize;
            let dst = write[a] as usize;
            self.psi[dst] = ((pos as u32) << 8) | u32::from(b);
            write[a] += 1;
        }
        self.setup_psi_segments(n, forced);
    }

    fn setup_psi_segments(&mut self, n: u32, forced: &[ForcedCut]) {
        self.tags_sorted.clear();
        let mut mark_row = 0u32;
        let mut mark_is_count = false;
        let mut mark_rep = 0u8;
        for &fc in forced {
            if fc.is_mark {
                mark_row = fc.row;
                mark_is_count = fc.is_count;
                mark_rep = fc.rep_byte;
                self.tags_sorted.push(TagMeta {
                    node: fc.row,
                    seg_id: 0,
                    is_count: fc.is_count,
                    rep_byte: fc.rep_byte,
                });
            } else {
                self.tags_sorted.push(TagMeta {
                    node: fc.row,
                    seg_id: u16::MAX,
                    is_count: true,
                    rep_byte: fc.rep_byte,
                });
            }
        }
        self.seg_start_nodes.clear();
        self.seg_starts_at_count.clear();
        self.seg_start_rep.clear();
        self.seg_start_nodes.push(mark_row);
        self.seg_starts_at_count.push(mark_is_count);
        self.seg_start_rep.push(mark_rep);

        self.tags_sorted.sort_unstable_by_key(|t| t.node);
        if n >= 32_768 {
            for k_a in 1..STRIDE_ANCHORS {
                let mut cand = ((mark_row as u64 + (k_a as u64 * n as u64) / STRIDE_ANCHORS as u64)
                    % n as u64) as u32;
                let mut found_clean = false;
                for _ in 0..8 {
                    if self
                        .tags_sorted
                        .binary_search_by_key(&cand, |t| t.node)
                        .is_err()
                    {
                        found_clean = true;
                        break;
                    }
                    cand = (cand + 1) % n;
                }
                if found_clean {
                    let sid = self.seg_start_nodes.len() as u16;
                    self.seg_start_nodes.push(cand);
                    self.seg_starts_at_count.push(false);
                    self.seg_start_rep.push(0);
                    self.tags_sorted.push(TagMeta {
                        node: cand,
                        seg_id: sid,
                        is_count: false,
                        rep_byte: 0,
                    });
                    self.tags_sorted.sort_unstable_by_key(|t| t.node);
                }
            }
        }
        for t in &self.tags_sorted {
            self.psi[t.node as usize] |= TAG;
        }
    }

    /// Bounded-segment emission on forward `psi` table with in-place sparse RLE1 expansion.
    fn emit_psi_segments_v2(&mut self, _n: usize, k: Kernels) {
        let num_segs = self.seg_start_nodes.len();
        self.ensure_frag_bufs(num_segs);
        self.segments.resize(num_segs, SegmentDesc::default());
        self.pieces.clear();

        for sid in 0..num_segs {
            let mut buf = std::mem::take(&mut self.frag_bufs[sid]);
            buf.clear();
            let start_row = self.seg_start_nodes[sid];
            let starts_at_count = self.seg_starts_at_count[sid];
            let start_rep = self.seg_start_rep[sid];

            let e0 = self.psi[start_row as usize] & !TAG;
            let b0 = (e0 & 0xFF) as u8;
            let mut row = e0 >> 8;

            let mut piece_buf_off = 0usize;
            let mut piece_raw_start = 0usize;
            let mut piece_is_ambig = starts_at_count;
            let mut piece_rep = start_rep;
            let mut piece_first = if starts_at_count { b0 } else { 0 };
            let mut piece_last_det_rel = u32::MAX;
            let mut piece_det_acc = 0u32;
            let mut piece_det_sup = 0u32;
            let mut ambig_limit = if starts_at_count { 5usize } else { 4usize };
            let mut next_det_elig = 4usize;

            if !starts_at_count {
                buf.push(b0);
            }
            let mut raw_pos = 1usize;
            let p_start = self.pieces.len() as u32;

            let next_seg = loop {
                let e_raw = self.psi[row as usize];
                if (e_raw & TAG) == 0 {
                    buf.push((e_raw & 0xFF) as u8);
                    row = e_raw >> 8;
                    raw_pos += 1;
                    continue;
                }
                let tag = self.lookup_tag(row);
                if tag.seg_id != u16::MAX {
                    break u32::from(tag.seg_id);
                }
                let e = e_raw & !TAG;
                let byte = (e & 0xFF) as u8;
                let nxt = e >> 8;
                if raw_pos < ambig_limit {
                    let body = &buf[piece_buf_off..];
                    let body_crc = zero_crc(body, k);
                    self.pieces.push(SegPiece {
                        buf_off: piece_buf_off as u32,
                        body_len: body.len() as u32,
                        raw_len: (raw_pos - piece_raw_start) as u32,
                        body_crc,
                        is_ambig_count: piece_is_ambig,
                        rep_byte: piece_rep,
                        first_byte: piece_first,
                        last_det_acc_rel: piece_last_det_rel,
                        det_accepted: piece_det_acc,
                        det_suppressed: piece_det_sup,
                    });
                    piece_buf_off = buf.len();
                    piece_raw_start = raw_pos;
                    piece_is_ambig = true;
                    piece_rep = tag.rep_byte;
                    piece_first = byte;
                    piece_last_det_rel = u32::MAX;
                    piece_det_acc = 0;
                    piece_det_sup = 0;
                    ambig_limit = raw_pos + 5;
                    next_det_elig = raw_pos + 5;
                } else if raw_pos >= next_det_elig {
                    let cnt = byte as usize;
                    if cnt > 0 {
                        let old = buf.len();
                        buf.resize(old + cnt, tag.rep_byte);
                    }
                    piece_last_det_rel = (raw_pos - piece_raw_start) as u32;
                    piece_det_acc += 1;
                    next_det_elig = raw_pos + 5;
                } else {
                    buf.push(byte);
                    piece_det_sup += 1;
                }
                row = nxt;
                raw_pos += 1;
            };

            let body = &buf[piece_buf_off..];
            let body_crc = zero_crc(body, k);
            self.pieces.push(SegPiece {
                buf_off: piece_buf_off as u32,
                body_len: body.len() as u32,
                raw_len: (raw_pos - piece_raw_start) as u32,
                body_crc,
                is_ambig_count: piece_is_ambig,
                rep_byte: piece_rep,
                first_byte: piece_first,
                last_det_acc_rel: piece_last_det_rel,
                det_accepted: piece_det_acc,
                det_suppressed: piece_det_sup,
            });
            let p_cnt = self.pieces.len() as u32 - p_start;
            self.frag_bufs[sid] = buf;
            self.segments[sid] = SegmentDesc {
                next_seg,
                buf_idx: sid as u32,
                piece_start: p_start,
                piece_count: p_cnt,
                total_raw_len: raw_pos as u32,
                starts_at_count,
            };
        }
    }

    /// O(|segments|) seam settlement: <= 16 GF(2) CRC combines per block!
    pub fn settle_and_verify(
        &mut self,
        n: usize,
        expected_crc: u32,
    ) -> Result<(usize, usize, usize, usize), CsrfError> {
        self.ops.clear();
        let mut cur_seg = 0u32; // Segment 0 always starts at orig_ptr.
        let mut raw_pos = 0usize;
        let mut next_eligible = 4usize;
        let mut expanded_len = 0usize;
        let mut crc_state = !0u32;
        let mut accepted = 0usize;
        let mut suppressed = 0usize;
        let mut ambig = 0usize;

        while raw_pos < n {
            let seg = self.segments[cur_seg as usize];
            if seg.total_raw_len == 0 {
                return Err(CsrfError::InvalidCycle);
            }
            let ps = seg.piece_start as usize;
            let pe = ps + seg.piece_count as usize;
            for pi in ps..pe {
                let p = self.pieces[pi];
                if p.is_ambig_count {
                    ambig += 1;
                    if raw_pos >= next_eligible {
                        accepted += 1;
                        let cnt = p.first_byte;
                        if cnt > 0 {
                            self.ops.push(DeliveryOp::Fill {
                                byte: p.rep_byte,
                                count: cnt,
                            });
                            crc_state = extend_repeat(crc_state, p.rep_byte, cnt as usize);
                            expanded_len += cnt as usize;
                        }
                        next_eligible = raw_pos + 5;
                    } else {
                        suppressed += 1;
                        self.ops.push(DeliveryOp::Byte(p.first_byte));
                        crc_state = extend_byte(crc_state, p.first_byte);
                        expanded_len += 1;
                    }
                }
                if p.body_len > 0 {
                    self.ops.push(DeliveryOp::Slice {
                        buf_idx: seg.buf_idx,
                        off: p.buf_off,
                        len: p.body_len,
                    });
                    crc_state = combine_state(crc_state, p.body_crc, p.body_len as usize);
                    expanded_len += p.body_len as usize;
                }
                accepted += p.det_accepted as usize;
                suppressed += p.det_suppressed as usize;
                if p.last_det_acc_rel != u32::MAX {
                    next_eligible = raw_pos + p.last_det_acc_rel as usize + 5;
                }
                raw_pos += p.raw_len as usize;
            }
            cur_seg = seg.next_seg;
        }

        if cur_seg != 0 || raw_pos != n {
            return Err(CsrfError::InvalidCycle);
        }
        if self.segments[0].starts_at_count && n >= next_eligible {
            return Err(CsrfError::TruncatedRle1);
        }
        let got_crc = !crc_state;
        if got_crc != expected_crc {
            return Err(CsrfError::CrcMismatch {
                expected: expected_crc,
                got: got_crc,
            });
        }
        Ok((expanded_len, accepted, suppressed, ambig))
    }

    /// Build only the Open graph (for matched-graph post-build ablation across M0/M1/M2/M3).
    pub fn build_open_only(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        n: u32,
        orig_ptr: u32,
        candidates: &[CountCandidate],
    ) -> Option<(u32, u32, bool)> {
        let (m_cap, strips_cap) = open_cap(records.len(), n as usize, orig_ptr)?;
        let forced = build_forced_cuts(orig_ptr, candidates);
        self.build_open_graph(records, counts, n, &forced, m_cap, strips_cap)
    }

    /// Run CSRF-v2 post-build (4-lane in-place sparse RLE1 + L2-hot local CRC + O(16) GF(2) settle)
    /// on the already-built Open graph.
    pub fn eval_open_csrf(
        &mut self,
        bits: u32,
        wide: bool,
        n: usize,
        expected_crc: u32,
        k: Kernels,
    ) -> Result<usize, CsrfError> {
        self.emit_open_segments_v2(bits, wide, k);
        let (exp_len, _, _, _) = self.settle_and_verify(n, expected_crc)?;
        Ok(exp_len)
    }

    /// Matched-graph control M0: exact same 4-lane Open walk into 16 raw segment buffers (NO sparse
    /// RLE1, NO local CRC) + contiguous assembly into `pre_out`, ready for dense `rle::unrle` + `crc32`.
    pub fn eval_open_dense_matched(
        &mut self,
        bits: u32,
        wide: bool,
        n: usize,
        pre_out: &mut Vec<u8>,
    ) {
        let num_segs = self.seg_start_nodes.len();
        self.ensure_frag_bufs(num_segs);
        let mut next_seg = vec![0u32; num_segs];
        let mut raw_lens = vec![0usize; num_segs];
        let mask = (1u32 << bits) - 1;

        struct Lane {
            active: bool,
            sid: usize,
            node: u32,
            edge: u32,
            buf: Vec<u8>,
            pos: usize,
        }
        let mut next_sid = 0usize;
        let mut lanes = Vec::with_capacity(4);
        for _ in 0..num_segs.min(4) {
            let sid = next_sid;
            next_sid += 1;
            let mut buf = std::mem::take(&mut self.frag_bufs[sid]);
            if buf.len() < 65_536 {
                buf.resize(65_536, 0);
            }
            let start = self.seg_start_nodes[sid];
            let e0 = self.edges[start as usize] & !TAG;
            let (code, nxt) = if wide {
                (self.extra[start as usize] as usize, e0)
            } else {
                ((e0 >> bits) as usize, e0 & mask)
            };
            let mut pos = 0usize;
            append_word_fast(
                &mut buf,
                &mut pos,
                code,
                &self.inline16,
                &self.lens,
                &self.spelling,
            );
            lanes.push(Lane {
                active: true,
                sid,
                node: nxt,
                edge: self.edges[nxt as usize],
                buf,
                pos,
            });
        }

        let mut remaining = num_segs;
        while remaining > 0 {
            for lane in &mut lanes {
                if !lane.active {
                    continue;
                }
                while lane.active && (lane.edge & TAG) != 0 {
                    let tag = self.lookup_tag(lane.node);
                    if tag.seg_id != u16::MAX {
                        let sid = lane.sid;
                        lane.buf.truncate(lane.pos);
                        raw_lens[sid] = lane.pos;
                        next_seg[sid] = u32::from(tag.seg_id);
                        self.frag_bufs[sid] = std::mem::take(&mut lane.buf);
                        remaining -= 1;
                        if next_sid < num_segs {
                            let nsid = next_sid;
                            next_sid += 1;
                            let mut buf = std::mem::take(&mut self.frag_bufs[nsid]);
                            if buf.len() < 65_536 {
                                buf.resize(65_536, 0);
                            }
                            let start = self.seg_start_nodes[nsid];
                            let e0 = self.edges[start as usize] & !TAG;
                            let (code, nxt) = if wide {
                                (self.extra[start as usize] as usize, e0)
                            } else {
                                ((e0 >> bits) as usize, e0 & mask)
                            };
                            let mut pos = 0usize;
                            append_word_fast(
                                &mut buf,
                                &mut pos,
                                code,
                                &self.inline16,
                                &self.lens,
                                &self.spelling,
                            );
                            *lane = Lane {
                                active: true,
                                sid: nsid,
                                node: nxt,
                                edge: self.edges[nxt as usize],
                                buf,
                                pos,
                            };
                        } else {
                            lane.active = false;
                        }
                    } else {
                        let e = lane.edge & !TAG;
                        let (code, nxt) = if wide {
                            (self.extra[lane.node as usize] as usize, e)
                        } else {
                            ((e >> bits) as usize, e & mask)
                        };
                        append_word_fast(
                            &mut lane.buf,
                            &mut lane.pos,
                            code,
                            &self.inline16,
                            &self.lens,
                            &self.spelling,
                        );
                        lane.node = nxt;
                        lane.edge = self.edges[nxt as usize];
                    }
                }
            }
            if remaining == 0 {
                break;
            }
            if !wide
                && lanes.len() == 4
                && lanes[0].active
                && lanes[1].active
                && lanes[2].active
                && lanes[3].active
            {
                let edges = &self.edges;
                let inline16 = &self.inline16;
                let lens = &self.lens;
                let spelling = &self.spelling;
                let (l01, l23) = lanes.split_at_mut(2);
                let (l0, l1) = l01.split_at_mut(1);
                let (l2, l3) = l23.split_at_mut(1);
                let (l0, l1, l2, l3) = (&mut l0[0], &mut l1[0], &mut l2[0], &mut l3[0]);
                let (mut e0, mut e1, mut e2, mut e3) = (l0.edge, l1.edge, l2.edge, l3.edge);
                loop {
                    let (c0, n0) = ((e0 >> bits) as usize, e0 & mask);
                    let (c1, n1) = ((e1 >> bits) as usize, e1 & mask);
                    let (c2, n2) = ((e2 >> bits) as usize, e2 & mask);
                    let (c3, n3) = ((e3 >> bits) as usize, e3 & mask);
                    let (ne0, ne1, ne2, ne3) = (
                        edges[n0 as usize],
                        edges[n1 as usize],
                        edges[n2 as usize],
                        edges[n3 as usize],
                    );
                    append_word_fast(&mut l0.buf, &mut l0.pos, c0, inline16, lens, spelling);
                    append_word_fast(&mut l1.buf, &mut l1.pos, c1, inline16, lens, spelling);
                    append_word_fast(&mut l2.buf, &mut l2.pos, c2, inline16, lens, spelling);
                    append_word_fast(&mut l3.buf, &mut l3.pos, c3, inline16, lens, spelling);
                    e0 = ne0;
                    e1 = ne1;
                    e2 = ne2;
                    e3 = ne3;
                    if ((e0 | e1 | e2 | e3) & TAG) != 0 {
                        l0.node = n0;
                        l0.edge = e0;
                        l1.node = n1;
                        l1.edge = e1;
                        l2.node = n2;
                        l2.edge = e2;
                        l3.node = n3;
                        l3.edge = e3;
                        break;
                    }
                }
            } else {
                for lane in &mut lanes {
                    if !lane.active {
                        continue;
                    }
                    while (lane.edge & TAG) == 0 {
                        let e = lane.edge;
                        let (code, nxt) = if wide {
                            (self.extra[lane.node as usize] as usize, e)
                        } else {
                            ((e >> bits) as usize, e & mask)
                        };
                        append_word_fast(
                            &mut lane.buf,
                            &mut lane.pos,
                            code,
                            &self.inline16,
                            &self.lens,
                            &self.spelling,
                        );
                        lane.node = nxt;
                        lane.edge = self.edges[nxt as usize];
                    }
                }
            }
        }

        // Assemble contiguous pre-RLE1 buffer in cycle order.
        pre_out.resize(n, 0);
        let mut cur = 0u32;
        let mut dst = 0usize;
        while dst < n {
            let l = raw_lens[cur as usize];
            pre_out[dst..dst + l].copy_from_slice(&self.frag_bufs[cur as usize][..l]);
            dst += l;
            cur = next_seg[cur as usize];
        }
    }

    pub fn eval_open_slab_tape_only(
        &mut self,
        bits: u32,
        wide: bool,
        n: usize,
        pool: &mut Vec<u8>,
        ops: &mut Vec<u32>,
        stops: &mut Vec<(u32, u32)>,
    ) -> Result<(), CsrfError> {
        self.build_open_slab_island_tape(bits, wide, n, pool, ops, stops)
    }

    /// Build Open graph + zero-HashMap deduplicated Open-slab island tape (for Arm `DIRECT-SLAB-TAPE`).
    #[allow(clippy::too_many_arguments)]
    pub fn build_open_and_slab_tape(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        n: u32,
        orig_ptr: u32,
        candidates: &[CountCandidate],
        pool: &mut Vec<u8>,
        ops: &mut Vec<u32>,
        stops: &mut Vec<(u32, u32)>,
    ) -> Result<Option<(Duration, Duration)>, CsrfError> {
        let Some((m_cap, strips_cap)) = open_cap(records.len(), n as usize, orig_ptr) else {
            return Ok(None);
        };
        let forced = build_forced_cuts(orig_ptr, candidates);
        let t0 = Instant::now();
        let Some((_m, bits, wide)) =
            self.build_open_graph(records, counts, n, &forced, m_cap, strips_cap)
        else {
            return Ok(None);
        };
        let d_graph = t0.elapsed();
        let t1 = Instant::now();
        self.build_open_slab_island_tape(bits, wide, n as usize, pool, ops, stops)?;
        let d_tape = t1.elapsed();
        Ok(Some((d_graph, d_tape)))
    }

    fn build_open_slab_island_tape(
        &mut self,
        bits: u32,
        wide: bool,
        n: usize,
        pool: &mut Vec<u8>,
        ops: &mut Vec<u32>,
        stops: &mut Vec<(u32, u32)>,
    ) -> Result<(), CsrfError> {
        pool.clear();
        ops.clear();
        stops.clear();

        pool.extend_from_slice(&self.spelling);
        let mask = (1u32 << bits) - 1;
        let mark_node = self.seg_start_nodes[0];
        let mut node = mark_node;
        let mut raw_pos = 0usize;
        let mut next_eligible = 4usize;

        let mut lit_start = pool.len();
        let mut lit_len = 0usize;
        let flush_lit =
            |ops: &mut Vec<u32>, lit_start: &mut usize, lit_len: &mut usize, pool_len: usize| {
                let mut off = *lit_start;
                let mut rem = *lit_len;
                while rem > 0 {
                    let chunk = rem.min(32);
                    ops.push(((off << 6) | chunk) as u32);
                    off += chunk;
                    rem -= chunk;
                }
                *lit_start = pool_len;
                *lit_len = 0;
            };

        loop {
            let e_raw = self.edges[node as usize];
            let is_tagged = (e_raw & TAG) != 0;
            let e = e_raw & !TAG;
            let (code, nxt) = if wide {
                (self.extra[node as usize] as usize, e)
            } else {
                ((e >> bits) as usize, e & mask)
            };

            let mut skip_first = false;
            if is_tagged {
                let tag = self.lookup_tag(node);
                if tag.is_count && raw_pos >= next_eligible {
                    flush_lit(ops, &mut lit_start, &mut lit_len, pool.len());
                    let count_byte =
                        first_byte_of_code(code, &self.inline16, &self.lens, &self.spelling);
                    let count_off = pool.len();
                    pool.push(count_byte);
                    stops.push((ops.len() as u32, count_off as u32));
                    lit_start = pool.len();
                    lit_len = 0;
                    next_eligible = raw_pos + 5;
                    skip_first = true;
                }
            }

            let l_tag = self.lens[code];
            if l_tag != LONG {
                let l = l_tag as usize;
                let start_i = usize::from(skip_first);
                let slice = &self.inline16[code][start_i..l];
                if !slice.is_empty() {
                    if lit_len == 0 {
                        lit_start = pool.len();
                    }
                    pool.extend_from_slice(slice);
                    lit_len += slice.len();
                }
                raw_pos += l;
            } else {
                let w = &self.inline16[code];
                let s = u32::from_le_bytes(w[0..4].try_into().unwrap()) as usize;
                let l = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
                let start_i = usize::from(skip_first);
                let eff_s = s + start_i;
                let eff_l = l - start_i;
                if eff_l >= 8 {
                    flush_lit(ops, &mut lit_start, &mut lit_len, pool.len());
                    let mut off = eff_s;
                    let mut rem = eff_l;
                    while rem > 0 {
                        let chunk = rem.min(32);
                        ops.push(((off << 6) | chunk) as u32);
                        off += chunk;
                        rem -= chunk;
                    }
                    lit_start = pool.len();
                    lit_len = 0;
                } else if eff_l > 0 {
                    if lit_len == 0 {
                        lit_start = pool.len();
                    }
                    pool.extend_from_slice(&self.spelling[eff_s..eff_s + eff_l]);
                    lit_len += eff_l;
                }
                raw_pos += l;
            }

            node = nxt;
            if raw_pos >= n {
                break;
            }
        }
        flush_lit(ops, &mut lit_start, &mut lit_len, pool.len());
        pool.extend_from_slice(&[0u8; 32]);
        if raw_pos != n || node != mark_node {
            return Err(CsrfError::InvalidCycle);
        }
        if self.seg_starts_at_count[0] && n >= next_eligible {
            return Err(CsrfError::TruncatedRle1);
        }
        Ok(())
    }
}

#[inline(always)]
fn append_word_fast(
    buf: &mut Vec<u8>,
    pos: &mut usize,
    code: usize,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
) -> usize {
    let p = *pos;
    let len = lens[code];
    if len != LONG {
        let l = len as usize;
        if p + INLINE > buf.len() {
            buf.resize((buf.len() * 2).max(p + INLINE + 4096), 0);
        }
        buf[p..p + INLINE].copy_from_slice(&inline16[code]);
        *pos = p + l;
        l
    } else {
        let w = &inline16[code];
        let s = u32::from_le_bytes(w[0..4].try_into().unwrap()) as usize;
        let l = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
        if p + l + INLINE > buf.len() {
            buf.resize((buf.len() * 2).max(p + l + INLINE + 4096), 0);
        }
        buf[p..p + l].copy_from_slice(&spelling[s..s + l]);
        *pos = p + l;
        l
    }
}

#[inline(always)]
fn append_word_skip1(
    buf: &mut Vec<u8>,
    pos: &mut usize,
    code: usize,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    spelling: &[u8],
) -> usize {
    let p = *pos;
    let len = lens[code];
    if len != LONG {
        let l = len as usize;
        if l > 1 {
            if p + l + INLINE > buf.len() {
                buf.resize((buf.len() * 2).max(p + l + INLINE + 4096), 0);
            }
            buf[p..p + l - 1].copy_from_slice(&inline16[code][1..l]);
            *pos = p + l - 1;
        }
        l
    } else {
        let w = &inline16[code];
        let s = u32::from_le_bytes(w[0..4].try_into().unwrap()) as usize;
        let l = u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize;
        if l > 1 {
            if p + l + INLINE > buf.len() {
                buf.resize((buf.len() * 2).max(p + l + INLINE + 4096), 0);
            }
            buf[p..p + l - 1].copy_from_slice(&spelling[s + 1..s + l]);
            *pos = p + l - 1;
        }
        l
    }
}

#[inline(always)]
fn first_byte_of_code(code: usize, inline16: &[[u8; INLINE]], lens: &[u8], spelling: &[u8]) -> u8 {
    if lens[code] != LONG {
        inline16[code][0]
    } else {
        let s = u32::from_le_bytes(inline16[code][0..4].try_into().unwrap()) as usize;
        spelling[s]
    }
}
