#![forbid(unsafe_code)]

use crate::{
    crc_combine, AcquireOutcome, AcquireStats, COUNT, LANES, LINK_MASK, MIN_SEGMENTED, SEGMENTS,
    START, TILE, WalkScratch, WalkTaggedOutcome,
};
use mibz2::{crc, Kernels};

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Default)]
struct LfCandidate {
    /// `r2 = row(p+2)`: `F[r2] = c`, `L[r2] = c`, `L[LF[r2]] = c`, `L[LF^2[r2]] = c`.
    r2: u32,
    /// True iff `r2 == LF[orig_ptr]` (`text[n-4..n] == c^4` with no count byte following).
    is_terminal: bool,
    /// Index in `items` of the nearest following physical quartet within 1..=4 encoded steps.
    next: u32,
    distance: u32,
    incoming: bool,
}

#[derive(Default)]
pub struct LfAcquireScratch {
    diag: Vec<u32>,
    items: Vec<LfCandidate>,
    pub count_rows: Vec<u32>,
}

/// SWAR zero-byte detector: returns non-zero iff any byte of `x` is 0.
#[inline(always)]
fn has_zero_byte(x: u64) -> u64 {
    x.wrapping_sub(0x0101_0101_0101_0101) & !x & 0x8080_8080_8080_8080
}

fn random_rows(n: usize, count: usize, out: &mut Vec<u32>) {
    out.clear();
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let n64 = n as u64;
    for _ in 0..count {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        out.push(((state >> 32) % n64) as u32);
    }
}

/// Safe sequential LF TVector builder (`lf[i] = (ll[i] as u32) | (LF[i] << 8)`).
/// Matched safe control for `Stock-Seg-LF-Safe`.
pub fn build_lf_safe(
    ll: &[u8],
    counts: &[u32; 256],
    lf: &mut Vec<u32>,
    first: &mut [u32; 257],
) -> bool {
    let n = ll.len();
    if n >= (1 << 22) {
        return false;
    }
    let mut cum = 0u32;
    first[0] = 0;
    for b in 0..256 {
        cum = cum.saturating_add(counts[b]);
        first[b + 1] = cum;
    }
    if cum as usize != n {
        return false;
    }
    lf.clear();
    lf.resize(n, 0);
    let mut ftab = [0u32; 256];
    ftab.copy_from_slice(&first[..256]);
    let lim = &first[1..257];

    let mut i = 0usize;
    while i + 8 <= n {
        let w = u64::from_ne_bytes(ll[i..i + 8].try_into().unwrap());
        if w == w.rotate_left(8) {
            let c = (w & 0xFF) as usize;
            let s = ftab[c];
            ftab[c] = s.wrapping_add(8);
            let base = (c as u32) | (s << 8);
            let dst = &mut lf[i..i + 8];
            dst[0] = base;
            dst[1] = base.wrapping_add(1 << 8);
            dst[2] = base.wrapping_add(2 << 8);
            dst[3] = base.wrapping_add(3 << 8);
            dst[4] = base.wrapping_add(4 << 8);
            dst[5] = base.wrapping_add(5 << 8);
            dst[6] = base.wrapping_add(6 << 8);
            dst[7] = base.wrapping_add(7 << 8);
            i += 8;
        } else {
            let src = &ll[i..i + 8];
            let dst = &mut lf[i..i + 8];
            for k in 0..8 {
                let c = src[k] as usize;
                let s = ftab[c];
                ftab[c] = s.wrapping_add(1);
                dst[k] = (c as u32) | (s << 8);
            }
            i += 8;
        }
    }
    while i < n {
        let c = ll[i] as usize;
        let s = ftab[c];
        ftab[c] = s.wrapping_add(1);
        lf[i] = (c as u32) | (s << 8);
        i += 1;
    }
    ftab == lim[..256]
}

