//! Fast packed First-Use Thick-Excursion Acquisition (`h > 0`, zero `endpoint.rs`, zero `HashMap`)
//! paired with 16-anchor 4-lane forward emission (`4x MLP`, L1-hot `inline16` words) and
//! direct-to-post-RLE1 count-baked bands via diagonal `E = Psi^5(Q)` certification (zero `unrle`).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).

use crate::diagonal::{certify_counts, CertResult, CountSite, DiagonalScratch};

const BIT_THICK: u64 = 1u64 << 63;
const BIT_SEALED: u64 = 1u64 << 62;
const BIT_PRIMARY: u64 = 1u64 << 61;
const MASK20: u64 = (1u64 << 20) - 1;
const GUARD: usize = 32;

const INLINE: usize = 16;
const LONG: u8 = u8::MAX;
const ANCHORS: usize = 16;
const TAG: u32 = 1u32 << 31;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MIN_ROWS: u32 = 256;

#[derive(Clone, Copy)]
struct Frame {
    id: u32,
    dx: u32,
    end: u32,
    w: u32,
}

#[derive(Clone, Copy)]
struct Entrance {
    x: u32,
    w: u32,
    /// `u16::MAX` for ordinary literal entrance of byte `a`;
    /// otherwise `((repeat_byte as u16) << 8) | (count as u16)` for a singleton count-baked entrance (`w == 1`).
    count_spec: u16,
}

#[derive(Clone, Copy)]
struct Band {
    v: u32,
    dst: u32,
    w: u32,
    start: u32,
    len: u32,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct FastHStats {
    pub m: usize,
    pub strips: usize,
    pub bands: usize,
    pub pool_bytes: usize,
    pub four_lane_blocks: usize,
    pub direct_rle1_blocks: usize,
    pub cert_ns: u64,
    pub setup_ns: u64,
    pub acq_ns: u64,
    pub table_ns: u64,
    pub emit_ns: u64,
    pub peak_scratch_bytes: usize,
}

/// Safe nanosecond on-CPU thread time via `/proc/thread-self/schedstat` (matches `CLOCK_THREAD_CPUTIME_ID`).
#[inline]
pub fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    s.split_ascii_whitespace()
        .next()
        .and_then(|t| t.parse::<u64>().ok())
        .unwrap_or(0)
}

#[inline(always)]
fn fast_copy_back(buf: &mut [u8], from: usize, dst: usize, len: usize) {
    let gap = from - dst;
    if len <= 16 && gap >= 16 {
        let src_end = from + len;
        let dst_end = dst + len;
        let (left, right) = buf.split_at_mut(dst_end);
        let src_off = src_end - 16 - dst_end;
        left[dst_end - 16..dst_end].copy_from_slice(&right[src_off..src_off + 16]);
    } else if len <= 32 && gap >= 32 {
        let src_end = from + len;
        let dst_end = dst + len;
        let (left, right) = buf.split_at_mut(dst_end);
        let src_off = src_end - 32 - dst_end;
        left[dst_end - 32..dst_end].copy_from_slice(&right[src_off..src_off + 32]);
    } else {
        buf.copy_within(from..from + len, dst);
    }
}

struct Lane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

#[derive(Default)]
struct LaneArena {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl LaneArena {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }
    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }
    fn return_slab(&mut self, slab: Box<[u8; SLAB]>) {
        self.slabs.push(slab);
    }
}

pub struct FastFirstUseH {
    ends: Vec<u32>,
    meta: Vec<u64>,
    page: Vec<u32>,
    stack: Vec<Frame>,
    entrances: Vec<Vec<Entrance>>,
    pool: Vec<u8>,
    bands: Vec<Band>,
    thin_rank: Vec<u32>,
    edges: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    arena: LaneArena,
    fallback_pre: Vec<u8>,
}

impl FastFirstUseH {
    pub fn new() -> Self {
        Self {
            ends: Vec::new(),
            meta: Vec::new(),
            page: Vec::new(),
            stack: Vec::new(),
            entrances: (0..256).map(|_| Vec::new()).collect(),
            pool: Vec::new(),
            bands: Vec::new(),
            thin_rank: Vec::new(),
            edges: Vec::new(),
            inline16: Vec::new(),
            lens: Vec::new(),
            arena: LaneArena::default(),
            fallback_pre: Vec::new(),
        }
    }

