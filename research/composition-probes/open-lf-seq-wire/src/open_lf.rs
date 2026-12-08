#![forbid(unsafe_code)]

//! Backward-LF `OpenCells` (`OpenLF`): eliminates `OutQ16` and `out`-buffer zero-fill by
//! wiring retained-row edges in `LF` orientation (`edges[j] = (code << bits) | dest`)
//! sequentially in L-order from a 3 KiB L1d band-cursor table, then walking `edges` via
//! `lanes_lf::walk`.

use crate::endpoint_ra::{
    arena_words_packed, induced_packed, induced_soa, Band, EndpointRa, INLINE,
};
use crate::lanes_lf::{self, ArenaLf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WireMode {
    /// `A1`: Pass 1 counts + collects thick strips only; `Wire` re-reads `records` via `maximal`.
    RereadRecords,
    /// `A2`/`A3`: Pass 1 emits pre-merged, `p`-split `(byte, width)` pairs into `out`
    /// (zero extra allocation, zero zero-fill); `Wire` streams directly from `out`.
    ThinBytesInOut,
    /// `A5` (rescue): single-pass injective-verified `pass1_fast` (zero `OutQ16`, zero `out`
    /// writes, zero lookahead on thin runs) + branchless 16B `w <= 4` sequential `edges` store.
    FastRecords,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InduceMode {
    /// Packed links overlaid in `edges` (0 B extra scratch; matches shipped `endpoint.rs`).
    Packed,
    /// Unpacked `u16` SoA links sized strictly to `nodes_most(ns)` (`A3`/`A4`/`A5`).
    Soa,
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub limit: u32,
    pub wire: WireMode,
    pub induce: InduceMode,
}

impl Config {
    pub const A1: Self = Config {
        limit: 16,
        wire: WireMode::RereadRecords,
        induce: InduceMode::Packed,
    };
    pub const A2: Self = Config {
        limit: 16,
        wire: WireMode::ThinBytesInOut,
        induce: InduceMode::Packed,
    };
    pub const A3_16: Self = Config {
        limit: 16,
        wire: WireMode::ThinBytesInOut,
        induce: InduceMode::Soa,
    };
    pub const A3_24: Self = Config {
        limit: 24,
        wire: WireMode::ThinBytesInOut,
        induce: InduceMode::Soa,
    };
    pub const A3_32: Self = Config {
        limit: 32,
        wire: WireMode::ThinBytesInOut,
        induce: InduceMode::Soa,
    };
    pub const A5_PACKED16: Self = Config {
        limit: 16,
        wire: WireMode::FastRecords,
        induce: InduceMode::Packed,
    };
    pub const A5_SOA16: Self = Config {
        limit: 16,
        wire: WireMode::FastRecords,
        induce: InduceMode::Soa,
    };
    pub const A5_SOA24: Self = Config {
        limit: 24,
        wire: WireMode::FastRecords,
        induce: InduceMode::Soa,
    };
    pub const A5_SOA32: Self = Config {
        limit: 32,
        wire: WireMode::FastRecords,
        induce: InduceMode::Soa,
    };
}

#[derive(Clone, Copy, Debug)]
pub struct Cap {
    pub m: u32,
    pub strips: usize,
}

impl Cap {
    pub const NONE: Cap = Cap {
        m: u32::MAX,
        strips: usize::MAX,
    };

    /// Structural cap for `0.10 <= r/n < 0.21`. Calibrated for `limit`: at `limit = 16` matches
    /// shipped `src/open.rs` (`256_000`, `0.27 * n`); at `limit = 24..32` raises the dense `m`
    /// cap per `explore-open-limit-landscape` so dense Wikidata blocks are not ejected to
    /// `Segmented`.
    pub fn dense(n: usize, limit: u32) -> Cap {
        let (max_m, num) = if limit <= 16 {
            (256_000u32, 27u64)
        } else if limit <= 24 {
            (272_000u32, 29u64)
        } else {
            (288_000u32, 31u64)
        };
        Cap {
            m: max_m.min((n as u64 * num / 100) as u32),
            strips: 16_384,
        }
    }
}

#[derive(Clone, Copy)]
pub struct FirstPass {
    pub thick_rows: [u32; 256],
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub m: u32,
    pub mark: u32,
    pub ns: usize,
    pub runs: usize,
    pub fast_records: bool,
    pub mark_thick_rec: usize,
}

impl Default for FirstPass {
    fn default() -> Self {
        FirstPass {
            thick_rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            mark: 0,
            ns: 0,
            runs: 0,
            fast_records: false,
            mark_thick_rec: usize::MAX,
        }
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

#[derive(Default)]
pub struct OpenLfKernel {
    pub endpoint: EndpointRa,
    pub bands: Vec<Band>,
    pub spelling: Vec<u8>,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline_ra: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub arena: ArenaLf,
}

impl OpenLfKernel {
    pub fn scratch_bytes(&self) -> usize {
        self.endpoint.scratch_bytes()
            + self.bands.capacity() * std::mem::size_of::<Band>()
            + self.spelling.capacity()
            + self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.inline_ra.capacity() * INLINE
            + self.lens.capacity()
            + self.arena.scratch_bytes()
    }

    #[cold]
    #[inline(never)]
    fn grow_edges(edges: &mut Vec<u32>, at: usize, cap_strips: usize) {
        let need = (at + 3)
            .max(2 * edges.len())
            .max(1024)
            .min(cap_strips.saturating_mul(3));
        edges.reserve_exact(need - edges.len());
        edges.resize(need, 0);
    }

    #[inline(always)]
    pub fn push_thin_piece(
        f: &mut FirstPass,
        c: u8,
        x: u32,
        w: u32,
        p: u32,
        record_thin: bool,
        out: &mut Vec<u8>,
    ) {
        let a = usize::from(c);
        if p.wrapping_sub(x) < w {
            f.mark = f.m + (p - x);
        }
        f.thin[a] += w;
        f.m += w;
        if record_thin {
            let mut rem = w;
            while rem > 255 {
                out.push(c);
                out.push(255);
                rem -= 255;
            }
            out.push(c);
            out.push(rem as u8);
        }
    }

    #[inline(always)]
    pub fn push_thick_piece(
        f: &mut FirstPass,
        edges: &mut Vec<u32>,
        cap_strips: usize,
        c: u8,
        x: u32,
        w: u32,
    ) {
        let a = usize::from(c);
        if f.ns < cap_strips {
            let at = 3 * f.ns;
            if edges.len() < at + 3 {
                Self::grow_edges(edges, at, cap_strips);
            }
            edges[at] = x;
            edges[at + 1] = f.thin[a] + f.thick_rows[a];
            edges[at + 2] = (w << 8) | u32::from(c);
        }
        f.ns += 1;
        f.thick[a] += 1;
        f.thick_rows[a] += w;
    }

    /// Pass 1 over `records`: count `thin`/`thick`, collect thick strips into `edges[..3*ns]`,
    /// and (when `RECORD_THIN`) stream `(byte, width)` thin pieces sequentially into `out`.
    /// Zero `OutQ16`, zero `out` zero-fill.
    #[inline(never)]
    fn pass1<const RECORD_THIN: bool>(
        &mut self,
        records: &[u16],
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<FirstPass> {
        if RECORD_THIN {
            out.clear();
            let need = records.len().saturating_mul(2);
            if out.capacity() < need {
                out.reserve(need - out.capacity());
            }
        }
        let mut f = FirstPass::default();
        let edges = &mut self.edges;
        let cap_strips = cap.strips;
        maximal(records, |c, pos, width| {
            f.runs += 1;
            if width <= limit {
                Self::push_thin_piece(&mut f, c, pos, width, p, RECORD_THIN, out);
            } else if p.wrapping_sub(pos) >= width {
                Self::push_thick_piece(&mut f, edges, cap_strips, c, pos, width);
            } else {
                split(c, pos, width, p, limit, |c, x, w, keep| {
                    if keep {
                        Self::push_thin_piece(&mut f, c, x, w, p, RECORD_THIN, out);
                    } else {
                        Self::push_thick_piece(&mut f, edges, cap_strips, c, x, w);
                    }
                });
            }
        });
        if f.m > cap.m || f.ns > cap.strips {
            return None;
        }
        Some(f)
    }

    /// `A5` fast single-pass counting + thick-strip collection over `records`:
    /// Zero `OutQ16`, zero `out` writes, zero lookahead on thin runs (`w <= limit && c != prev_c`).
    /// Keeps `mark`, `m`, `pos`, `prev_c` in registers with zero stack spills.
    #[inline(never)]
    fn pass1_fast(
        &mut self,
        records: &[u16],
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<FirstPass> {
        let mut f = FirstPass::default();
        let cap_strips = cap.strips;
        let edges = &mut self.edges;
        let mut thin = [0u32; 256];
        let mut pos = 0u32;
        let mut m = 0u32;
        let mut mark = 0u32;
        let mut prev_c = u16::MAX;
        let mut i = 0usize;
        let rlen = records.len();
        while i < rlen {
            let rec = records[i];
            let c = rec >> 8;
            let w = u32::from(rec & 0xFF);
            if c == prev_c {
                // Adjacent equal-byte records not preceded by a thick run (non-injective column).
                return self.pass1::<false>(records, p, limit, cap, out);
            }
            if w <= limit {
                if p.wrapping_sub(pos) < w {
                    mark = m + (p - pos);
                }
                thin[usize::from(c as u8)] += w;
                m += w;
                pos += w;
                prev_c = c;
                i += 1;
            } else {
                let rec_idx = i;
                let mut width = w;
                i += 1;
                while i < rlen && (records[i] >> 8) == c {
                    width += u32::from(records[i] & 0xFF);
                    i += 1;
                }
                let byte = c as u8;
                let a = usize::from(byte);
                f.thin[a] = thin[a];
                if p.wrapping_sub(pos) >= width {
                    Self::push_thick_piece(&mut f, edges, cap_strips, byte, pos, width);
                } else {
                    let end = pos + width;
                    if pos < p {
                        Self::push_thick_piece(&mut f, edges, cap_strips, byte, pos, p - pos);
                    }
                    mark = m;
                    f.mark_thick_rec = rec_idx;
                    thin[a] += 1;
                    f.thin[a] = thin[a];
                    m += 1;
                    if p + 1 < end {
                        Self::push_thick_piece(&mut f, edges, cap_strips, byte, p + 1, end - p - 1);
                    }
                }
                pos += width;
                prev_c = c;
            }
        }
        f.thin = thin;
        f.m = m;
        f.mark = mark;
        f.fast_records = true;
        if f.m > cap.m || f.ns > cap.strips {
            return None;
        }
        Some(f)
    }

    /// Finish construction and walk from a completed `FirstPass` (used both by `try_run` and by
    /// `fused_mtf` which runs MTF+RLE2 directly into `FirstPass`).
    #[inline(never)]
    pub fn finish_and_walk(
        &mut self,
        f: &FirstPass,
        records: Option<&[u16]>,
        n: u32,
        p: u32,
        cfg: Config,
        out: &mut Vec<u8>,
    ) {
        let FirstPass {
            thick_rows,
            thin,
            thick,
            m,
            mark,
            ns,
            fast_records,
            mark_thick_rec,
            ..
        } = *f;
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        assert!(m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(thick);

        let need = match cfg.induce {
            InduceMode::Packed => arena_words_packed(ns, m as usize + 4),
            InduceMode::Soa => (4 * ns).max(m as usize + 4),
        };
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

        let cursors = match cfg.induce {
            InduceMode::Packed => induced_packed(
                &mut self.endpoint,
                &mut self.edges,
                &mut self.bands,
                &mut self.spelling,
                &mut self.inline_ra,
                &mut self.lens,
                ns,
                n,
                m,
                &thin,
            ),
            InduceMode::Soa => induced_soa(
                &mut self.endpoint,
                &mut self.edges,
                &mut self.bands,
                &mut self.spelling,
                &mut self.inline_ra,
                &mut self.lens,
                ns,
                n,
                m,
                &thin,
            ),
        };

        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        let need_edges = m as usize + 4;
        if self.edges.len() < need_edges {
            self.edges.resize(need_edges, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }

        // Sequential L-order wiring of `edges_lf[0..m]`!
        match (cfg.wire, wide) {
            (WireMode::FastRecords, false) if fast_records => {
                wire_lf_fast_narrow(
                    records.expect("records required for FastRecords"),
                    cfg.limit,
                    mark_thick_rec,
                    &self.bands,
                    &cursors,
                    &thin,
                    bits,
                    m as usize,
                    &mut self.edges[..m as usize + 4],
                );
            }
            (WireMode::ThinBytesInOut, false) => {
                wire_lf_thin_narrow(
                    &out[..],
                    &self.bands,
                    &cursors,
                    &thin,
                    bits,
                    &mut self.edges[..m as usize],
                );
            }
            (WireMode::ThinBytesInOut, true) => {
                wire_lf_thin_wide(
                    &out[..],
                    &self.bands,
                    &cursors,
                    &thin,
                    &mut self.edges[..m as usize],
                    &mut self.extra[..m as usize],
                );
            }
            (WireMode::RereadRecords | WireMode::FastRecords, false) => {
                wire_lf_records_narrow(
                    records.expect("records required for RereadRecords"),
                    p,
                    cfg.limit,
                    &self.bands,
                    &cursors,
                    &thin,
                    bits,
                    &mut self.edges[..m as usize],
                );
            }
            (WireMode::RereadRecords | WireMode::FastRecords, true) => {
                wire_lf_records_wide(
                    records.expect("records required for RereadRecords"),
                    p,
                    cfg.limit,
                    &self.bands,
                    &cursors,
                    &thin,
                    &mut self.edges[..m as usize],
                    &mut self.extra[..m as usize],
                );
            }
        }

        // 4-lane right-aligned backward bounded-slab walk (or single-lane fallback).
        if lanes_lf::fits(wide, self.lens.len(), m, bits) {
            lanes_lf::walk(
                &mut self.edges[..m as usize],
                &self.spelling,
                &self.inline_ra,
                &self.lens,
                n as usize,
                mark,
                bits,
                &mut self.arena,
                out,
            );
        } else {
            lanes_lf::emit_lf(
                &self.edges[..m as usize],
                &self.extra,
                &self.spelling,
                &self.inline_ra,
                &self.lens,
                n as usize,
                mark,
                bits,
                out,
            );
        }
    }

    pub fn try_run(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cfg: Config,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<FirstPass> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let f = match cfg.wire {
            WireMode::RereadRecords => self.pass1::<false>(records, p, cfg.limit, cap, out)?,
            WireMode::ThinBytesInOut => self.pass1::<true>(records, p, cfg.limit, cap, out)?,
            WireMode::FastRecords => self.pass1_fast(records, p, cfg.limit, cap, out)?,
        };
        self.finish_and_walk(&f, Some(records), n as u32, p, cfg, out);
        Some(f)
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_cross_rv(
    a: usize,
    mut w: u32,
    mut j: usize,
    bands: &[Band],
    bits: u32,
    cur_band: &mut [u32; 256],
    cur_rv: &mut [u64; 256],
    edges: &mut [u32],
) -> usize {
    let rv = cur_rv[a];
    let mut rem = (rv >> 32) as u32;
    let mut val = rv as u32;
    let mut ci = cur_band[a] as usize;
    while w > 0 {
        if rem == 0 {
            ci += 1;
            let b = bands[ci];
            let bstart = bands[ci - 1].end();
            rem = b.end() - bstart;
            val = (b.code() << bits) | b.dst();
        }
        let take = w.min(rem);
        let mut v = val;
        for e in &mut edges[j..j + take as usize] {
            *e = v;
            v = v.wrapping_add(1);
        }
        j += take as usize;
        val = val.wrapping_add(take);
        rem -= take;
        w -= take;
    }
    cur_band[a] = ci as u32;
    cur_rv[a] = (u64::from(rem) << 32) | u64::from(val);
    j
}

/// `A5` fast sequential wiring: injective-verified `records` -> packed `u64` `[rem|val]` cursor
/// (1 load + 1 store per run, zero tuple-return `memcpy`, register-kept `j`) + 16B SSE2 store
/// to `edges_padded[j..j+4]` for `w <= fast_w`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_lf_fast_narrow(
    records: &[u16],
    limit: u32,
    mark_thick_rec: usize,
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    m: usize,
    edges_padded: &mut [u32],
) {
    assert!(edges_padded.len() >= m + 4);
    let mut cur_band = [0u32; 256];
    let mut cur_rv = [0u64; 256];
    for a in 0..256 {
        if thin[a] > 0 {
            let ci = cursors[a];
            let b = bands[ci];
            let bstart = if ci == 0 { 0 } else { bands[ci - 1].end() };
            cur_band[a] = ci as u32;
            let rem = b.end() - bstart;
            let val = (b.code() << bits) | b.dst();
            cur_rv[a] = (u64::from(rem) << 32) | u64::from(val);
        }
    }
    let fast_w = limit.min(4);
    let mut j = 0usize;
    let mut i = 0usize;
    let rlen = records.len();
    while i < rlen {
        let rec = records[i];
        let w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        if w <= fast_w {
            let rv = cur_rv[a];
            let w64 = u64::from(w);
            let w_hi = w64 << 32;
            if rv >= w_hi && j < m {
                let v = rv as u32;
                let dst: &mut [u32; 4] = (&mut edges_padded[j..j + 4]).try_into().unwrap();
                *dst = [v, v.wrapping_add(1), v.wrapping_add(2), v.wrapping_add(3)];
                cur_rv[a] = rv.wrapping_sub(w_hi - w64);
                j += w as usize;
                i += 1;
                continue;
            }
            j = wire_cross_rv(
                a,
                w,
                j,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rv,
                &mut edges_padded[..m],
            );
            i += 1;
        } else if w <= limit {
            let rv = cur_rv[a];
            let w64 = u64::from(w);
            let w_hi = w64 << 32;
            if rv >= w_hi && j + (w as usize) <= m {
                let mut val = rv as u32;
                for e in &mut edges_padded[j..j + w as usize] {
                    *e = val;
                    val = val.wrapping_add(1);
                }
                cur_rv[a] = rv.wrapping_sub(w_hi - w64);
                j += w as usize;
            } else {
                j = wire_cross_rv(
                    a,
                    w,
                    j,
                    bands,
                    bits,
                    &mut cur_band,
                    &mut cur_rv,
                    &mut edges_padded[..m],
                );
            }
            i += 1;
        } else {
            if i == mark_thick_rec {
                j = wire_cross_rv(
                    a,
                    1,
                    j,
                    bands,
                    bits,
                    &mut cur_band,
                    &mut cur_rv,
                    &mut edges_padded[..m],
                );
            }
            let c = rec >> 8;
            i += 1;
            while i < rlen && (records[i] >> 8) == c {
                i += 1;
            }
        }
    }
    debug_assert_eq!(j, m);
}

/// Initialize the 3 KiB L1d-resident band cursor tables for narrow `edges_lf`.
#[inline(always)]
fn init_cursors_narrow(
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
) -> ([u32; 256], [u32; 256], [u32; 256]) {
    let mut cur_band = [0u32; 256];
    let mut cur_rem = [0u32; 256];
    let mut cur_val = [0u32; 256];
    for a in 0..256 {
        if thin[a] > 0 {
            let ci = cursors[a];
            let b = bands[ci];
            let bstart = if ci == 0 { 0 } else { bands[ci - 1].end() };
            cur_band[a] = ci as u32;
            cur_rem[a] = b.end() - bstart;
            cur_val[a] = (b.code() << bits) | b.dst();
        }
    }
    (cur_band, cur_rem, cur_val)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_cross_narrow(
    a: usize,
    mut w: u32,
    j: &mut usize,
    bands: &[Band],
    bits: u32,
    cur_band: &mut [u32; 256],
    cur_rem: &mut [u32; 256],
    cur_val: &mut [u32; 256],
    edges: &mut [u32],
) {
    let mut rem = cur_rem[a];
    let mut val = cur_val[a];
    let mut ci = cur_band[a] as usize;
    while w > 0 {
        if rem == 0 {
            ci += 1;
            let b = bands[ci];
            let bstart = bands[ci - 1].end();
            rem = b.end() - bstart;
            val = (b.code() << bits) | b.dst();
        }
        let take = w.min(rem);
        let dst = *j;
        let mut v = val;
        for e in &mut edges[dst..dst + take as usize] {
            *e = v;
            v = v.wrapping_add(1);
        }
        *j = dst + take as usize;
        val = val.wrapping_add(take);
        rem -= take;
        w -= take;
    }
    cur_band[a] = ci as u32;
    cur_rem[a] = rem;
    cur_val[a] = val;
}

/// 100% sequential read of `thin_bytes` + 100% sequential write to `edges[0..m]`.
#[inline(never)]
fn wire_lf_thin_narrow(
    thin_bytes: &[u8],
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    edges: &mut [u32],
) {
    let (mut cur_band, mut cur_rem, mut cur_val) = init_cursors_narrow(bands, cursors, thin, bits);
    let mut j = 0usize;
    for pair in thin_bytes.as_chunks::<2>().0 {
        let a = usize::from(pair[0]);
        let w = u32::from(pair[1]);
        let rem = cur_rem[a];
        if w <= rem {
            let v = cur_val[a];
            if w == 1 {
                edges[j] = v;
                j += 1;
            } else {
                let mut val = v;
                for e in &mut edges[j..j + w as usize] {
                    *e = val;
                    val = val.wrapping_add(1);
                }
                j += w as usize;
            }
            cur_val[a] = v.wrapping_add(w);
            cur_rem[a] = rem - w;
        } else {
            wire_cross_narrow(
                a,
                w,
                &mut j,
                bands,
                bits,
                &mut cur_band,
                &mut cur_rem,
                &mut cur_val,
                edges,
            );
        }
    }
    debug_assert_eq!(j, edges.len());
}

#[cold]
#[inline(never)]
fn wire_lf_thin_wide(
    thin_bytes: &[u8],
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut cur_band = [0usize; 256];
    let mut cur_rem = [0u32; 256];
    let mut cur_dst = [0u32; 256];
    let mut cur_code = [0u32; 256];
    for a in 0..256 {
        if thin[a] > 0 {
            let ci = cursors[a];
            let b = bands[ci];
            let bstart = if ci == 0 { 0 } else { bands[ci - 1].end() };
            cur_band[a] = ci;
            cur_rem[a] = b.end() - bstart;
            cur_dst[a] = b.dst();
            cur_code[a] = b.code();
        }
    }
    let mut j = 0usize;
    for pair in thin_bytes.as_chunks::<2>().0 {
        let a = usize::from(pair[0]);
        let mut w = u32::from(pair[1]);
        while w > 0 {
            if cur_rem[a] == 0 {
                cur_band[a] += 1;
                let ci = cur_band[a];
                let b = bands[ci];
                let bstart = bands[ci - 1].end();
                cur_rem[a] = b.end() - bstart;
                cur_dst[a] = b.dst();
                cur_code[a] = b.code();
            }
            let take = w.min(cur_rem[a]) as usize;
            let mut d = cur_dst[a];
            let c = cur_code[a];
            for k in 0..take {
                edges[j + k] = d;
                extra[j + k] = c;
                d += 1;
            }
            j += take;
            cur_dst[a] = d;
            cur_rem[a] -= take as u32;
            w -= take as u32;
        }
    }
    debug_assert_eq!(j, edges.len());
}

/// `A1` wiring: re-read `records` sequentially, writing `edges[0..m]` sequentially.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_lf_records_narrow(
    records: &[u16],
    p: u32,
    limit: u32,
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    bits: u32,
    edges: &mut [u32],
) {
    let (mut cur_band, mut cur_rem, mut cur_val) = init_cursors_narrow(bands, cursors, thin, bits);
    let mut j = 0usize;
    maximal(records, |c, pos, width| {
        let emit_thin = |a: usize,
                         w: u32,
                         j: &mut usize,
                         cur_band: &mut [u32; 256],
                         cur_rem: &mut [u32; 256],
                         cur_val: &mut [u32; 256],
                         edges: &mut [u32]| {
            let rem = cur_rem[a];
            if w <= rem {
                let v = cur_val[a];
                if w == 1 {
                    edges[*j] = v;
                    *j += 1;
                } else {
                    let mut val = v;
                    for e in &mut edges[*j..*j + w as usize] {
                        *e = val;
                        val = val.wrapping_add(1);
                    }
                    *j += w as usize;
                }
                cur_val[a] = v.wrapping_add(w);
                cur_rem[a] = rem - w;
            } else {
                wire_cross_narrow(a, w, j, bands, bits, cur_band, cur_rem, cur_val, edges);
            }
        };
        if width <= limit {
            emit_thin(
                usize::from(c),
                width,
                &mut j,
                &mut cur_band,
                &mut cur_rem,
                &mut cur_val,
                edges,
            );
        } else if p.wrapping_sub(pos) < width {
            emit_thin(
                usize::from(c),
                1,
                &mut j,
                &mut cur_band,
                &mut cur_rem,
                &mut cur_val,
                edges,
            );
        }
    });
    debug_assert_eq!(j, edges.len());
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_lf_records_wide(
    records: &[u16],
    p: u32,
    limit: u32,
    bands: &[Band],
    cursors: &[usize; 256],
    thin: &[u32; 256],
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut tmp = Vec::with_capacity(records.len() * 2);
    maximal(records, |c, pos, width| {
        if width <= limit {
            let mut rem = width;
            while rem > 255 {
                tmp.push(c);
                tmp.push(255);
                rem -= 255;
            }
            tmp.push(c);
            tmp.push(rem as u8);
        } else if p.wrapping_sub(pos) < width {
            tmp.push(c);
            tmp.push(1);
        }
    });
    wire_lf_thin_wide(&tmp, bands, cursors, thin, edges, extra);
}

/// Full `OpenCells`-compatible inverse-BWT route using `OpenLF` + `Segmented` fallback.
pub struct OpenLfCells {
    pub kernel: OpenLfKernel,
    pub fallback: mibz2::bwt::Segmented,
    pub cfg: Config,
    pub opened: usize,
    pub fallback_count: usize,
}

impl OpenLfCells {
    pub fn new(cfg: Config) -> Self {
        OpenLfCells {
            kernel: OpenLfKernel::default(),
            fallback: mibz2::bwt::Segmented::default(),
            cfg,
            opened: 0,
            fallback_count: 0,
        }
    }

    pub fn cap(&self, records: usize, n: usize, p: u32) -> Option<Cap> {
        if n == 0 || n > 900_000 || p as usize >= n {
            None
        } else if records * 64 >= n && records * 10 < n {
            Some(Cap::NONE)
        } else if records * 64 >= n && records * 100 < n * 21 {
            Some(Cap::dense(n, self.cfg.limit))
        } else {
            None
        }
    }

    pub fn invert_runs(
        &mut self,
        r: &mibz2::runs::Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: mibz2::Kernels,
    ) {
        if let Some(cap) = self.cap(r.records().len(), n, p) {
            if self
                .kernel
                .try_run(r.records(), n, p, self.cfg, cap, out)
                .is_some()
            {
                self.opened += 1;
                return;
            }
        }
        self.fallback_count += 1;
        mibz2::bwt::InverseBwt::invert_runs(&mut self.fallback, r, n, p, out, k);
    }
}
