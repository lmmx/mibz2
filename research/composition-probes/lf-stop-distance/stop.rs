//! Backward LF. A distance ramp after each segment start measures
//! overshoot. One strided byte array serves both full and draining lanes.
use super::{prefetch, repeat_cycle, walk_back, SegScratch, TVector, MIN_SEGMENTED, PF_L1};

const S: usize = 512;
const L: usize = 32;
const Q: usize = 32;
const STRIDE: usize = L * Q;

#[inline(always)]
fn step<const FULL: bool>(t: &[u32], rows: &mut [u32; L], dst: &mut [u8], active: usize) {
    assert!(active <= L && dst.len() >= active * Q);
    let read = |row: u32| t[row as usize];
    for j in 0..Q {
        if FULL {
            macro_rules! store {
                ($i:expr,$e:expr) => {{
                    let e = $e;
                    dst[$i * Q + Q - 1 - j] = e as u8;
                    rows[$i] = e >> 8;
                    prefetch::<PF_L1>(t.as_ptr(), e >> 8);
                }};
            }
            macro_rules! bank {
                ($base:expr) => {{
                    let a = $base;
                    let w = [
                        read(rows[a]),
                        read(rows[a + 1]),
                        read(rows[a + 2]),
                        read(rows[a + 3]),
                        read(rows[a + 4]),
                        read(rows[a + 5]),
                        read(rows[a + 6]),
                        read(rows[a + 7]),
                    ];
                    store!(a, w[0]);
                    store!(a + 1, w[1]);
                    store!(a + 2, w[2]);
                    store!(a + 3, w[3]);
                    store!(a + 4, w[4]);
                    store!(a + 5, w[5]);
                    store!(a + 6, w[6]);
                    store!(a + 7, w[7]);
                }};
            }
            const { assert!(L == 32) };
            bank!(0);
            bank!(8);
            bank!(16);
            bank!(24);
        } else {
            for i in 0..active {
                let e = read(rows[i]);
                rows[i] = e >> 8;
                prefetch::<PF_L1>(t.as_ptr(), e >> 8);
                dst[i * Q + Q - 1 - j] = e as u8;
            }
        }
    }
}

// In a fixed-width interval, each segment owns one reversed Q-byte
// record per batch. Only the last record can be partial, right aligned.
#[inline(always)]
fn join(
    ribbon: &[u8],
    out: &mut [u8],
    at: &mut usize,
    mut pos: usize,
    mut left: usize,
    stride: usize,
) {
    while left >= Q {
        *at -= Q;
        out[*at..*at + Q].copy_from_slice(&ribbon[pos..pos + Q]);
        pos += stride;
        left -= Q;
    }
    if left > 0 {
        *at -= left;
        out[*at..*at + left].copy_from_slice(&ribbon[pos + Q - left..pos + Q]);
    }
}

// No more segments start after the first empty slot. Each subsequent
// change of width retires at least one of the remaining L-1 lanes.
#[derive(Clone, Copy, Default)]
struct Epoch {
    start: usize,
    live: u32,
    per_lane: usize,
}

#[inline(never)]
pub(super) fn ramp_walk(
    tt: &mut TVector,
    p: u32,
    out: &mut Vec<u8>,
    s: &mut SegScratch,
    k: crate::Kernels,
) {
    let n = tt.len();
    if !(MIN_SEGMENTED..=900_000).contains(&n) {
        return super::walk_back_room_with_kernels(tt, p, out, s, k);
    }
    walk(tt, p, out, s);
}