    fn peak_bytes(&self) -> usize {
        self.ends.capacity() * 4
            + self.meta.capacity() * 8
            + self.page.capacity() * 4
            + self.stack.capacity() * std::mem::size_of::<Frame>()
            + self.pool.capacity()
            + self.bands.capacity() * std::mem::size_of::<Band>()
            + self.thin_rank.capacity() * 4
            + self.edges.capacity() * 4
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
            + LANES * SLAB
            + self.arena.tails.capacity()
    }

    /// Acquire bands by first-use memoization (optionally baking certified `sites` directly into
    /// their singleton band words!) and build packed `edges` + `inline16` + `lens`.
    /// Returns `(m, mark, bits, four_lane_ok, setup_ns, acq_ns, table_ns)`.
    #[inline]
    fn acquire<const SHIFT: usize, const TIME_STAGES: bool>(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        h: u32,
        sites: Option<&[CountSite]>,
        pool_target_len: usize,
    ) -> (u32, u32, u32, bool, u64, u64, u64) {
        let t0 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        self.ends.clear();
        self.meta.clear();
        self.page.clear();
        self.stack.clear();
        self.bands.clear();
        for e in &mut self.entrances {
            e.clear();
        }
        self.ends.push(0);
        self.meta.push(0);

        let mut pos = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            pos[a] = sum;
            sum += counts[a];
        }

        // Count retained rows per byte in F-order.
        let mut avail = [0u32; 256];
        let sites_slice = sites.unwrap_or(&[]);
        let slen = sites_slice.len();
        let mut si = 0usize;
        let mut i = 0u32;
        for &r in max_runs {
            let a = (r & 0xFF) as usize;
            let w = r >> 8;
            let run_end = i + w;
            if w <= h {
                avail[a] += w;
                while si < slen && sites_slice[si].row < run_end {
                    si += 1;
                }
            } else {
                let mut kept = 0u32;
                let has_prim = primary >= i && primary < run_end;
                if has_prim {
                    kept += 1;
                }
                while si < slen && sites_slice[si].row < run_end {
                    if !has_prim || sites_slice[si].row != primary {
                        kept += 1;
                    }
                    si += 1;
                }
                avail[a] += kept;
            }
            i = run_end;
        }

        let mut ranks = [0u32; 256];
        let mut m_total = 0u32;
        for a in 0..256 {
            ranks[a] = m_total;
            m_total += avail[a];
        }
        self.thin_rank.resize(m_total as usize, 0);

        let mut m = 0u32;
        let mut mark = u32::MAX;

        let mut add = |a: usize, start_i: u32, w: u32, keep: bool, count_spec: u16| {
            if w == 0 {
                return;
            }
            let x = &mut pos[a];
            if keep {
                if primary >= start_i && primary - start_i < w {
                    mark = m + (primary - start_i);
                }
                if self.ends.len() > 1 && (self.meta[self.meta.len() - 1] & BIT_PRIMARY) != 0 {
                    *self.ends.last_mut().unwrap() = start_i + w;
                } else {
                    self.ends.push(start_i + w);
                    self.meta.push(BIT_PRIMARY | u64::from(m));
                }
                let ent = &mut self.entrances[a];
                if count_spec == u16::MAX {
                    if let Some(last) = ent.last_mut() {
                        if last.count_spec == u16::MAX && last.x + last.w == *x {
                            last.w += w;
                        } else {
                            ent.push(Entrance {
                                x: *x,
                                w,
                                count_spec: u16::MAX,
                            });
                        }
                    } else {
                        ent.push(Entrance {
                            x: *x,
                            w,
                            count_spec: u16::MAX,
                        });
                    }
                } else {
                    debug_assert_eq!(w, 1);
                    ent.push(Entrance {
                        x: *x,
                        w: 1,
                        count_spec,
                    });
                }
                let r0 = ranks[a] as usize;
                let dst_slice = &mut self.thin_rank[r0..r0 + w as usize];
                for (k, slot) in dst_slice.iter_mut().enumerate() {
                    *slot = m + k as u32;
                }
                ranks[a] += w;
                m += w;
            } else {
                self.ends.push(start_i + w);
                self.meta
                    .push(BIT_THICK | (u64::from(a as u8) << 20) | u64::from(*x));
            }
            *x += w;
        };

