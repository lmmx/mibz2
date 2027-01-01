//! E3, sibling of the existing tour. Stage whole links until the live page flush.
#![forbid(unsafe_code)]
use super::*;

impl Arena {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn chase_raw<T: Tape>(
        &mut self,
        storage: &mut Vec<u32>,
        m: usize,
        root: u32,
        bits: u32,
        stop: u32,
        max_pages: usize,
        out: &mut T,
    ) -> Option<Phase1Setup> {
        if !matches!(bits, 17 | 18) {
            return self.chase_pages(&mut storage[..m], root, bits, stop, max_pages, out);
        }
        let bound = 1usize << bits;
        if storage.len() < bound {
            if storage.try_reserve_exact(bound - storage.len()).is_err() {
                return self.chase_pages(&mut storage[..m], root, bits, stop, max_pages, out);
            }
            storage.resize(bound, 0);
        }
        self.next_page.clear();
        let links = &mut storage[..bound];
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial = at.map(|a| std::mem::replace(&mut links[a], (stop << bits) | a as u32));
        let mut head = [NONE_PAGE; N];
        let mut tail = [NONE_PAGE; N];
        let mut used = [0u16; N];
        let phase = match bits {
            17 => self.raw_lanes::<17, T>(
                links, m, &initial, root, stop, max_pages, out, &mut head, &mut tail, &mut used,
            ),
            _ => self.raw_lanes::<18, T>(
                links, m, &initial, root, stop, max_pages, out, &mut head, &mut tail, &mut used,
            ),
        };
        for (a, link) in at.into_iter().zip(initial) {
            links[a] = link;
        }
        let (path, pages) = phase?;
        Some((path, pages, head, tail, used))
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn raw_lanes<const BITS: u32, T: Tape>(
        &mut self,
        links: &[u32],
        m: usize,
        initial: &[u32; N],
        root: u32,
        stop: u32,
        max_pages: usize,
        out: &mut T,
        head: &mut [u16; N],
        tail: &mut [u16; N],
        used: &mut [u16; N],
    ) -> Option<([usize; N], usize)> {
        const L: usize = 12;
        const { assert!(matches!(BITS, 17 | 18) && L <= N) };
        let links = &links[..1usize << BITS];
        let mask = (1u32 << BITS) - 1;
        let mut follower = [N; N];
        let mut owner: [usize; L] = std::array::from_fn(|i| i);
        let mut state: [u32; L] = std::array::from_fn(|i| initial[i]);
        let mut batch = [[0u32; QUANTUM]; L];
        let (mut next, mut complete, mut taken, mut pages) = (L, 0, 0, 0);
        while complete < N {
            for step in 0..QUANTUM {
                for lane in 0..L {
                    let link = state[lane];
                    batch[lane][step] = link;
                    state[lane] = links[(link & mask) as usize];
                }
            }
            for lane in 0..L {
                let part = owner[lane];
                if part == N {
                    continue;
                }
                let done = state[lane] >> BITS == stop;
                let codes = batch[lane].map(|v| (v >> BITS) as u16);
                let len = if done {
                    codes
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
                let mut p = tail[part];
                let mut offset = usize::from(used[part]);
                if p == NONE_PAGE || offset == T::CODES {
                    if pages >= max_pages {
                        return None;
                    }
                    let id = pages as u16;
                    pages += 1;
                    self.next_page.push(NONE_PAGE);
                    if p == NONE_PAGE {
                        head[part] = id;
                    } else {
                        self.next_page[usize::from(p)] = id;
                    }
                    tail[part] = id;
                    p = id;
                    offset = 0;
                }
                let dst = out.codes(p, offset, len);
                if len == QUANTUM {
                    write_u16_quantum32_fast(dst.try_into().unwrap(), &codes);
                } else {
                    write_u16_slice_le(dst, &codes[..len]);
                }
                used[part] = (offset + len) as u16;
                if done {
                    let x = (state[lane] & mask) as usize;
                    let delta = (x + m - root as usize) % m;
                    let id = (delta * N).div_ceil(m);
                    if id >= N || id * m / N != delta {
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
        Some((trace_cycle(&follower)?, pages))
    }
}
