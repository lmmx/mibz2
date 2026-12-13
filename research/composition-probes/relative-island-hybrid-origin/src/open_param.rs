#![forbid(unsafe_code)]

use std::time::Instant;

const PAGE: usize = 64;
const TERMINAL: u16 = 256;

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
    /// 0..255 spells one thick byte; 256 exits to retained rank.
    symbol: u16,
}

#[derive(Clone, Copy)]
struct Band {
    end_z: u32,
    dst: u32,
    code: u32,
}

#[derive(Clone, Copy)]
struct ThinRun {
    thin_rank: u32,
    width: u32,
}

/// Packed 32-byte inline word for 1..=31 B words (`bytes[..len]`) or a pointer into padded `spelling`.
#[derive(Clone, Copy)]
pub struct PackedWord32 {
    pub bytes: [u8; 32],
}

/// Metadata for each code `0..num_codes`:
/// - `len`: total word length (`>= 1`; `wide_len = len - 1`, trailing thin byte is at `len - 1`).
/// - `off`: start offset in padded `spelling` (valid for all `code >= 256`).
#[derive(Clone, Copy, Default)]
pub struct WordMeta {
    pub off: u32,
    pub len: u32,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct ConstructTimings {
    pub pass1_ns: u128,
    pub tiles_ns: u128,
    pub trace_ns: u128,
    pub wire_ns: u128,
}

/// Parameterized `#![forbid(unsafe_code)]` Open strip-elimination kernel supporting any width
/// threshold `limit` (`4, 8, 16, 32, ...`) and exposing `edges`, `spelling` (with 32B guard),
/// `meta`, and `packed32` for downstream ephemeral-island, joint-streaming, hybrid, and
/// relative-destination evaluators.
#[derive(Default)]
pub struct OpenParam {
    pub n: usize,
    pub m: u32,
    pub mark: u32,
    pub bits: u32,
    pub mask: u32,
    pub wide_codes: bool,
    pub edges: Vec<u32>,
    pub extra_codes: Vec<u32>,
    pub spelling: Vec<u8>,
    pub meta: Vec<WordMeta>,
    pub packed32: Vec<PackedWord32>,
    pub num_strips: usize,
    pub num_bands: usize,
    pub max_word_len: usize,

    // Reusable scratch across blocks (kept bounded per worker)
    strips: Vec<Strip>,
    strip_order: Vec<u32>,
    tiles: Vec<Tile>,
    directory: Vec<u32>,
    bands: Vec<Band>,
    thin_runs: Vec<Vec<ThinRun>>,
}

impl OpenParam {
    pub fn new() -> Self {
        Self {
            thin_runs: (0..256).map(|_| Vec::new()).collect(),
            ..Self::default()
        }
    }

    /// Peak working memory (bytes) currently allocated inside this per-worker kernel.
    pub fn allocated_bytes(&self) -> usize {
        self.edges.capacity() * 4
            + self.extra_codes.capacity() * 4
            + self.spelling.capacity()
            + self.meta.capacity() * std::mem::size_of::<WordMeta>()
            + self.packed32.capacity() * std::mem::size_of::<PackedWord32>()
            + self.strips.capacity() * std::mem::size_of::<Strip>()
            + self.strip_order.capacity() * 4
            + self.tiles.capacity() * std::mem::size_of::<Tile>()
            + self.directory.capacity() * 4
            + self.bands.capacity() * std::mem::size_of::<Band>()
            + self
                .thin_runs
                .iter()
                .map(|v| v.capacity() * std::mem::size_of::<ThinRun>())
                .sum::<usize>()
    }

    /// Build the exact Open retained graph and padded spelling dictionary for threshold `limit`.
    /// Returns `Some(timings)` on success, or `None` when the block should fall back (e.g.
    /// `n == 0`, zero thick strips, or a non-terminating/malformed thick cycle).
    pub fn construct(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        limit: u32,
        build_packed32: bool,
    ) -> Option<ConstructTimings> {
        let n = ll.len();
        if n == 0 || (orig_ptr as usize) >= n {
            return None;
        }
        let mut timings = ConstructTimings::default();
        let t0 = Instant::now();

        let mut first = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            first[a] = sum;
            sum += counts[a];
        }
        if sum as usize != n {
            return None;
        }

        self.strips.clear();
        for v in &mut self.thin_runs {
            v.clear();
        }
        let mut seen = [0u32; 256];
        let mut thick_cnt = [0u32; 256];
        let mut m = 0u32;
        let mut mark = u32::MAX;

