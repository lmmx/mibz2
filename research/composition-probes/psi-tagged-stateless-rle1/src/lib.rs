#![forbid(unsafe_code)]

pub mod lf_tag;

use mibz2::{bwt::{self, InverseBwt}, crc, rle, ErrorKind, Kernels};
use std::sync::OnceLock;

/// Bit 31: segment start flag (same bit as `mibz2::bwt::START`).
pub const START: u32 = 1 << 31;
/// Bit 30: accepted RLE1 count vertex flag (`n <= 900_000 < 2^20`, so bits 28..31 are free).
pub const COUNT: u32 = 1 << 30;
/// Mask removing both `START` and `COUNT` flags.
pub const LINK_MASK: u32 = !(START | COUNT);

pub const LANES: usize = 32;
pub const SEGMENTS: usize = 64;
pub const TILE: usize = 256;
pub const MIN_SEGMENTED: usize = 4096;

// ---------------------------------------------------------------------------
// Exact GF(2) CRC-32/BZIP2 linear shift-and-combine (MSB-first, POLY 0x04C11DB7)
// ---------------------------------------------------------------------------

struct CrcCombineTables {
    /// `pow2[j]` is the 32x32 GF(2) matrix for feeding `2^j` zero bytes into `crc::update`.
    pow2: [[u32; 32]; 24],
}

fn mat_vec(mat: &[u32; 32], mut v: u32) -> u32 {
    let mut out = 0u32;
    while v != 0 {
        let b = v.trailing_zeros() as usize;
        out ^= mat[b];
        v &= v - 1;
    }
    out
}

fn mat_mul(a: &[u32; 32], b: &[u32; 32]) -> [u32; 32] {
    let mut out = [0u32; 32];
    for i in 0..32 {
        out[i] = mat_vec(a, b[i]);
    }
    out
}

fn crc_tables() -> &'static CrcCombineTables {
    static TABLES: OnceLock<CrcCombineTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut pow2 = [[0u32; 32]; 24];
        for b in 0..32 {
            pow2[0][b] = crc::update(1u32 << b, &[0u8]);
        }
        for j in 1..24 {
            pow2[j] = mat_mul(&pow2[j - 1], &pow2[j - 1]);
        }
        CrcCombineTables { pow2 }
    })
}

/// Advance a raw CRC-32/BZIP2 register `s` by `len` zero bytes in GF(2).
#[inline]
pub fn crc_shift(mut s: u32, mut len: usize) -> u32 {
    if s == 0 || len == 0 {
        return s;
    }
    let tables = crc_tables();
    let mut bit = 0usize;
    while len != 0 {
        if len & 1 != 0 {
            s = mat_vec(&tables.pow2[bit], s);
        }
        len >>= 1;
        bit += 1;
    }
    s
}

/// Combine two CRC-32/BZIP2 raw registers: `s1` after prefix, `c2 = update_with(0, slice2, k)` of length `len2`.
#[inline]
pub fn crc_combine(s1: u32, c2: u32, len2: usize) -> u32 {
    crc_shift(s1, len2) ^ c2
}

// ---------------------------------------------------------------------------
// Exact wrapping little-endian u64 per-block fold with 0..7-byte slice carry
// (Matches `research/composition-probes/deferred-placement/fold.rs` & `island-loans-i9`)
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
pub struct Fold {
    sum: u64,
    tail: [u8; 8],
    n: usize,
}

impl Fold {
    #[inline]
    pub fn feed(&mut self, mut bytes: &[u8]) {
        if self.n != 0 {
            let k = (8 - self.n).min(bytes.len());
            self.tail[self.n..self.n + k].copy_from_slice(&bytes[..k]);
            self.n += k;
            if self.n < 8 {
                return;
            }
            self.sum = self.sum.wrapping_add(u64::from_le_bytes(self.tail));
            self.n = 0;
            bytes = &bytes[k..];
        }
        let mut words = bytes.chunks_exact(8);
        let mut sum = self.sum;
        for word in &mut words {
            sum = sum.wrapping_add(u64::from_le_bytes(word.try_into().unwrap()));
        }
        self.sum = sum;
        let last = words.remainder();
        self.n = last.len();
        self.tail[..self.n].copy_from_slice(last);
    }