/// Combined sequential `LF` table build + zero-`Psi` diagonal-interval sparse RLE1 count
/// acquisition (`acquire_counts_lf`).
///
/// Builds `lf[i] = L[i] | (LF[i] << 8)` sequentially per `F`-bucket `fc ∈ 0..256`.
/// For buckets with `counts[fc] >= 4`, collects the per-symbol diagonal `D_c = { i ∈ F_c : L[i] == fc }`
/// into a single reused L2-hot `Vec<u32>` during the same sequential pass.
/// Immediately at the end of bucket `fc`, uses 4 binary searches on `D_c` + O(1) `Psi(y) = D_c[y - lo2]`
/// inversion to extract every exact cyclic quartet `r2 = row(p+2)` with zero `Psi` table and zero
/// random `lf` probes on non-quartets.
#[allow(clippy::result_unit_err)]
pub fn build_lf_and_acquire_counts(
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: u32,
    lf: &mut Vec<u32>,
    first: &mut [u32; 257],
    scratch: &mut LfAcquireScratch,
) -> Result<AcquireOutcome, ()> {
    let n = ll.len();
    if n >= (1 << 22) {
        return Err(());
    }
    let mut cum = 0u32;
    first[0] = 0;
    for b in 0..256 {
        cum = cum.saturating_add(counts[b]);
        first[b + 1] = cum;
    }
    if cum as usize != n {
        return Err(());
    }
    lf.clear();
    lf.resize(n, 0);
    scratch.items.clear();
    scratch.count_rows.clear();

    let mut ftab = [0u32; 256];
    ftab.copy_from_slice(&first[..256]);
    let lim = &first[1..257];
    let mut stats = AcquireStats {
        n_post: n,
        ..AcquireStats::default()
    };

    for fc in 0..256usize {
        let lo = first[fc] as usize;
        let hi = first[fc + 1] as usize;
        if lo == hi {
            continue;
        }
        if hi - lo < 4 || n < 4 {
            // Cannot form a quartet `fc^4`: pure sequential LF build, zero diagonal check.
            let mut i = lo;
            while i < hi {
                let c = ll[i] as usize;
                let s = ftab[c];
                ftab[c] = s.wrapping_add(1);
                lf[i] = (c as u32) | (s << 8);
                i += 1;
            }
            continue;
        }

        scratch.diag.clear();
        let fc_u8 = fc as u8;
        let fc_splat = u64::from_ne_bytes([fc_u8; 8]);
        let mut i = lo;
        while i + 8 <= hi {
            let w = u64::from_ne_bytes(ll[i..i + 8].try_into().unwrap());
            if w == w.rotate_left(8) {
                let c = (w & 0xFF) as usize;
                let s = ftab[c];
                ftab[c] = s.wrapping_add(8);
                let base = (c as u32) | (s << 8);
                let dst = &mut lf[i..i + 8];
                dst[0] = base;
                dst[1] = base.wrapping_add(1 << 8);
                dst[2] = base.wrapping_add(2 << 8);
                dst[3] = base.wrapping_add(3 << 8);
                dst[4] = base.wrapping_add(4 << 8);
                dst[5] = base.wrapping_add(5 << 8);
                dst[6] = base.wrapping_add(6 << 8);
                dst[7] = base.wrapping_add(7 << 8);
                if c == fc {
                    let b = i as u32;
                    scratch.diag.extend_from_slice(&[
                        b,
                        b + 1,
                        b + 2,
                        b + 3,
                        b + 4,
                        b + 5,
                        b + 6,
                        b + 7,
                    ]);
                }
                i += 8;
            } else {
                let src = &ll[i..i + 8];
                let dst = &mut lf[i..i + 8];
                for k in 0..8 {
                    let c = src[k] as usize;
                    let s = ftab[c];
                    ftab[c] = s.wrapping_add(1);
                    dst[k] = (c as u32) | (s << 8);
                }
                if has_zero_byte(w ^ fc_splat) != 0 {
                    for (k, &b) in src.iter().enumerate() {
                        if b == fc_u8 {
                            scratch.diag.push((i + k) as u32);
                        }
                    }
                }
                i += 8;
            }
        }
        while i < hi {
            let c = ll[i] as usize;
            let s = ftab[c];
            ftab[c] = s.wrapping_add(1);
            lf[i] = (c as u32) | (s << 8);
            if c == fc {
                scratch.diag.push(i as u32);
            }
            i += 1;
        }

        // Diagonal-interval quartet discovery for symbol `fc` while `scratch.diag` is L1/L2-hot.
        if scratch.diag.len() >= 3 {
            let d = &scratch.diag;
            let lo2 = lf[d[0] as usize] >> 8;
            let hi2 = lo2 + d.len() as u32;
            let a2 = d.partition_point(|&x| x < lo2);
            let b2 = a2 + d[a2..].partition_point(|&x| x < hi2);
            stats.rank_queries += 2;
            if b2 > a2 {
                let lo3 = lf[d[a2] as usize] >> 8;
                let hi3 = lo3 + (b2 - a2) as u32;
                let a3 = a2 + d[a2..b2].partition_point(|&x| x < lo3);
                let b3 = a3 + d[a3..b2].partition_point(|&x| x < hi3);
                stats.rank_queries += 2;
                if b3 > a3 {
                    stats.cyclic += (b3 - a3) as u64;
                    for &r0 in &d[a3..b3] {
                        let r1 = d[(r0 - lo2) as usize];
                        let r2 = d[(r1 - lo2) as usize];
                        if r2 == orig_ptr || r1 == orig_ptr || r0 == orig_ptr {
                            continue;
                        }
                        scratch.items.push(LfCandidate {
                            r2,
                            is_terminal: false,
                            next: NONE,
                            distance: 0,
                            incoming: false,
                        });
                    }
                }
            }
        }
    }

    if ftab != lim[..256] {
        return Err(());
    }
    if n < 4 || scratch.items.is_empty() {
        return Ok(AcquireOutcome::Ok(stats));
    }

    let lf_orig = lf[orig_ptr as usize] >> 8;
    let items = &mut scratch.items;
    stats.physical = items.len() as u64;
    for it in items.iter_mut() {
        it.is_terminal = it.r2 == lf_orig;
    }
    items.sort_unstable_by_key(|c| c.r2);

    // Link each quartet `items[i]` backward along LF (1..=4 steps) to its nearest preceding
    // physical quartet `items[j]`, stopping if `orig_ptr` (block start boundary) is crossed.
    for i in 0..items.len() {
        let mut cur = items[i].r2;
        let mut dist = 1u32;
        while dist <= 4 {
            cur = lf[cur as usize] >> 8;
            stats.psi_steps += 1;
            if cur == orig_ptr {
                break;
            }
            if let Ok(j) = items.binary_search_by_key(&cur, |c| c.r2) {
                if items[j].next != NONE || items[i].incoming {
                    return Ok(AcquireOutcome::Fallback);
                }
                items[j].next = i as u32;
                items[j].distance = dist;
                items[i].incoming = true;
                stats.links += 1;
                break;
            }
            dist += 1;
        }
    }

    // Greedy forward chain acceptance (`cooldown = 5` after each accepted count).
    let mut processed = 0usize;
    let mut terminal_accepted = false;
    for start in 0..items.len() {
        if items[start].incoming {
            continue;
        }
        stats.chains += 1;
        let mut cooldown = 0u32;
        let mut idx = start as u32;
        while idx != NONE {
            let it = items[idx as usize];
            processed += 1;
            if processed > items.len() {
                return Ok(AcquireOutcome::Fallback);
            }
            if cooldown == 0 {
                if it.is_terminal {
                    terminal_accepted = true;
                } else {
                    stats.counts += 1;
                    scratch.count_rows.push(it.r2);
                    cooldown = 5;
                }
            }
            cooldown = cooldown.saturating_sub(it.distance);
            idx = it.next;
        }
    }
    if processed != items.len() {
        return Ok(AcquireOutcome::Fallback);
    }
    if terminal_accepted {
        // Certify single-orbit (primitive) column before returning RunUnfinished so periodic
        // multi-cycle inputs cannot trigger a false RunUnfinished.
        let mut cur = orig_ptr;
        let mut steps = 0usize;
        loop {
            cur = lf[cur as usize] >> 8;
            steps += 1;
            if cur == orig_ptr || steps >= n {
                break;
            }
        }
        if steps == n && cur == orig_ptr {
            return Ok(AcquireOutcome::RunUnfinished);
        }
        return Ok(AcquireOutcome::Fallback);
    }

    Ok(AcquireOutcome::Ok(stats))
}

