#![forbid(unsafe_code)]
//! Unified `#![forbid(unsafe_code)]` Open-block kernels for comparing:
//! - Forward `Slot4 OutQ16` + `OverlaidAos6` + (`W4` stitch | Forward `CO-L1RC`):
//!   `C1_fwd_v2b`, `C2_fwd_col1rc`, `C3_fwd_dmtf_col1rc`
//! - Zero-`OutQ16` Backward `OpenLF` + `OverlaidAos6` + (`BackRa` | Reverse-Read `CO-L1RC-LF`
//!   reusing `thin_runs` `u16_buf` as `tape`):
//!   `V0_lf_v2_backra`, `V1_lf_dmtf_backra`, `V2..V6` (`DMTF-OpenLF-COL1RC`).

#[allow(dead_code)]
pub mod backra_lf;
pub mod cycle_tape_lf;
#[allow(dead_code)]
pub mod endpoint_overlay;
#[allow(dead_code)]
pub mod lanes;
pub mod open_lf;
#[allow(
    dead_code,
    clippy::chunks_exact_to_as_chunks,
    clippy::manual_is_multiple_of
)]
mod outq;

pub use cycle_tape_lf::{CycleArena, CycleSpec, CycleTelemetry};
pub use endpoint_overlay::{long_word, INLINE, LONG};
pub use lanes::WalkMode;
pub use open_lf::{DirectLfPass, LfBackend, OpenHeapBreakdown, OpenLfKernel};

use cycle_tape_lf::{repeat_period as repeat, walk_cycle_rle_crc_with_tape};
use endpoint_overlay::{arena_words_aos6, induced_aos6_overlay, Band, EndpointScratch};
use mibz2::{crc, rle, ErrorKind, Kernels};

pub const LIMIT: u32 = 16;
const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
const OPEN_BAND: (usize, usize) = (21, 100);
const DENSE_M_16: u32 = 256_000;
const DENSE_STRIPS: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };

    #[inline]
    pub fn dense(n: usize) -> Cap {
        Cap {
            m: DENSE_M_16.min((n as u64 * 27 / 100) as u32),
            strips: DENSE_STRIPS,
        }
    }
}

#[inline]
pub fn open_cap(cap127_recs: usize, n: usize, p: u32) -> Option<Cap> {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        None
    } else if cap127_recs * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
        Some(Cap::NONE)
    } else if cap127_recs * OPEN_BAND.1 < n * OPEN_BAND.0 {
        Some(Cap::dense(n))
    } else {
        None
    }
}

#[inline(always)]
fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FwdBackend {
    W4Stitch,
    CycleForward(CycleSpec),
}

impl FwdBackend {
    #[inline]
    pub const fn is_cycle_fused(self) -> bool {
        matches!(self, Self::CycleForward(_))
    }
}

/// Reusable Forward `Slot4 OutQ16` + `OverlaidAos6` kernel (`C1_fwd_v2b`, `C2_fwd_col1rc`,
/// `C3_fwd_dmtf_col1rc`).
#[derive(Default)]
pub struct OpenFwdKernel {
    endpoint: EndpointScratch,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    spill: outq::Spill,
    /// Dedicated `u16` tape for Forward `CO-L1RC` (`OutQ16` cannot be reused as `tape` cleanly
    /// while `out` is written during Phase B).
    tape: Vec<u16>,
    lanes_arena: lanes::Arena,
    cycle_arena: CycleArena,
}

impl OpenFwdKernel {
    pub fn heap_breakdown(&self, bwt_out_cap: usize, outq_out_cap: usize) -> OpenHeapBreakdown {
        OpenHeapBreakdown {
            edges_bytes: self.edges.capacity() * 4 + self.extra.capacity() * 4,
            u16_buf_bytes: self.tape.capacity() * 2,
            outq_bytes: self.spill.scratch_bytes() + outq_out_cap,
            endpoint_aux_bytes: self.endpoint.scratch_bytes()
                + self.bands.capacity() * std::mem::size_of::<Band>(),
            words_bytes: self.spelling.capacity()
                + self.inline16.capacity() * INLINE
                + self.lens.capacity(),
            walk_arena_bytes: self.lanes_arena.scratch_bytes() + self.cycle_arena.scratch_bytes(),
            bwt_out_bytes: bwt_out_cap,
        }
    }

    pub fn cycle_telemetry(&self) -> CycleTelemetry {
        self.cycle_arena.telemetry
    }

