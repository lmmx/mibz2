#![forbid(unsafe_code)]
//! Clean standalone copy of `src/open.rs` for the `decoder-composition` challenger.
//! Exposes both the unfused `try_run` path (matching production `OpenCells`) and the
//! streaming `FoldSink` interface driven directly from L1d-chunked `Huff -> MTF+RLE2`.

mod endpoint;
mod lanes;
mod outq;

pub const LIMIT: u32 = 16;
pub const INLINE: usize = 16;
const LONG: u8 = u8::MAX;

pub const OPEN_OUTRIGHT: (usize, usize) = (1, 10);
pub const OPEN_BAND: (usize, usize) = (21, 100);
pub const DENSE_M: u32 = 256_000;
pub const DENSE_M_RATIO: (u64, u64) = (27, 100);
pub const DENSE_STRIPS: usize = 16_384;
const LAZY_DENSITY: (usize, usize) = (3, 20);

#[inline(always)]
pub fn lazy_counts_admit(records: usize, n: usize) -> bool {
    records * LAZY_DENSITY.1 < n * LAZY_DENSITY.0 && records * 64 >= n
}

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

    pub fn dense(n: usize) -> Cap {
        Cap {
            m: DENSE_M.min((n as u64 * DENSE_M_RATIO.0 / DENSE_M_RATIO.1) as u32),
            strips: DENSE_STRIPS,
        }
    }
}

pub fn cap(records: usize, n: usize, p: u32) -> Option<Cap> {
    if n == 0 || n > 900_000 || p as usize >= n {
        None
    } else if lazy_counts_admit(records, n) {
        if records * OPEN_OUTRIGHT.1 < n * OPEN_OUTRIGHT.0 {
            Some(Cap::NONE)
        } else {
            Some(Cap::dense(n))
        }
    } else if records * 64 >= n && records * OPEN_BAND.1 < n * OPEN_BAND.0 {
        Some(Cap::dense(n))
    } else {
        None
    }
}

#[derive(Default, Clone, Copy, Debug)]
#[allow(dead_code)]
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

#[derive(Clone, Copy)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

