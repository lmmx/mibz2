//! Single-pass chunked-queue First-Use Thick-Excursion Acquisition (`F3_opt`, `h > 0`)
//! directly from `Runs::records()`:
//! - ZERO `endpoint.rs` interval-exchange elimination
//! - ZERO `HashMap` interning
//! - ZERO `coalesce_records` / `max_runs` intermediate buffer
//! - ZERO `thin_rank` 256-bucket random scatter (replaced by L1-hot 16-entry chunked `(m, w)` queues)
//! - ZERO `Vec::resize(..., 0)` per-block zero-fill churn on reusable buffers
//! - `SHIFT = 8` (`14 KB` L1-hot page directory over ~3,000 coarse strips/block)
//! - Packed `u32` `edges[m]` + L1-hot `inline16` + 16-anchor 4-lane forward emission (`4x MLP`)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).

use crate::firstuse_4lane::thread_cpu_ns;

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
const QCHUNK: usize = 16;

#[derive(Clone, Copy)]
struct Frame {
    id: u32,
    dx: u32,
    end: u32,
    w: u32,
}

#[derive(Clone, Copy)]
struct ThickRec {
    from: u32,
    rel_to: u32,
    w: u32,
    a: u8,
}

#[derive(Clone, Copy)]
struct Entrance {
    rel_x: u32,
    w: u32,
}

