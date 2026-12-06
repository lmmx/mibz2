//! Derived-column primary-index transport against libbzip2 (registration.md, E1-E5).
#[path = "../../../../tests/common/mod.rs"]
mod common;

use common::{craft, crc32, oracle, Spec};
use derived_origptr_transport::{rebuild, unrle1, Case, Column};
use mibz2::Kernels;
use std::collections::BTreeMap;

#[derive(Default)]
struct Tally {
    blocks: u64,
    oracle_calls: u64,
    accepted: u64,
    rejected: u64,
    invalid_columns: u64,
    partial_laps: u64,
    cases: BTreeMap<Case, u64>,
}

impl Tally {
    fn line(&self, suite: &str) -> String {
        let c = |k| self.cases.get(&k).copied().unwrap_or(0);
        format!(
            "{suite}\tblocks={}\toracle_calls={}\taccepted={}\trejected={}\tinvalid_columns={}\tpartial_laps={}\tInside={}\tOutsideMeeting={}\tOutsideDisjoint={}\tAbsent={}",
            self.blocks,
            self.oracle_calls,
            self.accepted,
            self.rejected,
            self.invalid_columns,
            self.partial_laps,
            c(Case::Inside),
            c(Case::OutsideMeeting),
            c(Case::OutsideDisjoint),
            c(Case::Absent)
        )
    }
}

fn level_for(n: usize) -> u8 {
    (n.div_ceil(100_000)).clamp(1, 9) as u8
}

/// E1-E4 for one column and primary at every context in `ctxs`
fn check_block(l: &[u8], orig_ptr: usize, ctxs: &[Vec<u8>], t: &mut Tally, k: Kernels) {
    let col = Column::new(l);
    let valid = col.is_valid_bwt();
    if !valid {
        t.invalid_columns += 1;
    }
    if orig_ptr < l.len() {
        let cyc = col
            .cycles()
            .into_iter()
            .find(|c| c.contains(&(orig_ptr as u32)))
            .unwrap();
        if l.len() % cyc.len() != 0 {
            t.partial_laps += 1;
        }
    }
    t.blocks += 1;
    let mut first: Option<Option<Vec<u8>>> = None;
    for w in ctxs {
        let got = rebuild(&col, w, orig_ptr)
            .unwrap_or_else(|v| panic!("E3 {v:?}: l={l:?} orig_ptr={orig_ptr} w={w:?}"));
        let walked = got.as_ref().map(|r| r.walked.clone());
        if let Some(r) = &got {
            *t.cases.entry(r.case).or_default() += 1;
            // E4: the fallback only on columns no block has
            assert!(
                !(valid && r.case == Case::OutsideDisjoint),
                "E4: disjoint on a valid column l={l:?} orig_ptr={orig_ptr} w={w:?}"
            );
            // E2: the plain walk
            assert_eq!(
                r.walked,
                col.walk(orig_ptr),
                "E2: l={l:?} orig_ptr={orig_ptr} w={w:?}"
            );
        }
        match &first {
            None => first = Some(walked),
            Some(f) => assert_eq!(*f, walked, "contexts disagree l={l:?} w={w:?}"),
        }
    }
    // E1: one stream, its CRCs from the derived path's own output
    let derived = first.unwrap().and_then(|w| unrle1(&w));
    assert_eq!(
        derived,
        common::reference(l, orig_ptr as u32),
        "reference l={l:?} orig_ptr={orig_ptr}"
    );
    let crc = derived.as_deref().map(crc32).unwrap_or(0);
    let mut spec = Spec::of(l.to_vec(), orig_ptr as u32);
    spec.crc = Some(crc);
    let stream = craft(level_for(l.len()), &[spec], None);
    t.oracle_calls += 1;
    let lib = oracle(&stream);
    match (&derived, &lib) {
        (Some(d), Ok(o)) => {
            assert_eq!(d, o, "E1 l={l:?} orig_ptr={orig_ptr}");
            t.accepted += 1;
        }
        (None, Err(_)) => t.rejected += 1,
        _ => panic!(
            "E1 disagreement: derived {:?} libbzip2 {:?} l={l:?} orig_ptr={orig_ptr}",
            derived.as_ref().map(|d| d.len()),
            lib.as_ref().map(|o| o.len())
        ),
    }
    // the repository's own decoder on the same stream, for the record
    let ours = common::ours(&stream, k).expect("panic");
    assert_eq!(ours.is_ok(), lib.is_ok(), "mibz2 vs libbzip2 acceptance");
    if let (Ok(a), Ok(b)) = (&ours, &lib) {
        assert_eq!(a, b);
    }
}