impl Strip {
    #[inline(always)]
    fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
struct Tile {
    end: u32,
    delta: u32,
    symbol: u16,
}

#[derive(Clone, Copy)]
struct Band(u64);

impl Band {
    #[inline(always)]
    fn new(end: u32, dst: u32, code: u32) -> Self {
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
    #[inline(always)]
    fn end(self) -> u32 {
        (self.0 & 0xF_FFFF) as u32
    }
    #[inline(always)]
    fn dst(self) -> u32 {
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
    tiles: Vec<Tile>,
    directory: Vec<u32>,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    offsets: Vec<u32>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    lanes: lanes::Arena,
}

impl Kernel {
    pub fn scratch_bytes(&self) -> usize {
        self.tiles.capacity() * std::mem::size_of::<Tile>()
            + self.directory.capacity() * 4
            + self.bands.capacity() * 8
            + self.spelling.capacity()
            + self.offsets.capacity() * 4
            + self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
    }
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

pub fn within_cap(records: &[u16], p: u32, limit: u32, cap: Cap) -> bool {
    let (mut pos, mut m, mut ns) = (0u32, 0u32, 0usize);
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = rec >> 8;
        let mut width = u32::from(rec & 0xFF);
        i += 1;
        while i < records.len() && (records[i] >> 8) == c {
            width += u32::from(records[i] & 0xFF);
            i += 1;
        }
        if width <= limit {
            m += width;
        } else if p.wrapping_sub(pos) >= width {
            ns += 1;
        } else {
            m += 1;
            ns += usize::from(pos < p) + usize::from(p + 1 < pos + width);
        }
        if m > cap.m || ns > cap.strips {
            return false;
        }
        pos += width;
    }
    true
}

pub struct Pass<'a, const CHUNK: usize = { outq::CHUNK }, const STRIDE: usize = { outq::STRIDE }> {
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

#[derive(Clone, Copy)]
pub struct First {
    thick_rows: [u32; 256],
    thin: [u32; 256],
    thick: [u32; 256],
    pub m: u32,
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

pub struct FoldSink<'a> {
    pass: Pass<'a, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>,
    p: u32,
    c: u8,
    pos: u32,
    width: u32,
}

impl<'a> FoldSink<'a> {
    #[inline(always)]
    pub fn retained_m(&self) -> u32 {
        self.pass.f.m
    }

    #[inline(always)]
    pub fn thick_ns(&self) -> usize {
        self.pass.ns
    }

    #[inline(always)]
    pub fn flush(&mut self) {
        if self.width != 0 {
            self.pass
                .take::<true>(self.c, self.pos, self.width, self.p, LIMIT);
            self.pos += self.width;
            self.width = 0;
        }
    }

    #[inline(always)]
    pub fn run(&mut self, c: u8, total: u32) {
        if c == self.c && self.width != 0 {
            self.width += total;
            return;
        }
        self.flush();
        self.c = c;
        self.width = total;
    }

    #[inline(always)]
    pub fn batch(&mut self, runs: &[u32], injective: bool) -> u64 {
        if injective {
            self.flush();
            self.flush_batch_direct(runs)
        } else {
            self.flush_batch_merging(runs)
        }
    }

    #[inline(always)]
    fn flush_batch_direct(&mut self, runs: &[u32]) -> u64 {
        let no_epoch = (self.pass.f.m & 0xFFFF) + (runs.len() as u32) * LIMIT < (1 << 16);
        if no_epoch {
            self.flush_batch_no_epoch(runs)
        } else {
            self.flush_batch_fallback(runs)
        }
    }

    #[inline(never)]
    fn flush_batch_no_epoch(&mut self, runs: &[u32]) -> u64 {
        self.flush_batch_inner::<true>(runs)
    }

    #[cold]
    #[inline(never)]
    fn flush_batch_fallback(&mut self, runs: &[u32]) -> u64 {
        self.flush_batch_inner::<false>(runs)
    }

    #[inline(always)]
    fn flush_batch_inner<const NO_EPOCH: bool>(&mut self, runs: &[u32]) -> u64 {
        let mut cur = self.pos;
        let mut m = self.pass.f.m;
        let p = self.p;
        self.pass.f.runs += runs.len();
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            if width <= LIMIT {
                let a = usize::from(c);
                if p.wrapping_sub(cur) < width {
                    self.pass.f.mark = m + (p - cur);
                    self.pass.f.mark_byte = c;
                }
                self.pass
                    .queues
                    .push_thin_fast::<NO_EPOCH>(a, m, width, &self.pass.f.thin);
                self.pass.f.thin[a] += width;
                m += width;
            } else if p.wrapping_sub(cur) >= width {
                self.pass.piece::<true>(c, cur, width, false, p);
            } else {
                self.pass.f.m = m;
                self.pass.take_marked::<true>(c, cur, width, p, LIMIT);
                m = self.pass.f.m;
            }
            cur += width;
        }
        let delta = cur.wrapping_sub(self.pos);
        self.pass.f.m = m;
        self.pos = cur;
        u64::from(delta)
    }

    #[cold]
    #[inline(never)]
    fn flush_batch_merging(&mut self, runs: &[u32]) -> u64 {
        let mut sum = 0u64;
        let mut cur = self.pos;
        let mut pc = self.c;
        let mut pw = self.width;
        let p = self.p;
        for &packed in runs {
            let c = (packed >> 24) as u8;
            let width = packed & 0x00FF_FFFF;
            sum += u64::from(width);
            if c == pc && pw != 0 {
                pw += width;
            } else {
                if pw != 0 {
                    self.pass.take::<true>(pc, cur, pw, p, LIMIT);
                    cur += pw;
                }
                pc = c;
                pw = width;
            }
        }
        self.pos = cur;
        self.c = pc;
        self.width = pw;
        sum
    }

    pub fn into_state(mut self) -> (First, usize, FoldHeads, bool) {
        self.flush();
        let pass = self.pass;
        let ns = pass.ns;
        let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
        (f, ns, FoldHeads(heads), over)
    }
}

pub struct FoldHeads(outq::Heads);

impl Kernel {
    pub fn begin_fold_sink<'a>(
        &'a mut self,
        out: &'a mut [u8],
        bound: u32,
        strips: usize,
        p: u32,
    ) -> FoldSink<'a> {
        FoldSink {
            pass: Pass {
                queues: outq::QueuesOf::<{ outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>::new(
                    out,
                    &mut self.spill,
                    bound,
                ),
                edges: &mut self.edges,
                ns: 0,
                cap_strips: strips,
                f: First::default(),
            },
            p,
            c: 0,
            pos: 0,
            width: 0,
        }
    }