    #[inline]
    pub fn finish(self) -> u64 {
        self.tail[..self.n]
            .iter()
            .fold(self.sum, |a, &b| a.wrapping_add(u64::from(b)))
    }
}

#[inline]
pub fn fold_slice(bytes: &[u8]) -> u64 {
    let mut f = Fold::default();
    f.feed(bytes);
    f.finish()
}

// ---------------------------------------------------------------------------
// Safe Psi TVector builder (`tt[s] = ll[s] | (i << 8)`, matching `bwt::build`)
// ---------------------------------------------------------------------------

/// Build forward-Psi `tt` (`tt[s] = (ll[s] as u32) | ((i as u32) << 8)`) and F-bucket
/// boundaries `first[0..257]` in 100% safe Rust.
pub fn build_psi_safe(
    ll: &[u8],
    counts: &[u32; 256],
    tt: &mut Vec<u32>,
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
    tt.clear();
    tt.resize(n, 0);
    let mut ftab = [0u32; 256];
    ftab.copy_from_slice(&first[..256]);
    let lim = &first[1..257];

    // Fast run-aware pass over `ll`: detects 8-byte monochromatic runs in one u64 check.
    let mut i = 0usize;
    while i + 8 <= n {
        let w = u64::from_ne_bytes(ll[i..i + 8].try_into().unwrap());
        if w == w.rotate_left(8) {
            let c = ll[i] as usize;
            let s = ftab[c] as usize;
            if s + 8 > lim[c] as usize {
                return false;
            }
            let ll_s = &ll[s..s + 8];
            let tt_s = &mut tt[s..s + 8];
            let base = (i as u32) << 8;
            for k in 0..8 {
                tt_s[k] = (ll_s[k] as u32) | base.wrapping_add((k as u32) << 8);
            }
            ftab[c] = (s + 8) as u32;
            i += 8;
        } else {
            for k in 0..8 {
                let row = i + k;
                let c = ll[row] as usize;
                let s = ftab[c] as usize;
                if s >= lim[c] as usize {
                    return false;
                }
                tt[s] = (ll[s] as u32) | ((row as u32) << 8);
                ftab[c] = (s + 1) as u32;
            }
            i += 8;
        }
    }
    while i < n {
        let c = ll[i] as usize;
        let s = ftab[c] as usize;
        if s >= lim[c] as usize {
            return false;
        }
        tt[s] = (ll[s] as u32) | ((i as u32) << 8);
        ftab[c] = (s + 1) as u32;
        i += 1;
    }
    ftab == lim[..256]
}

// ---------------------------------------------------------------------------
// Zero-index T7 Psi-table sparse RLE1 count acquisition with virtual terminal
// candidate (exact `RunUnfinished` detection before walking a single byte)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct Candidate {
    /// F row reached after four Psi moves (4th `c` row).
    /// When `is_terminal == true`, `row == orig_ptr`.
    row: u32,
    /// L row of the candidate count byte (`Psi(row)`), or `u32::MAX` if `is_terminal`.
    after: u32,
    /// Value of the count byte `L[after]`, or 0 if `is_terminal`.
    val: u8,
    /// True iff the four `c`'s sit at `text[n-4..n]` with NO count byte following.
    is_terminal: bool,
    next: u32,
    distance: u32,
    incoming: bool,
}

const NONE: u32 = u32::MAX;

