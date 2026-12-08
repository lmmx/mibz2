//! A residual builder for `fixed:GF:1:4` that works from the run records and the histogram,
//! without expanding the column or indexing every row. It must return exactly what
//! `reference::residual` returns. Research only; see ../README.md.

use mibz2::ideal::construction;

const INLINE: usize = 16;
const LONG: u8 = u8::MAX;
/// Rows per sample of the row -> run index.
const SHIFT: u32 = 4;

/// The census grid point k/16 snapped to the nearest F-bucket boundary (ties to the lower);
/// identical to the reference.
fn snapped(counts: &[u32; 256], n: usize, k: usize) -> usize {
    let target = (k * n / 16) as i64;
    let mut best = 0i64;
    let mut acc = 0i64;
    for &c in counts {
        if c > 0 {
            acc += i64::from(c);
            if (acc - target).abs() < (best - target).abs() {
                best = acc;
            }
        }
    }
    best as usize
}

/// Reusable scratch, one per worker thread.
#[derive(Default)]
pub struct Scratch {
    // maximal runs of L
    start: Vec<u32>,
    lfs: Vec<u32>,
    byte: Vec<u8>,
    idx: Vec<u32>,
    // level-1 groups
    g_first: Vec<u32>,
    g_width: Vec<u32>,
    g_exit: Vec<u32>,
    g_spell: Vec<(u32, u32)>,
    g_lit: Vec<u16>,
    pool: Vec<u8>,
    // D segments (maximal D-runs) in row order
    s_start: Vec<u32>,
    s_tok: Vec<u32>,
    s_lfd: Vec<u32>,
    s_kbase: Vec<u32>,
    s_kend: Vec<u32>,
    s_idx: Vec<u32>,
    // segments grouped by byte (stable), hence by token in row order
    by_byte: Vec<u32>,
    s_byte: Vec<u8>,
    // level 2
    chain: Vec<u32>,
    path: Vec<u32>,
    token_code: Vec<u32>,
    next: Vec<u32>,
    code: Vec<u32>,
}

pub static STATS: [std::sync::atomic::AtomicU64; 8] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 8];
fn stat(i: usize, v: u64) {
    STATS[i].fetch_add(v, std::sync::atomic::Ordering::Relaxed);
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::new(Scratch::default());
}

pub fn residual(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    SCRATCH.with(|s| build(&mut s.borrow_mut(), records, n, p))
}

#[inline(always)]
fn find(start: &[u32], idx: &[u32], x: u32) -> usize {
    let mut j = idx[(x >> SHIFT) as usize] as usize;
    while start[j + 1] <= x {
        j += 1;
    }
    j
}

