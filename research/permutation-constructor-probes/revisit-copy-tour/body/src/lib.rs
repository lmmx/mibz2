#![forbid(unsafe_code)]
//! The online revisit-copy tour: exact inverse BWT from the last column and the primary row,
//! with no elimination, no links table and no word tape.
//!
//! The tour starts at the primary row and spells text in order. A retained row's first visit
//! walks its word through the strips one run piece at a time. On the way every row it meets
//! starts an itinerary class: the rows that pass the same pieces up to the next retained row.
//! A class is an interval (`Itinerary.lean`), found after the walk by intersecting the pieces'
//! bounds from the end. A later visit to a known band, or a walk that meets a known strip class,
//! copies the class's earlier output and resumes at its exit plus the row offset.
//!
//! Retained rows and strips are Open's: maximal runs wider than 16, cut at the primary row.

const LIMIT: usize = 16;

#[derive(Default, Debug, Clone, Copy)]
pub struct Stats {
    pub first_visits: u64,
    pub walked: u64,
    pub band_copies: u64,
    pub class_copies: u64,
}

/// A run piece in F order: rows `[f, f + w)` of the first column map onto rows `[s, s + w)`
/// of the last, whose byte is `c`. `base` is the retained rank of row `s` for a thin run.
#[derive(Clone, Copy, Default)]
struct Piece {
    f: u32,
    s: u32,
    w: u32,
    base: u32,
    c: u8,
    thin: bool,
}

#[derive(Clone, Copy)]
struct Class {
    end: u32, // one past the last row of the class
    y0: u32,  // the walked row
    o0: u32,  // its output position
    len: u32, // bytes to the exit
    e0: u32,  // its exit rank
}

#[derive(Clone, Copy, Default)]
struct Band {
    k0: u32,
    o0: u32,
    len: u32,
    e0: u32,
}

#[derive(Default)]
pub struct Scratch {
    pieces: Vec<Piece>,
    bits: Vec<u64>,
    cum: Vec<u32>,
    row_of_rank: Vec<u32>,
    piece_of_rank: Vec<u32>,
    vband: Vec<u32>,
    bands: Vec<Band>,
    cst: Vec<u64>,
    cid: Vec<u32>,
    classes: Vec<Class>,
    path: Vec<(u32, i64, i64)>,
    class_first: Vec<u32>,
}

/// v2 (the registered rescue): an n-entry class map written over every new class's rows
pub const V2: bool = true;

impl Scratch {
    #[inline]
    fn piece_at(&self, y: u32) -> usize {
        let w = (y >> 6) as usize;
        let mask = u64::MAX >> (63 - (y & 63));
        (self.cum[w] + (self.bits[w] & mask).count_ones()) as usize - 1
    }

    /// the known class holding strip row `z` of the strip starting at row `lo`
    #[inline]
    fn known(&self, z: u32, lo: u32) -> Option<usize> {
        let mut w = (z >> 6) as usize;
        let mut bits = self.cst[w] & (u64::MAX >> (63 - (z & 63)));
        let lw = (lo >> 6) as usize;
        loop {
            if bits != 0 {
                let a = (w as u32) * 64 + 63 - bits.leading_zeros();
                if a < lo {
                    return None;
                }
                let c = self.cid[a as usize] as usize - 1;
                return if self.classes[c].end > z { Some(c) } else { None };
            }
            if w == lw || w == 0 {
                return None;
            }
            w -= 1;
            bits = self.cst[w];
        }
    }
}

