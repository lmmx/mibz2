#![forbid(unsafe_code)]
#![allow(dead_code)]

//! Standalone copy of shipped `src/open.rs` (`bff974f7`) with parameterized strip selection
//! (`Uniform` and `PerByte`) and `#[inline(never)]` phase markers for exact Callgrind/Cachegrind
//! attribution. `endpoint.rs` and `lanes.rs` are verbatim copies; `outq.rs` adds only `push_wide`.

pub mod decoupled;
mod endpoint;
pub(crate) mod fast_a6a;
pub(crate) mod fast_a6b;
pub(crate) mod lanes;
mod outq;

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
    soa: fast_a6b::SoaEndpoint,
    predecessor: Option<u32>,
    spill: outq::Spill,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    lanes: lanes::Arena,
    pub arena2048: decoupled::DecoupledArena<2048>,
    pub arena4096: decoupled::DecoupledArena<4096>,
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

    /// Construct only (Pass1 + Induced + Wire) and snapshot the exact built walk inputs
    /// for Stage 1 walk-only isolation on identical `edges`.
    pub fn construct_only(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        out_scratch: &mut Vec<u8>,
    ) -> BuiltBlock {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let (f, ns, heads) = if limit <= 16 {
            self.phase_pass1_uniform::<false>(records, n as u32, p, limit, out_scratch)
        } else {
            self.phase_pass1_uniform::<true>(records, n as u32, p, limit, out_scratch)
        };
        let mut stats = Counts {
            n,
            runs: f.runs,
            ..Counts::default()
        };
        let (cursors, _) = self.phase_induced(&f, ns, n as u32, &mut stats);
        let (bits, _) = self.phase_wire(&f, &out_scratch[..], &heads, &cursors, &mut stats);
        let m = stats.retained;
        BuiltBlock {
            edges: self.edges[..m].to_vec(),
            extra: self.extra.clone(),
            spelling: self.spelling.clone(),
            inline16: self.inline16.clone(),
            lens: self.lens.clone(),
            n,
            mark: f.mark,
            bits,
            predecessor: self.predecessor,
        }
    }

    /// Run verbatim shipped `lanes::walk` (or fallback) on a `BuiltBlock`.
    #[inline(never)]
    pub fn walk_built_shipped(&mut self, b: &mut BuiltBlock, out: &mut Vec<u8>) {
        let m = b.edges.len();
        let use_lanes = b.predecessor.is_none()
            && lanes::fits(!b.extra.is_empty(), b.lens.len(), m as u32, b.bits);
        if use_lanes {
            lanes::walk(
                &mut b.edges[..m],
                &b.spelling,
                &b.inline16,
                &b.lens,
                b.n,
                b.mark,
                b.bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(
                b.predecessor,
                &b.edges[..m],
                &b.extra,
                &b.spelling,
                &b.inline16,
                &b.lens,
                b.n,
                b.mark,
                b.bits,
                out,
            );
        }
    }
    /// Report peak memory of this kernel's internal buffers (bytes).
    pub fn memory_report(&self) -> (usize, usize, usize) {
        let base_kernel = self.bands.capacity() * 8
            + self.spelling.capacity()
            + self.edges.capacity() * 4
            + self.extra.capacity() * 4
            + self.inline16.capacity() * INLINE
            + self.lens.capacity();
        (
            base_kernel,
            self.soa.scratch_bytes(),
            self.arena2048.arena_bytes(),
        )
    }

    /// Stage 3 full paid Open worker pipeline (`Symbols` -> BWT-inverted `bwt_out`), charging
    /// every stage (`A5 MTF/RLE2` + `A6a Pass1` + `A6b Induced` + `A6c Wire` + `A7 Walk`).
    #[inline(never)]
    pub fn run_full_bwt(
        &mut self,
        symbols: &mibz2::block::Symbols,
        n_expected: usize,
        runs_scratch: &mut mibz2::runs::Runs,
        cfg: FullConfig,
        kernels: mibz2::Kernels,
        out: &mut Vec<u8>,
    ) -> usize {
        let p = symbols.orig_ptr;
        let (f, ns, heads, n, use_slot_stride) = match cfg.a6a {
            A6aMode::Shipped => {
                let n = mibz2::runs::front(symbols, runs_scratch, kernels).expect("runs::front");
                let (f, ns, heads) = if cfg.limit <= 16 {
                    self.phase_pass1_uniform::<false>(
                        runs_scratch.records(),
                        n as u32,
                        p,
                        cfg.limit,
                        out,
                    )
                } else {
                    self.phase_pass1_uniform::<true>(
                        runs_scratch.records(),
                        n as u32,
                        p,
                        cfg.limit,
                        out,
                    )
                };
                (f, ns, heads, n, false)
            }
            A6aMode::Slot8Records => {
                let n = mibz2::runs::front(symbols, runs_scratch, kernels).expect("runs::front");
                let inj = fast_a6a::is_injective(symbols);
                let (f, ns, heads) = fast_a6a::pass1_slot8_records(
                    runs_scratch.records(),
                    n as u32,
                    p,
                    cfg.limit,
                    inj,
                    out,
                    &mut self.spill,
                    &mut self.edges,
                );
                (f, ns, heads, n, true)
            }
            A6aMode::FusedU128Mtf => {
                if let Some((f, ns, heads, n_u32)) = fast_a6a::pass1_fused_u128_mtf(
                    symbols,
                    n_expected as u32,
                    cfg.limit,
                    out,
                    &mut self.spill,
                    &mut self.edges,
                ) {
                    (f, ns, heads, n_u32 as usize, true)
                } else {
                    let n =
                        mibz2::runs::front(symbols, runs_scratch, kernels).expect("runs::front");
                    let (f, ns, heads) = fast_a6a::pass1_slot8_records(
                        runs_scratch.records(),
                        n as u32,
                        p,
                        cfg.limit,
                        false,
                        out,
                        &mut self.spill,
                        &mut self.edges,
                    );
                    (f, ns, heads, n, true)
                }
            }
        };

        let mut stats = Counts {
            n,
            runs: f.runs,
            ..Counts::default()
        };

        let cursors = match cfg.a6b {
            A6bMode::Shipped => {
                let (c, _) = self.phase_induced(&f, ns, n as u32, &mut stats);
                c
            }
            A6bMode::SoaUnpacked => {
                if fast_a6b::SoaEndpoint::fits(ns) {
                    self.phase_induced_soa(&f, ns, n as u32, &mut stats)
                } else {
                    let (c, _) = self.phase_induced(&f, ns, n as u32, &mut stats);
                    c
                }
            }
        };

        let bits = if use_slot_stride {
            self.phase_wire_of::<{ fast_a6a::SLOT_C }, { fast_a6a::SLOT_STRIDE }>(
                &f,
                &out[..],
                &heads,
                &cursors,
                &mut stats,
            )
        } else {
            let (b, _) = self.phase_wire(&f, &out[..], &heads, &cursors, &mut stats);
            b
        };

        let m = stats.retained;
        match cfg.walk {
            WalkMode::Shipped4 => {
                self.phase_walk(n, m, f.mark, bits, out);
            }
            WalkMode::Decoupled8B64 => {
                self.phase_walk_decoupled::<8, 64, 32, 2048, true>(n, m, f.mark, bits, out);
            }
            WalkMode::Decoupled8B128 => {
                self.phase_walk_decoupled::<8, 128, 32, 2048, true>(n, m, f.mark, bits, out);
            }
            WalkMode::Decoupled8B128V1 => {
                self.phase_walk_decoupled::<8, 128, 32, 2048, false>(n, m, f.mark, bits, out);
            }
            WalkMode::Decoupled12B128 => {
                self.phase_walk_decoupled::<12, 128, 32, 2048, true>(n, m, f.mark, bits, out);
            }
            WalkMode::Decoupled12B128V1 => {
                self.phase_walk_decoupled::<12, 128, 32, 2048, false>(n, m, f.mark, bits, out);
            }
            WalkMode::Decoupled12B64 => {
                self.phase_walk_decoupled::<12, 64, 32, 2048, true>(n, m, f.mark, bits, out);
            }
        }
        n
    }

    #[inline(never)]
    fn phase_induced_soa(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        stats: &mut Counts,
    ) -> [usize; 256] {
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        let first = starts(all);
        let mut write = starts(f.thick);
        let need = 4 * ns;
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
        self.soa.induced(
            strips_raw,
            image_order,
            ns,
            n,
            f.m,
            &f.thin,
            &mut self.bands,
            &mut self.spelling,
            &mut self.inline16,
            &mut self.lens,
            stats,
        )
    }

    #[inline(never)]
    fn phase_wire_of<const CHUNK: usize, const STRIDE: usize>(
        &mut self,
        f: &First,
        out: &[u8],
        heads: &outq::Heads,
        cursors: &[usize; 256],
        stats: &mut Counts,
    ) -> u32 {
        let m = f.m;
        stats.retained = m as usize;
        stats.bands = self.bands.len();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            let add = m as usize - self.edges.len();
            self.edges.reserve_exact(add);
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
                cursors,
                m as usize,
                f.mark,
                f.mark_byte,
                bits,
                &mut self.edges,
            ));
        } else {
            wire_fwd_edges::<CHUNK, STRIDE>(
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
        bits
    }

    #[inline(never)]
    fn phase_walk_decoupled<
        const K: usize,
        const B: usize,
        const ANCHORS: usize,
        const SLAB: usize,
        const SPEC_BREAK: bool,
    >(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        if self.predecessor.is_none()
            && decoupled::fits(
                !self.extra.is_empty(),
                self.lens.len(),
                m as u32,
                bits,
                ANCHORS,
            )
            && SLAB == 2048
        {
            decoupled::walk::<K, B, ANCHORS, 2048, false, SPEC_BREAK>(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.arena2048,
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

#[derive(Clone, Copy, Debug)]
pub enum A6aMode {
    Shipped,
    Slot8Records,
    FusedU128Mtf,
}

#[derive(Clone, Copy, Debug)]
pub enum A6bMode {
    Shipped,
    SoaUnpacked,
}

#[derive(Clone, Copy, Debug)]
pub enum WalkMode {
    Shipped4,
    Decoupled8B64,
    Decoupled8B128,
    Decoupled8B128V1,
    Decoupled12B128,
    Decoupled12B128V1,
    Decoupled12B64,
}

#[derive(Clone, Copy, Debug)]
pub struct FullConfig {
    pub a6a: A6aMode,
    pub a6b: A6bMode,
    pub walk: WalkMode,
    pub limit: u32,
}

/// Frozen output of Open construction (`Pass1 + Induced + Wire`) for isolated walk comparisons.
pub struct BuiltBlock {
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub spelling: Vec<u8>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub n: usize,
    pub mark: u32,
    pub bits: u32,
    pub predecessor: Option<u32>,
}

impl BuiltBlock {
    #[inline(never)]
    pub fn walk_decoupled<
        const K: usize,
        const B: usize,
        const ANCHORS: usize,
        const SLAB: usize,
        const LIT_FAST: bool,
        const SPEC_BREAK: bool,
    >(
        &mut self,
        arena: &mut decoupled::DecoupledArena<SLAB>,
        out: &mut Vec<u8>,
    ) {
        let m = self.edges.len();
        if self.predecessor.is_none()
            && decoupled::fits(
                !self.extra.is_empty(),
                self.lens.len(),
                m as u32,
                self.bits,
                ANCHORS,
            )
        {
            decoupled::walk::<K, B, ANCHORS, SLAB, LIT_FAST, SPEC_BREAK>(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                self.n,
                self.mark,
                self.bits,
                arena,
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
                self.n,
                self.mark,
                self.bits,
                out,
            );
        }
    }

    #[inline(never)]
    pub fn walk_decoupled_rle_crc<
        const K: usize,
        const B: usize,
        const ANCHORS: usize,
        const SLAB: usize,
        const LIT_FAST: bool,
    >(
        &mut self,
        arena: &mut decoupled::DecoupledArena<SLAB>,
        out: &mut Vec<u8>,
        kernels: mibz2::Kernels,
    ) -> Result<u32, mibz2::ErrorKind> {
        let m = self.edges.len();
        if self.predecessor.is_none()
            && decoupled::fits(
                !self.extra.is_empty(),
                self.lens.len(),
                m as u32,
                self.bits,
                ANCHORS,
            )
        {
            decoupled::walk_and_rle_crc::<K, B, ANCHORS, SLAB, LIT_FAST>(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                self.n,
                self.mark,
                self.bits,
                arena,
                out,
                kernels,
            )
        } else {
            let mut tmp = Vec::new();
            walk_slices(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                self.n,
                self.mark,
                self.bits,
                &mut tmp,
            );
            out.clear();
            mibz2::rle::unrle(&tmp[..self.n], out, kernels)?;
            Ok(mibz2::crc::crc32(out, kernels))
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
