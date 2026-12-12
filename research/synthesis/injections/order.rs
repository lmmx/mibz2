// Research module appended to the archived Open. The product of a literal
// projection and sparse insertions, first in retained, then in byte time.
#![forbid(unsafe_code)]
use super::{long_word, INLINE, LONG};
use std::array::from_fn;

const ANCHORS: usize = 16;
const K: usize = 4;
const TAG: u32 = 1 << 31;
type Tile = [u16; 4];

#[derive(Default)]
pub(super) struct Store {
    packed: Vec<Tile>,
}
#[derive(Clone, Copy, Default)]
struct Span {
    start: usize,
    stride: usize,
    len: usize,
    next: usize,
}

struct Input<'a> {
    edges: &'a [u32],
    bits: u32,
    mask: u32,
}

// Four temporal positions of each lane. No lookups or length arithmetic.
// e0 may contain the just-cleared first anchor. After a hit return the
// start of the tile and re-evaluate only the affected tile's boundaries.
#[inline(never)]
fn read<const W: usize>(
    b: &Input,
    mut e: [u32; W],
    slots: &mut [Tile],
) -> Option<(usize, [u32; W])> {
    let advance = |v: [u32; W]| -> [u32; W] { from_fn(|i| b.edges[(v[i] & b.mask) as usize]) };
    let code = |x: u32| (x >> b.bits) as u16;
    for (t, s) in slots.chunks_exact_mut(W).enumerate() {
        let a = advance(e);
        let c = advance(a);
        let d = advance(c);
        let f = advance(d);
        let mut hit = 0;
        for i in 0..W {
            s[i] = [code(e[i]), code(a[i]), code(c[i]), code(d[i])];
            hit |= a[i] | c[i] | d[i] | f[i];
        }
        if hit & TAG != 0 {
            return Some((t, e));
        }
        e = f;
    }
    None
}

#[inline(never)]
fn trace(
    b: &Input,
    anchors: [u32; ANCHORS],
    packed: &mut [Tile],
) -> Option<([Span; K * ANCHORS], usize)> {
    let mut spans = [Span::default(); K * ANCHORS];
    let mut first = [usize::MAX; ANCHORS];
    let mut last = [usize::MAX; ANCHORS];
    let mut ends = [usize::MAX; ANCHORS];
    let mut used = 0;
    let mut w = K;
    let mut active: [usize; K] = from_fn(|i| i);
    let mut edge: [u32; K] = from_fn(|i| b.edges[anchors[i] as usize] & !TAG);
    let mut next = w;
    let mut count = 0;
    let mut visits = 0;
    while w != 0 {
        let mut saved = [0; K];
        macro_rules! run {
            ($n:literal) => {{
                let (t, r) = read::<$n>(b, from_fn(|i| edge[i]), &mut packed[used..])?;
                saved[..$n].copy_from_slice(&r);
                t
            }};
        }
        let t = match w {
            4 => run!(4),
            3 => run!(3),
            2 => run!(2),
            1 => run!(1),
            _ => unreachable!(),
        };
        let mut live = 0;
        for i in 0..w {
            let seg = active[i];
            let mut value = saved[i];
            let mut length = 0;
            let mut j;
            loop {
                j = value & b.mask;
                value = b.edges[j as usize];
                length += 1;
                if length == 4 || value & TAG != 0 {
                    break;
                }
            }
            let part = Span {
                start: used + i,
                stride: w,
                len: 4 * t + length,
                next: usize::MAX,
            };
            visits += part.len;
            if visits > b.edges.len() {
                return None;
            }
            if first[seg] == usize::MAX {
                first[seg] = count;
            } else {
                spans[last[seg]].next = count;
            }
            last[seg] = count;
            spans[count] = part;
            count += 1;
            if value & TAG != 0 {
                ends[seg] = anchors.iter().position(|&x| x == j)?;
                if next == ANCHORS {
                    continue;
                }
                active[live] = next;
                edge[live] = b.edges[anchors[next] as usize] & !TAG;
                next += 1;
            } else {
                active[live] = seg;
                edge[live] = value;
            }
            live += 1;
        }
        used += (t + 1) * w;
        w = live;
    }
    if visits != b.edges.len() {
        return None;
    }
    // Splice a single circuit beginning at the mark. Reject any other
    // shapes before evaluation. The caller then uses ordinary lanes.
    let mut at = 0;
    for i in 0..ANCHORS {
        let next = ends[at];
        if i + 1 == ANCHORS {
            if next != 0 {
                return None;
            }
        } else {
            if next == 0 {
                return None;
            }
            spans[last[at]].next = first[next];
        }
        at = next;
    }
    Some((spans, used))
}

