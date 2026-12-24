//! Local kernel screen, never a public performance claim.
#![forbid(unsafe_code)]
mod eliminate;
mod phrase;

use mibz2::{
    runs::{self, Runs},
    stream::{Event, Scanner, SliceSource},
    zipper::Zipper,
    Kernels, PassProbe,
};
use phrase::{construct, ARMS};
use std::{hint::black_box, time::Instant};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let path = &args[1];
    let choice = if args[2] == "zipper" { 1 } else { 7 };
    let data = std::fs::read(path).unwrap();
    let k = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut probe = PassProbe::default();
    let mut r = Runs::default();
    let mut z = Zipper::default();
    let mut open = 0;
    let mut syms = Vec::new();
    println!("block\tsplit\tround\tfirst\trecords\truns\tspans\tdemand\tfragments\tlive_bytes\tpass1_ns\tzip_ns");
    while let Event::Block {
        index, symbols: b, ..
    } = scanner.next(syms).unwrap()
    {
        let n = runs::front(&b, &mut r, k).unwrap();
        let recs = r.records();
        if runs::takes_runs(&b) && recs.len() * 64 >= n && recs.len() * 100 < n * 21 {
            let p = b.orig_ptr;
            let id = construct(recs, p as usize, ARMS[0]);
            let ctrl = eliminate::measure(&id);
            if recs.len() * 10 >= n && (ctrl.m > (n * 27 / 100).min(256000) || ctrl.strips > 16384)
            {
                syms = b.syms;
                continue;
            }
            let reference = construct(recs, p as usize, ARMS[choice]);
            assert!(reference.work.largest > 0 && ARMS[choice].arm.ends_with('+'));
            let counts = r.phrase_counts();
            assert_eq!(counts.iter().sum::<u32>() as usize, n);
            probe.setup(recs, n);
            let split = if open < 117 { "train" } else { "hold" };
            // Both warm before any observations. Validate the *timed*
            // representation against the hash-based word oracle.
            let check = |zip: &Zipper| {
                let mut idx = 0;
                let mut rest = reference.runs[0].width;
                zip.check(reference.p, reference.skip, |word, w| {
                    let run = reference.runs[idx];
                    assert_eq!(word, reference.words[run.id]);
                    assert!(w != 0 && w <= rest);
                    rest -= w;
                    if rest == 0 {
                        idx += 1;
                        if idx < reference.runs.len() {
                            rest = reference.runs[idx].width;
                        }
                    }
                });
                assert_eq!(idx, reference.runs.len());
            };
            z.build(recs, counts, p);
            check(&z);
            assert_eq!(probe.slot(recs, p), (ctrl.m, ctrl.strips));
            let [spans, demands, frags, live] = z.occupied();
            for round in 0..12 {
                let first = (round + open) % 2;
                let mut ns = [0u128; 2];
                for a in [first, 1 - first] {
                    let t = Instant::now();
                    if a == 0 {
                        black_box(probe.slot(black_box(recs), p));
                    } else {
                        z.build(black_box(recs), black_box(counts), p);
                    }
                    ns[a] = t.elapsed().as_nanos();
                }
                println!("{index}\t{split}\t{round}\t{first}\t{}\t{}\t{spans}\t{demands}\t{frags}\t{live}\t{}\t{}",
                    recs.len(),id.runs.len(),ns[0],ns[1]);
            }
            check(&z);
            open += 1;
        }
        syms = b.syms;
    }
    assert_eq!(open, 233);
}