// As for the production walk, tt is an LF permutation. An anchor has a
// unique first return to an anchor, even on a cycle shorter than n.
fn walk(tt: &mut TVector, p: u32, out: &mut Vec<u8>, s: &mut SegScratch) {
    let n = tt.len();
    assert!((S..=900_000).contains(&n) && (p as usize) < n);
    let t = &mut tt.0;
    if s.bufs.is_empty() {
        s.bufs.push(Vec::new());
    }
    let ribbon = &mut s.bufs[0];
    let needed = n + S * Q;
    if t.try_reserve_exact(S * Q).is_err()
        || ribbon
            .try_reserve_exact(needed.saturating_sub(ribbon.len()))
            .is_err()
    {
        return walk_back(tt, p, out);
    }
    if ribbon.len() < needed {
        ribbon.resize(needed, 0);
    }
    s.next.resize(S, 0);
    s.n = 0;
    s.first = 0;
    // Every new link fits 24 bits and is below the extended length.
    // The last, unreachable ramp slot wraps to the first.
    t.extend((0..S * Q).map(|i| ((n + (i + 1) % (S * Q)) as u32) << 8));
    let anchor = |i: usize| (p as usize + i * n / S) % n;
    let mut saved = [0u32; S];
    let mut begin = [0u32; S];
    let mut len = [0u32; S];
    // A nonzero suffix records its lane in the first partially full batch, plus one.
    let mut suffix = [0u8; S];
    for (i, slot) in saved.iter_mut().enumerate() {
        *slot = std::mem::replace(&mut t[anchor(i)], ((n + i * Q) as u32) << 8);
    }
    let mut rows: [u32; L] = std::array::from_fn(|i| saved[i] >> 8);
    let mut ids: [usize; L] = std::array::from_fn(|i| {
        begin[i] = (i * Q) as u32;
        i
    });
    let mut queued = L;
    // At most n real bytes across the disjoint segments, plus at
    // most Q artificial bytes per segment. The saved byte stays outside.
    let mut pos = 0;
    loop {
        step::<true>(t, &mut rows, &mut ribbon[pos..pos + STRIDE], L);
        pos += STRIDE;
        if rows.iter().copied().max().unwrap() < n as u32 {
            continue;
        }
        let mut drain = false;
        for i in 0..L {
            let r = rows[i] as usize;
            if r >= n {
                let id = ids[i];
                // One anchor read and delta % Q artificial row reads.
                // At most Q-1 artificial reads, so delta/Q stays the anchor ID.
                let delta = r - n;
                s.next[id] = delta / Q;
                let count = (pos + i * Q - begin[id] as usize) / STRIDE;
                len[id] = (count * Q - 1 - delta % Q) as u32;
                if queued < S {
                    begin[queued] = (pos + i * Q) as u32;
                    rows[i] = saved[queued] >> 8;
                    ids[i] = queued;
                    queued += 1;
                } else {
                    ids[i] = S;
                    drain = true;
                }
            }
        }
        if drain {
            break;
        }
    }
    let mut active = 0;
    for i in 0..L {
        let id = ids[i];
        if id != S {
            len[id] = (((pos + i * Q - begin[id] as usize) / STRIDE) * Q) as u32;
            suffix[id] = (active + 1) as u8;
            rows[active] = rows[i];
            ids[active] = id;
            active += 1;
        }
    }
    // Compact in stable order only when a lane finishes. Its rank
    // among surviving bits is its column for the next epoch.
    let mut epochs = [Epoch::default(); L];
    let mut last = [0usize; L];
    let mut ne = 0;
    debug_assert!(active < L);
    let mut live = (1u32 << active) - 1;
    let mut group_start = pos;
    let mut per_lane = 0;
    let mut total = 0;
    while active > 0 {
        let end = pos + active * Q;
        step::<false>(t, &mut rows, &mut ribbon[pos..end], active);
        pos = end;
        per_lane += Q;
        total += Q;
        if rows[..active].iter().all(|&r| r < n as u32) {
            continue;
        }
        epochs[ne] = Epoch {
            start: group_start,
            live,
            per_lane,
        };
        ne += 1;
        per_lane = 0;
        group_start = pos;
        let mut kept = 0;
        for i in 0..active {
            let r = rows[i] as usize;
            let id = ids[i];
            if r < n {
                rows[kept] = rows[i];
                ids[kept] = id;
                kept += 1;
            } else {
                let delta = r - n;
                s.next[id] = delta / Q;
                let slot = suffix[id] as usize - 1;
                last[slot] = total - 1 - delta % Q;
                live &= !(1u32 << slot);
            }
        }
        active = kept;
    }
    for (i, &entry) in saved.iter().enumerate() {
        t[anchor(i)] = entry;
    }
    t.truncate(n);
    out.resize(n, 0);
    let mut at = n;
    let mut id = 0;
    loop {
        at -= 1;
        out[at] = saved[id] as u8;
        join(
            ribbon,
            out,
            &mut at,
            begin[id] as usize,
            len[id] as usize,
            STRIDE,
        );
        if suffix[id] != 0 {
            let index = suffix[id] as usize - 1;
            let bit = 1u32 << index;
            let mut left = last[index];
            for e in &epochs[..ne] {
                if left == 0 {
                    break;
                }
                debug_assert!(e.live & bit != 0);
                let col = (e.live & (bit - 1)).count_ones() as usize;
                let stride = e.live.count_ones() as usize * Q;
                let take = left.min(e.per_lane);
                join(ribbon, out, &mut at, e.start + col * Q, take, stride);
                left -= take;
            }
            debug_assert_eq!(left, 0);
        }
        id = s.next[id];
        if id == 0 {
            break;
        }
    }
    repeat_cycle(out, n - at);
}

#[cfg(test)]
mod checks;