// ---------------------------------------------------------------------------
// Matched safe 32-lane plain LF backward walk (`Stock-Seg-LF-Safe`)
// ---------------------------------------------------------------------------

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn handle_marked_plain(
    mut marked: u64,
    j: usize,
    lf: &[u32],
    starts: &[u32],
    bufs: &mut [Vec<u8>],
    next: &mut [usize],
    lane_seg: &mut [usize; LANES],
    rows: &mut [u32; LANES],
    st: &mut [usize; LANES],
    tile: &[[u8; TILE]; LANES],
    queued: &mut usize,
    ns: usize,
) -> bool {
    while marked != 0 {
        let k = marked.trailing_zeros() as usize;
        marked &= marked - 1;
        let seg = lane_seg[k];
        let s0 = st[k];
        if j > s0 {
            bufs[seg].extend_from_slice(&tile[k][s0..j]);
        }
        next[seg] = starts.binary_search(&rows[k]).unwrap();
        if *queued == ns {
            for i in 0..LANES {
                if i != k {
                    let waiting = (marked >> i) & 1 != 0;
                    let end = j + usize::from(!waiting);
                    if end > st[i] {
                        bufs[lane_seg[i]].extend_from_slice(&tile[i][st[i]..end]);
                    }
                }
            }
            return true;
        }
        let q = lf[starts[*queued] as usize] & LINK_MASK;
        bufs[*queued].push(q as u8);
        lane_seg[k] = *queued;
        rows[k] = q >> 8;
        *queued += 1;
        st[k] = j + 1;
    }
    false
}