    pub fn stream_parts<'a>(
        &'a mut self,
        outq_backing: &'a mut Vec<u8>,
        bound_n: usize,
    ) -> FwdStreamParts<'a> {
        let want = bound_n + INLINE;
        if outq_backing.len() < want {
            outq_backing.resize(want, 0);
        }
        FwdStreamParts {
            out: outq_backing.as_mut_slice(),
            spill: &mut self.spill,
            edges: &mut self.edges,
        }
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn finish_stream(
        &mut self,
        done: FwdStreamDone,
        n: usize,
        p: u32,
        cap127_recs: usize,
        backend: FwdBackend,
        bwt_out: &mut Vec<u8>,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<Option<u32>, ErrorKind> {
        let Some(cap) = open_cap(cap127_recs, n, p) else {
            return Ok(None);
        };
        if done.over || done.m > cap.m || done.ns > cap.strips || done.m == 0 {
            return Ok(None);
        }
        let crc = self.wire_and_walk(done, n as u32, backend, bwt_out, out, kernels)?;
        Ok(Some(crc))
    }

    /// Non-streamed Pass 1 from `V2MaximalSink.maximal` (for short tail blocks).
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn run_from_maxruns(
        &mut self,
        maximal: &[u32],
        cap127_recs: usize,
        n: usize,
        p: u32,
        backend: FwdBackend,
        bwt_out: &mut Vec<u8>,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<Option<u32>, ErrorKind> {
        let Some(cap) = open_cap(cap127_recs, n, p) else {
            return Ok(None);
        };
        let done = {
            let backing: &mut Vec<u8> = if backend.is_cycle_fused() {
                &mut *out
            } else {
                &mut *bwt_out
            };
            let parts = self.stream_parts(backing, n);
            let mut pass = FwdStreamPass::new(parts, p, cap.m, cap.strips.min(65_536));
            pass.push_batch(maximal);
            pass.finish()
        };
        if done.over || done.m > cap.m || done.ns > cap.strips || done.m == 0 {
            return Ok(None);
        }
        let crc = self.wire_and_walk(done, n as u32, backend, bwt_out, out, kernels)?;
        Ok(Some(crc))
    }

    #[inline(never)]
    fn wire_and_walk(
        &mut self,
        done: FwdStreamDone,
        n: u32,
        backend: FwdBackend,
        bwt_out: &mut Vec<u8>,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<u32, ErrorKind> {
        let FwdStreamDone {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            ns,
            heads,
            over: _,
        } = done;

        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        debug_assert!(m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(thick);

        let need = arena_words_aos6(ns, m as usize + 8);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }

        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let byte = (sw[2] & 0xFF) as u8;
                let a = usize::from(byte);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }

        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 && self.spelling.capacity() < 48 * 1024 {
            self.spelling
                .reserve_exact(48 * 1024 - self.spelling.capacity());
        }

        let cursors = induced_aos6_overlay::<false>(
            &mut self.endpoint,
            &mut self.edges,
            &mut self.bands,
            &mut self.spelling,
            &mut self.inline16,
            &mut self.lens,
            ns,
            n,
            m,
            &thin,
        );

        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }

        {
            let outq_backing: &[u8] = if backend.is_cycle_fused() {
                out
            } else {
                bwt_out
            };
            for a in 0..256 {
                if thin[a] == 0 {
                    continue;
                }
                let mut reader = outq::ReaderOf::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>::new(
                    outq_backing,
                    &self.spill,
                    &heads,
                    a,
                );
                let mut b_idx = cursors[a];
                let mut left = thin[a] as usize;
                let mut start = if b_idx == 0 {
                    0
                } else {
                    self.bands[b_idx - 1].end()
                };
                while left > 0 {
                    let b = self.bands[b_idx];
                    let take = ((b.end() - start) as usize).min(left);
                    let dst = b.dst() as usize;
                    if !wide {
                        reader.wire(&mut self.edges[dst..dst + take], b.code() << bits);
                    } else {
                        reader.wire(&mut self.edges[dst..dst + take], 0);
                        self.extra[dst..dst + take].fill(b.code());
                    }
                    left -= take;
                    start = b.end();
                    b_idx += 1;
                }
            }
        }

        match backend {
            FwdBackend::CycleForward(spec) => walk_cycle_rle_crc_with_tape::<false>(
                spec,
                &mut self.edges[..m as usize],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n as usize,
                mark,
                bits,
                &mut self.tape,
                &mut self.cycle_arena,
                out,
                kernels,
            ),
            FwdBackend::W4Stitch => {
                if lanes::fits(wide, self.lens.len(), m, bits) {
                    lanes::walk(
                        WalkMode::W4,
                        &mut self.edges[..m as usize],
                        &self.spelling,
                        &self.inline16,
                        &self.lens,
                        n as usize,
                        mark,
                        bits,
                        &mut self.lanes_arena,
                        bwt_out,
                    );
                } else {
                    emit(
                        &self.edges[..m as usize],
                        &self.extra,
                        &self.spelling,
                        &self.inline16,
                        &self.lens,
                        n as usize,
                        mark,
                        bits,
                        bwt_out,
                    );
                }
                out.clear();
                rle::unrle(bwt_out, out, kernels)?;
                Ok(crc::crc32(out, kernels))
            }
        }
    }
}