        // Pass 1: maximal runs -> thin_runs + thick strips (splitting around orig_ptr if needed).
        let mut pos = 0usize;
        while pos < n {
            let a = ll[pos];
            let mut end = pos + 1;
            while end < n && ll[end] == a {
                end += 1;
            }
            let width = (end - pos) as u32;
            let ai = usize::from(a);
            let p_u32 = pos as u32;
            if width <= limit {
                if orig_ptr >= p_u32 && orig_ptr < p_u32 + width {
                    mark = m + (orig_ptr - p_u32);
                }
                self.thin_runs[ai].push(ThinRun {
                    thin_rank: m,
                    width,
                });
                m += width;
                seen[ai] += width;
            } else if orig_ptr >= p_u32 && orig_ptr < p_u32 + width {
                let left = orig_ptr - p_u32;
                if left > 0 {
                    self.strips.push(Strip {
                        from: p_u32,
                        to: first[ai] + seen[ai],
                        width: left,
                        byte: a,
                    });
                    thick_cnt[ai] += 1;
                    seen[ai] += left;
                }
                mark = m;
                self.thin_runs[ai].push(ThinRun {
                    thin_rank: m,
                    width: 1,
                });
                m += 1;
                seen[ai] += 1;
                let right = (p_u32 + width) - (orig_ptr + 1);
                if right > 0 {
                    self.strips.push(Strip {
                        from: orig_ptr + 1,
                        to: first[ai] + seen[ai],
                        width: right,
                        byte: a,
                    });
                    thick_cnt[ai] += 1;
                    seen[ai] += right;
                }
            } else {
                self.strips.push(Strip {
                    from: p_u32,
                    to: first[ai] + seen[ai],
                    width,
                    byte: a,
                });
                thick_cnt[ai] += 1;
                seen[ai] += width;
            }
            pos = end;
        }
        timings.pass1_ns = t0.elapsed().as_nanos();

        if m == 0 || mark == u32::MAX || self.strips.is_empty() {
            return None;
        }

        // Pass 2a: build tile directory and image-ordered strip index.
        let t1 = Instant::now();
        let ns = self.strips.len();
        self.strip_order.resize(ns, 0);
        let mut write = [0u32; 256];
        let mut ssum = 0u32;
        for a in 0..256 {
            write[a] = ssum;
            ssum += thick_cnt[a];
        }
        self.tiles.clear();
        let mut last_x = 0u32;
        let mut retained_x = 0u32;
        for (i, &s) in self.strips.iter().enumerate() {
            let ai = usize::from(s.byte);
            self.strip_order[write[ai] as usize] = i as u32;
            write[ai] += 1;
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
        if last_x < n as u32 {
            self.tiles.push(Tile {
                end: n as u32,
                delta: retained_x.wrapping_sub(last_x),
                symbol: TERMINAL,
            });
            retained_x += n as u32 - last_x;
        }
        debug_assert_eq!(retained_x, m);

        self.directory.clear();
        let mut ti = 0usize;
        for x in (0..n as u32).step_by(PAGE) {
            while self.tiles[ti].end <= x {
                ti += 1;
            }
            self.directory.push(ti as u32);
        }
        timings.tiles_ns = t1.elapsed().as_nanos();

        // Pass 2b: trace thick bands for each bucket's non-thick F-gaps.
        let t2 = Instant::now();
        self.bands.clear();
        self.spelling.clear();
        self.meta.clear();
        self.meta.resize(256, WordMeta { off: 0, len: 1 });
        for c in 0..256u32 {
            self.meta[c as usize] = WordMeta { off: c, len: 1 };
        }
        let mut max_word_len = 1usize;
        let mut cursors = [0usize; 256];
        let mut si = 0usize;
        for a in 0..256 {
            cursors[a] = self.bands.len();
            let mut z = 0u32;
            let mut x = first[a];
            let end_si = write[a] as usize;
            while si < end_si {
                let s = self.strips[self.strip_order[si] as usize];
                if !self.trace_interval(x, s.to, a as u8, n, &mut z, &mut max_word_len) {
                    return None;
                }
                x = s.to + s.width;
                si += 1;
            }
            if !self.trace_interval(x, first[a] + counts[a], a as u8, n, &mut z, &mut max_word_len)
            {
                return None;
            }
        }
        // Pad spelling with 32 trailing guard bytes so 32-byte burst loads are always in-bounds.
        self.spelling.extend_from_slice(&[0u8; 32]);

        if build_packed32 {
            let num_codes = self.meta.len();
            self.packed32.resize(num_codes, PackedWord32 { bytes: [0; 32] });
            for c in 0..256 {
                self.packed32[c].bytes[0] = c as u8;
            }
            for c in 256..num_codes {
                let wm = self.meta[c];
                let len = (wm.len as usize).min(32);
                let off = wm.off as usize;
                self.packed32[c].bytes[..len].copy_from_slice(&self.spelling[off..off + len]);
            }
        }
        timings.trace_ns = t2.elapsed().as_nanos();

        // Pass 3: wire forward edges[0..m] by lockstep zip of thin_runs[a] and bands[cursors[a]..].
        let t3 = Instant::now();
        let bits = if m <= 1 {
            1
        } else {
            (u32::BITS - (m - 1).leading_zeros()).max(1)
        };
        let mask = (1u32 << bits) - 1;
        let num_codes = self.meta.len();
        let wide_codes = num_codes - 1 > (u32::MAX >> bits) as usize;

        self.edges.resize(m as usize, 0);
        self.extra_codes.clear();
        if wide_codes {
            self.extra_codes.resize(m as usize, 0);
        }

        for a in 0..256 {
            let mut bi = cursors[a];
            let mut bstart = 0u32;
            let mut z = 0u32;
            for &tr in &self.thin_runs[a] {
                let mut rem = tr.width;
                let mut rank = tr.thin_rank;
                while rem > 0 {
                    let b = self.bands[bi];
                    let avail = b.end_z - z;
                    let span = rem.min(avail);
                    let dest = (b.dst + (z - bstart)) as usize;
                    let code = b.code;
                    if wide_codes {
                        for k in 0..span as usize {
                            self.edges[dest + k] = rank + k as u32;
                            self.extra_codes[dest + k] = code;
                        }
                    } else {
                        let pack = code << bits;
                        for k in 0..span as usize {
                            self.edges[dest + k] = pack | (rank + k as u32);
                        }
                    }
                    rank += span;
                    z += span;
                    rem -= span;
                    if z == b.end_z {
                        bstart = b.end_z;
                        bi += 1;
                    }
                }
            }
        }
        timings.wire_ns = t3.elapsed().as_nanos();

        self.n = n;
        self.m = m;
        self.mark = mark;
        self.bits = bits;
        self.mask = mask;
        self.wide_codes = wide_codes;
        self.num_strips = ns;
        self.num_bands = self.bands.len();
        self.max_word_len = max_word_len;
        Some(timings)
    }