fn all_words(alpha: &[u8], len: usize) -> Vec<Vec<u8>> {
    let mut v = vec![Vec::new()];
    for _ in 0..len {
        v = v
            .into_iter()
            .flat_map(|p| {
                alpha.iter().map(move |&c| {
                    let mut q = p.clone();
                    q.push(c);
                    q
                })
            })
            .collect();
    }
    v
}

#[test]
fn s1_exhaustive() {
    let k = Kernels::detect();
    for (alpha, max) in [(&[0u8, 1][..], 10usize), (&[0u8, 1, 2][..], 6)] {
        let mut t = Tally::default();
        let mut ctxs = all_words(alpha, 1);
        ctxs.extend(all_words(alpha, 2));
        for n in 1..=max {
            for l in all_words(alpha, n) {
                for p in 0..=n {
                    check_block(&l, p, &ctxs, &mut t, k);
                }
            }
        }
        println!("{}", t.line(&format!("S1 alphabet={}", alpha.len())));
    }
}

/// A fixed-seed generator (splitmix64), so every run sees the same cases
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    /// skewed byte over an alphabet of `a`: low bytes far more common
    fn byte(&mut self, a: u64) -> u8 {
        let x = self.below(a);
        let y = self.below(a);
        x.min(y) as u8
    }
}

/// The BWT column of a block, by sorting its rotations, and the sorted position of each
/// rotation-0 copy (the rows equal to rotation 0)
fn bwt(block: &[u8]) -> (Vec<u8>, Vec<usize>) {
    let n = block.len();
    let mut rot: Vec<usize> = (0..n).collect();
    let key = |s: usize| {
        block[s..]
            .iter()
            .chain(&block[..s])
            .copied()
            .collect::<Vec<u8>>()
    };
    rot.sort_by_cached_key(|&s| key(s));
    let l = rot.iter().map(|&s| block[(s + n - 1) % n]).collect();
    let r0 = key(0);
    let copies = (0..n).filter(|&i| key(rot[i]) == r0).collect();
    (l, copies)
}

fn contexts_from(rng: &mut Rng, block: &[u8], a: u64) -> Vec<Vec<u8>> {
    let mut v = Vec::new();
    for _ in 0..4 {
        let len = 1 + rng.below(6) as usize;
        if rng.below(4) != 0 && !block.is_empty() {
            // present: a cyclic factor of the block
            let s = rng.below(block.len() as u64) as usize;
            v.push((0..len).map(|i| block[(s + i) % block.len()]).collect());
        } else {
            v.push((0..len).map(|_| rng.byte(a)).collect());
        }
    }
    v
}

#[test]
fn s2_random() {
    let k = Kernels::detect();
    let mut rng = Rng(0x6465_7269_7665_6421);
    let mut t = Tally::default();
    for i in 0..4000u64 {
        let a = [2u64, 4, 16, 256][(i % 4) as usize];
        let n = 1 + rng.below(4096) as usize;
        if i % 2 == 0 {
            // malformed in general: a random column
            let l: Vec<u8> = (0..n).map(|_| rng.byte(a)).collect();
            let p = rng.below(n as u64 + 1) as usize;
            let ctxs = contexts_from(&mut rng, &l, a);
            check_block(&l, p, &ctxs, &mut t, k);
        } else {
            // valid: the BWT of a random or periodic block, a random copy as primary
            let block: Vec<u8> = if rng.below(2) == 0 {
                (0..n).map(|_| rng.byte(a)).collect()
            } else {
                let p = 1 + rng.below(40) as usize;
                let x: Vec<u8> = (0..p).map(|_| rng.byte(a)).collect();
                let q = (n / p).clamp(2, 64);
                x.repeat(q)
            };
            let (l, copies) = bwt(&block);
            let p = copies[rng.below(copies.len() as u64) as usize];
            let ctxs = contexts_from(&mut rng, &block, a);
            check_block(&l, p, &ctxs, &mut t, k);
        }
    }
    println!("{}", t.line("S2"));
}