#[derive(Default)]
pub struct AcquireScratch {
    items: Vec<Candidate>,
    pub count_rows: Vec<u32>,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcquireStats {
    pub cyclic: u64,
    pub physical: u64,
    pub counts: u64,
    pub count_sum: u64,
    pub rank_queries: u64,
    pub psi_steps: u64,
    pub links: u64,
    pub chains: u64,
    pub n_post: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcquireOutcome {
    /// Exact accepted count rows populated in `scratch.count_rows`.
    Ok(AcquireStats),
    /// Exact pre-walk proof that the block terminates with an unfinished `aaaa` run.
    RunUnfinished,
    /// Multi-cycle / periodic / non-primitive column: caller must fall back to plain walk+unrle.
    Fallback,
}

#[inline(always)]
fn rank_end_psi(tt: &[u32], first: &[u32; 257], c: u8, row: u32) -> u32 {
    let lo = first[c as usize] as usize;
    let hi = first[c as usize + 1] as usize;
    lo as u32 + tt[lo..hi].partition_point(|&e| (e >> 8) < row) as u32
}

/// Acquire all exact accepted RLE1 count rows directly from `tt` (Psi table) with zero
/// auxiliary run index and zero pre-RLE1 byte scan.
pub fn acquire_counts_psi(
    tt: &[u32],
    first: &[u32; 257],
    orig_ptr: u32,
    scratch: &mut AcquireScratch,
) -> AcquireOutcome {
    let n = tt.len();
    scratch.items.clear();
    scratch.count_rows.clear();
    let mut stats = AcquireStats {
        n_post: n,
        ..AcquireStats::default()
    };
    if n < 4 {
        return AcquireOutcome::Ok(stats);
    }

    for c in 0..=255u8 {
        let mut lo = first[c as usize];
        let mut hi = first[c as usize + 1];
        if hi - lo < 4 {
            continue;
        }
        // Three backward extensions from F-bucket `c` give I(c^4).
        let mut power = 2;
        while power <= 4 && lo < hi {
            lo = rank_end_psi(tt, first, c, lo);
            hi = rank_end_psi(tt, first, c, hi);
            stats.rank_queries += 2;
            power += 1;
        }
        if lo >= hi {
            continue;
        }
        stats.cyclic += (hi - lo) as u64;
        'rows: for x in lo..hi {
            let mut row = x;
            let mut is_terminal = false;
            for step in 0..4 {
                let to = tt[row as usize] >> 8;
                let sym = tt[to as usize] as u8;
                stats.psi_steps += 1;
                if sym != c {
                    return AcquireOutcome::Fallback;
                }
                row = to;
                if row == orig_ptr {
                    if step < 3 {
                        // Crosses physical seam (text[n-1] -> text[0]): not a physical c^4.
                        continue 'rows;
                    } else {
                        // step == 3: the 4 c's are text[n-4..n] with NO following count byte!
                        is_terminal = true;
                    }
                }
            }
            if is_terminal {
                scratch.items.push(Candidate {
                    row,
                    after: NONE,
                    val: 0,
                    is_terminal: true,
                    next: NONE,
                    distance: 0,
                    incoming: false,
                });
            } else {
                let after = tt[row as usize] >> 8;
                let val = tt[after as usize] as u8;
                stats.psi_steps += 1;
                scratch.items.push(Candidate {
                    row,
                    after,
                    val,
                    is_terminal: false,
                    next: NONE,
                    distance: 0,
                    incoming: false,
                });
            }
        }
    }

    let items = &mut scratch.items;
    stats.physical = items.len() as u64;
    if items.is_empty() {
        return AcquireOutcome::Ok(stats);
    }

    items.sort_unstable_by_key(|c| c.row);

    // Link each non-terminal candidate to the nearest following candidate within 4 encoded steps.
    for i in 0..items.len() {
        if items[i].is_terminal {
            continue;
        }
        let mut row = items[i].after;
        let mut distance = 1u32;
        while distance <= 4 {
            if let Ok(j) = items.binary_search_by_key(&row, |c| c.row) {
                if items[j].incoming {
                    return AcquireOutcome::Fallback;
                }
                items[j].incoming = true;
                items[i].next = j as u32;
                items[i].distance = distance;
                stats.links += 1;
                break;
            }
            if row == orig_ptr {
                // Reached physical end of block without hitting another candidate.
                break;
            }
            if distance < 4 {
                row = tt[row as usize] >> 8;
                stats.psi_steps += 1;
            }
            distance += 1;
        }
    }

    // Greedy chain acceptance (`cooldown = 5` after each accepted count).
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
                return AcquireOutcome::Fallback;
            }
            if cooldown == 0 {
                if it.is_terminal {
                    terminal_accepted = true;
                } else {
                    stats.counts += 1;
                    stats.count_sum += it.val as u64;
                    scratch.count_rows.push(it.after);
                    cooldown = 5;
                }
            }
            cooldown = cooldown.saturating_sub(it.distance);
            idx = it.next;
        }
    }
    if processed != items.len() {
        return AcquireOutcome::Fallback;
    }
    if terminal_accepted {
        return AcquireOutcome::RunUnfinished;
    }

    // Exact post-RLE1 block length: each accepted count byte is removed (-1) and replaced by `val` copies.
    stats.n_post = (n as u64 - stats.counts + stats.count_sum) as usize;
    AcquireOutcome::Ok(stats)
}

