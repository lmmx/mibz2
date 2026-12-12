#![forbid(unsafe_code)]
#![allow(dead_code)]

//! Verbatim mirror of shipped `origin/master` `src/open.rs` + `endpoint.rs` + `outq.rs` +
//! `lanes.rs`, instrumented with per-stage timers (`A6a`, `A6b`, `A6c`, `A7`, `A8`) and
//! band-export hooks so thick-span disclosure arms share the exact same `A6a`, `A6c`, `A7`,
//! and `A8` stages as shipped `Open`.

pub mod endpoint;
pub mod lanes;
pub mod outq;

use mibz2::Kernels;
use std::time::Instant;

pub const INLINE: usize = 16;
pub const LONG: u8 = u8::MAX;
pub const LIMIT: u32 = 16;

#[derive(Default, Clone, Copy, Debug)]
pub struct StageTimings {
    pub a6a_ns: u64,
    pub a6b_ns: u64,
    pub a6c_ns: u64,
    pub a7_ns: u64,
    pub a8_ns: u64,
}

impl StageTimings {
    pub fn add_assign(&mut self, o: StageTimings) {
        self.a6a_ns += o.a6a_ns;
        self.a6b_ns += o.a6b_ns;
        self.a6c_ns += o.a6c_ns;
        self.a7_ns += o.a7_ns;
        self.a8_ns += o.a8_ns;
    }
    pub fn ce_ns(&self) -> u64 {
        self.a6a_ns + self.a6b_ns + self.a6c_ns + self.a7_ns
    }
    pub fn total_ns(&self) -> u64 {
        self.ce_ns() + self.a8_ns
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Counts {
    pub open_nodes: usize,
    pub steps: usize,
    pub rules: usize,
    pub n: usize,
    pub runs: usize,
    pub retained: usize,
    pub thick: usize,
    pub bands: usize,
    pub words: usize,
    pub copies: usize,
    pub traced: usize,
    pub thick_area: usize,
    pub unit_work: usize,
    pub longest: usize,
    pub table_bytes: usize,
    pub spirals: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Strip {
    pub from: u32,
    pub to: u32,
    pub width: u32,
    pub byte: u8,
}

impl Strip {
    #[inline(always)]
    pub fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Band(pub u64);

impl Band {
    #[inline(always)]
    pub fn new(end: u32, dst: u32, code: u32) -> Self {
        debug_assert!(end <= 900_000 && dst <= 900_000 && code < (1 << 24));
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
    #[inline(always)]
    pub fn end(self) -> u32 {
        (self.0 & 0xF_FFFF) as u32
    }
    #[inline(always)]
    pub fn dst(self) -> u32 {
        ((self.0 >> 20) & 0xF_FFFF) as u32
    }
    #[inline(always)]
    pub fn code(self) -> u32 {
        (self.0 >> 40) as u32
    }
}

#[derive(Clone, Copy)]
pub struct First {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub mark_byte: u8,
    pub runs: usize,
}

impl Default for First {
    fn default() -> Self {
        First {
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            mark_byte: 0,
            runs: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };
}

#[derive(Default)]
pub struct Kernel {
    endpoint: endpoint::Endpoint,
    pub(crate) predecessor: Option<u32>,
    spill: outq::Spill,
    pub(crate) bands: Vec<Band>,
    pub(crate) spelling: Vec<u8>,
    pub(crate) edges: Vec<u32>,
    pub(crate) extra: Vec<u32>,
    pub(crate) inline16: Vec<[u8; INLINE]>,
    pub(crate) lens: Vec<u8>,
    lanes: lanes::Arena,
}

fn maximal(records: &[u16], mut visit: impl FnMut(u8, u32, u32)) {
    let mut pos = 0;
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut width = u32::from(rec & 255);
        i += 1;
        while i < records.len() && (records[i] >> 8) as u8 == c {
            width += u32::from(records[i] & 255);
            i += 1;
        }
        visit(c, pos, width);
        pos += width;
    }
}

#[inline(always)]
fn split(
    c: u8,
    pos: u32,
    width: u32,
    p: u32,
    limit: u32,
    mut visit: impl FnMut(u8, u32, u32, bool),
) {
    let end = pos + width;
    if width > limit && (pos..end).contains(&p) {
        if pos < p {
            visit(c, pos, p - pos, false);
        }
        visit(c, p, 1, true);
        if p + 1 < end {
            visit(c, p + 1, end - p - 1, false);
        }
    } else {
        visit(c, pos, width, width <= limit);
    }
}

struct Pass<'a, const CHUNK: usize = { outq::CHUNK }, const STRIDE: usize = { outq::STRIDE }> {
    queues: outq::QueuesOf<'a, CHUNK, STRIDE>,
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    f: First,
}

impl<const CHUNK: usize, const STRIDE: usize> Pass<'_, CHUNK, STRIDE> {
    #[inline(always)]
    fn take<const QUEUE: bool>(&mut self, c: u8, pos: u32, width: u32, p: u32, limit: u32) {
        self.f.runs += 1;
        if width <= limit {
            self.piece::<QUEUE>(c, pos, width, true, p);
            return;
        }
        if p.wrapping_sub(pos) >= width {
            self.piece::<QUEUE>(c, pos, width, false, p);
        } else {
            self.take_marked::<QUEUE>(c, pos, width, p, limit);
        }
    }

    #[cold]
    #[inline(never)]
    fn take_marked<const QUEUE: bool>(&mut self, c: u8, pos: u32, width: u32, p: u32, limit: u32) {
        split(c, pos, width, p, limit, |c, x, w, keep| {
            self.piece::<QUEUE>(c, x, w, keep, p)
        });
    }

    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let need = (at + 3)
            .max(2 * self.edges.len())
            .max(1024)
            .min(self.cap_strips.saturating_mul(3));
        self.edges.reserve_exact(need - self.edges.len());
        self.edges.resize(need, 0);
    }

    #[inline(always)]
    fn piece<const QUEUE: bool>(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            let f = &mut self.f;
            if p.wrapping_sub(x) < w {
                f.mark = f.m + (p - x);
                f.mark_byte = c;
            }
            if QUEUE {
                self.queues.push(a, f.m, w, &f.thin);
            }
            f.thin[a] += w;
            f.m += w;
        } else {
            if self.ns < self.cap_strips {
                let at = 3 * self.ns;
                if self.edges.len() < at + 3 {
                    self.grow_edges(at);
                }
                let f = &self.f;
                self.edges[at..at + 3].copy_from_slice(&[
                    x,
                    f.thin[a] + f.thick_rows[a],
                    (w << 8) | u32::from(c),
                ]);
            }
            self.ns += 1;
            self.f.thick[a] += 1;
            self.f.thick_rows[a] += w;
        }
    }
}

struct StripState<'a> {
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    thick: [u32; 256],
    thick_rows: [u32; 256],
    mark: u32,
    mark_byte: u8,
    merged: usize,
}