pub struct FwdStreamParts<'a> {
    out: &'a mut [u8],
    spill: &'a mut outq::Spill,
    edges: &'a mut Vec<u32>,
}

pub struct FwdStreamDone {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub ns: usize,
    heads: outq::Heads,
    pub over: bool,
}

pub struct FwdStreamPass<'a> {
    queues: outq::QueuesOf<'a, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>,
    edges: &'a mut Vec<u32>,
    thick_rows: [u32; 256],
    thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub ns: usize,
    pub pos: u32,
    p: u32,
    cap_m: u32,
    cap_strips: usize,
    pub over: bool,
}

impl<'a> FwdStreamPass<'a> {
    pub fn new(parts: FwdStreamParts<'a>, p: u32, cap_m: u32, cap_strips: usize) -> Self {
        let queues = outq::QueuesOf::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>::new(
            parts.out,
            parts.spill,
            cap_m,
        );
        Self {
            queues,
            edges: parts.edges,
            thick_rows: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            ns: 0,
            pos: 0,
            p,
            cap_m,
            cap_strips,
            over: false,
        }
    }

    #[cold]
    #[inline(never)]
    fn push_thick(&mut self, c: u8, x: u32, w: u32) {
        let a = usize::from(c);
        if self.ns < self.cap_strips {
            let at = 3 * self.ns;
            if self.edges.len() < at + 3 {
                OpenLfKernel::grow_edges(self.edges, at, self.cap_strips);
            }
            let thin_a = self.queues.exact_thin_a(a);
            self.edges[at] = x;
            self.edges[at + 1] = thin_a + self.thick_rows[a];
            self.edges[at + 2] = (w << 8) | u32::from(c);
        }
        self.ns += 1;
        self.thick[a] += 1;
        self.thick_rows[a] += w;
        if self.ns > self.cap_strips {
            self.over = true;
        }
    }

    /// Direct per-run push for `DirectSlot4Sink` (`C3_fwd_dmtf_col1rc`): avoids `v2.maximal`
    /// completely by pushing straight into `Slot4 OutQ16`.
    #[inline(always)]
    pub fn push_run_direct(&mut self, c: u8, w: u32) {
        let pos = self.pos;
        if w <= LIMIT {
            if self.p.wrapping_sub(pos) < w {
                self.mark = self.m + (self.p - pos);
            }
            self.queues.push_slot8(usize::from(c), self.m, w);
            self.m += w;
            self.pos = pos + w;
            if self.m > self.cap_m {
                self.over = true;
            }
        } else {
            self.push_thick_maybe_split(c, pos, w);
            self.pos = pos + w;
        }
    }

    #[cold]
    #[inline(never)]
    fn push_thick_maybe_split(&mut self, c: u8, pos: u32, w: u32) {
        if self.p.wrapping_sub(pos) >= w {
            self.push_thick(c, pos, w);
        } else {
            let end = pos + w;
            if pos < self.p {
                self.push_thick(c, pos, self.p - pos);
            }
            self.mark = self.m;
            self.queues.push_slot8(usize::from(c), self.m, 1);
            self.m += 1;
            if self.m > self.cap_m {
                self.over = true;
            }
            if self.p + 1 < end {
                self.push_thick(c, self.p + 1, end - self.p - 1);
            }
        }
    }

    #[inline(never)]
    pub fn push_batch(&mut self, maximal: &[u32]) {
        for &packed in maximal {
            let c = (packed >> 24) as u8;
            let w = packed & 0x00FF_FFFF;
            if w > 0 {
                self.push_run_direct(c, w);
            }
        }
    }

    pub fn finish(self) -> FwdStreamDone {
        let thin = std::array::from_fn(|a| self.queues.exact_thin_a(a));
        let over = self.over || self.queues.over();
        let heads = self.queues.heads();
        FwdStreamDone {
            thick_rows: self.thick_rows,
            thin,
            thick: self.thick,
            m: self.m,
            mark: self.mark,
            ns: self.ns,
            heads,
            over,
        }
    }
}

/// Single-lane forward fallback required by `lanes.rs`.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn emit(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    let m = edges.len();
    let mask = (1u32 << bits) - 1;
    let wide = !extra.is_empty();
    out.clear();
    if out.capacity() < n {
        out.reserve(n - out.capacity());
    }
    let mut j = mark;
    for _ in 0..m {
        let e = edges[j as usize];
        let code = if wide {
            extra[j as usize] as usize
        } else {
            (e >> bits) as usize
        };
        j = e & mask;
        let len = lens[code];
        let word: &[u8] = if len == LONG {
            long_word(&inline[code], spelling)
        } else {
            &inline[code][..usize::from(len)]
        };
        let take = word.len().min(n - out.len());
        out.extend_from_slice(&word[..take]);
        if j == mark || out.len() == n {
            break;
        }
    }
    repeat(n, out);
}