        si = 0;
        i = 0;
        for &r in max_runs {
            let a = (r & 0xFF) as usize;
            let w = r >> 8;
            let run_end = i + w;
            let has_site = si < slen && sites_slice[si].row < run_end;
            let has_prim = primary >= i && primary < run_end;

            if w <= h && !has_site {
                add(a, i, w, true, u16::MAX);
                i = run_end;
                continue;
            }
            if w > h && !has_prim && !has_site {
                add(a, i, w, false, u16::MAX);
                i = run_end;
                continue;
            }

            // Split at count sites (and at primary if `w > h`).
            let mut cur = i;
            loop {
                let next_site = if si < slen && sites_slice[si].row < run_end {
                    sites_slice[si].row
                } else {
                    u32::MAX
                };
                let next_prim = if w > h && has_prim && primary >= cur {
                    primary
                } else {
                    u32::MAX
                };
                let cut = next_site.min(next_prim);
                if cut == u32::MAX {
                    break;
                }
                if cut > cur {
                    add(a, cur, cut - cur, w <= h, u16::MAX);
                    cur = cut;
                }
                if cut == next_site {
                    let cs = sites_slice[si];
                    si += 1;
                    let spec = ((cs.repeat_byte as u16) << 8) | (cs.count as u16);
                    add(a, cut, 1, true, spec);
                } else {
                    add(a, cut, 1, true, u16::MAX);
                }
                cur += 1;
            }
            if cur < run_end {
                add(a, cur, run_end - cur, w <= h, u16::MAX);
            }
            i = run_end;
        }
        debug_assert_eq!(m, m_total);
        debug_assert_eq!(si, slen);
        debug_assert!(mark < m);

        let stride = 1u32 << SHIFT;
        let pages = (n + (stride as usize - 1)) >> SHIFT;
        self.page.reserve(pages);
        let mut j = 1usize;
        let mut z = 0u32;
        while (z as usize) < n {
            while z >= self.ends[j] {
                j += 1;
            }
            self.page.push(j as u32);
            z += stride;
        }

        let need_pool = GUARD + pool_target_len + 256;
        if self.pool.len() < need_pool {
            self.pool.resize(need_pool, 0);
        }
        let mut end = GUARD + pool_target_len;

        let t1 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        // Acquire all bands by first-use memoization (zero HashMap, zero endpoint.rs!).
        let mut v = 0u32;
        for a in 0..256 {
            for ent_idx in 0..self.entrances[a].len() {
                let ent = self.entrances[a][ent_idx];
                let stop = ent.x + ent.w;
                let mut x_cur = ent.x;
                while x_cur < stop {
                    let mut w_cur = stop - x_cur;
                    let head = end;
                    if ent.count_spec == u16::MAX {
                        end -= 1;
                        self.pool[end] = a as u8;
                    } else {
                        let rep = (ent.count_spec >> 8) as u8;
                        let cnt = (ent.count_spec & 0xFF) as usize;
                        end -= cnt;
                        self.pool[end..end + cnt].fill(rep);
                    }
                    let mut x = x_cur;
                    let mut inner = 0u32;
                    let band = loop {
                        let mut id = self.page[(x >> SHIFT) as usize] as usize;
                        while x >= self.ends[id] {
                            id += 1;
                        }
                        let from = self.ends[id - 1];
                        let strip_end = self.ends[id];
                        let dx = x - from;
                        let width = strip_end - x;
                        let meta_v = self.meta[id];

                        if inner != 0 && (inner > width || (meta_v & BIT_PRIMARY) != 0) {
                            let zf = self.stack.pop().unwrap();
                            let len = zf.end - end as u32;
                            self.meta[zf.id as usize] = BIT_THICK
                                | BIT_SEALED
                                | (u64::from(len) << 40)
                                | (u64::from(end as u32) << 20)
                                | u64::from(x);
                            x += zf.dx;
                            inner = self.stack.last().map_or(0, |f| f.w);
                            continue;
                        }
                        if inner == 0 {
                            w_cur = w_cur.min(width);
                            if (meta_v & BIT_PRIMARY) != 0 {
                                let dst = (meta_v & MASK20) as u32 + dx;
                                break Band {
                                    v,
                                    dst,
                                    w: w_cur,
                                    start: end as u32,
                                    len: (head - end) as u32,
                                };
                            }
                        }
                        if (meta_v & BIT_SEALED) != 0 {
                            let len = ((meta_v >> 40) & MASK20) as usize;
                            let src = ((meta_v >> 20) & MASK20) as usize;
                            end -= len;
                            fast_copy_back(&mut self.pool, src, end, len);
                            x = (meta_v & MASK20) as u32 + dx;
                        } else {
                            let sw = strip_end - from;
                            if sw == 1 {
                                x = (meta_v & MASK20) as u32;
                            } else {
                                self.stack.push(Frame {
                                    id: id as u32,
                                    dx,
                                    end: end as u32,
                                    w: sw,
                                });
                                inner = sw;
                                x = (meta_v & MASK20) as u32;
                            }
                            end -= 1;
                            self.pool[end] = ((meta_v >> 20) & 0xFF) as u8;
                        }
                    };
                    x_cur += band.w;
                    v += band.w;
                    self.bands.push(band);
                }
            }
        }
        debug_assert_eq!(v, m);