/// Safe 32-lane backward LF walk + reversed assembly (`Stock-Seg-LF-Safe` control).
pub fn walk_lf_plain_safe(
    lf: &mut [u32],
    orig_ptr: u32,
    s: &mut WalkScratch,
    out: &mut Vec<u8>,
) {
    let n = lf.len();
    out.clear();
    if n == 0 {
        return;
    }
    if n < MIN_SEGMENTED {
        out.resize(n, 0);
        let mut i = orig_ptr as usize;
        let mut m = n;
        for k in 0..n {
            let e = lf[i];
            out[n - 1 - k] = e as u8;
            i = (e >> 8) as usize;
            if i == orig_ptr as usize {
                m = k + 1;
                break;
            }
        }
        if m < n {
            out.copy_within(n - m..n, 0);
            let mut filled = m;
            while filled < n {
                let take = filled.min(n - filled);
                out.copy_within(0..take, filled);
                filled += take;
            }
        }
        return;
    }

    random_rows(n, SEGMENTS - 1, &mut s.starts);
    s.starts.push(orig_ptr);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        lf[r as usize] |= START;
    }

    let cap = 2 * n / ns + 64;
    if s.bufs.len() < ns {
        s.bufs.resize_with(ns, Vec::new);
    }
    for b in &mut s.bufs[..ns] {
        b.clear();
        if b.capacity() < cap {
            b.reserve(cap - b.capacity());
        }
    }
    s.next.clear();
    s.next.resize(ns, usize::MAX);

    let starts = &s.starts;
    let bufs = &mut s.bufs;
    let next = &mut s.next;

    let mut lane_seg = [usize::MAX; LANES];
    let mut rows = [0u32; LANES];
    let mut queued = 0usize;
    let mut active = 0usize;
    while active < LANES && queued < ns {
        let q = lf[starts[queued] as usize] & LINK_MASK;
        bufs[queued].push(q as u8);
        lane_seg[active] = queued;
        rows[active] = q >> 8;
        queued += 1;
        active += 1;
    }

    if active == LANES {
        let mut tile = [[0u8; TILE]; LANES];
        'full: loop {
            let mut st = [0usize; LANES];
            for j in 0..TILE {
                let mut marked: u64 = 0;
                for k in 0..LANES {
                    let q = lf[rows[k] as usize];
                    if q >= START {
                        marked |= 1u64 << k;
                    } else {
                        tile[k][j] = q as u8;
                        rows[k] = q >> 8;
                    }
                }
                if marked != 0
                    && handle_marked_plain(
                        marked,
                        j,
                        lf,
                        starts,
                        bufs,
                        next,
                        &mut lane_seg,
                        &mut rows,
                        &mut st,
                        &tile,
                        &mut queued,
                        ns,
                    )
                {
                    break 'full;
                }
            }
            for k in 0..LANES {
                let s0 = st[k];
                bufs[lane_seg[k]].extend_from_slice(&tile[k][s0..TILE]);
            }
        }
    }

    let mut live = [(0usize, 0u32); LANES];
    let mut nlive = 0usize;
    for k in 0..active {
        let seg = lane_seg[k];
        if next[seg] == usize::MAX {
            live[nlive] = (seg, rows[k]);
            nlive += 1;
        }
    }
    while nlive > 0 {
        let mut i = 0;
        while i < nlive {
            let (seg, row) = live[i];
            let q = lf[row as usize];
            if q >= START {
                next[seg] = starts.binary_search(&row).unwrap();
                nlive -= 1;
                live[i] = live[nlive];
                continue;
            }
            bufs[seg].push(q as u8);
            live[i].1 = q >> 8;
            i += 1;
        }
    }

    for &r in &s.starts {
        lf[r as usize] &= LINK_MASK;
    }

    // Reversed assembly matching `SegScratch::assemble_reversed`.
    out.resize(n, 0);
    let mut at = n;
    let first_seg = s.starts.binary_search(&orig_ptr).unwrap();
    let mut seg = first_seg;
    while at > 0 {
        let b = &mut s.bufs[seg];
        let len = b.len().min(at);
        at -= len;
        let slice = &mut b[..len];
        slice.reverse();
        out[at..at + len].copy_from_slice(slice);
        seg = s.next[seg];
        if seg == first_seg {
            break;
        }
    }
    if at > 0 {
        let m = n - at;
        out.copy_within(at..n, 0);
        let mut filled = m;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
}