#[derive(Clone, Copy)]
struct Band {
    dst: u32,
    w: u32,
    start: u32,
    len: u32,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct OptHStats {
    pub m: usize,
    pub strips: usize,
    pub thick_recs: usize,
    pub bands: usize,
    pub pool_bytes: usize,
    pub four_lane_blocks: usize,
    pub pass1_ns: u64,
    pub prep_ns: u64,
    pub acq_ns: u64,
    pub tbl_ns: u64,
    pub emit_ns: u64,
    pub peak_scratch_bytes: usize,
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

/// Chunked per-byte FIFO queue of packed thin-run records `(m_start << 6) | w` (`w <= 32`).
struct ChunkQueue {
    chunks: Vec<[u32; QCHUNK]>,
    next: Vec<u32>,
    head: [u32; 256],
    tail: [u32; 256],
    tail_len: [u8; 256],
}

impl ChunkQueue {
    fn new() -> Self {
        Self {
            chunks: Vec::new(),
            next: Vec::new(),
            head: [u32::MAX; 256],
            tail: [u32::MAX; 256],
            tail_len: [0; 256],
        }
    }

    #[inline]
    fn reset(&mut self) {
        self.chunks.clear();
        self.next.clear();
        self.head.fill(u32::MAX);
        self.tail.fill(u32::MAX);
        self.tail_len.fill(0);
    }

    #[inline(always)]
    fn push(&mut self, a: usize, packed: u32) {
        let len = self.tail_len[a] as usize;
        let t = self.tail[a];
        if t != u32::MAX && len < QCHUNK {
            self.chunks[t as usize][len] = packed;
            self.tail_len[a] = (len + 1) as u8;
            return;
        }
        self.push_new_chunk(a, t, packed);
    }

    #[cold]
    #[inline(never)]
    fn push_new_chunk(&mut self, a: usize, old_tail: u32, packed: u32) {
        let id = self.chunks.len() as u32;
        let mut block = [0u32; QCHUNK];
        block[0] = packed;
        self.chunks.push(block);
        self.next.push(u32::MAX);
        if old_tail == u32::MAX {
            self.head[a] = id;
        } else {
            self.next[old_tail as usize] = id;
        }
        self.tail[a] = id;
        self.tail_len[a] = 1;
    }

    fn capacity_bytes(&self) -> usize {
        self.chunks.capacity() * std::mem::size_of::<[u32; QCHUNK]>() + self.next.capacity() * 4
    }
}

pub struct OptFirstUseH {
    q: ChunkQueue,
    thick: Vec<ThickRec>,
    entrances: Vec<Vec<Entrance>>,
    ends: Vec<u32>,
    meta: Vec<u64>,
    page: Vec<u32>,
    stack: Vec<Frame>,
    pool: Vec<u8>,
    bands: Vec<Band>,
    edges: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    arena: LaneArena,
}

impl OptFirstUseH {
    pub fn new() -> Self {
        Self {
            q: ChunkQueue::new(),
            thick: Vec::new(),
            entrances: (0..256).map(|_| Vec::new()).collect(),
            ends: Vec::new(),
            meta: Vec::new(),
            page: Vec::new(),
            stack: Vec::new(),
            pool: Vec::new(),
            bands: Vec::new(),
            edges: Vec::new(),
            inline16: Vec::new(),
            lens: Vec::new(),
            arena: LaneArena::default(),
        }
    }

    fn peak_bytes(&self) -> usize {
        self.q.capacity_bytes()
            + self.thick.capacity() * std::mem::size_of::<ThickRec>()
            + self.ends.capacity() * 4
            + self.meta.capacity() * 8
            + self.page.capacity() * 4
            + self.stack.capacity() * std::mem::size_of::<Frame>()
            + self.pool.capacity()
            + self.bands.capacity() * std::mem::size_of::<Band>()
            + self.edges.capacity() * 4
            + self.inline16.capacity() * INLINE
            + self.lens.capacity()
            + LANES * SLAB
            + self.arena.tails.capacity()
    }

    /// Single-pass direct inversion from `Runs::records()` (`&[u16]`) at threshold `H` (`H <= 32`).
    pub fn invert_records<const H: u32, const SHIFT: usize, const TIME_STAGES: bool>(
        &mut self,
        records: &[u16],
        n: usize,
        primary: u32,
        out: &mut Vec<u8>,
        mut stats: Option<&mut OptHStats>,
    ) {
        out.clear();
        if n == 0 {
            return;
        }
        let t0 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        self.q.reset();
        self.thick.clear();
        for e in &mut self.entrances {
            e.clear();
        }
        self.ends.clear();
        self.meta.clear();
        self.page.clear();
        self.stack.clear();
        self.bands.clear();

        let mut rel_pos = [0u32; 256];
        let mut thin_pending = [0u32; 256];
        let mut m = 0u32;
        let mut mark = u32::MAX;
        let mut pos = 0u32;

        // Pass 1: ONE single linear scan directly over `Runs::records()`!
        let mut idx = 0usize;
        let rlen = records.len();
        while idx < rlen {
            let rec = records[idx];
            let a = (rec >> 8) as usize;
            let mut w = u32::from(rec & 0xFF);
            idx += 1;
            while idx < rlen && (records[idx] >> 8) as usize == a {
                w += u32::from(records[idx] & 0xFF);
                idx += 1;
            }
            if w <= H {
                if primary >= pos && primary - pos < w {
                    mark = m + (primary - pos);
                }
                self.q.push(a, (m << 6) | w);
                m += w;
                thin_pending[a] += w;
                rel_pos[a] += w;
                pos += w;
            } else {
                // Flush pending thin entrance for byte `a` before this thick strip.
                let tp = thin_pending[a];
                if tp > 0 {
                    self.entrances[a].push(Entrance {
                        rel_x: rel_pos[a] - tp,
                        w: tp,
                    });
                    thin_pending[a] = 0;
                }
                if primary >= pos && primary - pos < w {
                    let before = primary - pos;
                    if before > 0 {
                        self.thick.push(ThickRec {
                            from: pos,
                            rel_to: rel_pos[a],
                            w: before,
                            a: a as u8,
                        });
                        rel_pos[a] += before;
                    }
                    // Primary singleton inside thick strip.
                    mark = m;
                    self.q.push(a, (m << 6) | 1);
                    m += 1;
                    self.entrances[a].push(Entrance {
                        rel_x: rel_pos[a],
                        w: 1,
                    });
                    rel_pos[a] += 1;
                    let after = (pos + w) - (primary + 1);
                    if after > 0 {
                        self.thick.push(ThickRec {
                            from: primary + 1,
                            rel_to: rel_pos[a],
                            w: after,
                            a: a as u8,
                        });
                        rel_pos[a] += after;
                    }
                } else {
                    self.thick.push(ThickRec {
                        from: pos,
                        rel_to: rel_pos[a],
                        w,
                        a: a as u8,
                    });
                    rel_pos[a] += w;
                }
                pos += w;
            }
        }
        debug_assert_eq!(pos as usize, n);
        debug_assert!(mark < m);

        // Flush remaining pending thin entrances and compute `base[256]`.
        let mut base = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            let tp = thin_pending[a];
            if tp > 0 {
                self.entrances[a].push(Entrance {
                    rel_x: rel_pos[a] - tp,
                    w: tp,
                });
            }
            base[a] = sum;
            sum += rel_pos[a];
        }
        debug_assert_eq!(sum as usize, n);

        let t1 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        // Prep: build `ends` and `meta` from ONLY `self.thick` (~1,500 thick strips/block!)
        // interleaving merged `BIT_PRIMARY` retained gaps!
        self.ends.reserve(2 * self.thick.len() + 3);
        self.meta.reserve(2 * self.thick.len() + 3);
        self.ends.push(0);
        self.meta.push(0);

        let mut cur_row = 0u32;
        let mut cur_m = 0u32;
        for tr in &self.thick {
            if tr.from > cur_row {
                let gap = tr.from - cur_row;
                self.ends.push(tr.from);
                self.meta.push(BIT_PRIMARY | u64::from(cur_m));
                cur_m += gap;
            }
            let abs_to = base[tr.a as usize] + tr.rel_to;
            self.ends.push(tr.from + tr.w);
            self.meta
                .push(BIT_THICK | (u64::from(tr.a) << 20) | u64::from(abs_to));
            cur_row = tr.from + tr.w;
        }
        if (cur_row as usize) < n {
            self.ends.push(n as u32);
            self.meta.push(BIT_PRIMARY | u64::from(cur_m));
            cur_m += n as u32 - cur_row;
        }
        debug_assert_eq!(cur_m, m);

        // Build L1-hot page table at stride `1 << SHIFT`.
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

        let need_pool = GUARD + n + 64;
        if self.pool.len() < need_pool {
            self.pool.resize(need_pool, 0);
        }
        let mut end = GUARD + n;

        let t2 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        // Acquire all bands by first-use memoization (only ~1,900 bands/block!).
        let mut band_a_end = [0usize; 256];
        for a in 0..256 {
            let ba = base[a];
            for ent_idx in 0..self.entrances[a].len() {
                let ent = self.entrances[a][ent_idx];
                let mut x_cur = ba + ent.rel_x;
                let stop = x_cur + ent.w;
                while x_cur < stop {
                    let mut w_cur = stop - x_cur;
                    let head = end;
                    end -= 1;
                    self.pool[end] = a as u8;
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
                    self.bands.push(band);
                }
            }
            band_a_end[a] = self.bands.len();
        }

        let t3 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        // Build `inline16`, `lens`, and `edges[m]` directly by lockstep walk of chunked queue `q`
        // and `bands` — ZERO `thin_rank` array, ZERO `Vec::resize` zero-fill churn!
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

        if self.inline16.len() < num_bands {
            self.inline16.resize(num_bands, [0u8; INLINE]);
        }
        if self.lens.len() < num_bands {
            self.lens.resize(num_bands, 0);
        }
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }

        let mut b_start = 0usize;
        for a in 0..256 {
            let b_end = band_a_end[a];
            if b_start == b_end {
                continue;
            }
            let mut cid = self.q.head[a];
            let tail_cid = self.q.tail[a];
            let tail_len = self.q.tail_len[a] as usize;
            let mut cpos = 0usize;
            let mut m_cur = 0u32;
            let mut rem_w = 0u32;

            for b_id in b_start..b_end {
                let b = self.bands[b_id];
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
                let mut dst = b.dst as usize;
                let mut bw = b.w;
                while bw > 0 {
                    if rem_w == 0 {
                        let clen = if cid == tail_cid { tail_len } else { QCHUNK };
                        if cpos == clen {
                            cid = self.q.next[cid as usize];
                            cpos = 0;
                        }
                        let packed = self.q.chunks[cid as usize][cpos];
                        cpos += 1;
                        m_cur = packed >> 6;
                        rem_w = packed & 63;
                    }
                    let take = bw.min(rem_w);
                    let t_usize = take as usize;
                    let slot_slice = &mut self.edges[dst..dst + t_usize];
                    let base_edge = code_shifted | m_cur;
                    for (k, slot) in slot_slice.iter_mut().enumerate() {
                        *slot = base_edge + k as u32;
                    }
                    dst += t_usize;
                    bw -= take;
                    m_cur += take;
                    rem_w -= take;
                }
            }
            b_start = b_end;
        }

        let t4 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        // Emit forward via 4-lane anchor walk (fallback 1-lane for tiny/short-orbit blocks).
        let used_4 = if four_lane_ok && self.emit_4lane(m, mark, bits, n, out) {
            true
        } else {
            self.emit_1lane(mark, bits, n, out);
            false
        };

        let t5 = if TIME_STAGES { thread_cpu_ns() } else { 0 };

        if let Some(st) = stats.as_deref_mut() {
            st.m += m as usize;
            st.strips += self.ends.len() - 1;
            st.thick_recs += self.thick.len();
            st.bands += num_bands;
            st.pool_bytes += (GUARD + n) - end;
            if used_4 {
                st.four_lane_blocks += 1;
            }
            st.pass1_ns += t1 - t0;
            st.prep_ns += t2 - t1;
            st.acq_ns += t3 - t2;
            st.tbl_ns += t4 - t3;
            st.emit_ns += t5 - t4;
            st.peak_scratch_bytes = st.peak_scratch_bytes.max(self.peak_bytes());
        }
    }

