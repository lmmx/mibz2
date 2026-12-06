//! `derived_select_rle_u8` written directly from `v4d`'s surviving bands.
//!
//! Layout and consumer are copied from
//! `research/permutation-product-probes/derived-column-routing/src/main.rs`
//! (`DerivedSelectRleU8`, `consume_derived_select_rle_u8`, `PrimaryRule`); only the builder is new:
//! it takes the band pieces produced by `run_v4e_with` instead of a prebuilt derived model.

use crate::constructors::{copy_chunks_32, repeat, FlatSpanMap, INLINE32};

/// Piece code reserved for the anchor whose excursion is split at `orig_ptr` (`r_split`).
pub const WILD: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub start: u32,
    pub width: u32,
    pub code: u32,
    pub delta: u16,
}

#[derive(Clone, Copy, Debug)]
pub enum PrimaryRule {
    Inside {
        mark_r: u32,
    },
    OutsideMeeting {
        r_split: u32,
        r_dest: u32,
        s1_span: u64,
        s2_span: u64,
    },
    OutsideDisjoint {
        self_span: u64,
    },
}

#[derive(Clone, Debug)]
pub struct RleU8Map {
    pub n: usize,
    pub k: usize,
    pub rule: PrimaryRule,
    /// `off_run[r]` = within-256-block band rank of anchor `r` (`0..=255`).
    pub off_run: Vec<u8>,
    /// `[0..nblocks]`: block base + `nblocks`; `[nblocks..]`: `(code << 16) | delta` per band.
    pub table: Vec<u32>,
    /// Bands written (after merging), for the census.
    pub bands: usize,
}

impl Default for RleU8Map {
    fn default() -> Self {
        Self {
            n: 0,
            k: 0,
            rule: PrimaryRule::Inside { mark_r: 0 },
            off_run: Vec::new(),
            table: Vec::new(),
            bands: 0,
        }
    }
}

impl RleU8Map {
    pub fn clear(&mut self) {
        self.n = 0;
        self.k = 0;
        self.rule = PrimaryRule::Inside { mark_r: 0 };
        self.off_run.clear();
        self.table.clear();
        self.bands = 0;
    }

    /// Routing bytes as `derived-column-routing` counts them: band rank column, 16-bit code and
    /// 16-bit delta per band, u32 block bases, and the primary-row rule plus metadata.
    pub fn routing_bytes(&self) -> usize {
        self.off_run.len() + self.table.len() * 4 + std::mem::size_of::<PrimaryRule>() + 16
    }
}

#[inline(always)]
pub fn push_piece(pieces: &mut Vec<Piece>, start: u32, width: u32, code: u32, delta: u16) {
    if let Some(last) = pieces.last_mut() {
        if last.code == code && last.delta == delta && last.start + last.width == start {
            last.width += width;
            return;
        }
    }
    pieces.push(Piece {
        start,
        width,
        code,
        delta,
    });
}

fn word(rep: &FlatSpanMap, span: u64) -> &[u8] {
    let s = span as u32 as usize;
    &rep.spelling[s..s + (span >> 32) as usize]
}

fn is_concat(rep: &FlatSpanMap, code: u32, s1: u64, s2: u64) -> bool {
    if code == WILD {
        return false;
    }
    let w = word(rep, rep.spans[code as usize]);
    let a = word(rep, s1);
    let b = word(rep, s2);
    w.len() == a.len() + b.len() && w[..a.len()] == *a && w[a.len()..] == *b
}