// ---------------------------------------------------------------------------
// Safe 32-lane `room_segments`-style walk (plain control & bit-30 COUNT-tagged)
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct WalkScratch {
    pub starts: Vec<u32>,
    pub bufs: Vec<Vec<u8>>,
    pub next: Vec<usize>,
    pub seg_crc: Vec<u32>,
    pub seg_pre_steps: Vec<usize>,
    pub cycle_order: Vec<usize>,
    pub first_seg: usize,
    pub total_pre_steps: usize,
    pub total_post_bytes: usize,
}

fn random_rows(n: usize, count: usize, out: &mut Vec<u32>) {
    out.clear();
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let n64 = n as u64;
    for _ in 0..count {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        out.push(((state >> 32) % n64) as u32);
    }
}

/// Safe 32-lane plain pre-RLE1 walk (matched apples-to-apples control for `walk_psi_tagged`).
pub fn walk_psi_plain_safe(
    tt: &mut [u32],
    orig_ptr: u32,
    s: &mut WalkScratch,
    out: &mut Vec<u8>,
) {
    let n = tt.len();
    out.clear();
    if n == 0 {
        return;
    }
    if n < MIN_SEGMENTED {
        out.resize(n, 0);
        let mut i = (tt[orig_ptr as usize] >> 8) as usize;
        for dst in out.iter_mut() {
            let e = tt[i];
            *dst = e as u8;
            i = (e >> 8) as usize;
        }
        return;
    }

    let r0 = tt[orig_ptr as usize] >> 8;
    random_rows(n, SEGMENTS - 1, &mut s.starts);
    s.starts.push(r0);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        tt[r as usize] |= START;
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
        let q = tt[starts[queued] as usize] & LINK_MASK;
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
                    let q = tt[rows[k] as usize];
                    if q >= START {
                        marked |= 1u64 << k;
                    } else {
                        tile[k][j] = q as u8;
                        rows[k] = q >> 8;
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let seg = lane_seg[k];
                    bufs[seg].extend_from_slice(&tile[k][st[k]..j]);
                    next[seg] = starts.binary_search(&rows[k]).unwrap();
                    if queued == ns {
                        for i in 0..LANES {
                            if i != k {
                                let waiting = (marked >> i) & 1 != 0;
                                let end = j + usize::from(!waiting);
                                bufs[lane_seg[i]].extend_from_slice(&tile[i][st[i]..end]);
                            }
                        }
                        break 'full;
                    }
                    let q = tt[starts[queued] as usize] & LINK_MASK;
                    bufs[queued].push(q as u8);
                    lane_seg[k] = queued;
                    rows[k] = q >> 8;
                    queued += 1;
                    st[k] = j + 1;
                }
            }
            for k in 0..LANES {
                bufs[lane_seg[k]].extend_from_slice(&tile[k][st[k]..TILE]);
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
            let (seg, mut row) = live[i];
            let q = tt[row as usize];
            if q >= START {
                next[seg] = starts.binary_search(&row).unwrap();
                nlive -= 1;
                live[i] = live[nlive];
                continue;
            }
            bufs[seg].push(q as u8);
            row = q >> 8;
            live[i].1 = row;
            i += 1;
        }
    }

    for &r in &s.starts {
        tt[r as usize] &= LINK_MASK;
    }

    out.reserve(n);
    let mut seg = s.starts.binary_search(&r0).unwrap();
    while out.len() < n {
        let b = &s.bufs[seg];
        let take = b.len().min(n - out.len());
        out.extend_from_slice(&b[..take]);
        seg = s.next[seg];
    }
}

