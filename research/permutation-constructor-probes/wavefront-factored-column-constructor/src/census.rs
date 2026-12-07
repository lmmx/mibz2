//! Stage 0 of `registration.md`: are `v4d`'s surviving Side-0 bands the derived column's F-bands,
//! up to the primary-row handling? The reference is built independently of `v4d`, from
//! `v0_fl_chase`'s per-anchor map on `A`, with the primary row undone as
//! `derived-column-routing` defines it.

use crate::constructors::{construct_v0_fl_chase, ConstructScratch, FlatSpanMap};
use crate::endpoint_v4b::construct_v4e_bands_rle_u8;
use crate::rle::{consume_rle_u8, PrimaryRule};

/// Synthetic fixtures copied verbatim from
/// `research/permutation-product-probes/derived-column-routing/src/main.rs`
/// (`run_synthetic_exactness`): 8 base texts, 4 primary-row constructions, 3 multi-cycle eBWTs.
pub fn synthetic15() -> Vec<(String, Vec<u8>, usize)> {
    let mut fixtures: Vec<(String, Vec<u8>, usize)> = Vec::new();
    let base_texts: Vec<(&str, Vec<u8>)> = vec![
        ("n1", b"a".to_vec()),
        ("n2", b"ab".to_vec()),
        ("periodic_16", b"abacabacabacabac".to_vec()),
        ("periodic_256", b"abac".repeat(64)),
        (
            "run_heavy",
            [
                vec![b'a'; 128],
                vec![b'b'; 96],
                vec![b'c'; 64],
                b"xyz".to_vec(),
            ]
            .concat(),
        ),
        (
            "json_rep",
            br#"{"id":"Q42","claims":{"P31":"Q5","P106":"Q36180"}}"#.repeat(16),
        ),
        {
            let mut dense = Vec::with_capacity(2048);
            let mut st = 0x1234_5678u32;
            for _ in 0..2048 {
                st = st.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                dense.push((st >> 24) as u8);
            }
            ("dense_lcg", dense)
        },
        {
            let mut lb = Vec::new();
            for len in 1..=96usize {
                lb.extend_from_slice(b"###");
                for k in 0..len {
                    lb.push(b'a' + ((len + k) % 26) as u8);
                }
            }
            ("long_boundary", lb)
        },
    ];
    for (name, text) in base_texts {
        let (l, orig_ptr) = bwt_forward_text(&text);
        fixtures.push((name.to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"abc1abc2abc3abc4abc5abc6abc7abc8abc9");
        fixtures.push(("case1_inside".to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"!zzzabc1abc2abc3abc4abc5abc6abc7abc8");
        fixtures.push(("case2_outside_before".to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"~zzzabc1abc2abc3abc4abc5abc6abc7abc8");
        fixtures.push(("case2_outside_after".to_string(), l, orig_ptr));
    }
    {
        let (l, orig_ptr) = bwt_forward_text(b"xyzabc");
        fixtures.push(("case2_single_hit".to_string(), l, orig_ptr));
    }
    {
        let (l, starts) =
            ebwt_multi_cycle(&[b"abc1abc2abc3abc4abc5abc6abc7abc8", b"defghijklmnop"]);
        fixtures.push((
            "case3_multicycle_disjoint".to_string(),
            l.clone(),
            starts[1],
        ));
        fixtures.push(("multicycle_meeting".to_string(), l, starts[0]));
    }
    {
        let (l, starts) = ebwt_multi_cycle(&[b"abc1abc2abc3abc4", b"abc5abc6abc7xyz"]);
        fixtures.push(("multicycle_both_hit".to_string(), l, starts[1]));
    }
    fixtures
}

fn bwt_forward_text(text: &[u8]) -> (Vec<u8>, usize) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for off in 0..n {
            let ca = text[(a + off) % n];
            let cb = text[(b + off) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0usize;
    for (idx, &rot) in rots.iter().enumerate() {
        if rot == 0 {
            orig_ptr = idx;
        }
        l.push(text[(rot + n - 1) % n]);
    }
    (l, orig_ptr)
}

fn ebwt_multi_cycle(texts: &[&[u8]]) -> (Vec<u8>, Vec<usize>) {
    let mut rots: Vec<(usize, usize)> = Vec::new();
    for (ti, t) in texts.iter().enumerate() {
        for off in 0..t.len() {
            rots.push((ti, off));
        }
    }
    let max_cmp = texts.iter().map(|t| t.len()).max().unwrap_or(1) * 2 + 4;
    rots.sort_by(|&(ta, oa), &(tb, ob)| {
        let a = texts[ta];
        let b = texts[tb];
        for step in 0..max_cmp {
            let ca = a[(oa + step) % a.len()];
            let cb = b[(ob + step) % b.len()];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        (ta, oa).cmp(&(tb, ob))
    });
    let mut l = Vec::with_capacity(rots.len());
    let mut starts = vec![0usize; texts.len()];
    for (idx, &(ti, off)) in rots.iter().enumerate() {
        let t = texts[ti];
        if off == 0 {
            starts[ti] = idx;
        }
        l.push(t[(off + t.len() - 1) % t.len()]);
    }
    (l, starts)
}

#[derive(Default, Clone, Debug)]
pub struct CensusRow {
    pub case: &'static str,
    pub m: usize,
    pub k: usize,
    pub bands_v4d: usize,
    pub bands_a_max: usize,
    pub r_d: usize,
    pub d_orig: i64,
    pub d_split: i64,
    pub d_merge: i64,
    pub d_nonmax: i64,
    pub residue: i64,
    pub split_band_width: usize,
    pub split_word_unique: bool,
    pub v4e_bands: usize,
    pub canonical_equal: bool,
    pub decode_exact: bool,
    pub declined: bool,
}

fn word_of(map: &FlatSpanMap, code: usize) -> &[u8] {
    let sp = map.spans[code];
    let s = sp as u32 as usize;
    &map.spelling[s..s + (sp >> 32) as usize]
}

fn edge_of(map: &FlatSpanMap, u: usize) -> (u32, usize) {
    let mask = (1u32 << map.bits) - 1;
    let e = map.edges[u];
    let code = if map.extra.is_empty() {
        (e >> map.bits) as usize
    } else {
        map.extra[u] as usize
    };
    (e & mask, code)
}

/// Maximal bands of a per-anchor `(next, word)` sequence: equal word, `next` advancing by one.
fn maximal_bands<W: PartialEq>(next: &[u32], word: &[W]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut s = 0usize;
    for i in 1..=next.len() {
        if i == next.len() || word[i] != word[i - 1] || next[i] != next[i - 1].wrapping_add(1) {
            out.push((s, i - s));
            s = i;
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn census_block(
    records: &[u16],
    n: usize,
    p: u32,
    walked: &[u8],
    scratch: &mut ConstructScratch,
    v4e_map: &mut FlatSpanMap,
    v0_map: &mut FlatSpanMap,
    raw: &mut Vec<[u32; 4]>,
    out: &mut Vec<u8>,
) -> CensusRow {
    let mut row = CensusRow::default();
    raw.clear();
    let cs =
        construct_v4e_bands_rle_u8(records, n, p, false, scratch, v4e_map, Some(raw)).expect("v4e");
    if cs.declined {
        row.declined = true;
        return row;
    }
    let v0 = construct_v0_fl_chase(records, n, p, false, scratch, v0_map).expect("v0");
    assert!(!v0.declined);
    assert_eq!((v0_map.l3, v0_map.r3), (v4e_map.l3, v4e_map.r3), "interval");
    let (l3, r3) = (v0_map.l3, v0_map.r3);
    let m = v0_map.edges.len();
    let mark = v0_map.mark as usize;
    let outside = p < l3 || p >= r3;
    let shift = usize::from(outside && p < l3);
    let k = (r3 - l3) as usize;
    row.m = m;
    row.k = k;
    row.bands_v4d = raw.len();

    // Per-anchor map on A from the independent reference, words compared by bytes.
    let mut next_a = Vec::with_capacity(m);
    let mut word_a: Vec<&[u8]> = Vec::with_capacity(m);
    for u in 0..m {
        let (nx, c) = edge_of(v0_map, u);
        next_a.push(nx);
        word_a.push(word_of(v0_map, c));
    }
    // v4d bands expand to exactly the same per-anchor map.
    let mut pos = 0usize;
    for &[s, w, dst, code] in raw.iter() {
        assert_eq!(s as usize, pos, "v4d bands not contiguous");
        let wd = word_of(v4e_map, code as usize);
        for j in 0..w as usize {
            assert_eq!(next_a[pos + j], dst + j as u32, "v4d successor");
            assert_eq!(word_a[pos + j], wd, "v4d word");
        }
        pos += w as usize;
    }
    assert_eq!(pos, m);
    let a_bands = maximal_bands(&next_a, &word_a);
    row.bands_a_max = a_bands.len();
    row.d_nonmax = row.bands_v4d as i64 - row.bands_a_max as i64;

    // Reference derived column on I: undo the primary row.
    let mut concat: Vec<u8> = Vec::new();
    let mut r_split: Option<usize> = None;
    let mut next_i: Vec<u32> = Vec::with_capacity(k);
    let mut word_i: Vec<&[u8]> = Vec::with_capacity(k);
    if !outside {
        row.case = "Inside";
        next_i.extend_from_slice(&next_a);
        word_i.extend_from_slice(&word_a);
    } else {
        let d2 = next_a[mark] as usize;
        let disjoint = d2 == mark;
        row.case = if disjoint {
            "OutsideDisjoint"
        } else {
            "OutsideMeeting"
        };
        let split_a = if disjoint {
            None
        } else {
            (0..m).find(|&u| u != mark && next_a[u] as usize == mark)
        };
        if let Some(sa) = split_a {
            concat.extend_from_slice(word_a[sa]);
            concat.extend_from_slice(word_a[mark]);
        }
        for u in 0..m {
            if u == mark {
                continue;
            }
            let (nx, wd) = if Some(u) == split_a {
                r_split = Some(u - if u > mark { shift } else { 0 });
                (d2, None)
            } else {
                (next_a[u] as usize, Some(word_a[u]))
            };
            next_i.push((nx - if nx > mark { shift } else { 0 }) as u32);
            word_i.push(wd.unwrap_or(&concat[..]));
        }
    }
    assert_eq!(next_i.len(), k);
    // Borrow fix-up: the wildcard row points at `concat`.
    let ref_bands = maximal_bands(&next_i, &word_i);
    row.r_d = ref_bands.len();

    // Decompose bands_A - r_D.
    if outside {
        row.d_orig = 1;
        // Joins on A: how many neighbours the mark anchor and the r_split anchor share a band with.
        let mut bid = vec![0usize; m];
        for (i, &(s, w)) in a_bands.iter().enumerate() {
            bid[s..s + w].fill(i);
        }
        let joins = |u: usize| -> i64 {
            i64::from(u > 0 && bid[u - 1] == bid[u]) + i64::from(u + 1 < m && bid[u + 1] == bid[u])
        };
        let mut d_merge = joins(mark);
        if let Some(rs) = r_split {
            let (bs, bw) = *ref_bands
                .iter()
                .find(|&&(s, w)| s <= rs && rs < s + w)
                .unwrap();
            row.split_band_width = bw;
            row.split_word_unique = word_i.iter().filter(|w| **w == &concat[..]).count() == 1;
            row.d_split = if bw == 1 {
                0
            } else if rs == bs || rs == bs + bw - 1 {
                1
            } else {
                2
            };
            let sa = rs + shift;
            d_merge += joins(sa);
            if sa.abs_diff(mark) == 1 && bid[sa] == bid[mark] {
                d_merge -= 1;
            }
        }
        row.d_merge = d_merge;
    }
    row.residue =
        (row.bands_a_max as i64 - row.r_d as i64) - (row.d_orig + row.d_split - row.d_merge);

    // Canonical equality: v4e's pieces against the reference F-bands (start, width, delta, word).
    let pieces = &scratch.v4b.pieces;
    row.v4e_bands = pieces.len();
    let mut eq = pieces.len() == ref_bands.len();
    if eq {
        for (pc, &(s, w)) in pieces.iter().zip(ref_bands.iter()) {
            let dref = (next_i[s] as u16).wrapping_sub(s as u16);
            let lone_wild = w == 1 && Some(s) == r_split;
            if pc.start as usize != s
                || pc.width as usize != w
                || pc.delta != dref
                || (!lone_wild && word_of(v4e_map, pc.code as usize) != word_i[s])
            {
                eq = false;
                break;
            }
        }
    }
    row.canonical_equal = eq;
    if let (PrimaryRule::OutsideMeeting { r_split: rs, .. }, Some(rr)) = (scratch.rle.rule, r_split)
    {
        assert_eq!(rs as usize, rr);
    }
    consume_rle_u8(&scratch.rle, v4e_map, out);
    row.decode_exact = out.as_slice() == walked;
    row
}
