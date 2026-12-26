// Exact whole-span incidences. The hint tables die before the first node store.
#![forbid(unsafe_code)]

use super::{flat_atom, retained::Starts, FlatSlice, FLAT_ESC};

const SIZE: usize = 2048;
const NEXT: u32 = 1 << 31;

// Together, address and tag cover every one of the 20 position bits and
// every width bit. A zero-initialised cell cannot hit a positive width.
#[inline(always)]
fn address(p: u32) -> usize {
    (p as usize >> 4) & (SIZE - 1)
}

#[inline(always)]
fn tag(p: u32, w: u32) -> u32 {
    (w << 9) | ((p >> 11) & 0x1f0) | (p & 15)
}

#[inline(always)]
fn clear(words: &mut [u32], i: usize) {
    words[i >> 5] &= !(1u32 << (i & 31));
}

// For a long path the first eight bytes are already in the register
// in natural order. Append the rest once, then reverse in place.
// Refuse a cycle, an escaped length or a short tape before use.
#[cold]
fn longer(
    dom: &[[u32; 2]],
    mut d: u32,
    first: u64,
    tape: &mut FlatSlice<'_>,
) -> Option<(usize, u32, usize)> {
    let start = tape.stop;
    if start + 8 > tape.limit {
        return None;
    }
    tape.v[start..start + 8].copy_from_slice(&first.to_be_bytes());
    let mut len = 8;
    while d & NEXT != 0 {
        if len + 1 >= FLAT_ESC || start + len >= tape.limit {
            return None;
        }
        d = dom[((d >> 8) & 65535) as usize][1];
        tape.v[start + len] = d as u8;
        len += 1;
    }
    tape.stop = start + len;
    tape.v[start..tape.stop].reverse();
    Some(((d >> 8) as usize, ((len as u32) << 19) | start as u32, len))
}

// A is read in root order. On following s -> t, image(s) = domain(t),
// so t's letter precedes s's in the new word. Transfer the node to the
// last B position. Every offset used for a word is <= the tape limit.
#[inline(always)]
fn path(dom: &[[u32; 2]], mut d: u32, tape: &mut FlatSlice<'_>) -> Option<(usize, u32, usize)> {
    if d & NEXT == 0 {
        return Some(((d >> 8) as usize, flat_atom(d as u8), 1));
    }
    let mut bytes = u64::from(d as u8);
    let mut len = 1;
    while d & NEXT != 0 {
        if len == 8 {
            return longer(dom, d, bytes, tape);
        }
        d = dom[((d >> 8) & 65535) as usize][1];
        bytes = (bytes << 8) | u64::from(d as u8);
        len += 1;
    }
    let start = tape.stop;
    if start + len > tape.limit {
        return None;
    }
    // FlatSlice reserves 32 accessible bytes beyond limit. Overlap
    // with the next write is only in the unused high bytes.
    tape.v[start..start + 8].copy_from_slice(&bytes.to_le_bytes());
    tape.stop += len;
    Some(((d >> 8) as usize, ((len as u32) << 19) | start as u32, len))
}