/// The block's pre-RLE1 bytes into `out`, from its last column `l` and primary row `p`
pub fn invert(l: &[u8], p: usize, s: &mut Scratch, out: &mut Vec<u8>) -> Stats {
    let n = l.len();
    assert!(p < n);
    let mut st = Stats::default();
    // run pieces in last-column order, the thick run holding p cut there
    let mut cnt = [0u32; 256];
    for &b in l {
        cnt[b as usize] += 1;
    }
    let mut start = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        start[c] = acc;
        acc += cnt[c];
    }
    let mut seen = start;
    s.pieces.clear();
    let mut m = 0u32;
    let mut i = 0usize;
    let mut push = |pieces: &mut Vec<Piece>, s0: usize, w: usize, c: u8, thin: bool, m: &mut u32| {
        let f = seen[c as usize];
        seen[c as usize] += w as u32;
        pieces.push(Piece { f, s: s0 as u32, w: w as u32, base: *m, c, thin });
        if thin {
            *m += w as u32;
        }
    };
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        let w = j - i;
        if w > LIMIT && (i..j).contains(&p) {
            if p > i {
                push(&mut s.pieces, i, p - i, c, false, &mut m);
            }
            push(&mut s.pieces, p, 1, c, true, &mut m);
            if p + 1 < j {
                push(&mut s.pieces, p + 1, j - p - 1, c, false, &mut m);
            }
        } else {
            push(&mut s.pieces, i, w, c, w <= LIMIT, &mut m);
        }
        i = j;
    }
    let m = m as usize;
    // retained ranks: their rows and pieces (in last-column order for now)
    s.row_of_rank.clear();
    s.row_of_rank.resize(m, 0);
    s.piece_of_rank.clear();
    s.piece_of_rank.resize(m, 0);
    // pieces into F order: a stable counting sort by byte
    let mut slot = start; // reuse as counts of pieces per byte
    let mut pc = [0u32; 257];
    for q in &s.pieces {
        pc[q.c as usize + 1] += 1;
    }
    for c in 0..256 {
        pc[c + 1] += pc[c];
        slot[c] = pc[c];
    }
    let np = s.pieces.len();
    let mut fo = vec![Piece::default(); np];
    for q in &s.pieces {
        let k = slot[q.c as usize] as usize;
        slot[q.c as usize] += 1;
        fo[k] = *q;
        if q.thin {
            for r in 0..q.w {
                s.row_of_rank[(q.base + r) as usize] = q.s + r;
                s.piece_of_rank[(q.base + r) as usize] = k as u32;
            }
        }
    }
    std::mem::swap(&mut s.pieces, &mut fo);
    // piece starts as a bitmap over F rows, with counts before each word
    let words = n.div_ceil(64);
    s.bits.clear();
    s.bits.resize(words, 0);
    for q in &s.pieces {
        s.bits[(q.f >> 6) as usize] |= 1 << (q.f & 63);
    }
    s.cum.clear();
    s.cum.reserve(words);
    let mut a = 0u32;
    for &b in &s.bits {
        s.cum.push(a);
        a += b.count_ones();
    }
    // known bands by retained rank, known strip classes by their first row
    s.vband.clear();
    s.vband.resize(m, 0);
    s.bands.clear();
    s.cst.clear();
    s.cst.resize(words, 0);
    s.cid.clear();
    s.cid.resize(n, 0);
    s.classes.clear();
    s.class_first.clear();
    out.clear();
    out.reserve(n);
    // the tour, from the primary row
    let p_rank = {
        let q = s.pieces.iter().find(|q| q.thin && q.s as usize == p && q.w == 1)
            .or_else(|| s.pieces.iter().find(|q| q.thin && (q.s as usize..(q.s + q.w) as usize).contains(&p)))
            .unwrap();
        q.base + (p as u32 - q.s)
    };
    let mut k = p_rank;
    while out.len() < n {
        let b = s.vband[k as usize];
        if b != 0 {
            let bd = s.bands[b as usize - 1];
            let o = bd.o0 as usize;
            out.extend_from_within(o..o + bd.len as usize);
            k = bd.e0 + (k - bd.k0);
            st.band_copies += 1;
            continue;
        }
        st.first_visits += 1;
        let o = out.len() as u32;
        let x = s.row_of_rank[k as usize];
        // the run x lies in (its last-column piece) bounds the band
        let own = {
            let q = s.pieces[s.piece_of_rank[k as usize] as usize];
            (q.s as i64 - x as i64, (q.s + q.w) as i64 - 1 - x as i64)
        };
        s.path.clear();
        let mut y = x;
        let mut own_c = own;
        let (exit, tail): (u32, Option<(i64, i64)>) = loop {
            let qi = s.piece_at(y);
            let q = s.pieces[qi];
            let cons = (
                own_c.0.max(q.f as i64 - y as i64),
                own_c.1.min((q.f + q.w) as i64 - 1 - y as i64),
            );
            s.path.push((y, cons.0, cons.1));
            out.push(q.c);
            st.walked += 1;
            let z = q.s + (y - q.f);
            if q.thin {
                break (q.base + (z - q.s), None);
            }
            let kc = if V2 { s.known_v2(z) } else { s.known(z, q.s) };
            if let Some(c) = kc {
                let cl = s.classes[c];
                let so = cl.o0 as usize;
                out.extend_from_within(so..so + cl.len as usize);
                st.class_copies += 1;
                let a = if V2 { s.class_first[c] } else { s.class_start(c, z, q.s) };
                break (cl.e0 + (z - cl.y0), Some((a as i64 - z as i64, cl.end as i64 - 1 - z as i64)));
            }
            own_c = (q.s as i64 - z as i64, (q.s + q.w) as i64 - 1 - z as i64);
            y = z;
        };
        // classes from the end: every walked row's extent is its constraints and all later ones
        let total = out.len() as u32 - o;
        let (mut lo, mut hi) = tail.unwrap_or((i64::MIN, i64::MAX));
        for t in (0..s.path.len()).rev() {
            let (yt, l0, h0) = s.path[t];
            lo = lo.max(l0);
            hi = hi.min(h0);
            let e = (exit as i64) - 0; // exit rank of the walked row itself
            if t == 0 {
                let k0 = k as i64;
                let id = s.bands.len() as u32 + 1;
                s.bands.push(Band { k0: k, o0: o, len: total, e0: e as u32 });
                for r in (k0 + lo)..=(k0 + hi) {
                    debug_assert_eq!(s.vband[r as usize], 0);
                    s.vband[r as usize] = id;
                }
            } else {
                let a = (yt as i64 + lo) as u32;
                let id = s.classes.len() as u32 + 1;
                s.classes.push(Class {
                    end: (yt as i64 + hi + 1) as u32,
                    y0: yt,
                    o0: o + t as u32,
                    len: total - t as u32,
                    e0: e as u32,
                });
                if V2 {
                    let b = (yt as i64 + hi + 1) as usize;
                    s.cid[a as usize..b].fill(id);
                    s.class_first.push(a);
                } else {
                    debug_assert_eq!(s.cid[a as usize], 0);
                    s.cid[a as usize] = id;
                    s.cst[(a >> 6) as usize] |= 1 << (a & 63);
                }
            }
        }
        k = exit;
    }
    assert_eq!(out.len(), n, "exact length");
    assert_eq!(k, p_rank, "the tour closes at the primary");
    st
}

impl Scratch {
    #[inline]
    fn known_v2(&self, z: u32) -> Option<usize> {
        let c = self.cid[z as usize];
        if c != 0 { Some(c as usize - 1) } else { None }
    }

    /// the first row of class `c`, found as the nearest start at or below `z`
    fn class_start(&self, _c: usize, z: u32, lo: u32) -> u32 {
        let mut w = (z >> 6) as usize;
        let mut bits = self.cst[w] & (u64::MAX >> (63 - (z & 63)));
        loop {
            if bits != 0 {
                return (w as u32) * 64 + 63 - bits.leading_zeros();
            }
            debug_assert!(w > (lo >> 6) as usize);
            w -= 1;
            bits = self.cst[w];
        }
    }
}