    #[inline]
    fn trace_interval(
        &mut self,
        mut x0: u32,
        end: u32,
        c: u8,
        n: usize,
        z: &mut u32,
        max_word_len: &mut usize,
    ) -> bool {
        while x0 < end {
            let mut width = end - x0;
            let mut x = x0;
            let start = self.spelling.len();
            let mut steps = 0usize;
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
                steps += 1;
                if steps > n {
                    return false;
                }
                self.spelling.push(t.symbol as u8);
            };
            let height = self.spelling.len() - start;
            let code = if height == 0 {
                u32::from(c)
            } else {
                self.spelling[start..].reverse();
                self.spelling.push(c);
                let len = height + 1;
                if len > *max_word_len {
                    *max_word_len = len;
                }
                let code = self.meta.len() as u32;
                self.meta.push(WordMeta {
                    off: start as u32,
                    len: len as u32,
                });
                code
            };
            *z += width;
            self.bands.push(Band {
                end_z: *z,
                dst: exit,
                code,
            });
            x0 += width;
        }
        true
    }

    #[inline(always)]
    pub fn step(&self, row: u32) -> (u32, u32) {
        if self.wide_codes {
            (self.edges[row as usize], self.extra_codes[row as usize])
        } else {
            let e = self.edges[row as usize];
            (e & self.mask, e >> self.bits)
        }
    }

    /// Reference 1-lane emission of pre-RLE1 bytes for exactness checks.
    pub fn emit_pre_rle_ref(&self, out: &mut Vec<u8>) -> bool {
        out.clear();
        out.reserve(self.n);
        let mut row = self.mark;
        for _ in 0..self.m {
            let (next, code) = self.step(row);
            if code < 256 {
                out.push(code as u8);
            } else {
                let wm = self.meta[code as usize];
                let off = wm.off as usize;
                out.extend_from_slice(&self.spelling[off..off + wm.len as usize]);
            }
            row = next;
        }
        if out.len() != self.n {
            // Periodic short cycle (e.g. "AAAA..." or "ABAB..."): repeat cycle to n bytes.
            if out.is_empty() || self.n % out.len() != 0 {
                return false;
            }
            let unit = out.len();
            while out.len() < self.n {
                out.extend_from_within(..unit);
            }
        }
        true
    }
}