    /// Helper for small-word unit tests starting from maximal runs `(w << 8) | a`.
    pub fn invert_max_runs<const H: u32, const SHIFT: usize>(
        &mut self,
        max_runs: &[u32],
        n: usize,
        primary: u32,
        out: &mut Vec<u8>,
    ) {
        let mut recs = Vec::with_capacity(max_runs.len());
        for &r in max_runs {
            let a = (r & 0xFF) as u16;
            let mut w = r >> 8;
            while w > 127 {
                recs.push((a << 8) | 127);
                w -= 127;
            }
            if w > 0 {
                recs.push((a << 8) | (w as u16));
            }
        }
        self.invert_records::<H, SHIFT, false>(&recs, n, primary, out, None);
    }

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

            let mut active = 0usize;
            while active < LANES {
                if w.start(&mut lanes_vec[active]) {
                    active += 1;
                } else {
                    break;
                }
            }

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

        for &a in &anchors {
            self.edges[a as usize] &= !TAG;
        }

        let mut seg_order = [0usize; ANCHORS];
        let mut seg_rank = [u8::MAX; ANCHORS];
        if !bad && steps == m_usize {
            let mut cur = 0usize;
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

    fn emit_1lane(&self, mark: u32, bits: u32, target_n: usize, out: &mut Vec<u8>) {
        out.clear();
        out.reserve(target_n);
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
    }
}