/// Resolve the `r_split` wildcard piece to its derived letter (`s1 s2`, successor `r_dest`)
/// and merge it with adjacent equal-letter equal-delta pieces.
pub fn resolve_wild_pieces(pieces: &mut Vec<Piece>, rule: PrimaryRule, rep: &FlatSpanMap) {
    if let PrimaryRule::OutsideMeeting {
        r_split,
        r_dest,
        s1_span,
        s2_span,
    } = rule
    {
        let wi = pieces
            .iter()
            .position(|p| p.code == WILD)
            .expect("wildcard piece");
        let dref = (r_dest as u16).wrapping_sub(r_split as u16);
        let join_prev = wi > 0
            && pieces[wi - 1].delta == dref
            && is_concat(rep, pieces[wi - 1].code, s1_span, s2_span);
        let join_next = wi + 1 < pieces.len()
            && pieces[wi + 1].delta == dref
            && is_concat(rep, pieces[wi + 1].code, s1_span, s2_span);
        match (join_prev, join_next) {
            (true, true) => {
                let next_w = pieces[wi + 1].width;
                pieces[wi - 1].width += 1 + next_w;
                pieces.drain(wi..wi + 2);
            }
            (true, false) => {
                pieces[wi - 1].width += 1;
                pieces.remove(wi);
            }
            (false, true) => {
                pieces[wi + 1].start -= 1;
                pieces[wi + 1].width += 1;
                pieces.remove(wi);
            }
            (false, false) => {
                pieces[wi].code = 0;
                pieces[wi].delta = dref;
            }
        }
    }
}

/// Resolve the `r_split` wildcard to its derived letter (the full return word `s1 s2`, successor
/// `r_dest`), merge it with neighbours that carry the same letter and delta, then write the
/// run-coded column. Returns `false` (nothing written) when `k` or a code exceeds 16 bits.
pub fn write_rle(
    rle: &mut RleU8Map,
    pieces: &mut Vec<Piece>,
    k: u32,
    rule: PrimaryRule,
    rep: &FlatSpanMap,
) -> bool {
    if k as usize > u16::MAX as usize || rep.spans.len() > u16::MAX as usize {
        return false;
    }
    resolve_wild_pieces(pieces, rule, rep);
    let k = k as usize;
    let nblocks = k.div_ceil(256).max(1);
    rle.k = k;
    rle.rule = rule;
    rle.off_run.clear();
    rle.off_run.resize(k, 0);
    rle.table.clear();
    rle.table.resize(nblocks, 0);
    rle.table.reserve(pieces.len());
    let off_run = &mut rle.off_run;
    for (g, p) in pieces.iter().enumerate() {
        let gb = (g + nblocks) as u32;
        let s = p.start as usize;
        let e = s + p.width as usize;
        let mut r = s;
        while r < e {
            let blk = r >> 8;
            if r & 255 == 0 {
                rle.table[blk] = gb;
            }
            let lim = e.min((blk + 1) << 8);
            let off = (gb - rle.table[blk]) as u8;
            off_run[r..lim].fill(off);
            r = lim;
        }
    }
    rle.table
        .extend(pieces.iter().map(|p| (p.code << 16) | u32::from(p.delta)));
    rle.bands = pieces.len();
    true
}

/// Exact copy of `consume_derived_select_rle_u8` with the dictionary taken from `dict`.
#[inline(never)]
pub fn consume_rle_u8(rep: &RleU8Map, dict: &FlatSpanMap, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let off_run = &rep.off_run;
    let table = &rep.table;
    let spans = &dict.spans;
    let spelling = &dict.spelling;

    match rep.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as usize;
            let stop = r;
            for _ in 0..rep.k {
                let g = table[r >> 8] as usize + usize::from(off_run[r]);
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at >= n {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32(
                spelling,
                s2_span as u32 as usize,
                (s2_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_dest as usize;
            let stop = r_split as usize;
            for _ in 0..rep.k {
                if r == stop || at >= n {
                    break;
                }
                let g = table[r >> 8] as usize + usize::from(off_run[r]);
                let e = table[g];
                let sp = spans[(e >> 16) as usize];
                r = (r as u16).wrapping_add(e as u16) as usize;
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
            if r == stop && at < n {
                copy_chunks_32(
                    spelling,
                    s1_span as u32 as usize,
                    (s1_span >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}
