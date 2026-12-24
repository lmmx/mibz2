//! Full paid site at the actual 10T Open constructor. The live test runs
//! direct with a single worker for deterministic blocks on this VM.
#![forbid(unsafe_code)]
use super::{Counts, Kernel, LONG};
use crate::placed::contiguous;
use std::{
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};

const F: bool = !cfg!(back_chain);
static MODE: AtomicUsize = AtomicUsize::new(0);
static INDEX: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, PartialEq)]
struct Signature {
    ranks: [u32; 257],
    cursors: [usize; 256],
    nodes: usize,
    steps: usize,
    bands: Vec<u64>,
    widths: Vec<u8>,
    dictionary: Vec<[u8; 16]>,
    long: Vec<u8>,
    raw: usize,
    suffix: Vec<(u32, u32, u8, u8)>,
    interior: Vec<(u32, u32, u32)>,
}
fn snapshot(k: &Kernel, cursors: [usize; 256], t: &Counts) -> Signature {
    let meta = &k.rle_meta;
    assert!(meta.valid && !t.spirals);
    assert_eq!(k.inline16.len(), k.lens.len());
    let mut dictionary = k.inline16.clone();
    for (&len, a) in k.lens.iter().zip(&mut dictionary) {
        if len != LONG {
            a[len as usize..].fill(0);
        }
    }
    Signature {
        ranks: meta.ret_start,
        cursors,
        nodes: t.open_nodes,
        steps: t.steps,
        bands: k.bands.iter().map(|b| b.0).collect(),
        widths: k.lens.clone(),
        dictionary,
        long: k.spelling.clone(),
        raw: meta.raw_mass,
        suffix: meta
            .suffix_bands
            .iter()
            .map(|a| (a.dst, a.span, a.a, a.max_j))
            .collect(),
        interior: meta
            .interior_bands
            .iter()
            .map(|a| (a.dst, a.span, a.code))
            .collect(),
    }
}
fn check(k: &Kernel, t: &Counts, c: [usize; 256], gold: &Signature) {
    let x = snapshot(k, c, t);
    assert_eq!(x.ranks, gold.ranks);
    assert_eq!(x.cursors, gold.cursors);
    assert_eq!(
        (x.nodes, x.steps, x.raw),
        (gold.nodes, gold.steps, gold.raw)
    );
    assert!(x.bands == gold.bands);
    assert!(x.widths == gold.widths);
    assert!(x.long == gold.long);
    assert!(x.dictionary == gold.dictionary);
    assert!(x.suffix == gold.suffix && x.interior == gold.interior);
}

#[inline(never)]
pub(super) fn pair(
    k: &mut Kernel,
    ns: usize,
    n: u32,
    thin: &[u32; 256],
    stats: &mut Counts,
    tail: &mut [u8],
) -> [usize; 256] {
    let mode = MODE.load(Ordering::Relaxed);
    if mode == 0 || !k.rle_meta.enabled {
        return k.induced_out_scratch_flat(ns, n, thin, stats, tail);
    }
    let idx = INDEX.fetch_add(1, Ordering::Relaxed);
    let hdr = k.edges[..4 * ns].to_vec();
    let initial = *stats;
    let reset = |k: &mut Kernel| {
        k.edges[..hdr.len()].copy_from_slice(&hdr);
        k.bands.clear();
        k.spelling.clear();
    };
    let mut counts = initial;
    let c = k.induced_out_scratch_flat(ns, n, thin, &mut counts, tail);
    let gold = snapshot(k, c, &counts);

    if mode == 2 {
        let mut pairs = [[0u128; 2]; 13];
        for (r, pair) in pairs.iter_mut().enumerate() {
            for j in 0..2 {
                let arm = (r + idx + j) & 1;
                reset(k);
                let mut counts = initial;
                let start = Instant::now();
                let c = if arm == 0 {
                    k.induced_out_scratch_flat(ns, n, thin, &mut counts, tail)
                } else {
                    k.promised::<F, false>(ns, n, thin, &mut counts, tail)
                        .expect("unexpected fallback")
                        .0
                };
                black_box((
                    &c,
                    &counts,
                    &k.bands,
                    &k.spelling,
                    &k.lens,
                    &k.inline16,
                    &k.rle_meta,
                ));
                pair[arm] = start.elapsed().as_nanos();
                if r == 0 || r == 12 {
                    check(k, &counts, c, &gold);
                }
            }
        }
        let mut line = format!(
            "{idx} {n} {} {ns} {} {}",
            initial.retained,
            gold.bands.len(),
            gold.steps
        );
        for [a, b] in pairs {
            use std::fmt::Write;
            write!(&mut line, " {a} {b}").unwrap();
        }
        println!("{line}");
    }
    // Pass an actual candidate handoff to the ordinary decoder on both
    // panels. Discovery counters exist only in this untimed instance.
    reset(k);
    let (c, bill, stop) = k
        .promised::<F, true>(ns, n, thin, stats, tail)
        .unwrap_or_else(|| panic!("unexpected refusal at {idx}"));
    check(k, stats, c, &gold);
    if mode == 1 {
        let row = [
            idx,
            n as usize,
            stats.retained,
            ns,
            gold.bands.len(),
            bill.initial,
            bill.domain_gaps,
            bill.image_gaps,
            bill.steps,
            bill.top,
            bill.bottom,
            bill.ties,
            bill.same,
            bill.use_top,
            bill.final_count,
            bill.reverse_split,
            bill.adjacency,
            bill.puts,
            bill.output_owner,
            stop - 256,
            gold.raw,
            gold.widths.len(),
            gold.suffix.len(),
            gold.interior.len(),
        ];
        println!(
            "{}",
            row.iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    c
}
pub fn run(b: &[u8], mode: usize) {
    assert!(mode == 1 || mode == 2);
    let expected = crate::decode_parallel(b, 1).expect("valid comparison input");
    MODE.store(mode, Ordering::Relaxed);
    let result = contiguous::budget::attempt_budget(b, 1, contiguous::MAX_OUTPUT);
    MODE.store(0, Ordering::Relaxed);
    let (got, workers) = result.unwrap_or_else(|| (crate::decode_parallel(b, 1).unwrap(), 0));
    assert!(got == expected);
    eprintln!(
        "exact {} {} {workers} {}",
        b.len(),
        got.len(),
        INDEX.load(Ordering::Relaxed)
    );
}
