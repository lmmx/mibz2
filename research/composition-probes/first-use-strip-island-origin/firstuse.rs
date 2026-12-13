//! First-use whole-strip memoized BWT inversion engines:
//! - `RefInk`: faithful Rust port of `firstwrite.hpp` `Ink(h=0)` (24B `Place`, `page[x>>4]`)
//! - `CompactInk`: L2-compact 4B `ends` + 8B bit-packed `meta`, tunable `SHIFT` & `min_memo_w`,
//!   guarded 16B/32B left-overshooting self-copies (`F1`)
//! - `DirectRle1Ink`: `CompactInk` + diagonal `E = Psi^5(Q)` singleton count-leaves for
//!   direct right-to-left post-RLE1 emission with zero `unrle` pass (`F2`)
//! - `FirstUseIslandsH`: thresholded first-use thick-excursion acquisition at `h > 0`
//!   (zero `endpoint.rs`, zero `HashMap`) + thin-row emission walk (`F3`)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).

use crate::diagonal::{certify_counts, CertResult, CountSite, DiagonalScratch};

/// Diagnostic counters collected per block (zero cost when not requested).
#[derive(Default, Clone, Copy, Debug)]
pub struct InkStats {
    pub num_strips: usize,
    pub thick_strips: usize,
    pub literals: usize,
    pub definitions: usize,
    pub copies: usize,
    pub short_copies: usize,
    pub short_bytes: usize,
    pub long_bytes: usize,
    pub max_depth: usize,
    pub page_looks: usize,
    pub page_steps: usize,
    pub count_leaves_hit: usize,
    pub direct_rle1_used: bool,
    pub peak_scratch_bytes: usize,
}

// ============================================================================
// B1: Faithful Rust port of firstwrite.hpp Ink(h=0)
// ============================================================================

#[derive(Clone, Copy)]
struct RefPlace {
    from: u32,
    to: u32,
    w: u32,
    a: u32,
    start: u32,
    len: u32,
}

#[derive(Clone, Copy)]
struct RefStack {
    id: u32,
    offset: u32,
    end: u32,
}

#[derive(Default)]
pub struct RefInk {
    p: Vec<RefPlace>,
    stack: Vec<RefStack>,
    page: Vec<u32>,
}

impl RefInk {
    pub fn invert_pre_rle1(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        out: &mut Vec<u8>,
        stats: Option<&mut InkStats>,
    ) {
        out.resize(n, 0);
        if n == 0 {
            return;
        }
        self.p.clear();
        self.stack.clear();
        self.page.clear();

        let mut pos = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            pos[a] = sum;
            sum += counts[a];
        }

        let mut prim_byte = 0u8;
        let mut prim_lf = 0u32;
        let mut i = 0u32;
        for &r in max_runs {
            let a = (r & 0xFF) as usize;
            let w = r >> 8;
            let x = &mut pos[a];
            if primary >= i && primary - i < w {
                let before = primary - i;
                if before > 0 {
                    self.p.push(RefPlace {
                        from: i,
                        to: *x,
                        w: before,
                        a: a as u32,
                        start: 0,
                        len: 0,
                    });
                    *x += before;
                }
                prim_byte = a as u8;
                prim_lf = *x;
                self.p.push(RefPlace {
                    from: primary,
                    to: 0,
                    w: 1,
                    a: 256,
                    start: 0,
                    len: 0,
                });
                *x += 1;
                let after = (i + w) - (primary + 1);
                if after > 0 {
                    self.p.push(RefPlace {
                        from: primary + 1,
                        to: *x,
                        w: after,
                        a: a as u32,
                        start: 0,
                        len: 0,
                    });
                    *x += after;
                }
            } else {
                self.p.push(RefPlace {
                    from: i,
                    to: *x,
                    w,
                    a: a as u32,
                    start: 0,
                    len: 0,
                });
                *x += w;
            }
            i += w;
        }
        debug_assert_eq!(i as usize, n);

        let pages = (n + 15) >> 4;
        self.page.reserve(pages);
        let mut j = 0usize;
        let mut z = 0u32;
        while (z as usize) < n {
            while z >= self.p[j].from + self.p[j].w {
                j += 1;
            }
            self.page.push(j as u32);
            z += 16;
        }