struct Spell<'a> {
    bytes: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
}
impl Spell<'_> {
    #[inline(always)]
    fn put(&self, id: usize, out: &mut [u8], dst: usize) -> usize {
        let n = self.lens[id];
        if n == LONG {
            let word = long_word(&self.inline[id], self.bytes);
            if dst + word.len() > out.len() {
                return out.len();
            }
            out[dst..dst + word.len()].copy_from_slice(word);
            dst + word.len()
        } else {
            out[dst..dst + INLINE].copy_from_slice(&self.inline[id]);
            dst + n as usize
        }
    }
}

#[inline(never)]
fn write(s: &Spell, spans: &[Span], tiles: &[Tile], out: &mut [u8], n: usize) -> Option<()> {
    let mut idx = 0;
    let mut dst = 0;
    loop {
        let part = spans[idx];
        let mut at = part.start;
        for _ in 0..part.len / 4 {
            let row = tiles[at];
            at += part.stride;
            if cfg!(sequential) {
                for c in row {
                    if dst > n {
                        return None;
                    }
                    dst = s.put(c as usize, out, dst);
                }
            } else {
                // h + 127 is high-bit set exactly when h is nonzero
                // (h<128; the edge tag has been removed).
                let packed = u64::from(row[0])
                    | (u64::from(row[1]) << 16)
                    | (u64::from(row[2]) << 32)
                    | (u64::from(row[3]) << 48);
                let mut flags = (packed + 0x7f007f007f007f00) & 0x8000800080008000;
                let mut residual = u32::from_le_bytes(row.map(|v| v as u8)) as u64;
                let mut prev = 0;
                while flags != 0 {
                    let j = (flags.trailing_zeros() / 16) as usize;
                    flags &= flags - 1;
                    if dst > n {
                        return None;
                    }
                    out[dst..dst + 4].copy_from_slice(&(residual as u32).to_le_bytes());
                    dst += j - prev;
                    if dst > n {
                        return None;
                    }
                    let id = (packed >> (16 * j)) as u16;
                    dst = s.put(id as usize, out, dst);
                    residual >>= 8 * (j + 1 - prev);
                    prev = j + 1;
                }
                if dst > n {
                    return None;
                }
                out[dst..dst + 4].copy_from_slice(&(residual as u32).to_le_bytes());
                dst += 4 - prev;
            }
        }
        if part.len % 4 != 0 {
            for &c in &tiles[at][..part.len % 4] {
                if dst > n {
                    return None;
                }
                dst = s.put(c as usize, out, dst);
            }
        }
        idx = part.next;
        if idx == usize::MAX {
            break;
        }
    }
    (dst == n).then_some(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn project(
    edges: &mut [u32],
    bytes: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    store: &mut Store,
    out: &mut Vec<u8>,
) -> Option<()> {
    if n < 65536 || bits < 16 || lens.len() > 32768 || edges.len() < ANCHORS {
        return None;
    }
    let m = edges.len();
    let anchors = from_fn(|i| ((mark as usize + (i * m) / ANCHORS) % m) as u32);
    for &a in &anchors {
        edges[a as usize] |= TAG;
    }
    let need = m.div_ceil(4) + K * ANCHORS;
    if store.packed.len() < need {
        store.packed.reserve_exact(need - store.packed.len());
        store.packed.resize(need, [0; 4]);
    }
    let b = Input {
        edges,
        bits,
        mask: (1 << bits) - 1,
    };
    let plan = trace(&b, anchors, &mut store.packed[..need]);
    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }
    let (spans, used) = plan?;
    let s = Spell {
        bytes,
        inline,
        lens,
    };
    out.resize(n + INLINE, 0);
    write(&s, &spans, &store.packed[..used], out, n)?;
    out.truncate(n);
    #[cfg(audit)]
    {
        let mut cnt = [0usize; 7];
        for &u in edges.iter() {
            let c = (u >> bits) as usize;
            let n = lens[c];
            let class = match (c, n) {
                (0..=255, _) => 0,
                (_, 0) => 1,
                (_, 1..=2) => 2,
                (_, 3..=4) => 3,
                (_, 5..=8) => 4,
                (_, 9..=16) => 5,
                _ => 6,
            };
            cnt[class] += 1;
        }
        eprintln!(
            "level {} {} {} {} {} {} {} {} {} {} {}",
            n,
            m,
            used,
            lens.len(),
            cnt[0],
            cnt[1],
            cnt[2],
            cnt[3],
            cnt[4],
            cnt[5],
            cnt[6]
        );
    }
    Some(())
}