/// Outcome of the stateless `COUNT`-tagged direct post-RLE1 32-lane walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkTaggedOutcome {
    /// Segments in `s.bufs` (in order `s.cycle_order`) hold exact final post-RLE1 bytes!
    /// If `FUSED_CRC == true`, `crc` is the exact block CRC-32/BZIP2 computed via L2-hot
    /// per-segment PCLMULQDQ + GF(2) `crc_combine`.
    Direct { crc: u32, n_post: usize },
    /// Multi-cycle / short-orbit column detected: caller must fall back to plain walk + unrle.
    Fallback,
}

/// Stateless, context-free 32-lane direct post-RLE1 walk over `COUNT`-tagged `Psi` `tt`.
///
/// Requires `count_rows` to already be tagged with `COUNT` in `tt` (or tags & untags them here).
/// When `FUSED_CRC == true`, computes each segment's zero-initialised CRC-32 immediately as the
/// segment finishes (while ~14 KiB hot in L2 cache!) and combines in cycle order via GF(2).
pub fn walk_psi_tagged_direct<const FUSED_CRC: bool>(
    tt: &mut [u32],
    orig_ptr: u32,
    count_rows: &[u32],
    expected_n_post: usize,
    kernels: Kernels,
    s: &mut WalkScratch,
) -> WalkTaggedOutcome {
    let n = tt.len();
    s.cycle_order.clear();
    s.total_pre_steps = 0;
    s.total_post_bytes = 0;
    if n == 0 {
        return WalkTaggedOutcome::Direct {
            crc: !(!0u32),
            n_post: 0,
        };
    }

    // Tag all accepted count vertices in-place in bit 30 of `tt` (0 B extra table!).
    for &r in count_rows {
        tt[r as usize] |= COUNT;
    }

    // Small block path (below MIN_SEGMENTED): single stateless pass into `s.bufs[0]`.
    if n < MIN_SEGMENTED {
        if s.bufs.is_empty() {
            s.bufs.push(Vec::new());
        }
        let b = &mut s.bufs[0];
        b.clear();
        if b.capacity() < expected_n_post {
            b.reserve(expected_n_post - b.capacity());
        }
        let r0 = (tt[orig_ptr as usize] & LINK_MASK) >> 8;
        let mut cur = r0;
        let mut steps = 0usize;
        let mut ok = true;
        loop {
            let q = tt[cur as usize];
            if q & COUNT != 0 {
                let cnt = (q & 0xFF) as usize;
                let Some(&rep) = b.last() else {
                    ok = false;
                    break;
                };
                if cnt > 0 {
                    b.resize(b.len() + cnt, rep);
                }
                cur = (q & LINK_MASK) >> 8;
            } else {
                b.push(q as u8);
                cur = q >> 8;
            }
            steps += 1;
            if cur == r0 || steps >= n {
                break;
            }
        }
        for &r in count_rows {
            tt[r as usize] &= LINK_MASK;
        }
        if !ok || steps != n || cur != r0 || b.len() != expected_n_post {
            return WalkTaggedOutcome::Fallback;
        }
        s.cycle_order.push(0);
        s.total_pre_steps = n;
        s.total_post_bytes = b.len();
        let block_crc = if FUSED_CRC { crc::crc32(b, kernels) } else { 0 };
        return WalkTaggedOutcome::Direct {
            crc: block_crc,
            n_post: b.len(),
        };
    }

    // Pick SEGMENTS-1 pseudo-random starts strictly avoiding COUNT rows, plus r0.
    let r0 = (tt[orig_ptr as usize] & LINK_MASK) >> 8;
    if tt[r0 as usize] & COUNT != 0 {
        for &r in count_rows {
            tt[r as usize] &= LINK_MASK;
        }
        return WalkTaggedOutcome::Fallback;
    }
    random_rows(n, SEGMENTS - 1, &mut s.starts);
    s.starts.retain(|&r| tt[r as usize] & COUNT == 0);
    s.starts.push(r0);
    s.starts.sort_unstable();
    s.starts.dedup();
    let ns = s.starts.len();
    for &r in &s.starts {
        tt[r as usize] |= START;
    }

    let cap = 2 * expected_n_post / ns + 320;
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
    s.seg_pre_steps.clear();
    s.seg_pre_steps.resize(ns, 0);
    if FUSED_CRC {
        s.seg_crc.clear();
        s.seg_crc.resize(ns, 0);
    }

    let starts = &s.starts;
    let bufs = &mut s.bufs;
    let next = &mut s.next;
    let seg_pre_steps = &mut s.seg_pre_steps;
    let seg_crc = &mut s.seg_crc;

    let mut lane_seg = [usize::MAX; LANES];
    let mut rows = [0u32; LANES];
    let mut queued = 0usize;
    let mut active = 0usize;

    while active < LANES && queued < ns {
        let q = tt[starts[queued] as usize] & LINK_MASK;
        bufs[queued].push(q as u8);
        seg_pre_steps[queued] = 1;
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
                    let q = tt[rows[k] as usize];
                    // SINGLE unsigned comparison tests BOTH bit 31 (START) and bit 30 (COUNT)!
                    if q >= COUNT {
                        marked |= 1u64 << k;
                    } else {
                        tile[k][j] = q as u8;
                        rows[k] = q >> 8;
                    }
                }
                while marked != 0 {
                    let k = marked.trailing_zeros() as usize;
                    marked &= marked - 1;
                    let seg = lane_seg[k];
                    let flushed = j - st[k];
                    if flushed > 0 {
                        bufs[seg].extend_from_slice(&tile[k][st[k]..j]);
                        seg_pre_steps[seg] += flushed;
                    }
                    let q = tt[rows[k] as usize];
                    if q & START != 0 {
                        // Segment ended!
                        if FUSED_CRC {
                            seg_crc[seg] = crc::update_with(0, &bufs[seg], kernels);
                        }
                        next[seg] = starts.binary_search(&rows[k]).unwrap();
                        if queued == ns {
                            for i in 0..LANES {
                                if i != k {
                                    let waiting = (marked >> i) & 1 != 0;
                                    let end = j + usize::from(!waiting);
                                    let f = end - st[i];
                                    if f > 0 {
                                        bufs[lane_seg[i]].extend_from_slice(&tile[i][st[i]..end]);
                                        seg_pre_steps[lane_seg[i]] += f;
                                    }
                                }
                            }
                            break 'full;
                        }
                        let nq = tt[starts[queued] as usize] & LINK_MASK;
                        bufs[queued].push(nq as u8);
                        seg_pre_steps[queued] = 1;
                        lane_seg[k] = queued;
                        rows[k] = nq >> 8;
                        queued += 1;
                        st[k] = j + 1;
                    } else {
                        // Sparse RLE1 COUNT vertex! Stateless replacement: emit `cnt` copies of `L[y]`.
                        // Guaranteed non-empty because START never lands on COUNT.
                        let cnt = (q & 0xFF) as usize;
                        let rep = *bufs[seg].last().unwrap();
                        if cnt > 0 {
                            let new_len = bufs[seg].len() + cnt;
                            bufs[seg].resize(new_len, rep);
                        }
                        seg_pre_steps[seg] += 1;
                        rows[k] = (q & LINK_MASK) >> 8;
                        st[k] = j + 1;
                    }
                }
            }
            for k in 0..LANES {
                let f = TILE - st[k];
                if f > 0 {
                    bufs[lane_seg[k]].extend_from_slice(&tile[k][st[k]..TILE]);
                    seg_pre_steps[lane_seg[k]] += f;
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
            let q = tt[row as usize];
            if q >= COUNT {
                if q & START != 0 {
                    if FUSED_CRC {
                        seg_crc[seg] = crc::update_with(0, &bufs[seg], kernels);
                    }
                    next[seg] = starts.binary_search(&row).unwrap();
                    nlive -= 1;
                    live[i] = live[nlive];
                    continue;
                } else {
                    let cnt = (q & 0xFF) as usize;
                    let rep = *bufs[seg].last().unwrap();
                    if cnt > 0 {
                        let new_len = bufs[seg].len() + cnt;
                        bufs[seg].resize(new_len, rep);
                    }
                    seg_pre_steps[seg] += 1;
                    live[i].1 = (q & LINK_MASK) >> 8;
                    i += 1;
                    continue;
                }
            }
            bufs[seg].push(q as u8);
            seg_pre_steps[seg] += 1;
            live[i].1 = q >> 8;
            i += 1;
        }
    }

    // Cleanly remove all flags from `tt`.
    for &r in &s.starts {
        tt[r as usize] &= LINK_MASK;
    }
    for &r in count_rows {
        tt[r as usize] &= LINK_MASK;
    }

    // Reconstruct cycle order from r0 and verify exact single-orbit coverage (`total_pre_steps == n`).
    let first_seg = s.starts.binary_search(&r0).unwrap();
    s.first_seg = first_seg;
    let mut seg = first_seg;
    let mut total_pre = 0usize;
    let mut total_post = 0usize;
    let mut reg = !0u32;
    for _ in 0..ns {
        s.cycle_order.push(seg);
        total_pre += s.seg_pre_steps[seg];
        let seg_len = s.bufs[seg].len();
        total_post += seg_len;
        if FUSED_CRC {
            reg = crc_combine(reg, s.seg_crc[seg], seg_len);
        }
        seg = s.next[seg];
        if seg == first_seg {
            break;
        }
    }
    s.total_pre_steps = total_pre;
    s.total_post_bytes = total_post;

    if seg != first_seg || total_pre != n || total_post != expected_n_post {
        return WalkTaggedOutcome::Fallback;
    }

    WalkTaggedOutcome::Direct {
        crc: if FUSED_CRC { !reg } else { 0 },
        n_post: total_post,
    }
}

