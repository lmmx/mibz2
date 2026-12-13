//! Fixed-size quanta. Starting a fragment pays the saved edge of its own anchor.
//! Arriving at an anchor leaves a lane at its sentinel for the rest of this quantum.
#![forbid(unsafe_code)]
use super::{long_word, INLINE, LONG};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
static ENABLED: AtomicBool = AtomicBool::new(false);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static TOURS: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
pub fn configure(active: bool) {
    ENABLED.store(active, Relaxed);
    for v in [&CALLS, &TOURS, &VISITS, &PEAK] {
        v.store(0, Relaxed);
    }
}
pub fn stats() -> [usize; 4] {
    [&CALLS, &TOURS, &VISITS, &PEAK].map(|v| v.load(Relaxed))
}
// Every live lane owns a page per tick. After the last launch the set of
// lanes can only shrink, so <= LANES stages describe the entire layout.
#[derive(Default, Copy, Clone)]
struct Fragment {
    first: usize,
    end: usize,
    lane: usize,
    last: usize,
}
#[derive(Default, Copy, Clone)]
struct Stage {
    first: usize,
    end: usize,
    base: usize,
    live: u8,
}
struct Order {
    fragments: [Fragment; N],
    stages: [Stage; LANES],
    path: [usize; N],
}
#[derive(Default)]
pub(super) struct Arena {
    pages: Vec<[u16; QUANTUM]>,
}

impl Arena {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk(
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
        CALLS.fetch_add(1, Relaxed);
        if !ENABLED.load(Relaxed) || !eligible {
            return false;
        }
        let Some(order) = self.route(links, root, bits, widths.len()) else {
            return false;
        };
        if !self.spell(&order, slots, widths, long, size, out) {
            return false;
        }
        TOURS.fetch_add(1, Relaxed);
        VISITS.fetch_add(links.len(), Relaxed);
        let total = self.pages.capacity() * std::mem::size_of::<[u16; QUANTUM]>();
        PEAK.fetch_max(total, Relaxed);
        true
    }

    fn route(&mut self, links: &mut [u32], root: u32, bits: u32, words: usize) -> Option<Order> {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if words > stop as usize || m > (1usize << bits) {
            return None;
        }
        // At most 31 wasted positions per fragment. Even the last partial
        // stage has space for an eight-page uncompacted write.
        let limit = m.div_ceil(QUANTUM) + N + LANES - 1;
        if self.pages.len() < limit {
            self.pages.reserve_exact(limit - self.pages.len());
            self.pages.resize(limit, [0; QUANTUM]);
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
    ) -> Option<Order> {
        let mask = (1 << bits) - 1;
        let m = links.len();
        let mut follower = [N; N];
        let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
        let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
        let mut fragments = [Fragment::default(); N];
        for (k, f) in fragments[..LANES].iter_mut().enumerate() {
            f.lane = k;
        }
        let mut stages = [Stage::default(); LANES];
        let mut next = LANES;
        let mut live = u8::MAX;
        let (mut taken, mut tick, mut used, mut stage) = (0, 0, 0, 0);
        let (mut first, mut base) = (0, 0);
        while live != 0 {
            let old = live;
            let batch: &mut [[u16; QUANTUM]; LANES] =
                self.pages.get_mut(used..used + LANES)?.try_into().ok()?;
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    state[lane] = *links.get((x & mask) as usize)?;
                }
            }
            tick += 1;
            for lane in 0..LANES {
                if old & (1 << lane) == 0 {
                    continue;
                }
                let part = owner[lane];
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
                if done {
                    let x = (state[lane] & mask) as usize;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[part] = id;
                    fragments[part].end = tick;
                    fragments[part].last = len;
                    if next < N {
                        owner[lane] = next;
                        state[lane] = initial[next];
                        fragments[next].first = tick;
                        fragments[next].lane = lane;
                        next += 1;
                    } else {
                        live &= !(1 << lane);
                    }
                }
            }
            // Dead lanes still run on self-loops. Keep only live pages. The
            // destination never exceeds the source and the move is stable.
            if old != u8::MAX {
                let mut dest = 0;
                for k in 0..LANES {
                    if old & (1 << k) != 0 {
                        if dest != k {
                            batch[dest] = batch[k];
                        }
                        dest += 1;
                    }
                }
                used += dest;
            } else {
                used += LANES;
            }
            if old != live {
                stages[stage] = Stage {
                    first,
                    end: tick,
                    base,
                    live: old,
                };
                stage += 1;
                first = tick;
                base = used;
            }
        }
        if taken != m {
            return None;
        }
        // An anchored secondary cycle either returns us too early or
        // leaves some fragments outside this traversal.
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
        (part == 0).then_some(Order {
            fragments,
            stages,
            path,
        })
    }
    #[inline(never)]
    fn spell(
        &self,
        order: &Order,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        out.resize(n + INLINE, 0);
        let mut d = 0;
        for &id in &order.path {
            let f = order.fragments[id];
            for stage in order.stages {
                if stage.first >= f.end || stage.live == 0 {
                    break;
                }
                if stage.end <= f.first {
                    continue;
                }
                let start = stage.first.max(f.first);
                let end = stage.end.min(f.end);
                let stride = stage.live.count_ones() as usize;
                let ordinal = (stage.live & ((1 << f.lane) - 1)).count_ones() as usize;
                let mut address = stage.base + (start - stage.first) * stride + ordinal;
                for tick in start..end {
                    let len = if tick + 1 == f.end { f.last } else { QUANTUM };
                    for &word in &self.pages[address][..len] {
                        let w = word as usize;
                        let len = widths[w];
                        if len == LONG {
                            let value = long_word(&slots[w], long);
                            if d + value.len() > n {
                                return false;
                            }
                            out[d..d + value.len()].copy_from_slice(value);
                            d += value.len();
                        } else {
                            if d >= n {
                                return false;
                            }
                            out[d..d + INLINE].copy_from_slice(&slots[w]);
                            d += usize::from(len);
                        }
                    }
                    address += stride;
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