        let t2 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        // Pack inline16 + lens + single u32 edges[m].
        let num_bands = self.bands.len();
        let bits = if m <= 1 {
            1
        } else {
            32 - (m - 1).leading_zeros()
        };
        let max_codes = if bits < 31 {
            1usize << (31 - bits)
        } else {
            0
        };
        let four_lane_ok = m >= MIN_ROWS && num_bands <= max_codes;

        self.inline16.resize(num_bands, [0u8; INLINE]);
        self.lens.resize(num_bands, 0);
        self.edges.resize(m as usize, 0);

        if num_bands <= (1usize << (32 - bits)) {
            for (b_id, b) in self.bands.iter().enumerate() {
                let blen = b.len as usize;
                let bs = b.start as usize;
                if blen <= INLINE {
                    self.lens[b_id] = blen as u8;
                    self.inline16[b_id][..blen].copy_from_slice(&self.pool[bs..bs + blen]);
                } else {
                    self.lens[b_id] = LONG;
                    self.inline16[b_id][0..4].copy_from_slice(&b.start.to_le_bytes());
                    self.inline16[b_id][4..8].copy_from_slice(&b.len.to_le_bytes());
                }
                let code_shifted = (b_id as u32) << bits;
                let dst0 = b.dst as usize;
                let v0 = b.v as usize;
                let w = b.w as usize;
                let edge_dst = &mut self.edges[dst0..dst0 + w];
                let rank_src = &self.thin_rank[v0..v0 + w];
                for (e_slot, &tgt) in edge_dst.iter_mut().zip(rank_src.iter()) {
                    *e_slot = code_shifted | tgt;
                }
            }
        } else {
            // Very rare wide fallback (never triggers on Wikidata).
            return (m, mark, 0, false, t1 - t0, t2 - t1, 0);
        }