// ---------------------------------------------------------------------------
// Bit-30 COUNT-tagged backward 32-lane direct post-RLE1 + L2-hot CRC walk
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct LfWalkScratch {
    pub ws: WalkScratch,
    pub seg_count_delta: Vec<isize>,
    pub pending_seam: Vec<(usize, u8)>,
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn handle_marked_zero_count<const FUSED_CRC: bool>(
    mut marked: u64,
    j: usize,
    lf: &[u32],
    starts: &[u32],
    bufs: &mut [Vec<u8>],
    next: &mut [usize],
    seg_crc: &mut [u32],
    lane_seg: &mut [usize; LANES],
    rows: &mut [u32; LANES],
    st: &mut [usize; LANES],
    tile: &[[u8; TILE]; LANES],
    queued: &mut usize,
    ns: usize,
    kernels: Kernels,
) -> bool {
    while marked != 0 {
        let k = marked.trailing_zeros() as usize;
        marked &= marked - 1;
        let seg = lane_seg[k];
        let s0 = st[k];
        if j > s0 {
            bufs[seg].extend_from_slice(&tile[k][s0..j]);
        }
        // Segment finished! Reverse in-place to forward text order while L1/L2-hot, then CRC.
        bufs[seg].reverse();
        if FUSED_CRC {
            seg_crc[seg] = crc::update_with(0, &bufs[seg], kernels);
        }
        next[seg] = starts.binary_search(&rows[k]).unwrap();
        if *queued == ns {
            for i in 0..LANES {
                if i != k {
                    let waiting = (marked >> i) & 1 != 0;
                    let end = j + usize::from(!waiting);
                    if end > st[i] {
                        bufs[lane_seg[i]].extend_from_slice(&tile[i][st[i]..end]);
                    }
                }
            }
            return true;
        }
        let q = lf[starts[*queued] as usize] & LINK_MASK;
        bufs[*queued].push(q as u8);
        lane_seg[k] = *queued;
        rows[k] = q >> 8;
        *queued += 1;
        st[k] = j + 1;
    }
    false
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn handle_marked_lf_tagged<const FUSED_CRC: bool>(
    mut marked: u64,
    j: usize,
    lf: &[u32],
    starts: &[u32],
    bufs: &mut [Vec<u8>],
    next: &mut [usize],
    seg_crc: &mut [u32],
    seg_count_delta: &mut [isize],
    pending_seam: &mut Vec<(usize, u8)>,
    lane_seg: &mut [usize; LANES],
    rows: &mut [u32; LANES],
    st: &mut [usize; LANES],
    tile: &[[u8; TILE]; LANES],
    queued: &mut usize,
    ns: usize,
    kernels: Kernels,
) -> bool {
    while marked != 0 {
        let k = marked.trailing_zeros() as usize;
        marked &= marked - 1;
        let seg = lane_seg[k];
        let s0 = st[k];
        if j > s0 {
            bufs[seg].extend_from_slice(&tile[k][s0..j]);
        }
        let q = lf[rows[k] as usize];
        if q & START != 0 {
            bufs[seg].reverse();
            if FUSED_CRC {
                seg_crc[seg] = crc::update_with(0, &bufs[seg], kernels);
            }
            next[seg] = starts.binary_search(&rows[k]).unwrap();
            if *queued == ns {
                for i in 0..LANES {
                    if i != k {
                        let waiting = (marked >> i) & 1 != 0;
                        let end = j + usize::from(!waiting);
                        if end > st[i] {
                            bufs[lane_seg[i]].extend_from_slice(&tile[i][st[i]..end]);
                        }
                    }
                }
                return true;
            }
            let nq = lf[starts[*queued] as usize] & LINK_MASK;
            bufs[*queued].push(nq as u8);
            lane_seg[k] = *queued;
            rows[k] = nq >> 8;
            *queued += 1;
            st[k] = j + 1;
        } else {
            // Accepted RLE1 quartet vertex `r2 = row(p+2)`!
            let c = (q & 0xFF) as u8;
            let b = &mut bufs[seg];
            let len = b.len();
            if len >= 2 {
                let v = b[len - 2] as usize;
                b.truncate(len - 2);
                b.resize(len + v, c);
                seg_count_delta[seg] += v as isize - 1;
            } else {
                // Rare (<0.2%) case: random START landed directly on `row(p+3)` (`len == 1`).
                // Push `c` for `row(p+2)` now and repair `v = bufs[prev_seg][0]` post-walk.
                b.push(c);
                pending_seam.push((seg, c));
            }
            rows[k] = (q & LINK_MASK) >> 8;
            st[k] = j + 1;
        }
    }
    false
}

/// Stateless 32-lane backward `LF` direct post-RLE1 + L2-hot CRC walk.
///
/// Accepts optional `forced_starts` (used only by unit/seam torture tests to deterministically
/// place `START` onto `row(p+3)`; pass `None` in normal execution).
pub fn walk_lf_tagged_direct_with_starts<const FUSED_CRC: bool>(
    lf: &mut [u32],
    orig_ptr: u32,
    count_rows: &[u32],
    kernels: Kernels,
    s: &mut LfWalkScratch,
    forced_starts: Option<&[u32]>,
) -> WalkTaggedOutcome {
    let n = lf.len();
    s.ws.cycle_order.clear();
    s.ws.total_pre_steps = 0;
    s.ws.total_post_bytes = 0;
    s.pending_seam.clear();

    if n == 0 {
        return WalkTaggedOutcome::Direct {
            crc: 0,
            n_post: 0,
        };
    }

    for &r in count_rows {
        lf[r as usize] |= COUNT;
    }

    // Small block path (unless forced_starts requests segmented execution for seam testing).
    if n < MIN_SEGMENTED && forced_starts.is_none() {
        if s.ws.bufs.is_empty() {
            s.ws.bufs.push(Vec::new());
        }
        let b = &mut s.ws.bufs[0];
        b.clear();
        if b.capacity() < n + 256 {
            b.reserve(n + 256 - b.capacity());
        }
        let mut cur = orig_ptr;
        let mut steps = 0usize;
        let mut ok = true;
        loop {
            let q = lf[cur as usize];
            if q & COUNT != 0 {
                let c = (q & 0xFF) as u8;
                let len = b.len();
                if len < 2 {
                    ok = false;
                    break;
                }
                let v = b[len - 2] as usize;
                b.truncate(len - 2);
                b.resize(len + v, c);
                cur = (q & LINK_MASK) >> 8;
            } else {
                b.push(q as u8);
                cur = q >> 8;
            }
            steps += 1;
            if cur == orig_ptr || steps >= n {
                break;
            }
        }
        for &r in count_rows {
            lf[r as usize] &= LINK_MASK;
        }
        if !ok || steps != n || cur != orig_ptr {
            return WalkTaggedOutcome::Fallback;
        }
        b.reverse();
        s.ws.cycle_order.push(0);
        s.ws.total_pre_steps = n;
        s.ws.total_post_bytes = b.len();
        let block_crc = if FUSED_CRC { crc::crc32(b, kernels) } else { 0 };
        return WalkTaggedOutcome::Direct {
            crc: block_crc,
            n_post: b.len(),
        };
    }

    if lf[orig_ptr as usize] & COUNT != 0 {
        for &r in count_rows {
            lf[r as usize] &= LINK_MASK;
        }
        return WalkTaggedOutcome::Fallback;
    }

    if let Some(fs) = forced_starts {
        s.ws.starts.clear();
        s.ws.starts.extend_from_slice(fs);
    } else {
        random_rows(n, SEGMENTS - 1, &mut s.ws.starts);
    }
    s.ws.starts.retain(|&r| (r as usize) < n && lf[r as usize] & COUNT == 0);
    s.ws.starts.push(orig_ptr);
    s.ws.starts.sort_unstable();
    s.ws.starts.dedup();
    let ns = s.ws.starts.len();
    for &r in &s.ws.starts {
        lf[r as usize] |= START;
    }

    let cap = 2 * n / ns + 320;
    if s.ws.bufs.len() < ns {
        s.ws.bufs.resize_with(ns, Vec::new);
    }
    for b in &mut s.ws.bufs[..ns] {
        b.clear();
        if b.capacity() < cap {
            b.reserve(cap - b.capacity());
        }
    }
    s.ws.next.clear();
    s.ws.next.resize(ns, usize::MAX);
    s.seg_count_delta.clear();
    s.seg_count_delta.resize(ns, 0);
    if FUSED_CRC {
        s.ws.seg_crc.clear();
        s.ws.seg_crc.resize(ns, 0);
    }

    let starts = &s.ws.starts;
    let bufs = &mut s.ws.bufs;
    let next = &mut s.ws.next;
    let seg_crc = &mut s.ws.seg_crc;
    let seg_count_delta = &mut s.seg_count_delta;
    let pending_seam = &mut s.pending_seam;

    let mut lane_seg = [usize::MAX; LANES];
    let mut rows = [0u32; LANES];
    let mut queued = 0usize;
    let mut active = 0usize;
    while active < LANES && queued < ns {
        let q = lf[starts[queued] as usize] & LINK_MASK;
        bufs[queued].push(q as u8);
        lane_seg[active] = queued;
        rows[active] = q >> 8;
        queued += 1;
        active += 1;
    }

    let zero_counts = count_rows.is_empty();

    if active == LANES {
        let mut tile = [[0u8; TILE]; LANES];
        if zero_counts {
            // ZERO-QUARTET FAST PATH: pure START-only hot loop (identical to plain walk)!
            'full_zero: loop {
                let mut st = [0usize; LANES];
                for j in 0..TILE {
                    let mut marked: u64 = 0;
                    for k in 0..LANES {
                        let q = lf[rows[k] as usize];
                        if q >= START {
                            marked |= 1u64 << k;
                        } else {
                            tile[k][j] = q as u8;
                            rows[k] = q >> 8;
                        }
                    }
                    if marked != 0
                        && handle_marked_zero_count::<FUSED_CRC>(
                            marked,
                            j,
                            lf,
                            starts,
                            bufs,
                            next,
                            seg_crc,
                            &mut lane_seg,
                            &mut rows,
                            &mut st,
                            &tile,
                            &mut queued,
                            ns,
                            kernels,
                        )
                    {
                        break 'full_zero;
                    }
                }
                for k in 0..LANES {
                    let s0 = st[k];
                    bufs[lane_seg[k]].extend_from_slice(&tile[k][s0..TILE]);
                }
            }
        } else {
            // TAGGED PATH: single unsigned `q >= COUNT` check tests BOTH START and COUNT!
            'full_tag: loop {
                let mut st = [0usize; LANES];
                for j in 0..TILE {
                    let mut marked: u64 = 0;
                    for k in 0..LANES {
                        let q = lf[rows[k] as usize];
                        if q >= COUNT {
                            marked |= 1u64 << k;
                        } else {
                            tile[k][j] = q as u8;
                            rows[k] = q >> 8;
                        }
                    }
                    if marked != 0
                        && handle_marked_lf_tagged::<FUSED_CRC>(
                            marked,
                            j,
                            lf,
                            starts,
                            bufs,
                            next,
                            seg_crc,
                            seg_count_delta,
                            pending_seam,
                            &mut lane_seg,
                            &mut rows,
                            &mut st,
                            &tile,
                            &mut queued,
                            ns,
                            kernels,
                        )
                    {
                        break 'full_tag;
                    }
                }
                for k in 0..LANES {
                    let s0 = st[k];
                    bufs[lane_seg[k]].extend_from_slice(&tile[k][s0..TILE]);
                }
            }
        }
    }

    // Finish remaining active lanes in tail.
    let mut live = [(0usize, 0u32); LANES];
    let mut nlive = 0usize;
    for k in 0..active {
        let seg = lane_seg[k];
        if next[seg] == usize::MAX {
            live[nlive] = (seg, rows[k]);
            nlive += 1;
        }
    }
    while nlive > 0 {
        let mut i = 0;
        while i < nlive {
            let (seg, row) = live[i];
            let q = lf[row as usize];
            if q >= COUNT {
                if q & START != 0 {
                    bufs[seg].reverse();
                    if FUSED_CRC {
                        seg_crc[seg] = crc::update_with(0, &bufs[seg], kernels);
                    }
                    next[seg] = starts.binary_search(&row).unwrap();
                    nlive -= 1;
                    live[i] = live[nlive];
                    continue;
                } else {
                    let c = (q & 0xFF) as u8;
                    let b = &mut bufs[seg];
                    let len = b.len();
                    if len >= 2 {
                        let v = b[len - 2] as usize;
                        b.truncate(len - 2);
                        b.resize(len + v, c);
                        seg_count_delta[seg] += v as isize - 1;
                    } else {
                        b.push(c);
                        pending_seam.push((seg, c));
                    }
                    live[i].1 = (q & LINK_MASK) >> 8;
                    i += 1;
                    continue;
                }
            }
            bufs[seg].push(q as u8);
            live[i].1 = q >> 8;
            i += 1;
        }
    }

    for &r in &s.ws.starts {
        lf[r as usize] &= LINK_MASK;
    }
    for &r in count_rows {
        lf[r as usize] &= LINK_MASK;
    }

    // Reconstruct backward cycle order from orig_ptr, then reverse to forward text order!
    let first_seg = s.ws.starts.binary_search(&orig_ptr).unwrap();
    s.ws.first_seg = first_seg;
    let mut seg = first_seg;
    for _ in 0..ns {
        s.ws.cycle_order.push(seg);
        seg = s.ws.next[seg];
        if seg == first_seg {
            break;
        }
    }
    if seg != first_seg {
        return WalkTaggedOutcome::Fallback;
    }

    // Repair any rare (<0.2%) pending_seam hits where START landed directly on `row(p+3)`.
    // Note: in backward order, `prev_seg` has `s.ws.next[prev_seg] == target_seg`, and
    // because `bufs[prev_seg]` was reversed into forward order, `row(p+4)` sits at `bufs[prev_seg][0]`.
    if !s.pending_seam.is_empty() {
        let mut prev_of = vec![usize::MAX; ns];
        for &bseg in &s.ws.cycle_order {
            prev_of[s.ws.next[bseg]] = bseg;
        }
        for &(target_seg, c) in &s.pending_seam {
            let prev_seg = prev_of[target_seg];
            if prev_seg == usize::MAX || s.ws.bufs[prev_seg].is_empty() {
                return WalkTaggedOutcome::Fallback;
            }
            let b = &mut s.ws.bufs[prev_seg];
            let v = b[0] as usize;
            if v == 0 {
                b.remove(0);
            } else if v == 1 {
                b[0] = c;
            } else {
                b.splice(0..1, std::iter::repeat_n(c, v));
            }
            s.seg_count_delta[prev_seg] += v as isize - 1;
            if FUSED_CRC {
                s.ws.seg_crc[prev_seg] = crc::update_with(0, b, kernels);
            }
        }
    }

    // Flip cycle_order to forward text order: `cycle_order[0]` is text[0..], last is `first_seg`.
    s.ws.cycle_order.reverse();

    let mut total_pre: isize = 0;
    let mut total_post = 0usize;
    let mut reg = !0u32;
    for &fseg in &s.ws.cycle_order {
        let seg_len = s.ws.bufs[fseg].len();
        total_post += seg_len;
        total_pre += seg_len as isize - s.seg_count_delta[fseg];
        if FUSED_CRC {
            reg = crc_combine(reg, s.ws.seg_crc[fseg], seg_len);
        }
    }
    if total_pre as usize != n {
        return WalkTaggedOutcome::Fallback;
    }
    s.ws.total_pre_steps = n;
    s.ws.total_post_bytes = total_post;

    WalkTaggedOutcome::Direct {
        crc: if FUSED_CRC { !reg } else { 0 },
        n_post: total_post,
    }
}

