//! Bounded 33-byte flat-pair deferral (`elim-pair33`) for Narrow elimination.
//!
//! When two nonempty flat handles have combined length `m + n >= 33`, records an 8-byte
//! deferred pair `[x, y]` in `pairs` and returns the nonzero zero-length handle
//! `pairs.len() as u32` (disjoint from empty `0`, atoms `len=1`, short `1..FLAT_ESC`, and
//! escaped `FLAT_ESC`). A subsequent nonempty join with a pair discharges up to four spans
//! directly. During two-ended bottom assignment (`assign_pairs`), each surviving pair is
//! resolved once into a flat tape handle and cached in place before `seal` / `seal_fused_avx2`
//! runs, so downstream sealing and wiring see only ordinary flat handles.
//!
//! When `atlas-elim-bm8` is enabled alongside `elim-pair33`, the merged `H33` variant runs
//! with `COPY = 32` (BM8 32-byte inline copies); otherwise `P33` runs with `COPY = 16`.
//!
//! **Safety (B5):** `#![forbid(unsafe_code)]`; every tape and pair-table access is
//! bounds-checked, and tape or pair-table exhaustion sets `tape.failed = true` and returns
//! `0` so the caller falls back cleanly to `induced_inline_short`.

#![forbid(unsafe_code)]

use super::{FlatSlice, FLAT_ESC, FLAT_MASK, FLAT_SPACE};

/// Combined length threshold (bytes) at which two nonempty flat handles defer into a pair.
pub(super) const PAIR_CUT: usize = 33;

#[inline(always)]
pub(super) fn is_pair(h: u32) -> bool {
    h.wrapping_sub(1) < FLAT_MASK
}

#[inline(always)]
fn put32(v: &mut [u8], from: usize, to: usize) {
    let bytes: [u8; 32] = v[from..from + 32].try_into().unwrap();
    v[to..to + 32].copy_from_slice(&bytes);
}

#[inline(always)]
pub(super) fn bm8_copy(v: &mut [u8], from: usize, to: usize, n: usize) {
    debug_assert!(from + n <= to || from >= to + n);
    debug_assert!(from + 32 <= v.len() && to + 32 <= v.len());
    debug_assert!(from + n <= v.len() && to + n <= v.len());
    if n <= 32 {
        put32(v, from, to);
    } else {
        let mut i = 0;
        while i + 32 <= n {
            put32(v, from + i, to + i);
            i += 32;
        }
        put32(v, from + n - 32, to + n - 32);
    }
}

#[inline(never)]
pub(super) fn append_spans<const COPY: usize, const N: usize>(
    t: &mut FlatSlice<'_>,
    words: [u32; N],
) -> u32 {
    let spans = words.map(|w| t.get(w));
    let mut len = 0usize;
    for &(_, n) in &spans {
        match len.checked_add(n) {
            Some(s) => len = s,
            None => {
                t.failed = true;
                return 0;
            }
        }
    }
    let prefix = if len >= FLAT_ESC { 4 } else { 0 };
    let p = match t.stop.checked_add(prefix) {
        Some(v) => v,
        None => {
            t.failed = true;
            return 0;
        }
    };
    let end = match p.checked_add(len) {
        Some(v) if v <= t.limit => v,
        _ => {
            t.failed = true;
            return 0;
        }
    };
    if prefix != 0 {
        t.v[t.stop..p].copy_from_slice(&(len as u32).to_le_bytes());
    }
    let mut dst = p;
    for (src, n) in spans {
        if n > 0 {
            if COPY == 32 {
                bm8_copy(t.v, src, dst, n);
            } else {
                t.v.copy_within(src..src + n, dst);
            }
            dst += n;
        }
    }
    debug_assert_eq!(dst, end);
    t.stop = end;
    ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
}

#[inline(never)]
fn discharge<const COPY: usize>(t: &mut FlatSlice<'_>, pairs: &[[u32; 2]], x: u32, y: u32) -> u32 {
    let parts = |w: u32| {
        if is_pair(w) {
            pairs[w as usize - 1]
        } else {
            [w, 0]
        }
    };
    let [a, b] = parts(x);
    let [c, d] = parts(y);
    append_spans::<COPY, 4>(t, [a, b, c, d])
}

#[inline(always)]
pub(super) fn join_pair<const COPY: usize>(
    t: &mut FlatSlice<'_>,
    pairs: &mut Vec<[u32; 2]>,
    x: u32,
    y: u32,
) -> u32 {
    if x == 0 {
        return y;
    }
    if y == 0 {
        return x;
    }
    let (m, n) = ((x >> 19) as usize, (y >> 19) as usize);
    if m == 0 || n == 0 {
        return discharge::<COPY>(t, pairs, x, y);
    }
    // Even an escaped length (FLAT_ESC >= 33) exceeds PAIR_CUT.
    if m + n >= PAIR_CUT {
        if pairs.len() + 1 >= FLAT_SPACE {
            t.failed = true;
            return 0;
        }
        pairs.push([x, y]);
        return pairs.len() as u32;
    }
    let p = t.stop;
    let end = p + m + n;
    if m <= COPY && n <= COPY && end <= t.limit {
        let (a, b) = ((x & FLAT_MASK) as usize, (y & FLAT_MASK) as usize);
        let u = *t.v[a..].first_chunk::<COPY>().unwrap();
        let v = *t.v[b..].first_chunk::<COPY>().unwrap();
        for (dst, src) in t.v[p..p + COPY].iter_mut().zip(u) {
            *dst = src;
        }
        for (dst, src) in t.v[p + m..p + m + COPY].iter_mut().zip(v) {
            *dst = src;
        }
        t.stop = end;
        (((m + n) as u32) << 19) | (p as u32)
    } else {
        append_spans::<COPY, 2>(t, [x, y])
    }
}

/// Resolve a potentially deferred pair handle into an ordinary flat tape handle,
/// caching the resolved handle in `pairs[h - 1]` so shared aliases copy only once.
#[inline(always)]
pub(super) fn resolve_handle<const COPY: usize>(
    t: &mut FlatSlice<'_>,
    pairs: &mut [[u32; 2]],
    h: u32,
) -> u32 {
    if !is_pair(h) {
        return h;
    }
    let slot = &mut pairs[h as usize - 1];
    if slot[1] != 0 {
        let flat = append_spans::<COPY, 2>(t, *slot);
        if t.failed {
            return 0;
        }
        *slot = [flat, 0];
    }
    slot[0]
}