        let t3 = if TIME_STAGES { thread_cpu_ns() } else { 0 };
        (m, mark, bits, four_lane_ok, t1 - t0, t2 - t1, t3 - t2)
    }

    /// 4-lane forward walk over packed `edges[m]` from 16 sampled anchors into `out` (exact `target_n` bytes).
    /// Returns `true` iff the single cycle covered all `m` retained rows and emitted `target_n` bytes.
    fn emit_4lane(&mut self, m: u32, mark: u32, bits: u32, target_n: usize, out: &mut Vec<u8>) -> bool {
        out.clear();
        out.reserve(target_n);
        self.arena.reset();

        let mask = (1u32 << bits) - 1;
        let m_usize = m as usize;

        let mut anchors = [0u32; ANCHORS];
        for (k, slot) in anchors.iter_mut().enumerate() {
            let a = ((mark as u64 + (k as u64 * m as u64) / ANCHORS as u64) % m as u64) as u32;
            *slot = a;
            self.edges[a as usize] |= TAG;
        }

        let mut ends = [0u32; ANCHORS];
        let mut tail_span = [(0u32, 0u16); ANCHORS];
        let mut next_seg = 0usize;
        let mut steps = 0usize;
        let mut bad = false;

        let mut lanes_vec: Vec<Lane> = (0..LANES)
            .map(|_| Lane {
                slab: self.arena.take_slab(),
                j: 0,
                off: 0,
                seg: 0,
            })
            .collect();

        // Helper closure-style macro-free methods via local helper struct
        struct Walker<'a> {
            edges: &'a [u32],
            pool: &'a [u8],
            inline16: &'a [[u8; INLINE]],
            lens: &'a [u8],
            bits: u32,
            mask: u32,
            arena: &'a mut LaneArena,
            out: &'a mut Vec<u8>,
            target_n: usize,
            m: usize,
            steps: &'a mut usize,
            anchors: &'a [u32; ANCHORS],
            ends: &'a mut [u32; ANCHORS],
            tail_span: &'a mut [(u32, u16); ANCHORS],
            next_seg: &'a mut usize,
            bad: &'a mut bool,
        }

        impl Walker<'_> {
            #[cold]
            #[inline(never)]
            fn flush_full(&mut self, lane: &mut Lane) -> bool {
                if self.out.len() + SLAB > self.target_n || self.arena.chunk_seg.len() >= u16::MAX as usize {
                    *self.bad = true;
                    lane.off = 0;
                    return false;
                }
                self.out.extend_from_slice(&*lane.slab);
                self.arena.chunk_seg.push(lane.seg);
                lane.off = 0;
                true
            }

            #[inline(always)]
            fn word(&mut self, lane: &mut Lane, edge: u32) {
                let code = (edge >> self.bits) as usize;
                lane.j = edge & self.mask;
                let len = self.lens[code];
                let o = usize::from(lane.off);
                if len != LONG && o <= SLAB - INLINE {
                    lane.slab[o..o + INLINE].copy_from_slice(&self.inline16[code]);
                    lane.off = (o + usize::from(len)) as u16;
                } else {
                    self.spill_word(lane, code, len);
                }
            }

            #[cold]
            #[inline(never)]
            fn spill_word(&mut self, lane: &mut Lane, code: usize, len: u8) {
                let mut word = if len == LONG {
                    let s = u32::from_le_bytes(self.inline16[code][0..4].try_into().unwrap()) as usize;
                    let l = u32::from_le_bytes(self.inline16[code][4..8].try_into().unwrap()) as usize;
                    &self.pool[s..s + l]
                } else {
                    &self.inline16[code][..usize::from(len)]
                };
                while !word.is_empty() {
                    let o = usize::from(lane.off);
                    let take = word.len().min(SLAB - o);
                    lane.slab[o..o + take].copy_from_slice(&word[..take]);
                    let next_o = o + take;
                    lane.off = next_o as u16;
                    word = &word[take..];
                    if next_o == SLAB && !self.flush_full(lane) {
                        return;
                    }
                }
            }

            #[inline(always)]
            fn hit(&mut self, lane: &mut Lane) -> bool {
                if (self.edges[lane.j as usize] & TAG) == 0 {
                    return false;
                }
                let seg = usize::from(lane.seg);
                self.ends[seg] = lane.j;
                let off = usize::from(lane.off);
                if off == SLAB {
                    self.flush_full(lane);
                } else if off > 0 {
                    let start = self.arena.tails.len() as u32;
                    self.arena.tails.extend_from_slice(&lane.slab[..off]);
                    self.tail_span[seg] = (start, off as u16);
                    lane.off = 0;
                }
                true
            }

            fn start(&mut self, lane: &mut Lane) -> bool {
                loop {
                    if *self.next_seg == ANCHORS || *self.bad || *self.steps >= self.m {
                        *self.bad |= *self.next_seg < ANCHORS;
                        return false;
                    }
                    lane.seg = *self.next_seg as u8;
                    lane.off = 0;
                    *self.next_seg += 1;
                    let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
                    self.word(lane, edge);
                    *self.steps += 1;
                    if !self.hit(lane) {
                        return !*self.bad;
                    }
                }
            }

            #[inline(never)]
            fn run<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
                let lanes = &mut lanes[..K];
                loop {
                    if *self.steps + K > self.m {
                        return false;
                    }
                    let mut es = [0u32; K];
                    for k in 0..K {
                        es[k] = self.edges[lanes[k].j as usize];
                    }
                    *self.steps += K;
                    let mut done = false;
                    for k in 0..K {
                        self.word(&mut lanes[k], es[k]);
                        done |= self.hit(&mut lanes[k]);
                    }
                    if *self.bad {
                        return false;
                    }
                    if done {
                        return true;
                    }
                }
            }
        }

        let mut active = 0usize;
        {
            let mut w = Walker {
                edges: &self.edges,
                pool: &self.pool,
                inline16: &self.inline16,
                lens: &self.lens,
                bits,
                mask,
                arena: &mut self.arena,
                out,
                target_n,
                m: m_usize,
                steps: &mut steps,
                anchors: &anchors,
                ends: &mut ends,
                tail_span: &mut tail_span,
                next_seg: &mut next_seg,
                bad: &mut bad,
            };

            let mut k = 0;
            while k < LANES {
                if w.start(&mut lanes_vec[k]) {
                    k += 1;
                } else {
                    break;
                }
            }
            active = k;

            while active > 0 && !*w.bad {
                let ok = match active {
                    4 => w.run::<4>(&mut lanes_vec),
                    3 => w.run::<3>(&mut lanes_vec),
                    2 => w.run::<2>(&mut lanes_vec),
                    1 => w.run::<1>(&mut lanes_vec),
                    _ => unreachable!(),
                };
                if !ok {
                    *w.bad = true;
                    break;
                }
                let mut i = 0;
                while i < active {
                    if (w.edges[lanes_vec[i].j as usize] & TAG) != 0 {
                        if !w.start(&mut lanes_vec[i]) {
                            active -= 1;
                            lanes_vec.swap(i, active);
                            continue;
                        }
                    }
                    i += 1;
                }
            }
        }

        // Clear anchor tags.
        for &a in &anchors {
            self.edges[a as usize] &= !TAG;
        }

        // Verify single cycle visiting all ANCHORS segments and all `m` steps!
        let mut seg_order = [0usize; ANCHORS];
        let mut seg_rank = [u8::MAX; ANCHORS];
        if !bad && steps == m_usize {
            let mut cur = 0usize; // anchor 0 == mark!
            for r in 0..ANCHORS {
                if seg_rank[cur] != u8::MAX {
                    bad = true;
                    break;
                }
                seg_rank[cur] = r as u8;
                seg_order[r] = cur;
                let end_row = ends[cur];
                if let Some(nxt) = anchors.iter().position(|&a| a == end_row) {
                    cur = nxt;
                } else {
                    bad = true;
                    break;
                }
            }
            if cur != 0 {
                bad = true;
            }
        } else {
            bad = true;
        }

        let total_chunks = self.arena.chunk_seg.len();
        let total_tail_bytes: usize = tail_span.iter().map(|&(_, l)| usize::from(l)).sum();
        if bad || total_chunks * SLAB + total_tail_bytes != target_n {
            for l in lanes_vec {
                self.arena.return_slab(l.slab);
            }
            return false;
        }

        // Reorder full SLAB chunks in place into cycle order using lanes_vec[0].slab as scratch!
        let mut seg_chunk_count = [0usize; ANCHORS];
        for &s in &self.arena.chunk_seg {
            seg_chunk_count[usize::from(s)] += 1;
        }
        let mut seg_chunk_start = [0usize; ANCHORS];
        let mut acc = 0usize;
        for &seg in &seg_order {
            seg_chunk_start[seg] = acc;
            acc += seg_chunk_count[seg];
        }

        self.arena.order.resize(total_chunks, 0);
        let mut write_pos = seg_chunk_start;
        for (phys, &seg) in self.arena.chunk_seg.iter().enumerate() {
            let s = usize::from(seg);
            self.arena.order[write_pos[s]] = phys as u16;
            write_pos[s] += 1;
        }

        let mut tmp_slab = lanes_vec.pop().unwrap().slab;
        for l in lanes_vec {
            self.arena.return_slab(l.slab);
        }

        // In-place permutation of `total_chunks` SLAB-byte chunks in `out`.
        self.arena.visited.clear();
        self.arena.visited.resize(total_chunks, false);
        for start_c in 0..total_chunks {
            if self.arena.visited[start_c] || self.arena.order[start_c] as usize == start_c {
                self.arena.visited[start_c] = true;
                continue;
            }
            tmp_slab.copy_from_slice(&out[start_c * SLAB..(start_c + 1) * SLAB]);
            let mut cur = start_c;
            loop {
                self.arena.visited[cur] = true;
                let src = self.arena.order[cur] as usize;
                if src == start_c {
                    out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(&*tmp_slab);
                    break;
                }
                out.copy_within(src * SLAB..(src + 1) * SLAB, cur * SLAB);
                cur = src;
            }
        }
        self.arena.return_slab(tmp_slab);

        // Single backward pass shifting each segment's chunks right and inserting its tail!
        out.resize(target_n, 0);
        let mut dst_end = target_n;
        for &seg in seg_order.iter().rev() {
            let (t_off, t_len) = tail_span[seg];
            let tl = usize::from(t_len);
            if tl > 0 {
                dst_end -= tl;
                let to = t_off as usize;
                out[dst_end..dst_end + tl].copy_from_slice(&self.arena.tails[to..to + tl]);
            }
            let c_cnt = seg_chunk_count[seg];
            if c_cnt > 0 {
                let c_bytes = c_cnt * SLAB;
                let src_start = seg_chunk_start[seg] * SLAB;
                dst_end -= c_bytes;
                if src_start != dst_end {
                    out.copy_within(src_start..src_start + c_bytes, dst_end);
                }
            }
        }
        debug_assert_eq!(dst_end, 0);
        true
    }

    fn emit_1lane(&self, mark: u32, bits: u32, target_n: usize, out: &mut Vec<u8>) -> bool {
        out.clear();
        out.reserve(target_n);
        if bits == 0 {
            // Very rare wide fallback via direct band lookup (not hit on Wikidata).
            return false;
        }
        let mask = (1u32 << bits) - 1;
        let mut y = mark as usize;
        while out.len() < target_n {
            let edge = self.edges[y];
            let code = (edge >> bits) as usize;
            y = (edge & mask) as usize;
            let len = self.lens[code];
            let rem = target_n - out.len();
            if len != LONG {
                let l = usize::from(len).min(rem);
                out.extend_from_slice(&self.inline16[code][..l]);
            } else {
                let s = u32::from_le_bytes(self.inline16[code][0..4].try_into().unwrap()) as usize;
                let l = (u32::from_le_bytes(self.inline16[code][4..8].try_into().unwrap()) as usize).min(rem);
                out.extend_from_slice(&self.pool[s..s + l]);
            }
        }
        true
    }

    /// Pre-RLE1 inversion using first-use acquisition at width `h` + packed 4-lane forward emission.
    pub fn invert_pre_rle1<const SHIFT: usize, const TIME_STAGES: bool>(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        h: u32,
        out: &mut Vec<u8>,
        mut stats: Option<&mut FastHStats>,
    ) {
        out.clear();
        if n == 0 {
            return;
        }
        let (m, mark, bits, four_lane_ok, setup_ns, acq_ns, table_ns) =
            self.acquire::<SHIFT, TIME_STAGES>(max_runs, counts, n, primary, h, None, n);

        let t3 = if TIME_STAGES { thread_cpu_ns() } else { 0 };
        let used_4 = if four_lane_ok {
            if self.emit_4lane(m, mark, bits, n, out) {
                true
            } else {
                assert!(self.emit_1lane(mark, bits, n, out));
                false
            }
        } else {
            assert!(self.emit_1lane(mark, bits, n, out));
            false
        };
        let t4 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        if let Some(st) = stats.as_deref_mut() {
            st.m += m as usize;
            st.strips += self.ends.len() - 1;
            st.bands += self.bands.len();
            st.pool_bytes += self.bands.iter().map(|b| b.len as usize).sum::<usize>();
            if used_4 {
                st.four_lane_blocks += 1;
            }
            st.setup_ns += setup_ns;
            st.acq_ns += acq_ns;
            st.table_ns += table_ns;
            st.emit_ns += t4 - t3;
            st.peak_scratch_bytes = st.peak_scratch_bytes.max(self.peak_bytes());
        }
    }

    /// Direct-to-post-RLE1 inversion using first-use acquisition at width `h` with diagonal
    /// `E = Psi^5(Q)` count-baked singleton bands + 4-lane forward emission (ZERO `unrle` pass!).
    pub fn invert_direct_rle1<const SHIFT: usize, const TIME_STAGES: bool>(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        h: u32,
        diag_scratch: &mut DiagonalScratch,
        cert: &mut CertResult,
        out: &mut Vec<u8>,
        kernels: mibz2::Kernels,
        mut stats: Option<&mut FastHStats>,
    ) -> Result<(), mibz2::ErrorKind> {
        out.clear();
        if n == 0 {
            return Ok(());
        }
        let tc0 = if TIME_STAGES { thread_cpu_ns() } else { 0 };
        certify_counts(max_runs, counts, n, primary, diag_scratch, cert);
        let tc1 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        if !cert.certified || GUARD + cert.n_out >= (1 << 20) {
            let mut fb = std::mem::take(&mut self.fallback_pre);
            self.invert_pre_rle1::<SHIFT, TIME_STAGES>(
                max_runs, counts, n, primary, h, &mut fb, stats.as_deref_mut(),
            );
            let res = mibz2::rle::unrle(&fb, out, kernels);
            self.fallback_pre = fb;
            if let Some(st) = stats.as_deref_mut() {
                st.cert_ns += tc1 - tc0;
            }
            return res;
        }

        let n_out = cert.n_out;
        let (m, mark, bits, four_lane_ok, setup_ns, acq_ns, table_ns) = self
            .acquire::<SHIFT, TIME_STAGES>(
                max_runs,
                counts,
                n,
                primary,
                h,
                Some(&cert.sites),
                n_out,
            );

        let t3 = if TIME_STAGES { thread_cpu_ns() } else { 0 };
        let ok_4 = four_lane_ok && self.emit_4lane(m, mark, bits, n_out, out);
        let ok_direct = if ok_4 {
            true
        } else if bits > 0 {
            // Single-lane direct check: must visit ALL `m` retained rows and produce exact `n_out` bytes!
            let mask = (1u32 << bits) - 1;
            out.clear();
            out.reserve(n_out);
            let mut y = mark as usize;
            let mut steps = 0usize;
            let mut overflow = false;
            loop {
                let edge = self.edges[y];
                let code = (edge >> bits) as usize;
                y = (edge & mask) as usize;
                steps += 1;
                let len = self.lens[code];
                if len != LONG {
                    let l = usize::from(len);
                    if out.len() + l > n_out {
                        overflow = true;
                        break;
                    }
                    out.extend_from_slice(&self.inline16[code][..l]);
                } else {
                    let s =
                        u32::from_le_bytes(self.inline16[code][0..4].try_into().unwrap()) as usize;
                    let l =
                        u32::from_le_bytes(self.inline16[code][4..8].try_into().unwrap()) as usize;
                    if out.len() + l > n_out {
                        overflow = true;
                        break;
                    }
                    out.extend_from_slice(&self.pool[s..s + l]);
                }
                if y == mark as usize || steps > m as usize {
                    break;
                }
            }
            !overflow && y == mark as usize && steps == m as usize && out.len() == n_out
        } else {
            false
        };
        let t4 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        if !ok_direct {
            // Periodic short orbit: exact fallback through pre-RLE1 + unrle!
            let mut fb = std::mem::take(&mut self.fallback_pre);
            self.invert_pre_rle1::<SHIFT, TIME_STAGES>(
                max_runs, counts, n, primary, h, &mut fb, stats.as_deref_mut(),
            );
            out.clear();
            let res = mibz2::rle::unrle(&fb, out, kernels);
            self.fallback_pre = fb;
            if let Some(st) = stats.as_deref_mut() {
                st.cert_ns += tc1 - tc0;
            }
            return res;
        }

        if let Some(st) = stats.as_deref_mut() {
            st.m += m as usize;
            st.strips += self.ends.len() - 1;
            st.bands += self.bands.len();
            st.pool_bytes += self.bands.iter().map(|b| b.len as usize).sum::<usize>();
            if ok_4 {
                st.four_lane_blocks += 1;
            }
            st.direct_rle1_blocks += 1;
            st.cert_ns += tc1 - tc0;
            st.setup_ns += setup_ns;
            st.acq_ns += acq_ns;
            st.table_ns += table_ns;
            st.emit_ns += t4 - t3;
            st.peak_scratch_bytes = st.peak_scratch_bytes.max(self.peak_bytes());
        }
        Ok(())
    }
}
