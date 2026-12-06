#![forbid(unsafe_code)]
//! Direct maximal-run LF table builder + 32-lane 128-segment pseudo-random-start backward walk
//! with per-lane L1d `[u8; 64]` staging buffers (`#![forbid(unsafe_code)]`).
//!
//! Fixes Attempt 2's BWT clustering straggler (evenly spaced starts caused 1 lane to walk 70%
//! of `text`/`pattern` serially) and eliminates per-byte `Vec::push` overhead via 64 B lane staging.

const LANES: usize = 32;
const SEGS: usize = 128;
const STAGE: usize = 64;
const MARK: u32 = 1u32 << 31;
const MIN_SEG: usize = 65_536;

#[derive(Default)]
pub struct FastSeg {
    lf: Vec<u32>,
    bufs: Vec<Vec<u8>>,
}

impl FastSeg {
    /// Fill `self.lf` directly from packed `(c << 24) | width` maximal runs and invert into `out`.
    pub fn invert_from_maxruns(
        &mut self,
        maximal: &[u32],
        counts: &[u32; 256],
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        out.clear();
        if n == 0 {
            return;
        }
        let mut base = [0u32; 256];
        let mut cum = 0u32;
        for b in 0..256 {
            base[b] = cum;
            cum += counts[b];
        }
        debug_assert_eq!(cum as usize, n);

        if self.lf.len() < n {
            self.lf.resize(n, 0);
        }
        let lf = &mut self.lf[..n];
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
        debug_assert_eq!(pos, n);

        walk_lf_back(lf, orig_ptr, &mut self.bufs, out);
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

fn walk_lf_back(lf: &mut [u32], orig_ptr: u32, bufs: &mut Vec<Vec<u8>>, out: &mut Vec<u8>) {
    let n = lf.len();
    out.clear();
    if n == 0 {
        return;
    }
    if n < MIN_SEG {
        out.resize(n, 0);
        let mut p = orig_ptr as usize;
        let mut m = n;
        for k in 0..n {
            let e = lf[p];
            out[n - 1 - k] = (e & 0xff) as u8;
            p = (e >> 8) as usize;
            if p == orig_ptr as usize {
                m = k + 1;
                break;
            }
        }
        repeat_cycle_front(out, m);
        return;
    }

    if bufs.len() < SEGS {
        bufs.resize_with(SEGS, Vec::new);
    }

    let mut starts = [0usize; SEGS];
    starts[0] = orig_ptr as usize;

    // 512-entry power-of-2 open-addressed map: `row -> seg_id`.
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
    // Pseudo-random starts (xorshift64) match uniform text positions and avoid BWT clustering!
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

    // Fast path: all `LANES` (32) active in lockstep with L1d `[u8; 64]` staging.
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
                    // Mark lane as retiring and drop to drain loop after this sweep.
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
            // Compact active lanes into `0..n_live`.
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

    // Drain remaining `< LANES` active segments.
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
    for &seg in chain[..chain_len].iter().rev() {
        bufs[seg].reverse();
        out.extend_from_slice(&bufs[seg]);
    }
    if cycle_bytes != n {
        let period = out.len().min(n);
        out.truncate(period);
        if period > 0 {
            while out.len() < n {
                let take = out.len().min(n - out.len());
                out.extend_from_within(..take);
            }
        }
    }
}
