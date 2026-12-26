//! Active positions in domain (A) and stable image (B) order.
#![forbid(unsafe_code)]
use super::{flat_atom, retained, FlatSlice, FLAT_MASK};

type Row = [u32; 4];

#[derive(Default, Copy, Clone)]
struct Bucket {
    first_rank: u32,
    last_rank: u32,
    first_gap: u32,
    last_gap: u32,
}

pub(super) struct Built {
    i: u32,
    j: u32,
    pub(super) first: u32,
    pub(super) nodes: usize,
    pub(super) widest: u32,
}

// An odd B gap 2*k+1 reserves A terminal base+k. Only B is read
// initially. Its first half-link names the *next* terminal in A.
#[inline(always)]
fn stitch(b: &mut [Row], base: u32, before: u32, next: u32) {
    let at = &mut b[before as usize][0];
    *at = (*at & 0xffff0000) | (base + (next >> 1));
}

#[inline(always)]
fn image_gap(b: &mut [Row], base: u32, gap: u32, width: u32) {
    b[gap as usize] = [(gap - 1) << 16, (width << 16) | (base + (gap >> 1)), 1, 0];
}

#[inline(always)]
pub(super) fn build_arrivals(
    a: &mut [Row],
    b: &mut [Row],
    strips: &[u32],
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    mut starts: Option<retained::Starts<'_>>,
) -> Built {
    let s = (strips.len() / 3) as u32;
    let terminal = 2 * s + 2;
    let rank_base = crate::open::starts(*thin);
    let ordinal = crate::open::starts(*thick);
    let mut at = ordinal;
    let mut bucket = [Bucket::default(); 256];
    let (mut i, mut end, mut kept) = (0u32, 0u32, 0u32);
    let (mut widest, mut gaps) = (0u32, 0u32);
    a[0] = [0; 4];
    b[0] = [0; 4];
    for strip in strips.chunks_exact(3) {
        let from = strip[0];
        let w = strip[2] >> 8;
        let c = (strip[2] & 255) as usize;
        let rank = rank_base[c] + strip[1];
        let k = at[c];
        at[c] += 1;
        let j = 2 * k + 2;
        assert!(w != 0 && from >= end && from.checked_add(w).is_some_and(|x| x <= n));
        let g = from - end;
        kept += g;
        if let Some(st) = starts.as_mut() {
            st.before(from, w, kept);
        }
        if g != 0 {
            a[i as usize + 1] = [i, g << 16, kept, 0];
            i += 1;
        }
        widest = widest.max(w).max(g);
        end = from + w;
        let state = &mut bucket[c];
        let mut prev = j - 2;
        if k == ordinal[c] {
            state.first_rank = rank;
        } else if rank != state.last_rank {
            assert!(rank > state.last_rank);
            let width = rank - state.last_rank;
            let gap = j - 1;
            image_gap(b, terminal, gap, width);
            if state.last_gap != 0 {
                stitch(b, terminal, state.last_gap, gap);
            } else {
                state.first_gap = gap;
            }
            state.last_gap = gap;
            prev = gap;
            widest = widest.max(width);
            gaps += 1;
        }
        state.last_rank = rank;
        let links = i | (prev << 16);
        let word = flat_atom(c as u8);
        i += 1;
        a[i as usize] = [links, j | (w << 16), 0, word];
        b[j as usize] = [links, i | (w << 16), 0, word];
    }
    if end < n {
        let width = n - end;
        kept += width;
        widest = widest.max(width);
        a[i as usize + 1] = [i, width << 16, kept, 0];
        i += 1;
    }
    assert_eq!(kept, m);
    if let Some(st) = starts.as_mut() {
        st.before(n, 1, m);
    }

    // The only missing predecessors are at seams between nonempty
    // strip buckets. Use B[0]'s low half as the head during closure.
    let (mut j, mut tail, mut rank) = (0u32, 0u32, 0u32);
    for c in 0..256 {
        let count = thick[c];
        if count == 0 {
            continue;
        }
        let state = bucket[c];
        if rank != state.first_rank {
            assert!(state.first_rank > rank);
            let width = state.first_rank - rank;
            widest = widest.max(width);
            let gap = j + 1;
            image_gap(b, terminal, gap, width);
            stitch(b, terminal, tail, gap);
            tail = gap;
            gaps += 1;
            // The first S provisionally linked to the preceding S.
            let first = &mut b[j as usize + 2];
            let id = first[1] & 65535;
            first[0] = (first[0] & 65535) | (gap << 16);
            a[id as usize][0] = first[0];
        }
        if state.last_gap != 0 {
            stitch(b, terminal, tail, state.first_gap);
            tail = state.last_gap;
        }
        rank = state.last_rank;
        j += 2 * count;
    }
    assert!(rank <= m && j == 2 * s);
    if rank < m {
        let width = m - rank;
        widest = widest.max(width);
        j += 1;
        image_gap(b, terminal, j, width);
        stitch(b, terminal, tail, j);
        gaps += 1;
    }
    assert!(gaps != 0 && i < terminal);
    Built {
        i,
        j,
        first: b[0][0] & 65535,
        nodes: (i + gaps) as usize,
        widest,
    }
}