fn build(s: &mut Scratch, records: &[u16], n32: u32, p32: u32) -> Option<construction::Substitute> {
    let n = n32 as usize;
    if p32 >= n32 {
        return None;
    }
    // ---- maximal runs, histogram, LF bases
    let mut counts = [0u32; 256];
    s.start.clear();
    s.byte.clear();
    let mut row = 0u32;
    let mut prev: i32 = -1;
    for &r in records {
        let (c, w) = ((r >> 8) as u8, u32::from(r & 255));
        if w == 0 {
            continue;
        }
        if i32::from(c) != prev {
            s.start.push(row);
            s.byte.push(c);
            prev = i32::from(c);
        }
        counts[usize::from(c)] += w;
        row += w;
    }
    if row as usize != n {
        return None;
    }
    let runs = s.start.len();
    s.start.push(n32);
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut nextf = base;
    s.lfs.clear();
    s.lfs.reserve(runs);
    for j in 0..runs {
        let c = usize::from(s.byte[j]);
        s.lfs.push(nextf[c]);
        nextf[c] += s.start[j + 1] - s.start[j];
    }
    let blocks = ((n32 - 1) >> SHIFT) as usize + 1;
    s.idx.clear();
    s.idx.resize(blocks, 0);
    for j in 0..runs {
        let (a, b) = (s.start[j], s.start[j + 1]);
        let mut k = (a + (1 << SHIFT) - 1) >> SHIFT;
        while (k << SHIFT) < b {
            s.idx[k as usize] = j as u32;
            k += 1;
        }
    }
    let (start, lfs, byte, idx) = (&s.start[..], &s.lfs[..], &s.byte[..], &s.idx[..]);
    let lf = |x: u32| -> (u32, usize) {
        let j = find(start, idx, x);
        (lfs[j] + (x - start[j]), j)
    };
    let (lo, hi) = (snapped(&counts, n, 1) as u32, snapped(&counts, n, 4) as u32);
    if lo >= hi {
        return None;
    }
    let inside = |x: u32| lo <= x && x < hi;
    // ---- mark transport
    let (mut mk, mut d) = (p32, 0usize);
    while !inside(mk) {
        mk = lf(mk).0;
        d += 1;
        if d > n {
            return None;
        }
    }
    // ---- level 1: first/stop per byte over I
    let mut first = [u32::MAX; 256];
    let mut stop = [0u32; 256];
    let j0 = find(start, idx, lo);
    let mut j = j0;
    while start[j] < hi {
        let (a, b) = (start[j].max(lo), start[j + 1].min(hi));
        let c = usize::from(byte[j]);
        if first[c] == u32::MAX {
            first[c] = lfs[j] + (a - start[j]);
        }
        stop[c] = lfs[j] + (b - start[j]);
        j += 1;
    }
    s.g_first.clear();
    s.g_width.clear();
    s.g_exit.clear();
    s.g_spell.clear();
    s.g_lit.clear();
    s.pool.clear();
    let mut l1 = 0u64;
    let mut group_begin = [0u32; 257];
    for c in 0..256 {
        group_begin[c] = s.g_first.len() as u32;
        if first[c] == u32::MAX {
            continue;
        }
        let mut x0 = first[c];
        while x0 < stop[c] {
            let ps = s.pool.len();
            let (width, exit, lit);
            if inside(x0) {
                width = stop[c].min(hi) - x0;
                exit = x0;
                lit = c as u16;
            } else {
                let mut w = if x0 < lo { stop[c].min(lo) } else { stop[c] } - x0;
                let mut x = x0;
                while !inside(x) {
                    let j = find(start, idx, x);
                    let e = if x < lo {
                        start[j + 1].min(lo)
                    } else {
                        start[j + 1]
                    };
                    w = w.min(e - x);
                    s.pool.push(byte[j]);
                    x = lfs[j] + (x - start[j]);
                    l1 += 1;
                }
                width = w.min(hi - x);
                exit = x;
                lit = u16::MAX;
            }
            s.pool[ps..].reverse();
            s.pool.push(c as u8);
            s.g_first.push(x0);
            s.g_width.push(width);
            s.g_exit.push(exit);
            s.g_spell.push((ps as u32, (s.pool.len() - ps) as u32));
            s.g_lit.push(lit);
            x0 += width;
        }
    }
    let ngroups = s.g_first.len();
    stat(0, 1);
    stat(1, runs as u64);
    stat(2, l1);
    stat(3, ngroups as u64);
    stat(6, u64::from(hi - lo));
    group_begin[256] = ngroups as u32;
    // ---- D as segments
    let k = hi - lo;
    let mkd = mk - lo;
    s.s_start.clear();
    s.s_tok.clear();
    s.s_lfd.clear();
    s.s_byte.clear();
    let mut cursor = group_begin;
    let mut j = j0;
    while start[j] < hi {
        let (a, b) = (start[j].max(lo), start[j + 1].min(hi));
        let c = usize::from(byte[j]);
        let mut t = lfs[j] + (a - start[j]);
        let tend = lfs[j] + (b - start[j]);
        let mut row = a - lo;
        while t < tend {
            let mut g = cursor[c] as usize;
            while t >= s.g_first[g] + s.g_width[g] {
                g += 1;
            }
            cursor[c] = g as u32;
            let gend = s.g_first[g] + s.g_width[g];
            let len = gend.min(tend) - t;
            s.s_start.push(row);
            s.s_tok.push(g as u32);
            s.s_lfd.push(s.g_exit[g] + (t - s.g_first[g]) - lo);
            s.s_byte.push(c as u8);
            row += len;
            t += len;
        }
        j += 1;
    }
    let nseg = s.s_start.len();
    stat(4, nseg as u64);
    s.s_start.push(k);
    // kept-rank base per segment, and the segment holding the mark
    s.s_kbase.clear();
    let mut m = 0u32;
    let mut mseg = usize::MAX;
    for q in 0..nseg {
        s.s_kbase.push(m);
        let (a, b) = (s.s_start[q], s.s_start[q + 1]);
        if b - a <= 16 {
            m += b - a;
        } else if a <= mkd && mkd < b {
            m += 1;
        }
        if a <= mkd && mkd < b {
            mseg = q;
        }
    }
    if mseg == usize::MAX {
        return None;
    }
    // kept_end from a segment's first row, when that row is kept
    s.s_kend.clear();
    s.s_kend.resize(nseg + 1, 0);
    for q in (0..nseg).rev() {
        let (a, b) = (s.s_start[q], s.s_start[q + 1]);
        s.s_kend[q] = if b - a <= 16 {
            if q + 1 < nseg && first_kept_at(&s.s_start, q + 1, mkd) {
                s.s_kend[q + 1]
            } else {
                b
            }
        } else {
            a + 1
        };
    }
    let sblocks = ((k - 1) >> SHIFT) as usize + 1;
    s.s_idx.clear();
    s.s_idx.resize(sblocks, 0);
    for q in 0..nseg {
        let (a, b) = (s.s_start[q], s.s_start[q + 1]);
        let mut kk = (a + (1 << SHIFT) - 1) >> SHIFT;
        while (kk << SHIFT) < b {
            s.s_idx[kk as usize] = q as u32;
            kk += 1;
        }
    }
    // ---- segments by byte (stable), i.e. by token in row order
    let mut bcount = [0u32; 257];
    for &c in &s.s_byte {
        bcount[usize::from(c) + 1] += 1;
    }
    for c in 0..256 {
        bcount[c + 1] += bcount[c];
    }
    s.by_byte.clear();
    s.by_byte.resize(nseg, 0);
    for q in 0..nseg {
        let c = usize::from(s.s_byte[q]);
        s.by_byte[bcount[c] as usize] = q as u32;
        bcount[c] += 1;
    }
    // ---- dictionary and level 2
    let mut inline16: Vec<[u8; INLINE]> = Vec::with_capacity(256 + 2 * ngroups);
    let mut lens: Vec<u8> = Vec::with_capacity(256 + 2 * ngroups);
    for c in 0..=255u8 {
        let mut v = [0; INLINE];
        v[0] = c;
        inline16.push(v);
        lens.push(1);
    }
    let mut spelling: Vec<u8> = Vec::new();
    s.token_code.clear();
    s.token_code.resize(ngroups, u32::MAX);
    s.next.clear();
    s.next.resize(m as usize, u32::MAX);
    s.code.clear();
    s.code.resize(m as usize, 0);
    let Scratch {
        s_start,
        s_tok,
        s_lfd,
        s_kbase,
        s_kend,
        s_idx,
        by_byte,
        chain,
        path,
        token_code,
        next,
        code,
        g_spell,
        g_lit,
        pool,
        ..
    } = s;
    let s_start = &s_start[..];
    let seg_of = |y: u32| -> usize { find(s_start, s_idx, y) };
    // rank of a kept row y in segment q
    let rank_in = |q: usize, y: u32| -> u32 {
        if s_start[q + 1] - s_start[q] <= 16 {
            s_kbase[q] + (y - s_start[q])
        } else {
            s_kbase[q]
        }
    };
    let kept_at = |q: usize, y: u32| -> bool { s_start[q + 1] - s_start[q] <= 16 || y == mkd };
    let kept_end = |q: usize, y: u32| -> u32 {
        if s_start[q + 1] - s_start[q] <= 16 {
            s_kend[q]
        } else if y + 1 == s_start[q + 1] && q + 1 < nseg && first_kept_at(s_start, q + 1, mkd) {
            s_kend[q + 1]
        } else {
            y + 1
        }
    };
    let strip_end = |q: usize, y: u32| -> u32 {
        if y < mkd && mkd < s_start[q + 1] {
            mkd
        } else {
            s_start[q + 1]
        }
    };
    let spell = |t: u32| -> &[u8] {
        let (o, l) = g_spell[t as usize];
        &pool[o as usize..(o + l) as usize]
    };
    // walk tokens in order; each token's segments are contiguous in by_byte
    let l2 = std::cell::Cell::new(0u64);
    let mut bi = 0usize;
    for t in 0..ngroups as u32 {
        // collect this token's kept rows' ranks into chains of consecutive occurrences
        chain.clear();
        // lfd of the first occurrence of the current chain
        let mut chain_lfd = 0u32;
        let flush = |chain: &mut Vec<u32>,
                     chain_lfd: u32,
                     inline16: &mut Vec<[u8; INLINE]>,
                     lens: &mut Vec<u8>,
                     spelling: &mut Vec<u8>,
                     path: &mut Vec<u32>,
                     token_code: &mut Vec<u32>,
                     next: &mut Vec<u32>,
                     code: &mut Vec<u32>| {
            let e = chain.len();
            let mut a = 0usize;
            while a < e {
                let mut width = (e - a) as u32;
                let mut y = chain_lfd + a as u32;
                path.clear();
                let mut q = seg_of(y);
                while !kept_at(q, y) {
                    width = width.min(strip_end(q, y) - y);
                    path.push(s_tok[q]);
                    l2.set(l2.get() + 1);
                    y = s_lfd[q] + (y - s_start[q]);
                    q = seg_of(y);
                }
                width = width.min(kept_end(q, y) - y);
                let cd = if path.is_empty() {
                    let lit = g_lit[t as usize];
                    if lit != u16::MAX {
                        u32::from(lit)
                    } else {
                        if token_code[t as usize] == u32::MAX {
                            let w = spell(t);
                            token_code[t as usize] = add(
                                &mut |sp: &mut Vec<u8>| sp.extend_from_slice(w),
                                w.len(),
                                inline16,
                                lens,
                                spelling,
                            );
                        }
                        token_code[t as usize]
                    }
                } else {
                    let len: usize = path
                        .iter()
                        .map(|&s| g_spell[s as usize].1 as usize)
                        .sum::<usize>()
                        + g_spell[t as usize].1 as usize;
                    let p: &Vec<u32> = path;
                    add(
                        &mut |sp: &mut Vec<u8>| {
                            for &s in p.iter().rev() {
                                sp.extend_from_slice(spell(s));
                            }
                            sp.extend_from_slice(spell(t));
                        },
                        len,
                        inline16,
                        lens,
                        spelling,
                    )
                };
                let rz = rank_in(q, y);
                for lane in 0..width {
                    let z = (rz + lane) as usize;
                    next[z] = chain[a + lane as usize];
                    code[z] = cd;
                }
                a += width as usize;
            }
            chain.clear();
        };
        let mut expect = u32::MAX; // lfd of the next occurrence of t
        while bi < nseg && s_tok[by_byte[bi] as usize] == t {
            let q = by_byte[bi] as usize;
            let (a, b) = (s_start[q], s_start[q + 1]);
            let l0 = s_lfd[q];
            if b - a <= 16 {
                if l0 != expect {
                    flush(
                        chain,
                        chain_lfd,
                        &mut inline16,
                        &mut lens,
                        &mut spelling,
                        path,
                        token_code,
                        next,
                        code,
                    );
                    chain_lfd = l0;
                }
                for y in a..b {
                    chain.push(s_kbase[q] + (y - a));
                }
                expect = l0 + (b - a);
            } else {
                // only the mark (if here) is kept; the occurrences before and after break chains
                if a <= mkd && mkd < b {
                    let lm = l0 + (mkd - a);
                    if lm != expect {
                        flush(
                            chain,
                            chain_lfd,
                            &mut inline16,
                            &mut lens,
                            &mut spelling,
                            path,
                            token_code,
                            next,
                            code,
                        );
                        chain_lfd = lm;
                    }
                    chain.push(s_kbase[q]);
                    expect = if mkd + 1 == b { lm + 1 } else { u32::MAX };
                } else {
                    expect = u32::MAX;
                }
            }
            bi += 1;
        }
        flush(
            chain,
            chain_lfd,
            &mut inline16,
            &mut lens,
            &mut spelling,
            path,
            token_code,
            next,
            code,
        );
    }
    stat(5, l2.get());
    stat(7, u64::from(m));
    if next.iter().any(|&nx| nx == u32::MAX) {
        return None;
    }
    // ---- mark: the walk must begin exactly at p, d forward bytes after the D-mark
    let word =
        |c: u32, inline16: &Vec<[u8; INLINE]>, lens: &Vec<u8>, spelling: &Vec<u8>| -> Vec<u8> {
            let c = c as usize;
            if lens[c] == LONG {
                let v = inline16[c];
                let a = u32::from_le_bytes(v[0..4].try_into().unwrap()) as usize;
                let b = u32::from_le_bytes(v[4..8].try_into().unwrap()) as usize;
                spelling[a..b].to_vec()
            } else {
                inline16[c][..usize::from(lens[c])].to_vec()
            }
        };
    let mut mark = rank_in(mseg, mkd);
    if d > 0 {
        let (mut at, mut j) = (0usize, mark);
        loop {
            let (nx, cd) = (next[j as usize], code[j as usize]);
            let w = word(cd, &inline16, &lens, &spelling);
            if at + w.len() > d {
                let o = d - at;
                if o == 0 {
                    mark = j;
                } else {
                    let v = m;
                    let (w1, w2) = (w[..o].to_vec(), w[o..].to_vec());
                    let c1 = add(
                        &mut |sp: &mut Vec<u8>| sp.extend_from_slice(&w1),
                        w1.len(),
                        &mut inline16,
                        &mut lens,
                        &mut spelling,
                    );
                    let c2 = add(
                        &mut |sp: &mut Vec<u8>| sp.extend_from_slice(&w2),
                        w2.len(),
                        &mut inline16,
                        &mut lens,
                        &mut spelling,
                    );
                    next[j as usize] = v;
                    code[j as usize] = c1;
                    next.push(nx);
                    code.push(c2);
                    m += 1;
                    mark = v;
                }
                break;
            }
            at += w.len();
            j = nx;
            if at > n {
                return None;
            }
        }
    }
    let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
    if m < 256 || inline16.len() - 1 > (((u32::MAX >> 1) >> bits) as usize) {
        return None;
    }
    let edges = next
        .iter()
        .zip(code.iter())
        .map(|(&nx, &cd)| nx | (cd << bits))
        .collect();
    Some(construction::Substitute {
        m,
        mark,
        bits,
        edges,
        spelling,
        inline16,
        lens,
    })
}

#[inline(always)]
fn first_kept_at(s_start: &[u32], q: usize, mkd: u32) -> bool {
    s_start[q + 1] - s_start[q] <= 16 || s_start[q] == mkd
}

fn add(
    w: &mut dyn FnMut(&mut Vec<u8>),
    len: usize,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let mut v = [0u8; INLINE];
    if len <= INLINE {
        let at = spelling.len();
        w(spelling);
        v[..len].copy_from_slice(&spelling[at..]);
        spelling.truncate(at);
        lens.push(len as u8);
    } else {
        let st = spelling.len() as u32;
        w(spelling);
        v[..4].copy_from_slice(&st.to_le_bytes());
        v[4..8].copy_from_slice(&(spelling.len() as u32).to_le_bytes());
        lens.push(LONG);
    }
    inline16.push(v);
    (inline16.len() - 1) as u32
}