        let mut st = InkStats::default();
        st.num_strips = self.p.len();
        let mut end = n;
        end -= 1;
        out[end] = prim_byte;
        let mut x = prim_lf;
        let mut inner = 0u32;

        loop {
            let mut id = self.page[(x >> 4) as usize] as usize;
            st.page_looks += 1;
            while x >= self.p[id].from + self.p[id].w {
                id += 1;
                st.page_steps += 1;
            }
            let t = self.p[id];
            let dx = x - t.from;
            let width = t.w - dx;
            if inner != 0 && (inner > width || t.a == 256) {
                let z = self.stack.pop().unwrap();
                let old = &mut self.p[z.id as usize];
                old.to = x;
                old.start = end as u32;
                old.len = z.end - end as u32;
                x += z.offset;
                inner = self.stack.last().map_or(0, |s| self.p[s.id as usize].w);
                continue;
            }
            if inner == 0 && t.a == 256 {
                break;
            }
            if t.len != 0 {
                let len = t.len as usize;
                let from = t.start as usize;
                end -= len;
                out.copy_within(from..from + len, end);
                x = t.to + dx;
                st.copies += 1;
                if len < 16 {
                    st.short_copies += 1;
                    st.short_bytes += len;
                } else {
                    st.long_bytes += len;
                }
            } else {
                st.literals += 1;
                if t.w == 1 {
                    x = t.to;
                } else {
                    self.stack.push(RefStack {
                        id: id as u32,
                        offset: dx,
                        end: end as u32,
                    });
                    st.definitions += 1;
                    if self.stack.len() > st.max_depth {
                        st.max_depth = self.stack.len();
                    }
                    inner = t.w;
                    x = t.to;
                }
                end -= 1;
                out[end] = t.a as u8;
            }
        }

        // Handle periodic short orbit (period d < n).
        if end > 0 {
            let d = n - end;
            out.copy_within(end..n, 0);
            let mut filled = d;
            while filled < n {
                let step = filled.min(n - filled);
                out.copy_within(0..step, filled);
                filled += step;
            }
        }

        if let Some(out_st) = stats {
            st.peak_scratch_bytes = self.p.capacity() * std::mem::size_of::<RefPlace>()
                + self.page.capacity() * 4
                + self.stack.capacity() * std::mem::size_of::<RefStack>();
            *out_st = st;
        }
    }
}

// ============================================================================
// F1 & F2: Compact L2-friendly First-Use (pre-RLE1 and direct post-RLE1)
// ============================================================================

const BIT_THICK: u64 = 1u64 << 63;
const BIT_SEALED: u64 = 1u64 << 62;
const BIT_PRIMARY: u64 = 1u64 << 61;
const BIT_COUNT: u64 = 1u64 << 60;
const MASK20: u64 = (1u64 << 20) - 1;
const GUARD: usize = 32;

#[derive(Clone, Copy)]
struct CompactFrame {
    id: u32,
    dx: u32,
    end: u32,
    w: u32,
}

#[derive(Default)]
pub struct CompactInk {
    /// 1-based strip exclusive endpoints: `ends[0] = 0`, strip `id` covers `ends[id-1]..ends[id]`.
    ends: Vec<u32>,
    /// 1-based packed 64-bit metadata (dummy entry at index 0).
    meta: Vec<u64>,
    /// Coarse page directory: `page[x >> SHIFT]` is the smallest 1-based strip `id` with `ends[id] > (x & !((1<<SHIFT)-1))`.
    page: Vec<u32>,
    stack: Vec<CompactFrame>,
    /// Pre-RLE1 scratch buffer used when `F2` falls back on uncertified/periodic blocks.
    fallback_buf: Vec<u8>,
}

/// Fast safe backward self-copy inside `buf[GUARD ..]`:
/// copies `buf[from .. from + len]` to `buf[dst .. dst + len]`, where `from >= dst + len`
/// and `dst >= GUARD`. Uses left-overshooting fixed-size 16B/32B slice copies whenever disjoint
/// so LLVM emits 1 unaligned SSE/AVX2 load+store with zero libc `memcpy` call.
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

