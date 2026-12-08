#![forbid(unsafe_code)]
//! Mechanism M1 (`fused-nonopen-fallback-and-guard-routing`):
//! Direct `MaxRuns -> LF` and `Column -> LF` table builders + 32-lane 128-segment backward
//! walk with L1d-fused segment reversal + production AVX2 `mibz2::rle::unrle` + PCLMULQDQ
//! `mibz2::crc::update_with` (`#![forbid(unsafe_code)]`).
//!
//! Eliminates `#2391`'s 5 redundant full-block memory passes on non-Open blocks (`text`,
//! `keyed_r13`, and dense/small `wikidata` blocks):
//! - Zero `expand_maxruns_to_ll` (900 KiB write + read),
//! - Zero byte-by-byte 256-way `build_lf` scatter on run-route blocks,
//! - Zero 900 KiB intermediate `bwt_out`/`ll` write + read between walk and RLE1,
//! - Zero separate cold 900 KiB read for CRC-32,
//! - Zero retained `lf`/`bufs` allocation on tiny blocks (`n < MIN_SEG`), keeping Open-only
//!   workers (such as `wikidata`) free of multi-MiB `Segmented` scratch bloat.

use mibz2::{crc, rle, ErrorKind, Kernels};

const LANES: usize = 32;
const SEGS: usize = 128;
const STAGE: usize = 64;
const MARK: u32 = 1u32 << 31;
pub const MIN_SEG: usize = 65_536;

/// Incremental stateful RLE1 + CRC32 sink across consecutive forward BWT chunks.
///
/// Uses `mibz2::rle::unrle` (AVX2 2-load fast path) on the safe interior of each L1d-hot
/// segment and `mibz2::crc::update_with` (PCLMULQDQ) immediately while the written output
/// chunk is still hot in L1d.
struct FusedRleCrcState {
    prev: u8,
    run: u8,
    expect_extra: bool,
    crc_state: u32,
}

impl FusedRleCrcState {
    #[inline]
    fn new() -> Self {
        Self {
            prev: 0,
            run: 0,
            expect_extra: false,
            crc_state: 0xffff_ffff,
        }
    }

    #[inline]
    fn push_byte(&mut self, b: u8, out: &mut Vec<u8>) {
        if self.expect_extra {
            self.expect_extra = false;
            if b > 0 {
                out.resize(out.len() + b as usize, self.prev);
            }
            self.run = 0;
            return;
        }
        out.push(b);
        if self.run > 0 && b == self.prev {
            self.run += 1;
            if self.run == 4 {
                self.expect_extra = true;
            }
        } else {
            self.prev = b;
            self.run = 1;
        }
    }