/// Each block of a stream as the decoder reads it: its column and primary index
fn columns(stream: &[u8], k: Kernels) -> Vec<(Vec<u8>, usize)> {
    use mibz2::stream::{Event, Scanner, SliceSource};
    let mut sc = Scanner::new(SliceSource(stream));
    let mut syms = Vec::new();
    let mut out = Vec::new();
    while let Event::Block { symbols, .. } = sc.next(std::mem::take(&mut syms)).expect("scan") {
        let mut l = Vec::new();
        let mut counts = [0u32; 256];
        mibz2::mtf::mtf(&symbols, &mut l, &mut counts, k).expect("mtf");
        out.push((l, symbols.orig_ptr as usize));
        syms = symbols.syms;
    }
    out
}

/// A word with no two equal neighbours: its powers have no run longer than two, so RLE1
/// is the identity on them
fn runless(rng: &mut Rng, len: usize, a: u64) -> Vec<u8> {
    let mut x: Vec<u8> = Vec::with_capacity(len);
    while x.len() < len {
        let c = rng.byte(a);
        if x.last() != Some(&c) {
            x.push(c);
        }
    }
    x
}

#[test]
fn s3_real_encoder() {
    let k = Kernels::detect();
    let mut rng = Rng(0x7265_616c_656e_6321);
    let mut t = Tally::default();
    // (copy index, number of copies) the encoder's primary names, on periodic blocks
    let mut copies: BTreeMap<(usize, usize), u64> = BTreeMap::new();
    let mut inputs: Vec<(Vec<u8>, bool)> = Vec::new();
    for p in 1..=40usize {
        for q in [2usize, 3, 4, 5, 7, 8, 16, 33, 64] {
            for a in [2u64, 3, 16] {
                let x = runless(&mut rng, p, a);
                inputs.push((x.repeat(q), true));
            }
        }
    }
    for i in 0..200 {
        let n = 1 + rng.below(20_000) as usize;
        let a = [2u64, 4, 64, 256][i % 4];
        inputs.push(((0..n).map(|_| rng.byte(a)).collect(), false));
    }
    let text = std::fs::read("../../../README.md").expect("README");
    inputs.push((text.clone(), false));
    inputs.push((text.repeat(3), true));
    for (data, periodic) in inputs {
        let stream = common::compress(&data, 1);
        let blocks = columns(&stream, k);
        assert_eq!(oracle(&stream).unwrap(), data);
        let mut whole = Vec::new();
        for (l, p) in &blocks {
            let col = Column::new(l);
            let walked = col.walk(*p);
            let mut ctxs: Vec<Vec<u8>> = Vec::new();
            for len in 1..=3 {
                for _ in 0..3 {
                    let s = rng.below(walked.len() as u64) as usize;
                    ctxs.push((0..len).map(|j| walked[(s + j) % walked.len()]).collect());
                }
            }
            check_block(l, *p, &ctxs, &mut t, k);
            for w in &ctxs {
                let r = rebuild(&col, w, *p).unwrap().unwrap();
                assert_ne!(r.case, Case::OutsideDisjoint);
                assert_eq!(r.walked, walked);
            }
            whole.extend(unrle1(&walked).unwrap());
            if periodic && blocks.len() == 1 {
                // equal rows are adjacent in sorted order: scan out from the primary
                let (mut lo, mut hi) = (*p, *p);
                while lo > 0 && col.walk(lo - 1) == walked {
                    lo -= 1;
                }
                while hi + 1 < l.len() && col.walk(hi + 1) == walked {
                    hi += 1;
                }
                *copies.entry((*p - lo, hi - lo + 1)).or_default() += 1;
            }
        }
        // E5: the derived path rebuilds the encoder's input
        assert_eq!(whole, data, "E5");
    }
    println!("{}", t.line("S3"));
    let c: Vec<String> = copies
        .iter()
        .map(|((a, q), n)| format!("({a},{q}):{n}"))
        .collect();
    println!("S3 copy_index_counts\t{}", c.join(" "));
}