#[inline]
pub fn walk_lf_tagged_direct<const FUSED_CRC: bool>(
    lf: &mut [u32],
    orig_ptr: u32,
    count_rows: &[u32],
    kernels: Kernels,
    s: &mut LfWalkScratch,
) -> WalkTaggedOutcome {
    walk_lf_tagged_direct_with_starts::<FUSED_CRC>(lf, orig_ptr, count_rows, kernels, s, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fold_slice, fold_slices_ordered, gather_slices};
    use mibz2::rle;

    fn bwt(text: &[u8]) -> (Vec<u8>, [u32; 256], u32) {
        let n = text.len();
        let mut rots: Vec<usize> = (0..n).collect();
        rots.sort_by(|&a, &b| {
            for k in 0..n {
                let ca = text[(a + k) % n];
                let cb = text[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let mut ll = Vec::with_capacity(n);
        let mut counts = [0u32; 256];
        let mut primary = 0u32;
        for (row, &start) in rots.iter().enumerate() {
            if start == 0 {
                primary = row as u32;
            }
            let b = text[(start + n - 1) % n];
            ll.push(b);
            counts[b as usize] += 1;
        }
        (ll, counts, primary)
    }

    #[test]
    fn lf_tag_exact_and_run_unfinished() {
        let k = Kernels::detect();
        let mut lf = Vec::new();
        let mut first = [0u32; 257];
        let mut acq = LfAcquireScratch::default();
        let mut lws = LfWalkScratch::default();
        let mut post = Vec::new();

        // Valid block with 0-count, positive count, and overlapping runs
        let text = b"xaaaa\x00yaaaa\x05zaaaaaaaaa_end";
        let (ll, counts, primary) = bwt(text);
        let mut want = Vec::new();
        rle::unrle_scalar(text, &mut want, 0).unwrap();

        let out = build_lf_and_acquire_counts(&ll, &counts, primary, &mut lf, &mut first, &mut acq)
            .unwrap();
        assert!(matches!(out, AcquireOutcome::Ok(_)));
        let res = walk_lf_tagged_direct::<true>(&mut lf, primary, &acq.count_rows, k, &mut lws);
        match res {
            WalkTaggedOutcome::Direct { crc: got_crc, n_post } => {
                assert_eq!(n_post, want.len());
                assert_eq!(got_crc, crc::crc32(&want, k));
                assert_eq!(fold_slices_ordered(&lws.ws), fold_slice(&want));
                gather_slices(&lws.ws, &mut post);
                assert_eq!(post, want);
            }
            WalkTaggedOutcome::Fallback => panic!("expected Direct"),
        }

        // Terminal RunUnfinished detection
        let bad = b"prefix_zzzz";
        let (ll2, counts2, primary2) = bwt(bad);
        let out2 = build_lf_and_acquire_counts(&ll2, &counts2, primary2, &mut lf, &mut first, &mut acq)
            .unwrap();
        assert_eq!(out2, AcquireOutcome::RunUnfinished);

        // Periodic fallback
        let per = b"abababab";
        let (ll3, counts3, primary3) = bwt(per);
        let out3 = build_lf_and_acquire_counts(&ll3, &counts3, primary3, &mut lf, &mut first, &mut acq)
            .unwrap();
        assert!(matches!(out3, AcquireOutcome::Ok(_)));
        let res3 = walk_lf_tagged_direct::<true>(&mut lf, primary3, &acq.count_rows, k, &mut lws);
        assert_eq!(res3, WalkTaggedOutcome::Fallback);
    }

    #[test]
    fn lf_tag_forced_pending_seam_exact() {
        let k = Kernels::detect();
        let text = b"head-AAAA\x00-mid-BBBB\x01-tail-CCCC\x10-end";
        let (ll, counts, primary) = bwt(text);
        let mut want = Vec::new();
        rle::unrle_scalar(text, &mut want, 0).unwrap();

        let mut lf = Vec::new();
        let mut first = [0u32; 257];
        let mut acq = LfAcquireScratch::default();
        let mut lws = LfWalkScratch::default();
        let mut post = Vec::new();

        assert!(matches!(
            build_lf_and_acquire_counts(&ll, &counts, primary, &mut lf, &mut first, &mut acq).unwrap(),
            AcquireOutcome::Ok(_)
        ));
        let mut psi = vec![0u32; lf.len()];
        for (i, &e) in lf.iter().enumerate() {
            psi[(e >> 8) as usize] = i as u32;
        }
        let mut forced = Vec::new();
        for &r2 in &acq.count_rows {
            let r3 = psi[r2 as usize];
            let r4 = psi[r3 as usize];
            forced.push(r3);
            forced.push(r4);
        }
        let res = walk_lf_tagged_direct_with_starts::<true>(
            &mut lf,
            primary,
            &acq.count_rows,
            k,
            &mut lws,
            Some(&forced),
        );
        match res {
            WalkTaggedOutcome::Direct { crc: got_crc, n_post } => {
                assert!(!lws.pending_seam.is_empty());
                assert_eq!(n_post, want.len());
                assert_eq!(got_crc, crc::crc32(&want, k));
                assert_eq!(fold_slices_ordered(&lws.ws), fold_slice(&want));
                gather_slices(&lws.ws, &mut post);
                assert_eq!(post, want);
            }
            WalkTaggedOutcome::Fallback => panic!("expected Direct"),
        }
    }
}

