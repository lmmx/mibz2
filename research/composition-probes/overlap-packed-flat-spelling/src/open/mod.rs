#![forbid(unsafe_code)]
#![allow(dead_code)]

//! Standalone copy of shipped `src/open.rs` (`bff974f7`) with parameterized strip selection
//! (`Uniform` and `PerByte`) and `#[inline(never)]` phase markers for exact Callgrind/Cachegrind
//! attribution. `endpoint.rs` and `lanes.rs` are verbatim copies; `outq.rs` adds only `push_wide`.

mod endpoint;
mod lanes;
pub mod open2;
mod outq;

pub use endpoint::DagMode;
pub use open2::{LabelledPerm, Level2Scratch};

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
    pub dag_inherit_hits: usize,
    pub dag_inherit_bytes: usize,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct BlockMetrics {
    pub counts: Counts,
    pub dict_len: usize,
    pub long_words: usize,
    pub spelling_bytes: usize,
    pub edges_bytes: usize,
    pub extra_bytes: usize,
    pub used_lanes: bool,
    pub used_wide_links: bool,
    pub used_wide_edges: bool,
}

#[derive(Clone, Debug)]
pub enum Selection {
    /// Keep runs with `width <= limit` thin; eliminate `width > limit`.
    Uniform { limit: u32, fast_wide_outq: bool },
    /// Per-byte threshold: keep runs of byte `c` with `width <= limits[c]` thin.
    /// Setting `limits[c] = u32::MAX` keeps every run of byte `c` thin (never eliminated).
    PerByte {
        limits: Box<[u32; 256]>,
        fast_wide_outq: bool,
    },
}

#[derive(Clone, Copy)]
pub(super) struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