impl CompactInk {
    /// Build `ends`, `meta`, and `page` for `F1` (pre-RLE1, only `primary` split out).
    /// Returns `(prim_byte, prim_lf)`.
    #[inline]
    fn setup_plain<const SHIFT: usize>(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        min_memo_w: u32,
    ) -> (u8, u32) {
        self.ends.clear();
        self.meta.clear();
        self.page.clear();
        self.stack.clear();

        self.ends.reserve(max_runs.len() + 4);
        self.meta.reserve(max_runs.len() + 4);
        self.ends.push(0);
        self.meta.push(0);

        let mut pos = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            pos[a] = sum;
            sum += counts[a];
        }

        let mut prim_byte = 0u8;
        let mut prim_lf = 0u32;
        let mut i = 0u32;

        for &r in max_runs {
            let a = (r & 0xFF) as usize;
            let w = r >> 8;
            let x = &mut pos[a];
            if primary >= i && primary - i < w {
                let before = primary - i;
                if before > 0 {
                    let tag = if before >= min_memo_w { BIT_THICK } else { 0 };
                    self.ends.push(i + before);
                    self.meta.push(tag | (u64::from(a as u8) << 20) | u64::from(*x));
                    *x += before;
                }
                prim_byte = a as u8;
                prim_lf = *x;
                self.ends.push(primary + 1);
                self.meta.push(BIT_PRIMARY);
                *x += 1;
                let after = (i + w) - (primary + 1);
                if after > 0 {
                    let tag = if after >= min_memo_w { BIT_THICK } else { 0 };
                    self.ends.push(i + w);
                    self.meta.push(tag | (u64::from(a as u8) << 20) | u64::from(*x));
                    *x += after;
                }
            } else {
                let tag = if w >= min_memo_w { BIT_THICK } else { 0 };
                self.ends.push(i + w);
                self.meta.push(tag | (u64::from(a as u8) << 20) | u64::from(*x));
                *x += w;
            }
            i += w;
        }
        debug_assert_eq!(i as usize, n);