#[inline(always)]
pub(super) fn build_hints(
    strips: &[u32],
    n: u32,
    m: u32,
    thin: &[u32; 256],
    thick: &[u32; 256],
    hdr: &mut [u32],
    a: &mut [u32],
    tape: &mut FlatSlice<'_>,
    mut first: [u32; 256],
    mut starts: Option<Starts<'_>>,
) -> Option<(u32, u32, u32)> {
    let (raw, empty) = strips.as_chunks::<3>();
    let ns = raw.len();
    let most = 3 * ns + 3;
    assert!(ns >= 683 && most <= 65536 && empty.is_empty() && a.len() >= 4 * most);
    assert!(m > 0 && n < (1 << 20) && tape.limit >= 255);
    let (pairs, rest) = hdr.split_at_mut(4 * ns);
    let (dom, img) = pairs.as_chunks_mut::<2>().0.split_at_mut(ns);
    let len = ns.div_ceil(32);
    let (roots, sinks) = rest[..2 * len].split_at_mut(len);
    roots.fill(u32::MAX);
    sinks.fill(u32::MAX);
    roots[len - 1] >>= 32 * len - ns;
    sinks[len - 1] >>= 32 * len - ns;
    let base = crate::open::starts(*thin);
    let mut write = crate::open::starts(*thick);
    let mut end = 0;
    let mut kept = 0;
    {
        let table = &mut a[..4 * SIZE + 2];
        table.fill(0);
        let (left, right) = table.as_chunks_mut::<2>().0.split_at_mut(SIZE);
        for (i, &[x, t, wb]) in raw.iter().enumerate() {
            let c = (wb & 255) as usize;
            let w = wb >> 8;
            assert!(w != 0 && x >= end && x.checked_add(w).is_some_and(|stop| stop <= n));
            kept += x - end;
            end = x + w;
            if let Some(s) = starts.as_mut() {
                s.before(x, w, kept);
            }
            let y = first[c] + t;
            first[c] += w;
            assert!(y < n);
            let k = write[c];
            write[c] += 1;
            img[k as usize] = [base[c] + t, 0];
            let tx = tag(x, w);
            let ty = tag(y, w);
            let [b, before] = right[address(x)];
            let [d, after] = left[address(y)];
            let mut dest = k << 8;
            if b == tx {
                // B of a previous strip ends at the current A.
                let row = &mut dom[(before & 65535) as usize][1];
                *row = (*row & 255) | NEXT | ((i as u32) << 8);
                clear(roots, i);
                clear(sinks, (before >> 16) as usize);
            }
            if d == ty {
                let j = (after & 65535) as usize;
                dest = NEXT | ((j as u32) << 8);
                clear(roots, j);
                clear(sinks, k as usize);
            }
            dom[i] = [kept, dest | c as u32];
            let pair = (k << 16) | i as u32;
            left[address(x)] = [tx, pair];
            right[if y > x { address(y) } else { SIZE }] = [ty, pair];
        }
    }
    assert_eq!(kept + (n - end), m);
    if let Some(s) = starts.as_mut() {
        s.before(n, 1, m);
    }

    let (mut last, mut prev, mut tail) = (0u32, 0u32, 0u32);
    let mut widest = 0;
    a[..4].fill(0);
    macro_rules! bottom {
        ($id:expr) => {{
            let next = $id;
            a[4 * tail as usize + 1] = prev | (next << 16);
            prev = tail;
            tail = next;
        }};
    }
    macro_rules! emit {
        ($w:expr, $word:expr) => {{
            let w = $w;
            let id = last + 1;
            let off = 4 * id as usize;
            a[off..off + 4].copy_from_slice(&[last | ((id + 1) << 16), 0, w, $word]);
            widest = widest.max(w);
            last = id;
        }};
    }
    let mut visited = 0;
    let mut span = m;
    let mut x = 0;
    for (q, &mask) in roots.iter().enumerate() {
        let mut bits = mask;
        while bits != 0 {
            let i = 32 * q + bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let [rank, d] = dom[i];
            if x < rank {
                emit!(rank - x, 0);
                bottom!(last);
            }
            x = rank;
            let (k, word, size) = path(dom, d, tape)?;
            visited += size;
            // ROOT EVENT
            let w = raw[i][2] >> 8;
            span += w;
            emit!(w, word);
            img[k][1] = last;
        }
    }
    // Disjoint intervals and exact equalities imply indegree and
    // outdegree <= 1. An unvisited component is a cycle, never a root.
    if visited != ns {
        return None;
    }
    if x < m {
        emit!(m - x, 0);
        bottom!(last);
    }
    let domain_end = last;
    x = 0;
    for (q, &mask) in sinks.iter().enumerate() {
        let mut bits = mask;
        while bits != 0 {
            let k = 32 * q + bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let [rank, node] = img[k];
            assert!(rank >= x && rank <= m && node > 0 && node <= domain_end);
            if x < rank {
                emit!(rank - x, 0);
                bottom!(last);
            }
            bottom!(node);
            x = rank;
        }
    }
    if x < m {
        emit!(m - x, 0);
        bottom!(last);
    }
    // As in retained.rs, provisional neighbours of both top ranges are
    // closed before use. Other links are zero or checked live node ids.
    assert!(domain_end > 0 && domain_end < last && (last as usize) < most);
    a[0] = domain_end | ((domain_end + 1) << 16);
    a[4 * (domain_end + 1) as usize] &= !0xffff;
    a[4 * last as usize] = (a[4 * last as usize] & 0xffff) | (1 << 16);
    a[4] |= last;
    a[4 * domain_end as usize] &= 0xffff;
    a[4 * tail as usize + 1] = prev;
    a[1] |= tail;
    Some((last + 1, span, widest))
}