impl StripState<'_> {
    #[cold]
    #[inline(never)]
    fn grow_edges(&mut self, at: usize) {
        let need = (at + 3)
            .max(2 * self.edges.len())
            .max(1024)
            .min(self.cap_strips.saturating_mul(3));
        self.edges.reserve_exact(need - self.edges.len());
        self.edges.resize(need, 0);
    }

    #[inline(always)]
    fn push_strip(&mut self, c: u8, x: u32, w: u32, thin_a: u32) {
        let a = usize::from(c);
        if self.ns < self.cap_strips {
            let at = 3 * self.ns;
            if self.edges.len() < at + 3 {
                self.grow_edges(at);
            }
            self.edges[at..at + 3].copy_from_slice(&[
                x,
                thin_a + self.thick_rows[a],
                (w << 8) | u32::from(c),
            ]);
        }
        self.ns += 1;
        self.thick[a] += 1;
        self.thick_rows[a] += w;
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn take_thick(
    records: &[u16],
    mut i: usize,
    rec: u16,
    mut width: u32,
    a: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [outq::Slot8; 256],
    meta: &mut outq::OutQMeta<'_, { outq::CHUNK }, { outq::STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    pos: u32,
) -> (usize, u32, u32) {
    if width == 127 {
        let c_hi = rec & 0xFF00;
        while i < records.len() && (records[i] & 0xFF00) == c_hi {
            width += u32::from(records[i] & 0xFF);
            i += 1;
            st.merged += 1;
        }
    }
    let thin_a = meta.thin_of(slots, a);
    if p.wrapping_sub(pos) >= width {
        st.push_strip(a as u8, pos, width, thin_a);
    } else {
        let end = pos + width;
        if pos < p {
            st.push_strip(a as u8, pos, p - pos, thin_a);
        }
        st.mark = m;
        st.mark_byte = a as u8;
        meta.push_slow(out, slots, a, m, 1);
        m += 1;
        if p + 1 < end {
            let thin_a2 = meta.thin_of(slots, a);
            st.push_strip(a as u8, p + 1, end - p - 1, thin_a2);
        }
    }
    (i, m, pos + width)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn process_chunk_slot8<const NO_MARK: bool, const NO_EPOCH: bool>(
    records: &[u16],
    mut i: usize,
    end_i: usize,
    p: u32,
    out: &mut [u8],
    slots: &mut [outq::Slot8; 256],
    meta: &mut outq::OutQMeta<'_, { outq::CHUNK }, { outq::STRIDE }>,
    st: &mut StripState<'_>,
    mut m: u32,
    mut pos: u32,
) -> (usize, u32, u32) {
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
            let s = slots[a];
            let next_cur = s.cur + (w << 1);
            let epoch_ok = NO_EPOCH || ((m & (outq::EPOCH - 1)) + w < outq::EPOCH);
            if next_cur <= s.end && epoch_ok {
                let cur = s.cur as usize;
                outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                slots[a].cur = next_cur;
            } else {
                meta.push_slow(out, slots, a, m, w);
            }
            m += w;
            pos += w;
        } else {
            (i, m, pos) = take_thick(records, i, rec, w, a, p, out, slots, meta, st, m, pos);
        }
    }
    (i, m, pos)
}