        // Build coarse page table at stride `1 << SHIFT`.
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
        (prim_byte, prim_lf)
    }

    /// Build `ends`, `meta`, and `page` for `F2` (direct post-RLE1):
    /// splits out `primary` AND every certified count site `s in sites` as singleton leaves.
    #[inline]
    fn setup_with_sites<const SHIFT: usize>(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        sites: &[CountSite],
        min_memo_w: u32,
    ) -> (u8, u32) {
        self.ends.clear();
        self.meta.clear();
        self.page.clear();
        self.stack.clear();

        self.ends.reserve(max_runs.len() + 2 * sites.len() + 4);
        self.meta.reserve(max_runs.len() + 2 * sites.len() + 4);
        self.ends.push(0);
        self.meta.push(0);

        let mut pos = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            pos[a] = sum;
            sum += counts[a];
        }

        let mut prim_byte = 0u8;
        let mut prim_lf = 0u32;
        let mut i = 0u32;
        let mut si = 0usize;
        let slen = sites.len();

        for &r in max_runs {
            let a = (r & 0xFF) as usize;
            let w = r >> 8;
            let run_end = i + w;
            let x = &mut pos[a];

            let has_primary = primary >= i && primary < run_end;
            let has_site = si < slen && sites[si].row < run_end;

            if !has_primary && !has_site {
                let tag = if w >= min_memo_w { BIT_THICK } else { 0 };
                self.ends.push(run_end);
                self.meta.push(tag | (u64::from(a as u8) << 20) | u64::from(*x));
                *x += w;
                i = run_end;
                continue;
            }

            // Split this run at `primary` and/or any count sites inside `[i, run_end)`.
            let mut cur = i;
            loop {
                let next_site = if si < slen && sites[si].row < run_end {
                    sites[si].row
                } else {
                    u32::MAX
                };
                let next_prim = if has_primary && primary >= cur {
                    primary
                } else {
                    u32::MAX
                };
                let cut = next_site.min(next_prim);
                if cut == u32::MAX {
                    break;
                }
                if cut > cur {
                    let seg_w = cut - cur;
                    let tag = if seg_w >= min_memo_w { BIT_THICK } else { 0 };
                    self.ends.push(cut);
                    self.meta.push(tag | (u64::from(a as u8) << 20) | u64::from(*x));
                    *x += seg_w;
                    cur = cut;
                }
                if cut == next_prim {
                    prim_byte = a as u8;
                    prim_lf = *x;
                    self.ends.push(cut + 1);
                    self.meta.push(BIT_PRIMARY);
                    if cut == next_site {
                        // Primary itself is in `E`; handled by `primary_count` at entry.
                        si += 1;
                    }
                } else {
                    let cs = sites[si];
                    si += 1;
                    self.ends.push(cut + 1);
                    self.meta.push(
                        BIT_COUNT
                            | (u64::from(cs.count) << 30)
                            | (u64::from(cs.repeat_byte) << 20)
                            | u64::from(*x),
                    );
                }
                *x += 1;
                cur += 1;
            }
            if cur < run_end {
                let seg_w = run_end - cur;
                let tag = if seg_w >= min_memo_w { BIT_THICK } else { 0 };
                self.ends.push(run_end);
                self.meta.push(tag | (u64::from(a as u8) << 20) | u64::from(*x));
                *x += seg_w;
            }
            i = run_end;
        }
        debug_assert_eq!(i as usize, n);
        debug_assert_eq!(si, slen);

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
        (prim_byte, prim_lf)
    }

    /// F1: Compact first-use inversion into pre-RLE1 buffer `out` (`out[GUARD..GUARD+n]` holds bytes,
    /// returned as slice `&out[GUARD..GUARD+n]`, or truncated/shifted into `out[0..n]`).
    /// Writes into `guard_buf` (which keeps the 32B left guard) and returns the active slice.
    pub fn invert_pre_rle1<const SHIFT: usize, const COLLECT: bool>(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        min_memo_w: u32,
        guard_buf: &mut Vec<u8>,
        mut stats: Option<&mut InkStats>,
    ) -> (usize, usize) {
        if n == 0 {
            return (0, 0);
        }
        let (prim_byte, prim_lf) =
            self.setup_plain::<SHIFT>(max_runs, counts, n, primary, min_memo_w);

        guard_buf.resize(GUARD + n, 0);
        let mut st = InkStats::default();
        if COLLECT {
            st.num_strips = self.ends.len() - 1;
            st.thick_strips = self.meta[1..]
                .iter()
                .filter(|&&m| (m & BIT_THICK) != 0)
                .count();
        }

        let mut end = GUARD + n - 1;
        guard_buf[end] = prim_byte;
        let mut x = prim_lf;
        let mut inner = 0u32;

        loop {
            let mut id = self.page[(x >> SHIFT) as usize] as usize;
            if COLLECT {
                st.page_looks += 1;
            }
            while x >= self.ends[id] {
                id += 1;
                if COLLECT {
                    st.page_steps += 1;
                }
            }
            let from = self.ends[id - 1];
            let strip_end = self.ends[id];
            let width = strip_end - x;
            let m = self.meta[id];

            if inner != 0 && (inner > width || (m & BIT_PRIMARY) != 0) {
                let z = self.stack.pop().unwrap();
                let len = z.end - end as u32;
                self.meta[z.id as usize] = BIT_THICK
                    | BIT_SEALED
                    | (u64::from(len) << 40)
                    | (u64::from(end as u32) << 20)
                    | u64::from(x);
                x += z.dx;
                inner = self.stack.last().map_or(0, |f| f.w);
                continue;
            }

            if (m & BIT_THICK) == 0 {
                // Leaf (`w < min_memo_w`) or Primary!
                if (m & BIT_PRIMARY) != 0 {
                    break;
                }
                if COLLECT {
                    st.literals += 1;
                }
                let dx = x - from;
                x = (m & MASK20) as u32 + dx;
                end -= 1;
                guard_buf[end] = ((m >> 20) & 0xFF) as u8;
            } else if (m & BIT_SEALED) != 0 {
                // Sealed thick strip: fast donor self-copy!
                let len = ((m >> 40) & MASK20) as usize;
                let src = ((m >> 20) & MASK20) as usize;
                end -= len;
                fast_copy_back(guard_buf, src, end, len);
                let dx = x - from;
                x = (m & MASK20) as u32 + dx;
                if COLLECT {
                    st.copies += 1;
                    if len < 16 {
                        st.short_copies += 1;
                        st.short_bytes += len;
                    } else {
                        st.long_bytes += len;
                    }
                }
            } else {
                // First visit to thick strip: push frame and spell from offset 0!
                let dx = x - from;
                let w = strip_end - from;
                self.stack.push(CompactFrame {
                    id: id as u32,
                    dx,
                    end: end as u32,
                    w,
                });
                if COLLECT {
                    st.literals += 1;
                    st.definitions += 1;
                    if self.stack.len() > st.max_depth {
                        st.max_depth = self.stack.len();
                    }
                }
                inner = w;
                x = (m & MASK20) as u32;
                end -= 1;
                guard_buf[end] = ((m >> 20) & 0xFF) as u8;
            }
        }

        // Handle short orbit (period d < n).
        if end > GUARD {
            let d = GUARD + n - end;
            guard_buf.copy_within(end..GUARD + n, GUARD);
            let mut filled = d;
            while filled < n {
                let step = filled.min(n - filled);
                guard_buf.copy_within(GUARD..GUARD + step, GUARD + filled);
                filled += step;
            }
        }

        if let Some(out_st) = stats.as_deref_mut() {
            st.peak_scratch_bytes = self.ends.capacity() * 4
                + self.meta.capacity() * 8
                + self.page.capacity() * 4
                + self.stack.capacity() * std::mem::size_of::<CompactFrame>();
            *out_st = st;
        }
        (GUARD, GUARD + n)
    }

    /// F2: Direct-to-post-RLE1 compact first-use inversion!
    /// Writes FINAL post-RLE1 output directly into `out[GUARD .. GUARD + final_len]` with ZERO
    /// pre-RLE1 intermediate buffer and ZERO `unrle` pass on certified overlap-free blocks.
    /// Falls back cleanly to exact `F1 + mibz2::rle::unrle` on uncertified, large (`>= 2^20`),
    /// or short-orbit blocks, preserving 100% byte and error parity (`RunUnfinished`).
    pub fn invert_direct_rle1<const SHIFT: usize, const COLLECT: bool>(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        min_memo_w: u32,
        diag_scratch: &mut DiagonalScratch,
        cert: &mut CertResult,
        out_guard_buf: &mut Vec<u8>,
        kernels: mibz2::Kernels,
        mut stats: Option<&mut InkStats>,
    ) -> Result<(usize, usize), mibz2::ErrorKind> {
        if n == 0 {
            return Ok((0, 0));
        }

        certify_counts(max_runs, counts, n, primary, diag_scratch, cert);

        // Require certified overlap-free AND `GUARD + n_out < 2^20` for 20-bit packed `start`.
        if !cert.certified || GUARD + cert.n_out >= (1 << 20) {
            return self.fallback_rle1::<SHIFT, COLLECT>(
                max_runs,
                counts,
                n,
                primary,
                min_memo_w,
                out_guard_buf,
                kernels,
                stats,
            );
        }

        let n_out = cert.n_out;
        let (prim_byte, prim_lf) = self.setup_with_sites::<SHIFT>(
            max_runs,
            counts,
            n,
            primary,
            &cert.sites,
            min_memo_w,
        );

        out_guard_buf.resize(GUARD + n_out, 0);
        let mut st = InkStats::default();
        if COLLECT {
            st.num_strips = self.ends.len() - 1;
            st.thick_strips = self.meta[1..]
                .iter()
                .filter(|&&m| (m & BIT_THICK) != 0)
                .count();
            st.direct_rle1_used = true;
        }

        let mut end = GUARD + n_out;
        let mut count_delta: isize = 0;

        if let Some((rep_byte, cnt)) = cert.primary_count {
            let c = cnt as usize;
            if c > end - GUARD {
                // Short-orbit mismatch; fall back safely.
                return self.fallback_rle1::<SHIFT, COLLECT>(
                    max_runs,
                    counts,
                    n,
                    primary,
                    min_memo_w,
                    out_guard_buf,
                    kernels,
                    stats,
                );
            }
            end -= c;
            out_guard_buf[end..end + c].fill(rep_byte);
            count_delta += c as isize - 1;
            if COLLECT {
                st.count_leaves_hit += 1;
            }
        } else {
            if end == GUARD {
                return self.fallback_rle1::<SHIFT, COLLECT>(
                    max_runs,
                    counts,
                    n,
                    primary,
                    min_memo_w,
                    out_guard_buf,
                    kernels,
                    stats,
                );
            }
            end -= 1;
            out_guard_buf[end] = prim_byte;
        }

        let mut x = prim_lf;
        let mut inner = 0u32;
        let mut short_orbit_overflow = false;

        loop {
            let mut id = self.page[(x >> SHIFT) as usize] as usize;
            if COLLECT {
                st.page_looks += 1;
            }
            while x >= self.ends[id] {
                id += 1;
                if COLLECT {
                    st.page_steps += 1;
                }
            }
            let from = self.ends[id - 1];
            let strip_end = self.ends[id];
            let width = strip_end - x;
            let m = self.meta[id];

            if inner != 0 && (inner > width || (m & (BIT_PRIMARY | BIT_COUNT)) != 0) {
                let z = self.stack.pop().unwrap();
                let len = z.end - end as u32;
                self.meta[z.id as usize] = BIT_THICK
                    | BIT_SEALED
                    | (u64::from(len) << 40)
                    | (u64::from(end as u32) << 20)
                    | u64::from(x);
                x += z.dx;
                inner = self.stack.last().map_or(0, |f| f.w);
                continue;
            }

            if (m & BIT_THICK) == 0 {
                if (m & BIT_PRIMARY) != 0 {
                    break;
                }
                if (m & BIT_COUNT) != 0 {
                    let c = ((m >> 30) & 0xFF) as usize;
                    let rep_byte = ((m >> 20) & 0xFF) as u8;
                    if c > end - GUARD {
                        short_orbit_overflow = true;
                        break;
                    }
                    end -= c;
                    out_guard_buf[end..end + c].fill(rep_byte);
                    count_delta += c as isize - 1;
                    x = (m & MASK20) as u32;
                    if COLLECT {
                        st.count_leaves_hit += 1;
                    }
                    continue;
                }
                if end == GUARD {
                    short_orbit_overflow = true;
                    break;
                }
                if COLLECT {
                    st.literals += 1;
                }
                let dx = x - from;
                x = (m & MASK20) as u32 + dx;
                end -= 1;
                out_guard_buf[end] = ((m >> 20) & 0xFF) as u8;
            } else if (m & BIT_SEALED) != 0 {
                let len = ((m >> 40) & MASK20) as usize;
                let src = ((m >> 20) & MASK20) as usize;
                if len > end - GUARD {
                    short_orbit_overflow = true;
                    break;
                }
                end -= len;
                fast_copy_back(out_guard_buf, src, end, len);
                let dx = x - from;
                x = (m & MASK20) as u32 + dx;
                if COLLECT {
                    st.copies += 1;
                    if len < 16 {
                        st.short_copies += 1;
                        st.short_bytes += len;
                    } else {
                        st.long_bytes += len;
                    }
                }
            } else {
                if end == GUARD {
                    short_orbit_overflow = true;
                    break;
                }
                let dx = x - from;
                let w = strip_end - from;
                self.stack.push(CompactFrame {
                    id: id as u32,
                    dx,
                    end: end as u32,
                    w,
                });
                if COLLECT {
                    st.literals += 1;
                    st.definitions += 1;
                    if self.stack.len() > st.max_depth {
                        st.max_depth = self.stack.len();
                    }
                }
                inner = w;
                x = (m & MASK20) as u32;
                end -= 1;
                out_guard_buf[end] = ((m >> 20) & 0xFF) as u8;
            }
        }

        // Exact single-cycle proof: `raw_emitted == (GUARD + n_out - end) - count_delta == n`.
        let final_emitted = (GUARD + n_out - end) as isize;
        let raw_emitted = final_emitted - count_delta;
        if short_orbit_overflow || end != GUARD || raw_emitted != n as isize {
            return self.fallback_rle1::<SHIFT, COLLECT>(
                max_runs,
                counts,
                n,
                primary,
                min_memo_w,
                out_guard_buf,
                kernels,
                stats,
            );
        }

        if let Some(out_st) = stats.as_deref_mut() {
            st.peak_scratch_bytes = self.ends.capacity() * 4
                + self.meta.capacity() * 8
                + self.page.capacity() * 4
                + self.stack.capacity() * std::mem::size_of::<CompactFrame>()
                + cert.sites.capacity() * std::mem::size_of::<CountSite>();
            *out_st = st;
        }
        Ok((GUARD, GUARD + n_out))
    }

    #[cold]
    fn fallback_rle1<const SHIFT: usize, const COLLECT: bool>(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        min_memo_w: u32,
        out_guard_buf: &mut Vec<u8>,
        kernels: mibz2::Kernels,
        mut stats: Option<&mut InkStats>,
    ) -> Result<(usize, usize), mibz2::ErrorKind> {
        let mut fb = std::mem::take(&mut self.fallback_buf);
        let (s, e) = self.invert_pre_rle1::<SHIFT, COLLECT>(
            max_runs,
            counts,
            n,
            primary,
            min_memo_w,
            &mut fb,
            stats.as_deref_mut(),
        );
        out_guard_buf.clear();
        let res = mibz2::rle::unrle(&fb[s..e], out_guard_buf, kernels);
        self.fallback_buf = fb;
        res?;
        if let Some(st) = stats {
            st.direct_rle1_used = false;
        }
        Ok((0, out_guard_buf.len()))
    }
}