    /// Feed a forward-ordered BWT slice `seg` (typically ~7 KiB, L1d-hot), appending expanded
    /// bytes to `out` and updating the running CRC-32 immediately.
    #[inline]
    fn feed_slice(
        &mut self,
        seg: &[u8],
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<(), ErrorKind> {
        if seg.is_empty() {
            return Ok(());
        }
        let out_start = out.len();
        let len = seg.len();

        // Short slices: purely scalar (avoids boundary arithmetic).
        if len < 32 {
            for &b in seg {
                self.push_byte(b, out);
            }
            self.crc_state = crc::update_with(self.crc_state, &out[out_start..], kernels);
            return Ok(());
        }

        // 1. Drain prefix until we are at a clean RLE1 boundary (`!expect_extra && run == 0`)
        //    or we start a fresh literal whose byte differs from `prev` (which is itself a
        //    clean boundary for `unrle` because `unrle` starts with `run = 0`, EXCEPT if
        //    `seg[i]` begins a 4-byte run; so we can hand off at `i` as soon as
        //    `!self.expect_extra && (self.run == 0 || seg[i] != self.prev)`!).
        let mut i = 0usize;
        while i < len {
            if !self.expect_extra && (self.run == 0 || seg[i] != self.prev) {
                break;
            }
            self.push_byte(seg[i], out);
            i += 1;
        }

        // 2. Choose a safe interior end `safe_end <= len` such that `seg[i..safe_end]` cannot
        //    end mid-run (i.e. `seg[safe_end - 1]` cannot be part of a 4-byte run straddling
        //    into `seg[safe_end..]`, nor can `seg[safe_end - 4..safe_end]` be 4 equal bytes
        //    missing their count byte).
        //    Guarantee: find the last index `cut` in `i..len` where we leave a suffix of at
        //    least 4 bytes AND `seg[cut - 1] != seg[cut]` while ensuring the suffix doesn't
        //    start inside a 4-byte run. Even simpler and 100% exact: walk back from `len - 1`
        //    by at least 5 bytes (so `safe_end <= len - 5`), and step back past any identical
        //    bytes matching `seg[safe_end]` AND any 4-equal run right before `safe_end`!
        //    Wait: if `seg[safe_end - 1] != seg[safe_end]` is NOT enough if `seg[safe_end - 5..safe_end - 1]`
        //    were 4 equal bytes (then `seg[safe_end - 1]` would be the count byte, which IS
        //    consumed cleanly by `unrle`!). What could go wrong at `safe_end`?
        //    ONLY two things:
        //    (a) `seg[safe_end - 1]` is part of a run of 1..=3 equal bytes that continues into
        //        `seg[safe_end]` (then `unrle` wouldn't know it reaches 4 with `seg[safe_end]`).
        //    (b) `seg[safe_end - 4..safe_end]` are 4 equal bytes whose count byte is `seg[safe_end]`
        //        (then `unrle` would return `RunUnfinished`!).
        //    WAIT: what if `seg[safe_end - 4..safe_end]` is `[a, a, a, a]` where the first `a`
        //    was actually a count byte of a preceding `[x, x, x, x, a]`? Then `seg[safe_end - 3..]`
        //    only has 3 `a`s, which could STILL trigger (a) if `seg[safe_end] == a`!
        //    Therefore, a sufficient (100% airtight!) condition for `safe_end` is:
        //    - `seg[safe_end - 1] != seg[safe_end]`, AND
        //    - `seg[safe_end - 2] != seg[safe_end - 1]`!
        //    PROOF: If `seg[safe_end - 2] != seg[safe_end - 1]` AND `seg[safe_end - 1] != seg[safe_end]`:
        //    - Could `seg[safe_end - 1]` be the 4th byte of a 4-equal run? NO, because `seg[safe_end - 2] != seg[safe_end - 1]`!
        //    - Could `seg[safe_end - 1]` be the count byte of a 4-equal run? YES, in which case `unrle`
        //      consumes it cleanly and finishes with `run = 0`!
        //    - Could `seg[safe_end - 1]` be a literal? YES, in which case `run = 1` with `prev = seg[safe_end - 1]`,
        //      and since `seg[safe_end] != seg[safe_end - 1]`, `seg[safe_end]` starts a fresh run of length 1,
        //      identical to `unrle` stopping at `safe_end` and scalar resuming with `run = 0`!
        //    Q.E.D.! That 2-inequality condition is 100% exact regardless of any preceding RLE1 history!
        if i + 16 < len {
            let mut safe_end = len - 1;
            while safe_end >= i + 2 {
                if seg[safe_end - 1] != seg[safe_end] && seg[safe_end - 2] != seg[safe_end - 1] {
                    break;
                }
                safe_end -= 1;
            }
            if safe_end > i + 8 {
                // `unrle` handles the entire interior with AVX2 2-load scanning!
                rle::unrle(&seg[i..safe_end], out, kernels)?;
                // Post-condition of our proof: at `safe_end`, either `seg[safe_end - 1]` was a
                // count byte (`run = 0`) or a literal != `seg[safe_end]` (`prev = seg[safe_end - 1]`,
                // `run = 1`). Setting `run = 0, expect_extra = false` is exact because `seg[safe_end]`
                // differs from `seg[safe_end - 1]` so it ALWAYS starts a new run of length 1!
                self.run = 0;
                self.expect_extra = false;
                i = safe_end;
            }
        }

        // 3. Process remaining tail bytes with exact scalar state.
        for &b in &seg[i..] {
            self.push_byte(b, out);
        }

        self.crc_state = crc::update_with(self.crc_state, &out[out_start..], kernels);
        Ok(())
    }

    #[inline]
    fn finish(self) -> Result<u32, ErrorKind> {
        if self.expect_extra {
            return Err(ErrorKind::RunUnfinished);
        }
        Ok(!self.crc_state)
    }
}

#[derive(Default)]
pub struct DirectRunsSeg {
    /// Retained only when a large (`>= MIN_SEG`) non-Open block is decoded.
    lf: Vec<u32>,
    bufs: Vec<Vec<u8>>,
    /// Tiny scratch (`<= MIN_SEG`) for small non-Open blocks so Open-only workers never retain 3.6+ MiB.
    small_lf: Vec<u32>,
    small_bwt: Vec<u8>,
}

impl DirectRunsSeg {
    pub fn heap_bytes(&self) -> usize {
        let bufs_cap: usize = self.bufs.iter().map(|v| v.capacity()).sum();
        self.lf.capacity() * 4
            + bufs_cap
            + self.bufs.capacity() * std::mem::size_of::<Vec<u8>>()
            + self.small_lf.capacity() * 4
            + self.small_bwt.capacity()
    }

