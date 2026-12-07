//! Open kernel driver composing Pass 1 (`Shipped`/`Slot4`), Endpoint Induction (`Narrow`,
//! `OverlaidAos6`, `Inline128Pack8`, `Inline128Unpack9`), Forward SIMD Wiring, and Walk+RLE1+CRC
//! (`Shipped`, `ZeroPermuteGather`, `SpeculativeSlabVec`, `SpeculativeSlabStitch`).

#![forbid(unsafe_code)]

use crate::endpoint::{
    arena_words, induced, EndpointKind, InductionDiag, INLINE,
};
use crate::lanes::{
    walk_gather_rle_crc, walk_shipped_rle_crc, walk_spec_slab_rle_crc, Arena, SpecArena, SpecDiag,
    VectoredOutput,
};
use crate::outq::{
    wire_fwd_edges, Heads, ShippedQueues, Slot4Queues, Spill, SHIP_CHUNK, SHIP_STRIDE, SLOT4_CHUNK,
    SLOT4_STRIDE,
};
use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::crc::crc32;
use mibz2::rle::unrle;
use mibz2::runs::Runs;
use mibz2::{ErrorKind, Kernels};

pub const LIMIT: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass1Kind {
    Shipped,
    Slot4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkKind {
    Shipped,
    Gather,
    SpecVec,
    SpecStitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arm {
    C0Ship,
    C1Matched,
    V1Aos6,
    V2aI128P8,
    V2bI128U9,
    V3aGather,
    V3bSpecVec,
    V4CompContig,
    V5CompVec,
    V5CompStitch,
}

impl Arm {
    pub const ALL: [Arm; 10] = [
        Arm::C0Ship,
        Arm::C1Matched,
        Arm::V1Aos6,
        Arm::V2aI128P8,
        Arm::V2bI128U9,
        Arm::V3aGather,
        Arm::V3bSpecVec,
        Arm::V4CompContig,
        Arm::V5CompVec,
        Arm::V5CompStitch,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Arm::C0Ship => "C0_ship",
            Arm::C1Matched => "C1_matched",
            Arm::V1Aos6 => "V1_aos6",
            Arm::V2aI128P8 => "V2a_i128p8",
            Arm::V2bI128U9 => "V2b_i128u9",
            Arm::V3aGather => "V3a_gather",
            Arm::V3bSpecVec => "V3b_spec_vec",
            Arm::V4CompContig => "V4_comp_contig",
            Arm::V5CompVec => "V5_comp_vec",
            Arm::V5CompStitch => "V5_comp_stitch",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == s)
    }

    pub fn config(self) -> Option<(Pass1Kind, EndpointKind, WalkKind)> {
        match self {
            Arm::C0Ship => None,
            Arm::C1Matched => Some((
                Pass1Kind::Shipped,
                EndpointKind::ShippedNarrow,
                WalkKind::Shipped,
            )),
            Arm::V1Aos6 => Some((
                Pass1Kind::Slot4,
                EndpointKind::OverlaidAos6,
                WalkKind::Shipped,
            )),
            Arm::V2aI128P8 => Some((
                Pass1Kind::Slot4,
                EndpointKind::Inline128Pack8,
                WalkKind::Shipped,
            )),
            Arm::V2bI128U9 => Some((
                Pass1Kind::Slot4,
                EndpointKind::Inline128Unpack9,
                WalkKind::Shipped,
            )),
            Arm::V3aGather => Some((
                Pass1Kind::Shipped,
                EndpointKind::ShippedNarrow,
                WalkKind::Gather,
            )),
            Arm::V3bSpecVec => Some((
                Pass1Kind::Shipped,
                EndpointKind::ShippedNarrow,
                WalkKind::SpecVec,
            )),
            Arm::V4CompContig => Some((
                Pass1Kind::Slot4,
                EndpointKind::Inline128Unpack9,
                WalkKind::Gather,
            )),
            Arm::V5CompVec => Some((
                Pass1Kind::Slot4,
                EndpointKind::Inline128Unpack9,
                WalkKind::SpecVec,
            )),
            Arm::V5CompStitch => Some((
                Pass1Kind::Slot4,
                EndpointKind::Inline128Unpack9,
                WalkKind::SpecStitch,
            )),
        }
    }
}

/// Exact Open admission check matching production `src/open.rs:OpenCells::cap`.
pub fn open_admits(records: usize, n: usize, p: u32) -> bool {
    if n == 0 || n > 900_000 || p as usize >= n {
        return false;
    }
    records * 64 >= n && records * 100 < n * 21
}

/// Exact structural cap for `0.10 <= r/n < 0.21`.
pub fn open_cap(records: usize, n: usize, p: u32) -> Option<(u32, usize)> {
    if !open_admits(records, n, p) {
        return None;
    }
    if records * 10 < n {
        Some((u32::MAX, usize::MAX))
    } else {
        let cap_m = 256_000u32.min((n as u64 * 27 / 100) as u32);
        Some((cap_m, 16_384))
    }
}

struct Pass1Result {
    thin: [u32; 256],
    thick: [u32; 256],
    thick_rows: [u32; 256],
    ns: usize,
    m: u32,
    mark: u32,
    heads: Heads,
    over: bool,
}

#[inline(always)]
fn grow_strips(edges: &mut Vec<u32>, at: usize, cap_strips: usize) {
    let need = (at + 3)
        .max(2 * edges.len())
        .max(1024)
        .min(cap_strips.saturating_mul(3));
    if edges.len() < need {
        edges.resize(need, 0);
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn pass1_shipped(
    records: &[u16],
    p: u32,
    cap_m: u32,
    cap_strips: usize,
    q_buf: &mut [u8],
    spill: &mut Spill,
    edges: &mut Vec<u32>,
) -> Pass1Result {
    let mut queues = ShippedQueues::new(q_buf, spill, cap_m);
    let mut thin = [0u32; 256];
    let mut thick = [0u32; 256];
    let mut thick_rows = [0u32; 256];
    let mut ns = 0usize;
    let mut m = 0u32;
    let mut mark = 0u32;
    let mut pos = 0u32;
    let mut i = 0usize;
    let len = records.len();

    while i < len {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut width = u32::from(rec & 255);
        i += 1;
        while i < len && (records[i] >> 8) as u8 == c {
            width += u32::from(records[i] & 255);
            i += 1;
        }
        let a = usize::from(c);
        if width <= LIMIT {
            if p.wrapping_sub(pos) < width {
                mark = m + (p - pos);
            }
            queues.push(a, m, width, &thin);
            thin[a] += width;
            m += width;
        } else if p.wrapping_sub(pos) >= width {
            if ns < cap_strips {
                let at = 3 * ns;
                if edges.len() < at + 3 {
                    grow_strips(edges, at, cap_strips);
                }
                edges[at] = pos;
                edges[at + 1] = thin[a] + thick_rows[a];
                edges[at + 2] = (width << 8) | u32::from(c);
            }
            ns += 1;
            thick[a] += 1;
            thick_rows[a] += width;
        } else {
            // Marked row inside thick strip: split into left thick, singleton mark, right thick
            if pos < p {
                let w = p - pos;
                if ns < cap_strips {
                    let at = 3 * ns;
                    if edges.len() < at + 3 {
                        grow_strips(edges, at, cap_strips);
                    }
                    edges[at] = pos;
                    edges[at + 1] = thin[a] + thick_rows[a];
                    edges[at + 2] = (w << 8) | u32::from(c);
                }
                ns += 1;
                thick[a] += 1;
                thick_rows[a] += w;
            }
            mark = m;
            queues.push(a, m, 1, &thin);
            thin[a] += 1;
            m += 1;
            let end = pos + width;
            if p + 1 < end {
                let w = end - p - 1;
                if ns < cap_strips {
                    let at = 3 * ns;
                    if edges.len() < at + 3 {
                        grow_strips(edges, at, cap_strips);
                    }
                    edges[at] = p + 1;
                    edges[at + 1] = thin[a] + thick_rows[a];
                    edges[at + 2] = (w << 8) | u32::from(c);
                }
                ns += 1;
                thick[a] += 1;
                thick_rows[a] += w;
            }
        }
        pos += width;
    }

    let over = queues.over();
    let heads = queues.heads();
    Pass1Result {
        thin,
        thick,
        thick_rows,
        ns,
        m,
        mark,
        heads,
        over,
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn pass1_slot4(
    records: &[u16],
    p: u32,
    cap_m: u32,
    cap_strips: usize,
    q_buf: &mut [u8],
    spill: &mut Spill,
    edges: &mut Vec<u32>,
) -> Pass1Result {
    let mut queues = Slot4Queues::new(q_buf, spill, cap_m);
    let mut thick = [0u32; 256];
    let mut thick_rows = [0u32; 256];
    let mut ns = 0usize;
    let mut m = 0u32;
    let mut mark = 0u32;
    let mut pos = 0u32;
    let mut i = 0usize;
    let len = records.len();

    // Note: for thick strip `to` coordinate, `thin_before[a]` is needed, so we track `thin_seen`
    // lazily only when a thick strip is emitted (via `queues.finish_thin()`? No, thick strips are
    // ~2% of runs, and maintaining `thin` only on `Slot4` or via `slot` read is O(1)!).
    // Even better: `queues.thin_base[a] + queues.current_fill(a)` is O(1) on thick strips,
    // keeping ZERO `thin[a] += width` memory write on the 98% thin-run hot path!
    let mut thin_shadow = [0u32; 256];
    let _ = &mut thin_shadow;

    while i < len {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut width = u32::from(rec & 255);
        i += 1;
        while i < len && (records[i] >> 8) as u8 == c {
            width += u32::from(records[i] & 255);
            i += 1;
        }
        let a = usize::from(c);
        if width <= LIMIT {
            if p.wrapping_sub(pos) < width {
                mark = m + (p - pos);
            }
            queues.push_thin(a, m, width);
            m += width;
        } else if p.wrapping_sub(pos) >= width {
            let thin_a = queues.thin_of(a);
            if ns < cap_strips {
                let at = 3 * ns;
                if edges.len() < at + 3 {
                    grow_strips(edges, at, cap_strips);
                }
                edges[at] = pos;
                edges[at + 1] = thin_a + thick_rows[a];
                edges[at + 2] = (width << 8) | u32::from(c);
            }
            ns += 1;
            thick[a] += 1;
            thick_rows[a] += width;
        } else {
            let thin_a = queues.thin_of(a);
            if pos < p {
                let w = p - pos;
                if ns < cap_strips {
                    let at = 3 * ns;
                    if edges.len() < at + 3 {
                        grow_strips(edges, at, cap_strips);
                    }
                    edges[at] = pos;
                    edges[at + 1] = thin_a + thick_rows[a];
                    edges[at + 2] = (w << 8) | u32::from(c);
                }
                ns += 1;
                thick[a] += 1;
                thick_rows[a] += w;
            }
            mark = m;
            queues.push_thin(a, m, 1);
            m += 1;
            let end = pos + width;
            if p + 1 < end {
                let w = end - p - 1;
                if ns < cap_strips {
                    let at = 3 * ns;
                    if edges.len() < at + 3 {
                        grow_strips(edges, at, cap_strips);
                    }
                    edges[at] = p + 1;
                    edges[at + 1] = (thin_a + 1) + thick_rows[a];
                    edges[at + 2] = (w << 8) | u32::from(c);
                }
                ns += 1;
                thick[a] += 1;
                thick_rows[a] += w;
            }
        }
        pos += width;
    }

    let thin = queues.finish_thin();
    let over = queues.over();
    let heads = queues.heads();
    Pass1Result {
        thin,
        thick,
        thick_rows,
        ns,
        m,
        mark,
        heads,
        over,
    }
}

/// Faster O(1) `thin_a` accessor for `pass1_slot4` — wait: calling `finish_thin()` (256-loop)
/// on every thick strip (~3000/block) would waste 750K iterations! Let's add `thin_of(a)` to
/// `Slot4Queues`? Better yet, keep `pass1_slot4` clean with a direct `thin_of(a)` helper!
/// (We'll expose `thin_of` on `Slot4Queues` right after writing this file.)

#[derive(Default)]
pub struct ProbeKernel {
    pub spill: Spill,
    pub bands: Vec<u64>,
    pub spelling: Vec<u8>,
    pub edges: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub stack: Vec<u32>,
    pub arena: Arena,
    pub spec_arena: SpecArena,
    pub raw_buf: Vec<u8>,
    pub out: Vec<u8>,
    pub vout: VectoredOutput,
    pub ship_open: OpenCells,
    pub diag_ind: InductionDiag,
    pub diag_spec: SpecDiag,
}

impl ProbeKernel {
    pub fn reset_diags(&mut self) {
        self.diag_ind = InductionDiag::default();
        self.diag_spec = SpecDiag::default();
    }

    /// Peak heap capacity (in bytes) of the Open kernel's internal state (excluding caller output).
    pub fn kernel_heap_bytes(&self, arm: Arm) -> usize {
        let base = self.spill.scratch_bytes()
            + 8 * self.bands.capacity()
            + self.spelling.capacity()
            + 4 * self.edges.capacity()
            + INLINE * self.inline16.capacity()
            + self.lens.capacity()
            + 4 * self.stack.capacity();
        match arm {
            Arm::V3bSpecVec | Arm::V5CompVec | Arm::V5CompStitch => {
                base + self.spec_arena.scratch_bytes()
            }
            _ => base + self.arena.scratch_bytes(),
        }
    }

    /// Exact endpoint scratch outside `edges` (must be `<= 4 * stack.capacity()`, i.e. `0 B`
    /// extra node/rule heap!).
    pub fn endpoint_extra_bytes(&self) -> usize {
        4 * self.stack.capacity()
    }

    /// Decode one Open-admitted block's `Runs` into exact RLE1-expanded bytes + CRC32.
    /// Returns `Ok(Some(crc))` when Open handled the block, `Ok(None)` if dense cap refused
    /// (caller falls back to `Segmented`), or `Err(ErrorKind)` on `RunUnfinished`.
    #[allow(clippy::too_many_arguments)]
    pub fn decode_open_runs(
        &mut self,
        arm: Arm,
        runs: &Runs,
        n: usize,
        p: u32,
        forced: bool,
        k: Kernels,
    ) -> Result<Option<u32>, ErrorKind> {
        let recs = runs.records();
        let (cap_m, cap_strips) = if forced {
            (u32::MAX, usize::MAX)
        } else {
            match open_cap(recs.len(), n, p) {
                Some(c) => c,
                None => return Ok(None),
            }
        };

        if arm == Arm::C0Ship {
            if !self.ship_open.invert_runs(runs, n, p, &mut self.raw_buf, k) {
                return Ok(None);
            }
            self.out.clear();
            unrle(&self.raw_buf, &mut self.out, k)?;
            return Ok(Some(crc32(&self.out, k)));
        }

        let (p1_kind, ep_kind, w_kind) = arm.config().unwrap();
        let use_vout_as_qbuf = matches!(w_kind, WalkKind::SpecVec | WalkKind::SpecStitch);
        let q_buf = if use_vout_as_qbuf {
            self.vout.buf.resize(n + INLINE, 0);
            &mut self.vout.buf[..]
        } else {
            self.raw_buf.resize(n + INLINE, 0);
            &mut self.raw_buf[..]
        };

        let p1 = match p1_kind {
            Pass1Kind::Shipped => {
                pass1_shipped(recs, p, cap_m, cap_strips, q_buf, &mut self.spill, &mut self.edges)
            }
            Pass1Kind::Slot4 => {
                pass1_slot4(recs, p, cap_m, cap_strips, q_buf, &mut self.spill, &mut self.edges)
            }
        };
        if p1.over || p1.m > cap_m || p1.ns > cap_strips {
            return Ok(None);
        }

        let ns = p1.ns;
        let m = p1.m;
        let mut bucket_start = [0u32; 256];
        let mut acc = 0u32;
        for (a, bs) in bucket_start.iter_mut().enumerate() {
            *bs = acc;
            acc += p1.thin[a] + p1.thick_rows[a];
        }
        let mut img_pos = [0u32; 256];
        let mut img_acc = 0u32;
        for (ip, &tk) in img_pos.iter_mut().zip(p1.thick.iter()) {
            *ip = img_acc;
            img_acc += tk;
        }

        let need_words = arena_words(ep_kind, ns, m as usize);
        if self.edges.len() < need_words {
            self.edges.resize(need_words, 0);
        }
        // Finalize strip `to` coordinates and build `image_order` in `edges[3*ns..4*ns]`
        for i in 0..ns {
            let at = 3 * i;
            let c = (self.edges[at + 2] & 0xFF) as usize;
            self.edges[at + 1] += bucket_start[c];
            let slot = img_pos[c] as usize;
            img_pos[c] += 1;
            self.edges[3 * ns + slot] = i as u32;
        }

        self.bands.clear();
        self.spelling.clear();
        let cursors = induced(
            ep_kind,
            ns,
            n as u32,
            m,
            &p1.thin,
            &mut self.edges,
            &mut self.bands,
            &mut self.spelling,
            &mut self.inline16,
            &mut self.lens,
            &mut self.stack,
            &mut self.diag_ind,
        );

        let bits = if m <= 1 { 1 } else { (m - 1).ilog2() + 1 };
        let q_read: &[u8] = if use_vout_as_qbuf {
            &self.vout.buf[..]
        } else {
            &self.raw_buf[..]
        };
        match p1_kind {
            Pass1Kind::Shipped => wire_fwd_edges::<SHIP_CHUNK, SHIP_STRIDE>(
                q_read,
                &self.spill,
                &p1.heads,
                &p1.thin,
                &self.bands,
                &cursors,
                bits,
                &mut self.edges[..m as usize],
            ),
            Pass1Kind::Slot4 => wire_fwd_edges::<SLOT4_CHUNK, SLOT4_STRIDE>(
                q_read,
                &self.spill,
                &p1.heads,
                &p1.thin,
                &self.bands,
                &cursors,
                bits,
                &mut self.edges[..m as usize],
            ),
        }

        let crc = match w_kind {
            WalkKind::Shipped => walk_shipped_rle_crc(
                &mut self.edges[..m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                p1.mark,
                bits,
                &mut self.arena,
                &mut self.raw_buf,
                &mut self.out,
                k,
            )?,
            WalkKind::Gather => walk_gather_rle_crc(
                &mut self.edges[..m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                p1.mark,
                bits,
                &mut self.arena,
                &mut self.raw_buf,
                &mut self.out,
                k,
            )?,
            WalkKind::SpecVec => walk_spec_slab_rle_crc(
                &mut self.edges[..m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                p1.mark,
                bits,
                &mut self.spec_arena,
                &mut self.vout,
                k,
                &mut self.diag_spec,
            )?,
            WalkKind::SpecStitch => {
                let c = walk_spec_slab_rle_crc(
                    &mut self.edges[..m as usize],
                    &self.spelling,
                    &self.inline16,
                    &self.lens,
                    n,
                    p1.mark,
                    bits,
                    &mut self.spec_arena,
                    &mut self.vout,
                    k,
                    &mut self.diag_spec,
                )?;
                self.vout.copy_contiguous(&mut self.out);
                c
            }
        };
        Ok(Some(crc))
    }

    /// Decode a raw BWT column `(l, p)` through `decode_open_runs` (used for exhaustive testing).
    pub fn invert_raw_bwt_for_test(
        &mut self,
        ep_kind: EndpointKind,
        p1_kind: Pass1Kind,
        l: &[u8],
        p: u32,
        out: &mut Vec<u8>,
    ) {
        // Build packed maximal runs capped at 127 matching mibz2::runs::Runs::records()
        let n = l.len();
        let mut recs: Vec<u16> = Vec::new();
        let mut i = 0;
        while i < n {
            let c = l[i];
            let mut w = 1usize;
            while i + w < n && l[i + w] == c && w < 127 {
                w += 1;
            }
            recs.push(((u16::from(c)) << 8) | (w as u16));
            i += w;
        }
        self.raw_buf.resize(n + INLINE, 0);
        let p1 = match p1_kind {
            Pass1Kind::Shipped => pass1_shipped(
                &recs,
                p,
                u32::MAX,
                usize::MAX,
                &mut self.raw_buf[..],
                &mut self.spill,
                &mut self.edges,
            ),
            Pass1Kind::Slot4 => pass1_slot4(
                &recs,
                p,
                u32::MAX,
                usize::MAX,
                &mut self.raw_buf[..],
                &mut self.spill,
                &mut self.edges,
            ),
        };
        let ns = p1.ns;
        let m = p1.m;
        let mut bucket_start = [0u32; 256];
        let mut acc = 0u32;
        for (a, bs) in bucket_start.iter_mut().enumerate() {
            *bs = acc;
            acc += p1.thin[a] + p1.thick_rows[a];
        }
        let mut img_pos = [0u32; 256];
        let mut img_acc = 0u32;
        for (ip, &tk) in img_pos.iter_mut().zip(p1.thick.iter()) {
            *ip = img_acc;
            img_acc += tk;
        }
        let need_words = arena_words(ep_kind, ns, m as usize);
        if self.edges.len() < need_words {
            self.edges.resize(need_words, 0);
        }
        for idx in 0..ns {
            let at = 3 * idx;
            let c = (self.edges[at + 2] & 0xFF) as usize;
            self.edges[at + 1] += bucket_start[c];
            let slot = img_pos[c] as usize;
            img_pos[c] += 1;
            self.edges[3 * ns + slot] = idx as u32;
        }
        self.bands.clear();
        self.spelling.clear();
        let cursors = induced(
            ep_kind,
            ns,
            n as u32,
            m,
            &p1.thin,
            &mut self.edges,
            &mut self.bands,
            &mut self.spelling,
            &mut self.inline16,
            &mut self.lens,
            &mut self.stack,
            &mut self.diag_ind,
        );
        let bits = if m <= 1 { 1 } else { (m - 1).ilog2() + 1 };
        match p1_kind {
            Pass1Kind::Shipped => wire_fwd_edges::<SHIP_CHUNK, SHIP_STRIDE>(
                &self.raw_buf[..],
                &self.spill,
                &p1.heads,
                &p1.thin,
                &self.bands,
                &cursors,
                bits,
                &mut self.edges[..m as usize],
            ),
            Pass1Kind::Slot4 => wire_fwd_edges::<SLOT4_CHUNK, SLOT4_STRIDE>(
                &self.raw_buf[..],
                &self.spill,
                &p1.heads,
                &p1.thin,
                &self.bands,
                &cursors,
                bits,
                &mut self.edges[..m as usize],
            ),
        }
        crate::lanes::emit_single_lane(
            &self.edges[..m as usize],
            &self.spelling,
            &self.inline16,
            &self.lens,
            n,
            p1.mark,
            bits,
            out,
        );
    }
}
