//! Track II runtime mode switch, per-stage diag telemetry, and 96-anchor Tour (inline16 + Guarded-32).
//! `#![forbid(unsafe_code)]`, used ONLY inside the scratch build directory.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;

/// Induce mode:
/// 0 = Stock ExprStore
/// 1 = FlatOnly
/// 2 = Side1Eq
/// 3 = Side1Cover
/// 4 = Side1CoverG32
static INDUCE_MODE: AtomicU8 = AtomicU8::new(0);
static TOUR_ENABLED: AtomicBool = AtomicBool::new(false);
static FLAT_CAP: AtomicUsize = AtomicUsize::new(1 << 19);

static CALLS: AtomicUsize = AtomicUsize::new(0);
static FLAT_OVERFLOWS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static LANES_USED: AtomicUsize = AtomicUsize::new(0);
static FALLBACK_WALK_USED: AtomicUsize = AtomicUsize::new(0);

static DIAG_PASS1_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_INDUCE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WIRE_NS: AtomicU64 = AtomicU64::new(0);
static DIAG_WALK_NS: AtomicU64 = AtomicU64::new(0);

static DIAG_MAX_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_CODES: AtomicUsize = AtomicUsize::new(0);
static DIAG_MAX_POOL_B: AtomicUsize = AtomicUsize::new(0);
static DIAG_SUM_POOL_B: AtomicUsize = AtomicUsize::new(0);

pub fn configure(induce_mode: u8, tour: bool) {
    INDUCE_MODE.store(induce_mode, Relaxed);
    TOUR_ENABLED.store(tour, Relaxed);
    FLAT_CAP.store(1 << 19, Relaxed);
    for v in [
        &CALLS,
        &FLAT_OVERFLOWS,
        &TOURS,
        &LANES_USED,
        &FALLBACK_WALK_USED,
        &DIAG_MAX_CODES,
        &DIAG_SUM_CODES,
        &DIAG_MAX_POOL_B,
        &DIAG_SUM_POOL_B,
    ] {
        v.store(0, Relaxed);
    }
    for v in [&DIAG_PASS1_NS, &DIAG_INDUCE_NS, &DIAG_WIRE_NS, &DIAG_WALK_NS] {
        v.store(0, Relaxed);
    }
}

pub fn set_flat_cap(cap: usize) {
    FLAT_CAP.store(cap, Relaxed);
}

#[inline(always)]
pub fn flat_cap() -> usize {
    FLAT_CAP.load(Relaxed)
}

#[inline(always)]
pub fn induce_mode() -> u8 {
    INDUCE_MODE.load(Relaxed)
}

#[inline(always)]
pub fn tour_enabled() -> bool {
    TOUR_ENABLED.load(Relaxed)
}