impl Strip {
    #[inline(always)]
    pub(super) fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Band(u64);

impl Band {
    #[inline(always)]
    pub(super) fn new(end: u32, dst: u32, code: u32) -> Self {
        debug_assert!(end <= 900_000 && dst <= 900_000 && code < (1 << 24));
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
    #[inline(always)]
    pub(super) fn end(self) -> u32 {
        (self.0 & 0xF_FFFF) as u32
    }
    #[inline(always)]
    pub(super) fn dst(self) -> u32 {
        ((self.0 >> 20) & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn code(self) -> u32 {
        (self.0 >> 40) as u32
    }
}

#[derive(Default)]
pub struct Kernel {
    endpoint: endpoint::Endpoint,
    predecessor: Option<u32>,
    spill: outq::Spill,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    lanes: lanes::Arena,
}

#[inline(always)]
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

#[derive(Clone, Copy)]
struct First {
    thick_rows: [u32; 256],
    thin: [u32; 256],
    thick: [u32; 256],
    m: u32,
    mark: u32,
    mark_byte: u8,
    runs: usize,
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

fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut total = 0;
    counts.map(|w| {
        let start = total;
        total += w;
        start
    })
}

struct Pass<'a> {
    queues: outq::Queues<'a>,
    edges: &'a mut Vec<u32>,
    ns: usize,
    cap_strips: usize,
    f: First,
}

impl Pass<'_> {
    #[inline(always)]
    fn take<const WIDE_PUSH: bool>(&mut self, c: u8, pos: u32, width: u32, p: u32, limit: u32) {
        self.f.runs += 1;
        if width <= limit {
            self.piece::<WIDE_PUSH>(c, pos, width, true, p);
            return;
        }
        if p.wrapping_sub(pos) >= width {
            self.piece::<WIDE_PUSH>(c, pos, width, false, p);
        } else {
            self.take_marked::<WIDE_PUSH>(c, pos, width, p, limit);
        }
    }

    #[cold]
    #[inline(never)]
    fn take_marked<const WIDE_PUSH: bool>(
        &mut self,
        c: u8,
        pos: u32,
        width: u32,
        p: u32,
        limit: u32,
    ) {
        split(c, pos, width, p, limit, |c, x, w, keep| {
            self.piece::<WIDE_PUSH>(c, x, w, keep, p)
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
    fn piece<const WIDE_PUSH: bool>(&mut self, c: u8, x: u32, w: u32, keep: bool, p: u32) {
        let a = usize::from(c);
        if keep {
            let f = &mut self.f;
            if p.wrapping_sub(x) < w {
                f.mark = f.m + (p - x);
                f.mark_byte = c;
            }
            if WIDE_PUSH {
                self.queues.push_wide(a, f.m, w, &f.thin);
            } else {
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

impl Kernel {
    #[inline(never)]
    fn phase_pass1_uniform<const WIDE_PUSH: bool>(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        out: &mut Vec<u8>,
    ) -> (First, usize, outq::Heads) {
        out.resize(n as usize + INLINE, 0);
        let mut pass = Pass {
            queues: outq::Queues::new(&mut out[..], &mut self.spill, u32::MAX),
            edges: &mut self.edges,
            ns: 0,
            cap_strips: usize::MAX,
            f: First::default(),
        };
        maximal(records, |c, pos, width| {
            pass.take::<WIDE_PUSH>(c, pos, width, p, limit);
        });
        let ns = pass.ns;
        let heads = pass.queues.heads();
        (pass.f, ns, heads)
    }

    #[inline(never)]
    fn phase_pass1_per_byte<const WIDE_PUSH: bool>(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limits: &[u32; 256],
        out: &mut Vec<u8>,
    ) -> (First, usize, outq::Heads) {
        out.resize(n as usize + INLINE, 0);
        let mut pass = Pass {
            queues: outq::Queues::new(&mut out[..], &mut self.spill, u32::MAX),
            edges: &mut self.edges,
            ns: 0,
            cap_strips: usize::MAX,
            f: First::default(),
        };
        maximal(records, |c, pos, width| {
            let lim = limits[usize::from(c)];
            pass.take::<WIDE_PUSH>(c, pos, width, p, lim);
        });
        let ns = pass.ns;
        let heads = pass.queues.heads();
        (pass.f, ns, heads)
    }

    #[inline(never)]
    fn phase_induced(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        stats: &mut Counts,
    ) -> ([usize; 256], bool) {
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        assert!(f.m > 0 && all.iter().sum::<u32>() == n);
        stats.retained = f.m as usize;
        stats.thick = ns;
        let first = starts(all);
        let mut write = starts(f.thick);
        let need = self.arena_words(ns, f.m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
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
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        let used_wide_links = self.wide(ns);
        let cursors = self.induced(ns, n, &f.thin, stats);
        stats.bands = self.bands.len();
        (cursors, used_wide_links)
    }

    #[inline(never)]
    fn phase_wire(
        &mut self,
        f: &First,
        out: &[u8],
        heads: &outq::Heads,
        cursors: &[usize; 256],
        stats: &mut Counts,
    ) -> (u32, bool) {
        let m = f.m;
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
                f.mark,
                f.mark_byte,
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
        (bits, wide)
    }

    #[inline(never)]
    fn phase_walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) -> bool {
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(
                self.predecessor,
                &self.edges[..m],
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
        use_lanes
    }

    pub fn run_policy(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        sel: &Selection,
        out: &mut Vec<u8>,
    ) -> BlockMetrics {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let (f, ns, heads) = match sel {
            Selection::Uniform {
                limit,
                fast_wide_outq: false,
            } => self.phase_pass1_uniform::<false>(records, n as u32, p, *limit, out),
            Selection::Uniform {
                limit,
                fast_wide_outq: true,
            } => self.phase_pass1_uniform::<true>(records, n as u32, p, *limit, out),
            Selection::PerByte {
                limits,
                fast_wide_outq: false,
            } => self.phase_pass1_per_byte::<false>(records, n as u32, p, limits, out),
            Selection::PerByte {
                limits,
                fast_wide_outq: true,
            } => self.phase_pass1_per_byte::<true>(records, n as u32, p, limits, out),
        };
        let mut stats = Counts {
            n,
            runs: f.runs,
            ..Counts::default()
        };
        let (cursors, used_wide_links) = self.phase_induced(&f, ns, n as u32, &mut stats);
        let (bits, used_wide_edges) = self.phase_wire(&f, &out[..], &heads, &cursors, &mut stats);
        let used_lanes = self.phase_walk(n, stats.retained, f.mark, bits, out);
        let long_words = self.lens[256..].iter().filter(|&&l| l == LONG).count();
        BlockMetrics {
            counts: stats,
            dict_len: self.lens.len(),
            long_words,
            spelling_bytes: self.spelling.len(),
            edges_bytes: 4 * stats.retained,
            extra_bytes: 4 * self.extra.len(),
            used_lanes,
            used_wide_links,
            used_wide_edges,
        }
    }

    /// Run `OpenCells` under `sel` and return the exact `edges` permutation (`next_j`, `code`),
    /// word lengths per code, `mark`, `m`, `bands.len()`, and `BlockMetrics`, plus decoded bytes
    /// in `out` (guaranteed identical to `run_policy`).
    pub fn inspect_block(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        sel: &Selection,
        out: &mut Vec<u8>,
    ) -> OpenBlockSnapshot {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let (f, ns, heads) = match sel {
            Selection::Uniform {
                limit,
                fast_wide_outq: false,
            } => self.phase_pass1_uniform::<false>(records, n as u32, p, *limit, out),
            Selection::Uniform {
                limit,
                fast_wide_outq: true,
            } => self.phase_pass1_uniform::<true>(records, n as u32, p, *limit, out),
            Selection::PerByte {
                limits,
                fast_wide_outq: false,
            } => self.phase_pass1_per_byte::<false>(records, n as u32, p, limits, out),
            Selection::PerByte {
                limits,
                fast_wide_outq: true,
            } => self.phase_pass1_per_byte::<true>(records, n as u32, p, limits, out),
        };
        let mut stats = Counts {
            n,
            runs: f.runs,
            ..Counts::default()
        };
        let (cursors, used_wide_links) = self.phase_induced(&f, ns, n as u32, &mut stats);

        // Always wire forward edges for exact inspection (so `edges[j]` holds `(code, next_j)`).
        let m = f.m;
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
        wire_fwd_edges::<{ outq::CHUNK }, { outq::STRIDE }>(
            &out[..],
            &self.spill,
            &heads,
            &self.bands,
            &cursors,
            bits,
            wide,
            &mut self.edges,
            &mut self.extra,
        );

        let mask = (1u32 << bits) - 1;
        let mut next_row = vec![0u32; m as usize];
        let mut row_code = vec![0u32; m as usize];
        let mut row_wlen = vec![0u32; m as usize];
        let mut long_visits = 0u64;
        let mut lit_visits = 0u64;
        for j in 0..m as usize {
            let e = self.edges[j];
            let nxt = e & mask;
            let code = if wide { self.extra[j] } else { e >> bits };
            let l = self.lens[code as usize];
            let wl = if l == LONG {
                long_visits += 1;
                long_word(&self.inline16[code as usize], &self.spelling).len() as u32
            } else {
                if code < 256 {
                    lit_visits += 1;
                }
                u32::from(l)
            };
            next_row[j] = nxt;
            row_code[j] = code;
            row_wlen[j] = wl;
        }

        // Capture `self.bands` metadata before walking.
        let mut induced_bands = Vec::with_capacity(self.bands.len());
        let mut k = 0u32;
        for a in 0..256 {
            let end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            for &b in &self.bands[cursors[a]..end] {
                let bend = b.end();
                let span = bend - k;
                let code = b.code();
                let l = self.lens[code as usize];
                let wl = if l == LONG {
                    long_word(&self.inline16[code as usize], &self.spelling).len() as u32
                } else {
                    u32::from(l)
                };
                induced_bands.push((a as u8, b.dst(), span, code, wl));
                k = bend;
            }
        }

        let used_lanes = self.phase_walk(n, stats.retained, f.mark, bits, out);
        let long_words = self.lens[256..].iter().filter(|&&l| l == LONG).count();
        let metrics = BlockMetrics {
            counts: stats,
            dict_len: self.lens.len(),
            long_words,
            spelling_bytes: self.spelling.len(),
            edges_bytes: 4 * stats.retained,
            extra_bytes: 4 * self.extra.len(),
            used_lanes,
            used_wide_links,
            used_wide_edges: wide,
        };
        OpenBlockSnapshot {
            metrics,
            m,
            mark: f.mark,
            thin: f.thin,
            thick_rows: f.thick_rows,
            thick: f.thick,
            next_row,
            row_code,
            row_wlen,
            lit_visits,
            long_visits,
            induced_bands,
        }
    }
}

/// Complete snapshot of an `OpenCells` block construction for Stage 1 residual oracle analysis.
pub struct OpenBlockSnapshot {
    pub metrics: BlockMetrics,
    pub m: u32,
    pub mark: u32,
    pub thin: [u32; 256],
    pub thick_rows: [u32; 256],
    pub thick: [u32; 256],
    pub next_row: Vec<u32>,
    pub row_code: Vec<u32>,
    pub row_wlen: Vec<u32>,
    pub lit_visits: u64,
    pub long_visits: u64,
    /// `(byte_a, dst, span, code, word_len)` for each post-induced band in `self.bands`.
    pub induced_bands: Vec<(u8, u32, u32, u32, u32)>,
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

#[allow(clippy::too_many_arguments)]
fn walk_slices(
    predecessor: Option<u32>,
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
    if let Some(before) = predecessor {
        emit_bidirectional(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}

pub(super) const INLINE: usize = 16;
pub(super) const LONG: u8 = u8::MAX;

pub(super) fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

pub(super) fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

pub(super) fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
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
pub(super) fn emit(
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
            (edge >> bits) as usize
        } else {
            extra[j as usize] as usize
        };
        j = edge & mask;
        let len = lens[code];
        if len != LONG {
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n.saturating_sub(at));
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

pub(super) fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}

/// Reusable 4-lane bounded-slab walk arena wrapper (`<= 80 KiB`).
#[derive(Default)]
pub struct WalkArena(lanes::Arena);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RepackMode {
    S0Unpacked,
    S1Contain,
    S2MatchtigSize,
    S3HotColdLocal,
    S4HotOnly,
}

impl Kernel {
    pub fn set_dag_mode(&mut self, mode: DagMode) {
        self.endpoint.dag_mode = mode;
    }

    /// Construct an `Open^1(limit)` `LabelledPerm` directly (without running the walk)
    /// under the specified `DagMode`, returning both the extracted permutation and metrics.
    pub fn build_perm(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        dag_mode: DagMode,
        scratch_out: &mut Vec<u8>,
    ) -> (LabelledPerm, BlockMetrics) {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        self.endpoint.dag_mode = dag_mode;
        let (f, ns, heads) =
            self.phase_pass1_uniform::<false>(records, n as u32, p, limit, scratch_out);
        let mut stats = Counts {
            n,
            runs: f.runs,
            ..Counts::default()
        };
        let (cursors, used_wide_links) = self.phase_induced(&f, ns, n as u32, &mut stats);
        let m = f.m;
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
        wire_fwd_edges::<{ outq::CHUNK }, { outq::STRIDE }>(
            &scratch_out[..],
            &self.spill,
            &heads,
            &self.bands,
            &cursors,
            bits,
            wide,
            &mut self.edges,
            &mut self.extra,
        );
        let long_words = self.lens[256..].iter().filter(|&&l| l == LONG).count();
        let metrics = BlockMetrics {
            counts: stats,
            dict_len: self.lens.len(),
            long_words,
            spelling_bytes: self.spelling.len(),
            edges_bytes: 4 * stats.retained,
            extra_bytes: 4 * self.extra.len(),
            used_lanes: false,
            used_wide_links,
            used_wide_edges: wide,
        };
        let perm = LabelledPerm {
            m,
            mark: f.mark,
            bits,
            wide,
            edges: self.edges[..m as usize].to_vec(),
            extra: if wide {
                self.extra[..m as usize].to_vec()
            } else {
                Vec::new()
            },
            inline16: self.inline16.clone(),
            lens: self.lens.clone(),
            spelling: self.spelling.clone(),
        };
        (perm, metrics)
    }
}

/// Run the verbatim shipped 4-lane bounded-slab walk (`lanes::walk`) on any `LabelledPerm`
/// (`Open^1(16)`, `Open^1(4)`, `Open^2(16,4)`, or repacked `S0`–`S4`).
/// Clones only the tagged anchor edges? No — `lanes::walk` restores all 16 anchor tag bits
/// before returning, so we take `&mut [u32]` on `perm.edges` cleanly with zero allocation.
#[inline(never)]
pub fn walk_perm_4lane(
    perm: &mut LabelledPerm,
    n: usize,
    arena: &mut WalkArena,
    out: &mut Vec<u8>,
) -> bool {
    let m = perm.m as usize;
    if lanes::fits(perm.wide, perm.lens.len(), perm.m, perm.bits) {
        lanes::walk(
            &mut perm.edges[..m],
            &perm.spelling,
            &perm.inline16,
            &perm.lens,
            n,
            perm.mark,
            perm.bits,
            &mut arena.0,
            out,
        );
        true
    } else {
        emit(
            &perm.edges[..m],
            &perm.extra,
            &perm.spelling,
            &perm.inline16,
            &perm.lens,
            n,
            perm.mark,
            perm.bits,
            out,
        );
        false
    }
}

/// Repack ONLY the live `LONG` (`len > 16`) words in `perm.spelling` using `mode`, leaving
/// `edges`, `m`, `mark`, `bits`, and `inline16` short words 100% bit-identical.
/// Computes exact per-code visit frequencies from `perm.edges[0..m]` (every retained row on
/// a single-cycle BWT is visited once) and verifies 100% byte-exactness of every repacked span.
pub fn repack_perm_long(
    perm: &LabelledPerm,
    mode: RepackMode,
    min_ov: usize,
    hot_frac: f64,
) -> (LabelledPerm, crate::packer::PackStats) {
    let dict_len = perm.lens.len();
    let mut freqs = vec![0u64; dict_len];
    let mask = (1u32 << perm.bits) - 1;
    let m = perm.m as usize;
    if perm.wide {
        for &c in &perm.extra[..m] {
            freqs[c as usize] += 1;
        }
    } else {
        for &e in &perm.edges[..m] {
            let c = (e >> perm.bits) as usize;
            freqs[c] += 1;
        }
    }
    let _ = mask;

    // Collect distinct live `LONG` codes (visited at least once) and deduplicate identical
    // byte slices (e.g., if a direct-mapped cache collision created two codes with equal bytes).
    let mut long_codes: Vec<usize> = Vec::new();
    let mut words: Vec<&[u8]> = Vec::new();
    let mut w_freqs: Vec<u64> = Vec::new();
    for (code, &freq) in freqs.iter().enumerate().take(dict_len) {
        if perm.lens[code] == LONG && freq > 0 {
            let w = long_word(&perm.inline16[code], &perm.spelling);
            long_codes.push(code);
            words.push(w);
            w_freqs.push(freq);
        }
    }

    let packed = match mode {
        RepackMode::S0Unpacked => crate::packer::pack_unpacked(&words, 0),
        RepackMode::S1Contain => crate::packer::pack_containment(&words, 0),
        RepackMode::S2MatchtigSize => crate::packer::pack_matchtig_size(&words, min_ov, 0),
        RepackMode::S3HotColdLocal => {
            crate::packer::pack_hot_cold_local(&words, &w_freqs, hot_frac, min_ov, 0)
        }
        RepackMode::S4HotOnly => crate::packer::pack_hot_only(&words, &w_freqs, 0),
    };
    crate::packer::verify_packed_arena(&packed, &words, 0);

    let mut out = perm.clone();
    out.spelling = packed.spelling;
    for (&code, &(start, len)) in long_codes.iter().zip(packed.spans.iter()) {
        out.inline16[code] = long_slot(start, start + len);
    }
    (out, packed.stats)
}