// ============================================================================
// F3: Thresholded First-Use Thick-Excursion Acquisition (h > 0, zero endpoint.rs, zero HashMap)
// ============================================================================

#[derive(Clone, Copy)]
struct Entrance {
    x: u32,
    w: u32,
}

#[derive(Clone, Copy)]
struct ThinBand {
    v: u32,
    dst: u32,
    w: u32,
    start: u32,
    len: u32,
}

#[derive(Default)]
pub struct FirstUseIslandsH {
    ends: Vec<u32>,
    meta: Vec<u64>,
    page: Vec<u32>,
    stack: Vec<CompactFrame>,
    entrances: Vec<Vec<Entrance>>,
    /// Compact spelling pool (all unique thick excursions written in reverse order by first use).
    pool: Vec<u8>,
    bands: Vec<ThinBand>,
    /// Retained-row forward/backward permutation tables: `target[dst] = next_retained`, `word_of[dst] = (start, len)`.
    thin_rank: Vec<u32>,
    target: Vec<u32>,
    word_start: Vec<u32>,
    word_len: Vec<u32>,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct IslandsHStats {
    pub m: usize,
    pub bands: usize,
    pub pool_bytes: usize,
    pub setup_ns: u64,
    pub acq_ns: u64,
    pub table_ns: u64,
    pub emit_ns: u64,
}

impl FirstUseIslandsH {
    pub fn new() -> Self {
        Self {
            entrances: (0..256).map(|_| Vec::new()).collect(),
            ..Self::default()
        }
    }