#[inline(always)]
pub fn record_open_entry() {
    CALLS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_flat_overflow() {
    FLAT_OVERFLOWS.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_lanes_walk() {
    LANES_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_fallback_walk() {
    FALLBACK_WALK_USED.fetch_add(1, Relaxed);
}

#[inline(always)]
pub fn record_diag_stages(pass1: u64, induce: u64, wire: u64, walk: u64) {
    DIAG_PASS1_NS.fetch_add(pass1, Relaxed);
    DIAG_INDUCE_NS.fetch_add(induce, Relaxed);
    DIAG_WIRE_NS.fetch_add(wire, Relaxed);
    DIAG_WALK_NS.fetch_add(walk, Relaxed);
}

#[inline(always)]
pub fn record_diag_dict(codes: usize, pool_bytes: usize) {
    DIAG_MAX_CODES.fetch_max(codes, Relaxed);
    DIAG_SUM_CODES.fetch_add(codes, Relaxed);
    DIAG_MAX_POOL_B.fetch_max(pool_bytes, Relaxed);
    DIAG_SUM_POOL_B.fetch_add(pool_bytes, Relaxed);
}

pub fn summary_stats() -> [u64; 13] {
    [
        CALLS.load(Relaxed) as u64,
        FLAT_OVERFLOWS.load(Relaxed) as u64,
        TOURS.load(Relaxed) as u64,
        LANES_USED.load(Relaxed) as u64,
        FALLBACK_WALK_USED.load(Relaxed) as u64,
        DIAG_PASS1_NS.load(Relaxed),
        DIAG_INDUCE_NS.load(Relaxed),
        DIAG_WIRE_NS.load(Relaxed),
        DIAG_WALK_NS.load(Relaxed),
        DIAG_MAX_CODES.load(Relaxed) as u64,
        DIAG_SUM_CODES.load(Relaxed) as u64,
        DIAG_MAX_POOL_B.load(Relaxed) as u64,
        DIAG_SUM_POOL_B.load(Relaxed) as u64,
    ]
}

#[derive(Default)]
pub(super) struct Arena {
    parts: Vec<Vec<u16>>,
}

impl Arena {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk<const FLAT_LONG: bool>(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !TOUR_ENABLED.load(Relaxed) || !eligible {
            return false;
        }
        let Some(order) = self.route(links, root, bits, widths.len()) else {
            return false;
        };
        if !self.spell::<FLAT_LONG>(&order, slots, widths, long, size, out) {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        true
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_g32(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        desc: &[u32],
        g32_long: &[(u32, u32)],
        pool: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !TOUR_ENABLED.load(Relaxed) || !eligible {
            return false;
        }
        let Some(order) = self.route(links, root, bits, desc.len()) else {
            return false;
        };
        if !self.spell_g32(&order, desc, g32_long, pool, size, out) {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        true
    }

    fn route(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        words: usize,
    ) -> Option<[usize; N]> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        self.parts.resize_with(N, Vec::new);
        for p in &mut self.parts {
            p.clear();
        }
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = self.run(links, &initial, root, bits, stop);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result
    }

    #[inline(never)]
    fn run(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        root: u32,
        bits: u32,
        stop: u32,
    ) -> Option<[usize; N]> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut batch = [[0u16; QUANTUM]; LANES];
        let mut next = LANES;
        let mut complete = 0;
        let mut taken = 0;
        while complete < N {
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            for lane in 0..LANES {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM)
                } else {
                    QUANTUM
                };
                taken += len;
                if taken > m || len == 0 {
                    return None;
                }
                self.parts[part].extend_from_slice(&batch[lane][..len]);
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[part] = id;
                    complete += 1;
                    if next < N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        next += 1;
                    } else {
                        owner[lane] = N;
                    }
                }
            }
        }
        if taken != m {
            return None;
        }
        let mut path = [0; N];
        let mut visited = [false; N];
        let mut part = 0;
        for x in &mut path {
            if *visited.get(part)? {
                return None;
            }
            visited[part] = true;
            *x = part;
            part = follower[part];
        }
        (part == 0).then_some(path)
    }

    #[inline(never)]
    fn spell<const FLAT_LONG: bool>(
        &self,
        path: &[usize; N],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0;
        for &fragment in path {
            for &word in &self.parts[fragment] {
                let w = word as usize;
                let len = widths[w];
                if len == LONG {
                    let value = long_word(&slots[w], long);
                    let extra = usize::from(FLAT_LONG);
                    if d + value.len() + extra > n {
                        return false;
                    }
                    out[d..d + value.len()].copy_from_slice(value);
                    if FLAT_LONG {
                        out[d + value.len()] = slots[w][8];
                    }
                    d += value.len() + extra;
                } else {
                    if d >= n {
                        return false;
                    }
                    out[d..d + INLINE].copy_from_slice(&slots[w]);
                    d += usize::from(len);
                }
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }

    #[inline(never)]
    fn spell_g32(
        &self,
        path: &[usize; N],
        desc: &[u32],
        g32_long: &[(u32, u32)],
        pool: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + 32, 0);
        let mut d = 0usize;
        for &fragment in path {
            for &word in &self.parts[fragment] {
                let cmd = desc[word as usize];
                let len = (cmd & 63) as usize;
                if len != 0 {
                    if d >= n {
                        return false;
                    }
                    let p = (cmd >> 6) as usize;
                    out[d..d + 32].copy_from_slice(&pool[p..p + 32]);
                    d += len;
                } else {
                    let (p, wlen) = g32_long[(cmd >> 6) as usize];
                    let (p, wlen) = (p as usize, wlen as usize);
                    if d + wlen > n {
                        return false;
                    }
                    out[d..d + wlen].copy_from_slice(&pool[p..p + wlen]);
                    d += wlen;
                }
            }
        }
        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }
}