pub fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

impl Kernel {
    fn begin<'a>(&'a mut self, out: &'a mut [u8], limit: u32, cap_strips: usize) -> Pass<'a> {
        Pass {
            queues: outq::Queues::new(out, &mut self.spill, limit),
            edges: &mut self.edges,
            ns: 0,
            cap_strips,
            f: First::default(),
        }
    }

    #[inline(never)]
    fn construct_first_slot8(
        &mut self,
        records: &[u16],
        p: u32,
        cap: Cap,
        out: &mut [u8],
    ) -> (First, usize, outq::Heads, bool) {
        const BATCH: usize = 256;
        let mut slots = [outq::Slot8::default(); 256];
        let mut meta = outq::OutQMeta::<{ outq::CHUNK }, { outq::STRIDE }>::new(
            out.len(),
            &mut self.spill,
            cap.m,
        );
        let mut st = StripState {
            edges: &mut self.edges,
            ns: 0,
            cap_strips: cap.strips,
            thick: [0; 256],
            thick_rows: [0; 256],
            mark: 0,
            mark_byte: 0,
            merged: 0,
        };
        let (mut i, mut m, mut pos) = (0usize, 0u32, 0u32);
        let total_recs = records.len();
        while i < total_recs {
            let end_i = (i + BATCH).min(total_recs);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = pos > p || (p - pos) >= chunk_recs * 127;
            let no_epoch = (m & (outq::EPOCH - 1)) + chunk_recs * LIMIT < outq::EPOCH;
            (i, m, pos) = match (no_mark, no_epoch) {
                (true, true) => process_chunk_slot8::<true, true>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (true, false) => process_chunk_slot8::<true, false>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (false, true) => process_chunk_slot8::<false, true>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
                (false, false) => process_chunk_slot8::<false, false>(
                    records, i, end_i, p, out, &mut slots, &mut meta, &mut st, m, pos,
                ),
            };
        }
        let thin = meta.all_thin(&slots);
        let heads = meta.heads();
        let over = meta.over();
        let f = First {
            thick_rows: st.thick_rows,
            thin,
            thick: st.thick,
            m,
            mark: st.mark,
            mark_byte: st.mark_byte,
            runs: total_recs - st.merged,
        };
        (f, st.ns, heads, over)
    }