/// Assemble cycle-ordered post-RLE1 slices from `s` into one contiguous `out` buffer.
pub fn gather_slices(s: &WalkScratch, out: &mut Vec<u8>) {
    out.clear();
    if out.capacity() < s.total_post_bytes {
        out.reserve(s.total_post_bytes - out.capacity());
    }
    for &seg in &s.cycle_order {
        out.extend_from_slice(&s.bufs[seg]);
    }
}

/// Consume cycle-ordered post-RLE1 slices directly with 0..7 byte word-carry fold (ZERO gather!).
pub fn fold_slices_ordered(s: &WalkScratch) -> u64 {
    let mut f = Fold::default();
    for &seg in &s.cycle_order {
        f.feed(&s.bufs[seg]);
    }
    f.finish()
}

/// Reference exact fallback decoder (used only when `AcquireOutcome::Fallback` or
/// `WalkTaggedOutcome::Fallback` fires on multi-cycle/periodic/corrupt inputs).
pub fn fallback_decode_block(
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: u32,
    kernels: Kernels,
    pre_buf: &mut Vec<u8>,
    post_buf: &mut Vec<u8>,
) -> Result<u32, ErrorKind> {
    let mut plain = bwt::Plain::default();
    plain.invert(ll, counts, orig_ptr, pre_buf);
    post_buf.clear();
    rle::unrle(pre_buf, post_buf, kernels)?;
    Ok(crc::crc32(post_buf, kernels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_combine_exact_across_splits() {
        let k = Kernels::detect();
        let data: Vec<u8> = (0..10_000).map(|i| ((i * 73 + 19) ^ (i >> 3)) as u8).collect();
        let want = crc::crc32(&data, k);
        for cuts in [
            vec![0, 1, 2, 3, 17, 128, 129, 4096, 9999, 10000],
            vec![0, 5000, 10000],
            vec![0, 13, 14, 15, 16, 17, 511, 512, 513, 8192, 10000],
        ] {
            let mut reg = !0u32;
            for w in cuts.windows(2) {
                let slice = &data[w[0]..w[1]];
                let c = crc::update_with(0, slice, k);
                reg = crc_combine(reg, c, slice.len());
            }
            assert_eq!(!reg, want);
        }
    }
}