#[cold]
#[inline(never)]
fn put_long(tape: &mut FlatSlice<'_>, x: u32, y: u32) -> u32 {
    tape.put(x, y)
}

#[inline(always)]
fn joined(tape: &mut FlatSlice<'_>, x: u32, y: u32) -> u32 {
    if x == 0 {
        return y;
    }
    if y == 0 {
        return x;
    }
    let m = (x >> 19) as usize;
    let n = (y >> 19) as usize;
    let p = tape.stop;
    let stop = p + m + n;
    if m > 32 || n > 32 || stop > tape.limit {
        return put_long(tape, x, y);
    }
    let a = (x & FLAT_MASK) as usize;
    let b = (y & FLAT_MASK) as usize;
    let u: [u8; 32] = tape.v[a..a + 32].try_into().unwrap();
    let v: [u8; 32] = tape.v[b..b + 32].try_into().unwrap();
    let to = &mut tape.v[p..p + m + 32];
    to[..32].copy_from_slice(&u);
    to[m..].copy_from_slice(&v);
    tape.stop = stop;
    ((m + n) as u32) << 19 | p as u32
}

#[inline(never)]
pub(super) fn eliminate_arrivals(
    a: &mut [Row],
    b: &mut [Row],
    tape: &mut FlatSlice<'_>,
    built: &Built,
    mut left: u32,
) -> usize {
    let (mut i, mut j) = (built.i, built.j);
    let (mut x, mut y) = (a[i as usize], b[j as usize]);
    let mut steps = 0;
    while left != 0 && !tape.failed {
        let (aw, bw) = (x[1] >> 16, y[1] >> 16);
        let w = aw.min(bw);
        assert!(w.wrapping_sub(1) < left);
        left -= w;
        steps += 1;
        let (px, py) = (x[0] & 65535, y[0] >> 16);
        let mut other_a = y[1] & 65535;
        let other_b = x[1] & 65535;
        if other_b == j {
            assert!(aw == bw && other_a == i);
            (i, j) = (px, py);
            (x, y) = (a[i as usize], b[j as usize]);
            continue;
        }
        let word = joined(tape, x[3], y[3]);
        let end = x[2];
        let mut links = (y[0] & 65535) | (x[0] & 0xffff0000);
        if aw > bw {
            // x keeps the left part, the product follows it in B.
            x[1] = ((aw - w) << 16) | j;
            x[2] = end.wrapping_sub(w); // unused on an active B side
            links = (links & 65535) | (j << 16);
        } else if aw < bw {
            if y[2] == 0 {
                y[1] = ((bw - w) << 16) | i;
                links = (links & 0xffff0000) | i;
            } else {
                // The A terminal is read forward. Keep its left name.
                y[1] -= w << 16;
                y[0] = (y[0] & 0xffff0000) | i;
                other_a = i;
            }
        }
        // Either opposite position may be reached on the very next
        // step. Inactive B positions (including sink 0) are never read.
        a[other_a as usize] = [links, other_b | (w << 16), end, word];
        b[other_b as usize] = [links, other_a | (w << 16), y[2], word];
        if aw <= bw {
            i = px;
            x = a[i as usize];
        }
        if aw >= bw {
            j = py;
            y = b[j as usize];
        }
    }
    if !tape.failed {
        assert_eq!((i, j), (0, 0));
    }
    steps
}