    /// Pass 1 (`A6a`) for `LIMIT == 0` when no exterior queues are needed (only strip listing
    /// and per-byte histogram `all[c]` for `first[c]` coordinate resolution).
    pub fn pass1_strips_only(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
    ) -> (First, usize, [u32; 256]) {
        let mut f = First::default();
        let mut ns = 0usize;
        let edges = &mut self.edges;
        maximal(records, |c, pos, width| {
            f.runs += 1;
            split(c, pos, width, p, 0, |c, x, w, keep| {
                let a = usize::from(c);
                if keep {
                    f.mark = 0;
                    f.mark_byte = c;
                    f.thin[a] += w;
                    f.m += w;
                } else {
                    let at = 3 * ns;
                    if edges.len() < at + 3 {
                        let need = (at + 3).max(2 * edges.len()).max(1024);
                        edges.resize(need, 0);
                    }
                    edges[at..at + 3].copy_from_slice(&[
                        x,
                        f.thin[a] + f.thick_rows[a],
                        (w << 8) | u32::from(c),
                    ]);
                    ns += 1;
                    f.thick[a] += 1;
                    f.thick_rows[a] += w;
                }
            });
        });
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        assert!(f.m == 1 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        for i in 0..ns {
            let sw = &mut edges[3 * i..3 * i + 3];
            let byte = (sw[2] & 0xFF) as u8;
            sw[1] += first[usize::from(byte)];
        }
        (f, ns, first)
    }

    /// Pass 1 (`A6a`) shared with shipped `Open` for any `limit > 0`, resolving thick-strip
    /// absolute F coordinates `to = first[c] + within_bucket_offset`.
    pub fn pass1_for_disclose(
        &mut self,
        records: &[u16],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
    ) -> (First, usize, outq::Heads, [u32; 256]) {
        out.resize(n as usize + INLINE, 0);
        let cap = Cap::NONE;
        let (f, ns, heads, over) = if injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..])
        } else {
            let mut pass = self.begin(&mut out[..], cap.m, cap.strips);
            maximal(records, |c, pos, width| {
                pass.take::<true>(c, pos, width, p, limit)
            });
            (pass.f, pass.ns, pass.queues.heads(), pass.queues.over())
        };
        assert!(!over);
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        assert!(f.m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        for i in 0..ns {
            let sw = &mut self.edges[3 * i..3 * i + 3];
            let byte = (sw[2] & 0xFF) as u8;
            sw[1] += first[usize::from(byte)];
        }
        (f, ns, heads, first)
    }

    /// Run shipped `Open` end-to-end with exact per-stage timers (`A6a`, `A6b`, `A6c`, `A7`, `A8`).
    #[allow(clippy::too_many_arguments)]
    pub fn run_open_timed(
        &mut self,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
        decoded: &mut Vec<u8>,
        kernels: Kernels,
    ) -> (Counts, StageTimings, Option<u32>) {
        let mut t = StageTimings::default();
        let t0 = Instant::now();
        out.resize(n + INLINE, 0);
        let cap = Cap::NONE;
        let (f, ns, heads, over) = if injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..])
        } else {
            let mut pass = self.begin(&mut out[..], cap.m, cap.strips);
            maximal(records, |c, pos, width| {
                pass.take::<true>(c, pos, width, p, limit)
            });
            (pass.f, pass.ns, pass.queues.heads(), pass.queues.over())
        };
        assert!(!over);
        let First {
            thick_rows,
            thin,
            thick,
            m,
            mark: _,
            mark_byte: _,
            runs,
        } = f;
        let mut stats = Counts {
            n,
            runs,
            retained: m as usize,
            thick: ns,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n as u32);
        let first = starts(all);
        t.a6a_ns = t0.elapsed().as_nanos() as u64;

        let t1 = Instant::now();
        let mut write = starts(thick);
        let need = self.arena_words(ns, m as usize);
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
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        let cursors = self.induced(ns, n as u32, &thin, &mut stats);
        stats.bands = self.bands.len();
        t.a6b_ns = t1.elapsed().as_nanos() as u64;

        let (a6c_ns, a7_ns, a8_ns, crc) =
            self.wire_and_walk_timed(&f, n, &cursors, &heads, out, decoded, kernels, &mut stats);
        t.a6c_ns = a6c_ns;
        t.a7_ns = a7_ns;
        t.a8_ns = a8_ns;
        (stats, t, crc)
    }

    /// Run exact `A6c` (wiring), `A7` (lanes/emit walk), and `A8` (RLE1+CRC32) using `self.bands`,
    /// `self.spelling`, `self.inline16`, `self.lens`, and `outq` queues already in `out`.
    #[allow(clippy::too_many_arguments)]
    pub fn wire_and_walk_timed(
        &mut self,
        f: &First,
        n: usize,
        cursors: &[usize; 256],
        heads: &outq::Heads,
        out: &mut Vec<u8>,
        decoded: &mut Vec<u8>,
        kernels: Kernels,
        stats: &mut Counts,
    ) -> (u64, u64, u64, Option<u32>) {
        let m = f.m;
        let mark = f.mark;
        let mark_byte = f.mark_byte;

        let t2 = Instant::now();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        stats.table_bytes = 4 * (m as usize + self.extra.len());
        self.predecessor = None;
        let xor = !lanes::fits(wide, self.lens.len(), m, bits);
        if !wide && m >= 65_536 && xor {
            self.predecessor = Some(wire_xor_edges::<{ outq::CHUNK }, { outq::STRIDE }>(
                out,
                &self.spill,
                heads,
                &self.bands,
                cursors,
                m as usize,
                mark,
                mark_byte,
                bits,
                &mut self.edges,
            ));
        } else {
            wire_fwd_edges::<{ outq::CHUNK }, { outq::STRIDE }>(
                out,
                &self.spill,
                heads,
                &self.bands,
                cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
            );
        }
        let a6c_ns = t2.elapsed().as_nanos() as u64;

        let t3 = Instant::now();
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m, bits);
        if use_lanes {
            lanes::walk(
                &mut self.edges[..m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else if let Some(before) = self.predecessor {
            emit_bidirectional(
                &self.edges[..m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                before,
                bits,
                out,
            );
        } else {
            emit(
                &self.edges[..m as usize],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }
        let a7_ns = t3.elapsed().as_nanos() as u64;

        let t4 = Instant::now();
        decoded.clear();
        let crc = match mibz2::rle::unrle(out, decoded, kernels) {
            Ok(()) => Some(mibz2::crc::crc32(decoded, kernels)),
            Err(_) => None,
        };
        let a8_ns = t4.elapsed().as_nanos() as u64;

        (a6c_ns, a7_ns, a8_ns, crc)
    }

    /// Export all emitted response bands as `(end_f_rank, dst_l_rank, spelled_bytes)` for
    /// exact band-for-band identity checking.
    pub fn export_spelled_bands(&self) -> Vec<(u32, u32, Vec<u8>)> {
        let mut res = Vec::with_capacity(self.bands.len());
        for &b in &self.bands {
            let code = b.code() as usize;
            let len = self.lens[code];
            let word = if len == LONG {
                long_word(&self.inline16[code], &self.spelling).to_vec()
            } else {
                self.inline16[code][..usize::from(len)].to_vec()
            };
            res.push((b.end(), b.dst(), word));
        }
        res
    }

    /// Peak allocated bytes across `Kernel`'s buffers (excluding caller's `out` and `decoded`).
    pub fn allocated_bytes(&self) -> usize {
        self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.bands.capacity() * 8
            + self.spelling.capacity()
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
    }

    pub fn last_a6b_substage(&self) -> (u64, u64, u64) {
        (
            self.endpoint.prep_ns,
            self.endpoint.elim_ns,
            self.endpoint.emit_ns,
        )
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_xor_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    m: usize,
    mark: u32,
    mark_byte: u8,
    bits: u32,
    edges: &mut [u32],
) -> u32 {
    edges[..m].fill(0);
    let cells = std::cell::Cell::from_mut(edges).as_slice_of_cells();
    let mut predecessor = mark;
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue =
            outq::XorReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a, cells, mark, mark_byte);
        for &band in bslice {
            let bend = band.end();
            queue.wire_xor(
                band.dst() as usize,
                (bend - k) as usize,
                band.code() << bits,
                &mut predecessor,
            );
            k = bend;
        }
    }
    predecessor
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            queue.wire(&mut edges[dst..dst + span], pack);
            k = bend;
        }
    }
}