    pub fn finish_and_walk_folded(
        &mut self,
        f: &First,
        ns: usize,
        heads: &FoldHeads,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) {
        let (stats, mark, bits) = self
            .finish_with::<true, true, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                f,
                ns,
                n as u32,
                p,
                &out[..],
                &heads.0,
            );
        self.walk(n, stats.retained, mark, bits, out);
    }

    /// Fused V7b Open finish + 4-lane walk directly into streaming RLE1 + L1d-hot CRC32.
    pub fn finish_and_walk_folded_to_rle_crc(
        &mut self,
        f: &First,
        ns: usize,
        heads: &FoldHeads,
        n: usize,
        p: u32,
        scratch_buf: &mut Vec<u8>,
        k: mibz2::Kernels,
        final_out: &mut Vec<u8>,
    ) -> Result<u32, mibz2::ErrorKind> {
        let (stats, mark, bits) = self
            .finish_with::<true, true, { outq::FOLD_CHUNK }, { outq::FOLD_STRIDE }>(
                f,
                ns,
                n as u32,
                p,
                &scratch_buf[..],
                &heads.0,
            );
        let m = stats.retained;
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            lanes::walk_to_rle_crc(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                scratch_buf,
                k,
                final_out,
            )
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
                scratch_buf,
            );
            let from = final_out.len();
            mibz2::rle::unrle(&scratch_buf[..n], final_out, k)?;
            Ok(mibz2::crc::crc32(&final_out[from..], k))
        }
    }

    /// Unfused OpenCells path matching production `OpenCells::invert_runs`.
    pub fn try_run_unfused(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> bool {
        let Some(c) = cap(records.len(), n, p) else {
            return false;
        };
        if c != Cap::NONE
            && !lazy_counts_admit(records.len(), n)
            && !within_cap(records, p, LIMIT, c)
        {
            return false;
        }
        out.resize(n + INLINE, 0);
        let mut pass = Pass::<{ outq::CHUNK }, { outq::STRIDE }> {
            queues: outq::Queues::new(&mut out[..], &mut self.spill, c.m),
            edges: &mut self.edges,
            ns: 0,
            cap_strips: c.strips,
            f: First::default(),
        };
        maximal(records, |byte, pos, width| {
            pass.take::<true>(byte, pos, width, p, LIMIT)
        });
        let ns = pass.ns;
        let (f, heads, over) = (pass.f, pass.queues.heads(), pass.queues.over());
        if over || f.m > c.m || ns > c.strips {
            return false;
        }
        let (stats, mark, bits) = self
            .finish_with::<true, true, { outq::CHUNK }, { outq::STRIDE }>(
                &f,
                ns,
                n as u32,
                p,
                &out[..],
                &heads,
            );
        self.walk(n, stats.retained, mark, bits, out);
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_with<
        const INDUCE: bool,
        const QUEUE: bool,
        const CHUNK: usize,
        const STRIDE: usize,
    >(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        _p: u32,
        out: &[u8],
        heads: &outq::Heads,
    ) -> (Counts, u32, u32) {
        let First {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            mark_byte,
            runs,
        } = *f;
        let mut stats = Counts {
            n: n as usize,
            runs,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n);
        stats.retained = m as usize;
        stats.thick = ns;
        let first = starts(all);
        let mut write = starts(thick);
        #[cfg(feature = "a6b-endpoint-redesign")]
        let use_redesign = INDUCE && !self.wide(ns);
        #[cfg(not(feature = "a6b-endpoint-redesign"))]
        let use_redesign = false;
        let need = self.arena_words(ns, m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
        self.tiles.clear();
        if !use_redesign {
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
        self.offsets.clear();
        let cursors = {
            #[cfg(feature = "a6b-endpoint-redesign")]
            if use_redesign {
                self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced(ns, n, &thin, &mut stats)
        };
        stats.bands = self.bands.len();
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
            self.predecessor = Some(wire_xor_edges::<CHUNK, STRIDE>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                m as usize,
                mark,
                mark_byte,
                bits,
                &mut self.edges,
            ));
        } else {
            wire_fwd_edges::<CHUNK, STRIDE>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
            );
        }
        (stats, mark, bits)
    }

    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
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

fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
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
fn emit(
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

fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty() && out.len() <= n);
    while out.len() < n {
        let take = out.len().min(n - out.len());
        out.extend_from_within(..take);
    }
}