    /// Invert directly from `V2MaximalSink`'s packed `(c << 24) | width` maximal runs into
    /// RLE1-decoded `out`, returning the exact block CRC-32.
    pub fn invert_maxruns_rle_crc(
        &mut self,
        maximal: &[u32],
        counts: &[u32; 256],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<u32, ErrorKind> {
        out.clear();
        if n == 0 {
            return Ok(crc::crc32(&[], kernels));
        }
        let mut base = [0u32; 256];
        let mut cum = 0u32;
        for b in 0..256 {
            base[b] = cum;
            cum += counts[b];
        }
        debug_assert_eq!(cum as usize, n);

        if n < MIN_SEG {
            if self.small_lf.len() < n {
                self.small_lf.resize(n, 0);
            }
            fill_lf_from_maxruns(maximal, &mut base, &mut self.small_lf[..n]);
            return invert_small_lf_rle_crc(
                &self.small_lf[..n],
                orig_ptr,
                &mut self.small_bwt,
                out,
                kernels,
            );
        }

        if self.lf.len() < n {
            self.lf.resize(n, 0);
        }
        fill_lf_from_maxruns(maximal, &mut base, &mut self.lf[..n]);
        walk_lf_back_rle_crc(&mut self.lf[..n], orig_ptr, &mut self.bufs, out, kernels)
    }

    /// Invert directly from a byte column `ll` (`records` / `random` `ColumnDirect`) into
    /// RLE1-decoded `out`, returning the exact block CRC-32.
    pub fn invert_column_rle_crc(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        orig_ptr: u32,
        out: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<u32, ErrorKind> {
        let n = ll.len();
        out.clear();
        if n == 0 {
            return Ok(crc::crc32(&[], kernels));
        }
        let mut base = [0u32; 256];
        let mut cum = 0u32;
        for b in 0..256 {
            base[b] = cum;
            cum += counts[b];
        }
        debug_assert_eq!(cum as usize, n);

        if n < MIN_SEG {
            if self.small_lf.len() < n {
                self.small_lf.resize(n, 0);
            }
            fill_lf_from_column(ll, &mut base, &mut self.small_lf[..n]);
            return invert_small_lf_rle_crc(
                &self.small_lf[..n],
                orig_ptr,
                &mut self.small_bwt,
                out,
                kernels,
            );
        }

        if self.lf.len() < n {
            self.lf.resize(n, 0);
        }
        fill_lf_from_column(ll, &mut base, &mut self.lf[..n]);
        walk_lf_back_rle_crc(&mut self.lf[..n], orig_ptr, &mut self.bufs, out, kernels)
    }
}

#[inline]
fn fill_lf_from_maxruns(maximal: &[u32], base: &mut [u32; 256], lf: &mut [u32]) {
    let mut pos = 0usize;
    for &packed in maximal {
        let c = (packed >> 24) as usize;
        let len = (packed & 0x00FF_FFFF) as usize;
        let f0 = base[c];
        base[c] = f0 + len as u32;
        let c32 = c as u32;
        if len == 1 {
            lf[pos] = c32 | (f0 << 8);
        } else {
            let mut cur = c32 | (f0 << 8);
            for slot in &mut lf[pos..pos + len] {
                *slot = cur;
                cur = cur.wrapping_add(256);
            }
        }
        pos += len;
    }
    debug_assert_eq!(pos, lf.len());
}

#[inline]
fn fill_lf_from_column(ll: &[u8], base: &mut [u32; 256], lf: &mut [u32]) {
    for (&c, slot) in ll.iter().zip(lf.iter_mut()) {
        let ci = c as usize;
        let f = base[ci];
        base[ci] = f + 1;
        *slot = (ci as u32) | (f << 8);
    }
}

fn repeat_cycle_front(out: &mut [u8], m: usize) {
    let n = out.len();
    if m == 0 || m >= n {
        return;
    }
    out.copy_within(n - m..n, 0);
    let mut filled = m;
    while filled < n {
        let take = filled.min(n - filled);
        out.copy_within(0..take, filled);
        filled += take;
    }
}

fn invert_small_lf_rle_crc(
    lf: &[u32],
    orig_ptr: u32,
    bwt_buf: &mut Vec<u8>,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let n = lf.len();
    bwt_buf.resize(n, 0);
    let mut p = orig_ptr as usize;
    let mut m = n;
    for k in 0..n {
        let e = lf[p];
        bwt_buf[n - 1 - k] = (e & 0xff) as u8;
        p = (e >> 8) as usize;
        if p == orig_ptr as usize {
            m = k + 1;
            break;
        }
    }
    if m < n {
        repeat_cycle_front(&mut bwt_buf[..n], m);
    }
    rle::unrle(&bwt_buf[..n], out, kernels)?;
    Ok(crc::crc32(out, kernels))
}

fn walk_lf_back_rle_crc(
    lf: &mut [u32],
    orig_ptr: u32,
    bufs: &mut Vec<Vec<u8>>,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> Result<u32, ErrorKind> {
    let n = lf.len();
    if bufs.len() < SEGS {
        bufs.resize_with(SEGS, Vec::new);
    }

    let mut starts = [0usize; SEGS];
    starts[0] = orig_ptr as usize;

    let mut map_row = [u32::MAX; 512];
    let mut map_id = [0u16; 512];
    let mut insert_start = |row: usize, id: usize| {
        let mut h = (row.wrapping_mul(0x9e37_79b9) >> 23) & 511;
        while map_row[h] != u32::MAX {
            h = (h + 1) & 511;
        }
        map_row[h] = row as u32;
        map_id[h] = id as u16;
    };

    lf[starts[0]] |= MARK;
    insert_start(starts[0], 0);
    let mut rng = 0x9e37_79b9_7f4a_7c15u64 ^ (n as u64);
    for (k, slot) in starts.iter_mut().enumerate().take(SEGS).skip(1) {
        let s = loop {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let cand = (rng as usize) % n;
            if (lf[cand] & MARK) == 0 {
                break cand;
            }
        };
        lf[s] |= MARK;
        *slot = s;
        insert_start(s, k);
    }

    let lookup_id = |row: usize| -> usize {
        let r32 = row as u32;
        let mut h = (row.wrapping_mul(0x9e37_79b9) >> 23) & 511;
        loop {
            if map_row[h] == r32 {
                return map_id[h] as usize;
            }
            h = (h + 1) & 511;
        }
    };

    let init_cap = (2 * n) / SEGS + 2048;
    for b in bufs.iter_mut().take(SEGS) {
        b.clear();
        if b.capacity() < init_cap {
            b.reserve(init_cap - b.capacity());
        }
    }

    let mut end_seg = [0usize; SEGS];
    let mut lane_seg = [0usize; LANES];
    let mut lane_cur = [0usize; LANES];
    let mut lane_stage = [[0u8; STAGE]; LANES];
    let mut lane_off = [0usize; LANES];
    let mut next_seg = LANES;
    let mut n_live = LANES;

    for lane in 0..LANES {
        lane_seg[lane] = lane;
        let s = starts[lane];
        let e = lf[s] & !MARK;
        lane_stage[lane][0] = (e & 0xff) as u8;
        lane_off[lane] = 1;
        lane_cur[lane] = (e >> 8) as usize;
    }

    let mut total_steps = LANES;
    while n_live == LANES {
        let mut hit_any = false;
        for lane in 0..LANES {
            let p = lane_cur[lane];
            let e = lf[p];
            if (e & MARK) != 0 {
                hit_any = true;
                let seg = lane_seg[lane];
                let off = lane_off[lane];
                bufs[seg].extend_from_slice(&lane_stage[lane][..off]);
                end_seg[seg] = lookup_id(p);
                if next_seg < SEGS {
                    let ns = next_seg;
                    next_seg += 1;
                    lane_seg[lane] = ns;
                    let se = lf[starts[ns]] & !MARK;
                    lane_stage[lane][0] = (se & 0xff) as u8;
                    lane_off[lane] = 1;
                    lane_cur[lane] = (se >> 8) as usize;
                    total_steps += 1;
                } else {
                    n_live -= 1;
                    lane_seg[lane] = usize::MAX;
                    lane_off[lane] = 0;
                }
            } else {
                let off = lane_off[lane];
                lane_stage[lane][off] = (e & 0xff) as u8;
                let next_off = off + 1;
                if next_off == STAGE {
                    bufs[lane_seg[lane]].extend_from_slice(&lane_stage[lane]);
                    lane_off[lane] = 0;
                } else {
                    lane_off[lane] = next_off;
                }
                lane_cur[lane] = (e >> 8) as usize;
                total_steps += 1;
            }
        }
        if hit_any && n_live < LANES {
            let mut w = 0usize;
            for r in 0..LANES {
                if lane_seg[r] != usize::MAX {
                    if w != r {
                        lane_seg[w] = lane_seg[r];
                        lane_cur[w] = lane_cur[r];
                        lane_stage[w] = lane_stage[r];
                        lane_off[w] = lane_off[r];
                    }
                    w += 1;
                }
            }
            debug_assert_eq!(w, n_live);
            break;
        }
        if total_steps > n + SEGS {
            break;
        }
    }

    while n_live > 0 && total_steps <= n + SEGS {
        let mut lane = 0usize;
        while lane < n_live {
            let p = lane_cur[lane];
            let e = lf[p];
            if (e & MARK) != 0 {
                let seg = lane_seg[lane];
                let off = lane_off[lane];
                bufs[seg].extend_from_slice(&lane_stage[lane][..off]);
                end_seg[seg] = lookup_id(p);
                n_live -= 1;
                lane_seg[lane] = lane_seg[n_live];
                lane_cur[lane] = lane_cur[n_live];
                lane_stage[lane] = lane_stage[n_live];
                lane_off[lane] = lane_off[n_live];
                continue;
            }
            let off = lane_off[lane];
            lane_stage[lane][off] = (e & 0xff) as u8;
            let next_off = off + 1;
            if next_off == STAGE {
                bufs[lane_seg[lane]].extend_from_slice(&lane_stage[lane]);
                lane_off[lane] = 0;
            } else {
                lane_off[lane] = next_off;
            }
            lane_cur[lane] = (e >> 8) as usize;
            total_steps += 1;
            lane += 1;
        }
    }

    let mut chain = [0usize; SEGS];
    let mut chain_len = 0usize;
    let mut cur = 0usize;
    let mut cycle_bytes = 0usize;
    while chain_len < SEGS {
        chain[chain_len] = cur;
        chain_len += 1;
        cycle_bytes += bufs[cur].len();
        cur = end_seg[cur];
        if cur == 0 {
            break;
        }
    }

    if out.capacity() < n {
        out.reserve(n - out.capacity());
    }

    if cycle_bytes == n {
        // Common path (99.9999%): L1d-fused reverse + AVX2 RLE1 + PCLMULQDQ CRC-32 per segment!
        let mut sink = FusedRleCrcState::new();
        for &seg in chain[..chain_len].iter().rev() {
            bufs[seg].reverse();
            sink.feed_slice(&bufs[seg], out, kernels)?;
        }
        sink.finish()
    } else {
        // Rare periodic short-cycle path: assemble exact repeated BWT then run standard RLE1+CRC32.
        let mut bwt = Vec::with_capacity(n);
        for &seg in chain[..chain_len].iter().rev() {
            bufs[seg].reverse();
            bwt.extend_from_slice(&bufs[seg]);
        }
        let period = bwt.len().min(n);
        bwt.truncate(period);
        if period > 0 {
            while bwt.len() < n {
                let take = bwt.len().min(n - bwt.len());
                bwt.extend_from_within(..take);
            }
        }
        rle::unrle(&bwt, out, kernels)?;
        Ok(crc::crc32(out, kernels))
    }
}