pub fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

pub fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

pub fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    if inline16.len() < 256 {
        inline16.clear();
        inline16.extend((0..=255u8).map(|c| {
            let mut v = [0; INLINE];
            v[0] = c;
            v
        }));
        lens.clear();
        lens.resize(256, 1);
    }
    inline16.truncate(256);
    lens.truncate(256);
    inline16.reserve_exact(words);
    lens.reserve_exact(words);
}

#[allow(clippy::too_many_arguments)]
pub fn emit(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mut at = 0;
    let mask = (1 << bits) - 1;
    let mut j = mark;
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            edge >> bits
        } else {
            extra[j as usize]
        } as usize;
        j = edge & mask;
        let len = lens[code];
        if len != LONG {
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[allow(clippy::too_many_arguments)]
fn emit_bidirectional(
    edges: &[u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    before: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mask = (1 << bits) - 1;
    let (mut prev, mut front) = (before, mark);
    let (mut back, mut next) = (before, mark);
    let (mut lo, mut hi) = (0, n);
    for pair in 0..=edges.len() / 2 {
        if lo == hi || (pair != 0 && front == next) {
            break;
        }
        let ef = edges[front as usize];
        let cf = (ef >> bits) as usize;
        let single = front == back;
        let lf = lens[cf];
        if lf != LONG && hi - lo >= INLINE {
            out[lo..lo + INLINE].copy_from_slice(&inline[cf]);
            lo += usize::from(lf);
        } else {
            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }
        if single {
            break;
        }
        let eb = edges[back as usize];
        let cb = (eb >> bits) as usize;
        let lb = lens[cb];
        if lb != LONG && hi - lo >= INLINE {
            let shifted = u128::from_le_bytes(inline[cb]) << (8 * (INLINE - usize::from(lb)));
            out[hi - INLINE..hi].copy_from_slice(&shifted.to_le_bytes());
            hi -= usize::from(lb);
        } else {
            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        }
        (prev, front) = (front, (ef & mask) ^ prev);
        (next, back) = (back, (eb & mask) ^ next);
    }
    if lo < hi {
        out.copy_within(hi..n, lo);
        out.truncate(lo + (n - hi));
        repeat(n, out);
    } else {
        out.truncate(n);
    }
}

pub fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}