    /// Acquire bands & thick spellings by first-use memoization at width threshold `h` (zero `endpoint.rs`,
    /// zero `HashMap`), then emit the pre-RLE1 block into `out[0..n]`.
    pub fn invert_pre_rle1<const SHIFT: usize>(
        &mut self,
        max_runs: &[u32],
        counts: &[u32; 256],
        n: usize,
        primary: u32,
        h: u32,
        out: &mut Vec<u8>,
        mut stats: Option<&mut IslandsHStats>,
    ) {
        use std::time::Instant;
        out.resize(n, 0);
        if n == 0 {
            return;
        }
        let t0 = Instant::now();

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

        // Count retained rows per byte so we know `thin_rank` in F-order.
        let mut avail = [0u32; 256];
        let mut i = 0u32;
        for &r in max_runs {
            let a = (r & 0xFF) as usize;
            let w = r >> 8;
            avail[a] += if w <= h {
                w
            } else if primary >= i && primary - i < w {
                1
            } else {
                0
            };
            i += w;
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

        let mut add = |a: usize, start_i: u32, w: u32, keep: bool| {
            if w == 0 {
                return;
            }
            let x = &mut pos[a];
            if keep {
                if primary >= start_i && primary - start_i < w {
                    mark = m + (primary - start_i);
                }
                // Merge consecutive retained strips into one `BIT_PRIMARY` (retained) range!
                if self.ends.len() > 1 && (self.meta[self.meta.len() - 1] & BIT_PRIMARY) != 0 {
                    *self.ends.last_mut().unwrap() = start_i + w;
                } else {
                    self.ends.push(start_i + w);
                    self.meta.push(BIT_PRIMARY | u64::from(m));
                }
                let ent = &mut self.entrances[a];
                if let Some(last) = ent.last_mut() {
                    if last.x + last.w == *x {
                        last.w += w;
                    } else {
                        ent.push(Entrance { x: *x, w });
                    }
                } else {
                    ent.push(Entrance { x: *x, w });
                }
                let r0 = ranks[a] as usize;
                for k in 0..w as usize {
                    self.thin_rank[r0 + k] = m + k as u32;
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

        i = 0;
        for &r in max_runs {
            let a = (r & 0xFF) as usize;
            let w = r >> 8;
            if w > h && primary >= i && primary - i < w {
                add(a, i, primary - i, false);
                add(a, primary, 1, true);
                add(a, primary + 1, (i + w) - (primary + 1), false);
            } else {
                add(a, i, w, w <= h);
            }
            i += w;
        }
        debug_assert_eq!(m, m_total);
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

        // Pool sized to GUARD + n (worst case, usually much smaller; written right-to-left).
        self.pool.resize(GUARD + n, 0);
        let mut end = GUARD + n;

        let t1 = Instant::now();

        // Acquire all bands by first-use memoization (no HashMap, no endpoint.rs!).
        let mut v = 0u32;
        for a in 0..256 {
            for ent_idx in 0..self.entrances[a].len() {
                let ent = self.entrances[a][ent_idx];
                let stop = ent.x + ent.w;
                let mut x_cur = ent.x;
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
                                break ThinBand {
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
                                self.stack.push(CompactFrame {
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

        let t2 = Instant::now();

        // Populate direct retained-row forward table.
        self.target.resize(m as usize, 0);
        self.word_start.resize(m as usize, 0);
        self.word_len.resize(m as usize, 0);
        for b in &self.bands {
            let dst0 = b.dst as usize;
            let v0 = b.v as usize;
            let w = b.w as usize;
            for k in 0..w {
                self.target[dst0 + k] = self.thin_rank[v0 + k];
                self.word_start[dst0 + k] = b.start;
                self.word_len[dst0 + k] = b.len;
            }
        }

        let t3 = Instant::now();

        // Emit forward from `mark` into `out[0..n]`.
        let mut y = mark as usize;
        let mut pos_out = 0usize;
        while pos_out < n {
            let s = self.word_start[y] as usize;
            let l = (self.word_len[y] as usize).min(n - pos_out);
            out[pos_out..pos_out + l].copy_from_slice(&self.pool[s..s + l]);
            pos_out += l;
            y = self.target[y] as usize;
        }

        let t4 = Instant::now();
        if let Some(st) = stats.as_deref_mut() {
            st.m = m as usize;
            st.bands = self.bands.len();
            st.pool_bytes = (GUARD + n) - end;
            st.setup_ns = (t1 - t0).as_nanos() as u64;
            st.acq_ns = (t2 - t1).as_nanos() as u64;
            st.table_ns = (t3 - t2).as_nanos() as u64;
            st.emit_ns = (t4 - t3).as_nanos() as u64;
        }
    }
}
