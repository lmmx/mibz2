//! Safe adapter, installed only under the private Program of the export.
//! The cycle follows V live heads with m as the address domain.
#![forbid(unsafe_code)]
use super::super::{
    page_start, trace_cycle, write_u16_quantum32_fast, write_u16_slice_le, N, NONE_PAGE,
    PAGE_CODES, QUANTUM, U16_PAGE_BYTES,
};
use super::Program;
use crate::open::{
    fence::{PREFIX, SLOTS, WIDTHS},
    interval_rle, Kernel,
};

impl Program {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn compressed(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        stop: u32,
        scratch: &mut Vec<u8>,
    ) -> Option<usize> {
        let v = o.rle_meta.visits;
        if !(N..=m).contains(&v)
            || !(16..=18).contains(&bits)
            || o.lens.len() < 256
            || o.lens.len() + (PREFIX - 256) > stop as usize
            || o.lens.len() != o.inline16.len()
        {
            return None;
        }
        let pages = v / PAGE_CODES + N + 2;
        let size = pages.checked_mul(U16_PAGE_BYTES)?;
        if size > n || pages >= usize::from(NONE_PAGE) {
            return None;
        }

        // The prefix always has the original 256 identity codes and then
        // the closed dictionary. The mutable part for this block is appended.
        // Retain a prefix only across programs with this representation.
        // Even a maximal legal edit suffix must fit. Roll back to
        // the existing run decoder on reservation failure. Avoid implicit
        // doubling of this larger dictionary at the first edit.
        let cap = (PREFIX - 256 + o.lens.len() + 4095).min(stop as usize);
        self.slots
            .try_reserve_exact(cap.saturating_sub(self.slots.len()))
            .ok()?;
        self.widths
            .try_reserve_exact(cap.saturating_sub(self.widths.len()))
            .ok()?;
        if !self.prefixed {
            self.slots.clear();
            self.widths.clear();
            self.slots.extend_from_slice(&SLOTS);
            self.widths.extend_from_slice(&WIDTHS);
            self.prefixed = true;
        }
        self.slots.truncate(PREFIX);
        self.widths.truncate(PREFIX);
        self.slots.extend_from_slice(&o.inline16[256..]);
        self.widths.extend_from_slice(&o.lens[256..]);
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        // Same validation and edits, in the dictionary that will be emitted.
        let planned = interval_rle::edited_length(o, n, m, root, bits);
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        let end = planned?;
        if end == 0 || end > 2 * n || self.widths.len() > stop as usize {
            return None;
        }
        if scratch.len() < size {
            scratch.try_reserve_exact(size - scratch.len()).ok()?;
            scratch.resize(size, 0);
        }
        // Preserve the original domain and protect every anchor.
        // Padding costs up to (2^b-m)*4 bytes. It lets safe indexing prove
        // bounds for every masked state. No legitimate edge enters the pad.
        let len = 1usize << bits;
        if o.edges.len() < len {
            o.edges.try_reserve_exact(len - o.edges.len()).ok()?;
            o.edges.resize(len, 0);
        }
        let links = &mut o.edges[..len];
        debug_assert!(links[..m].iter().all(
            |e| (e & ((1 << bits) - 1)) < (m as u32) && (e >> bits) < self.widths.len() as u32
        ));
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let result = match bits {
            16 => self.chase::<65536, 12>(links, &initial, m, v, root, stop, pages, scratch),
            17 => self.chase::<131072, 12>(links, &initial, m, v, root, stop, pages, scratch),
            18 => self.chase::<262144, 12>(links, &initial, m, v, root, stop, pages, scratch),
            _ => None,
        };
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        result?;
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;
        #[cfg(observe)]
        eprintln!(
            "captured {n} {m} {v} {end} {} {} {} {} {} {} {} {}",
            self.widths.len(),
            self.slots.capacity(),
            self.widths.capacity(),
            self.long.capacity(),
            o.edges.capacity(),
            scratch.capacity(),
            o.rle_meta.hits.len(),
            o.rle_meta.revert.len()
        );
        Some(end)
    }

    // The same page shape, segment identities and follower verification as
    // chase_pages. Use a new safe loop since m and the visit count differ.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn chase<const LEN: usize, const L: usize>(
        &mut self,
        links: &[u32],
        initial: &[u32; N],
        m: usize,
        v: usize,
        root: u32,
        stop: u32,
        max_pages: usize,
        out: &mut [u8],
    ) -> Option<()> {
        let edges: &[u32; LEN] = links.try_into().ok()?;
        let bits = LEN.trailing_zeros();
        let mask = LEN - 1;
        let pages = &mut self.arena.next_page;
        pages.clear();
        self.segments.clear();
        let mut first = [NONE_PAGE; N];
        let mut last = first;
        let mut used = [0u16; N];
        let mut follower = [N; N];
        let mut owner: [usize; L] = std::array::from_fn(|i| i);
        let mut state: [u32; L] = std::array::from_fn(|i| initial[i]);
        let mut batch = [[0u16; QUANTUM]; L];
        let (mut next, mut complete, mut taken) = (L, 0, 0);
        while complete < N {
            for j in 0..QUANTUM {
                for lane in 0..L {
                    let w = state[lane];
                    batch[lane][j] = (w >> bits) as u16;
                    state[lane] = edges[(w as usize) & mask];
                }
            }
            for lane in 0..L {
                let s = owner[lane];
                if s == N {
                    continue;
                }
                let done = (state[lane] >> bits) == stop;
                let len = if done {
                    batch[lane]
                        .iter()
                        .position(|&c| u32::from(c) == stop)
                        .unwrap_or(QUANTUM)
                } else {
                    QUANTUM
                };
                taken += len;
                if taken > v || len == 0 {
                    return None;
                }
                let mut pos = usize::from(used[s]);
                if last[s] == NONE_PAGE || pos == PAGE_CODES {
                    if pages.len() >= max_pages {
                        return None;
                    }
                    let p = pages.len() as u16;
                    pages.push(NONE_PAGE);
                    if last[s] == NONE_PAGE {
                        first[s] = p;
                    } else {
                        pages[usize::from(last[s])] = p;
                    }
                    last[s] = p;
                    pos = 0;
                }
                let address = page_start(out.len(), last[s], U16_PAGE_BYTES) + 2 * pos;
                let bytes = &mut out[address..address + 2 * len];
                if len == QUANTUM {
                    write_u16_quantum32_fast(bytes.try_into().unwrap(), &batch[lane]);
                } else {
                    write_u16_slice_le(bytes, &batch[lane][..len]);
                }
                used[s] = (pos + len) as u16;
                if done {
                    let x = (state[lane] as usize) & mask;
                    let offset = (x + m - root as usize) % m;
                    let id = (offset * N).div_ceil(m);
                    if id >= N || id * m / N != offset {
                        return None;
                    }
                    follower[s] = id;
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
        if taken != v {
            return None;
        }
        self.segments
            .extend(trace_cycle(&follower)?.map(|s| (first[s], last[s], used[s])));
        Some(())
    }
}