/// The oracle is not blind: a transport off by one row or byte is caught by libbzip2's CRC
/// check (a negative control on E1, not a theorem check)
#[test]
fn negative_control() {
    use derived_origptr_transport::{Derived, DerivedDecoder};
    let mut rng = Rng(0x6e65_6763_746c_2121);
    let (mut tried, mut caught) = (0u64, 0u64);
    for i in 0..500 {
        let a = [2u64, 4, 16][i % 3];
        let n = 8 + rng.below(512) as usize;
        let block: Vec<u8> = (0..n).map(|_| rng.byte(a)).collect();
        let (l, copies) = bwt(&block);
        let p = copies[0];
        let col = Column::new(&l);
        let w = vec![block[rng.below(n as u64) as usize]];
        let d = Derived::build(&col, &w).unwrap().unwrap();
        let dec = DerivedDecoder::new(&d.l_d, &d.dict);
        let (_, pi, delta) = derived_origptr_transport::transport(&col, Some(&d), p);
        let m = d.rows.len();
        for (pi2, delta2) in [((pi + 1) % m, delta), (pi, delta + 1)] {
            let wrong = dec.spell(pi2, delta2, n);
            if wrong == col.walk(p) {
                continue;
            }
            tried += 1;
            let Some(bytes) = unrle1(&wrong) else {
                caught += 1;
                continue;
            };
            let mut spec = Spec::of(l.clone(), p as u32);
            spec.crc = Some(crc32(&bytes));
            if oracle(&craft(1, &[spec], None)).is_err() {
                caught += 1;
            }
        }
    }
    println!("negative_control\ttried={tried}\tcaught={caught}");
    assert_eq!(tried, caught);
    assert!(tried > 500);
}

/// S4: the frozen held-out Wikidata blocks (the derived-column routing registration's: the
/// 233 Open-admitted blocks of 431, the last 116), if `MIBZ2_WIKIDATA` names the corpus
#[test]
fn s4_wikidata_heldout() {
    let Ok(path) = std::env::var("MIBZ2_WIKIDATA") else {
        println!("S4\tskipped: MIBZ2_WIKIDATA unset");
        return;
    };
    let k = Kernels::detect();
    let raw = std::fs::read(&path).expect("corpus");
    let all = columns(&raw, k);
    assert_eq!(all.len(), 431);
    let primary: Vec<&(Vec<u8>, usize)> = all
        .iter()
        .filter(|(l, _)| {
            let n = l.len();
            let r = 1 + l.windows(2).filter(|p| p[0] != p[1]).count();
            n > 0 && r * 64 >= n && r * 100 < n * 21
        })
        .collect();
    assert_eq!(primary.len(), 233);
    let heldout = &primary[117..];
    assert_eq!(heldout.len(), 116);
    let mut t = Tally::default();
    for (l, p) in heldout {
        let col = Column::new(l);
        let walked = col.walk(*p);
        let mut freq: std::collections::HashMap<[u8; 3], u32> = Default::default();
        let n = walked.len();
        for i in 0..n {
            *freq
                .entry([walked[i], walked[(i + 1) % n], walked[(i + 2) % n]])
                .or_default() += 1;
        }
        let mut top: Vec<([u8; 3], u32)> = freq.into_iter().collect();
        top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut ctxs: Vec<Vec<u8>> = top.iter().take(8).map(|(g, _)| g.to_vec()).collect();
        // and the primary's own first byte, and a context absent from the block
        ctxs.push(vec![col.f[*p]]);
        ctxs.push(vec![0xff, 0x00, 0xff]);
        check_block(l, *p, &ctxs, &mut t, k);
    }
    println!("{}", t.line("S4 wikidata-heldout"));
}
