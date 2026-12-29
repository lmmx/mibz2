#![forbid(unsafe_code)]
use super::*;
#[inline(always)]
fn put<const PACK: bool>(dst: &mut [u8], src: &[u16; QUANTUM]) {
    if !PACK {
        let d: &mut [u8; 64] = dst.try_into().unwrap();
        for (r, c) in d.chunks_exact_mut(2).zip(src) {
            r.copy_from_slice(&c.to_le_bytes());
        }
    } else {
        let d: &mut [u8; 48] = dst.try_into().unwrap();
        for k in 0..32 {
            d[k] = src[k] as u8;
        }
        for k in 0..16 {
            d[32 + k] = ((src[2 * k] >> 8) & 15) as u8 | ((src[2 * k + 1] >> 4) & 240) as u8;
        }
    }
}
// Start with precisely the anchor set of the shipped tour. Pad the tail of
// the final quantum in a lane. Its length alone defines which codes exist.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn lanes<const B: u32, const L: usize, const PACK: bool>(
    links: &[u32],
    initial: [u32; N],
    root: u32,
    stop: u32,
    pages: usize,
    out: &mut [u8],
    arena: &mut Arena,
) -> Option<Phase1Setup> {
    let m = links.len();
    let mut head = [NONE_PAGE; N];
    let mut tail = head;
    let mut used = [0u16; N];
    let mut follower = [N; N];
    let mut owner: [usize; L] = std::array::from_fn(|k| k);
    let mut state: [u32; L] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; L];
    let (mut next, mut complete, mut taken, mut allocated) = (L, 0, 0, 0usize);
    let mask = (1u32 << B) - 1;
    let size = if PACK { 48 } else { 64 };
    while complete < N {
        for step in 0..QUANTUM {
            for lane in 0..L {
                let x = state[lane];
                batch[lane][step] = (x >> B) as u16;
                state[lane] = links[(x & mask) as usize];
            }
        }
        for lane in 0..L {
            let part = owner[lane];
            if part == N {
                continue;
            }
            let done = state[lane] >> B == stop;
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
            let mut p = tail[part];
            let mut n = used[part] as usize;
            if p == NONE_PAGE || n == PAGE_CODES {
                if allocated >= pages {
                    return None;
                }
                let q = allocated as u16;
                allocated += 1;
                arena.next_page.push(NONE_PAGE);
                if p == NONE_PAGE {
                    head[part] = q
                } else {
                    arena.next_page[p as usize] = q
                }
                p = q;
                tail[part] = q;
                n = 0;
            }
            let at = (pages - p as usize - 1) * size * 8 + (n / 32) * size;
            put::<PACK>(&mut out[at..at + size], &batch[lane]);
            used[part] = (n + len) as u16;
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
    Some((trace_cycle(&follower)?, allocated, head, tail, used))
}
fn chase<const PACK: bool>(
    links: &mut [u32],
    root: u32,
    bits: u32,
    stop: u32,
    pages: usize,
    out: &mut [u8],
    arena: &mut Arena,
) -> Option<Phase1Setup> {
    arena.next_page.clear();
    let m = links.len();
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let original: [u32; N] = std::array::from_fn(|i| {
        let x = at[i];
        std::mem::replace(&mut links[x], (stop << bits) | x as u32)
    });
    macro_rules! go {
        ($b:literal,$l:literal) => {
            lanes::<$b, $l, PACK>(links, original, root, stop, pages, out, arena)
        };
    }
    let r = match bits {
        16 => go!(16, 8),
        17 => go!(17, 12),
        18 => go!(18, 12),
        _ => None,
    };
    for (x, t) in at.into_iter().zip(original) {
        links[x] = t;
    }
    r
}
