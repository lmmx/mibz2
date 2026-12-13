//! The Cells step under hardware counters (grothendieckian-synthesis--cells-step-counters;
//! registration: ../README.md). The kernel is MONODROMY 1's, `examples/rauzy.rs` at the digest
//! `build.rs` checks, compiled unchanged into the module `kernel` below. Nothing here is
//! `unsafe`; the kernel's own `unsafe` blocks are the example's, unchanged.
//!
//! ```text
//! cells-step-counters MODE FILE EVERY MIN REPS     one JSON line (stdout)
//! ```
//!
//! Every block of FILE with at least MIN rows, every EVERY-th of those, is read once (scan,
//! MTF, the column), and the Cells kernel's bytes are checked against the walk's on it once;
//! only its run records, its length and its primary index are kept. Then, REPS times over all
//! kept blocks, in order:
//! - MODE `slots`: the kernel's order stage (`slots`) alone;
//! - MODE `step`: `slots`, then the induction (`induce_cells`), its result kept by
//!   `black_box`.
//!
//! Both modes do the same reading, checking and clock reads, so a counter's `step` total less
//! its `slots` total is the induction's, over REPS × (the blocks' cells) Cells steps. `cells`
//! is the kernel's own count of its steps (`induce_cells::<true>`). `induce_ns` is the summed
//! clock of the induction calls alone (`step`; 0 in `slots`), a cross-check on the cycles.

use std::hint::black_box;
use std::time::Instant;

#[allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]
mod kernel {
    include!(concat!(env!("OUT_DIR"), "/rauzy_kernel.rs"));

    /// One block, as the loop needs it
    pub struct Block {
        pub n: usize,
        pub p: u32,
        pub recs: Vec<u16>,
        pub cells: u64,
    }

    /// The kernel, opaque outside this module
    #[derive(Default)]
    pub struct Cells(Kernel);

    /// FILE's admitted blocks, each checked: the Cells kernel's bytes equal the walk's
    pub fn load(data: &[u8], every: usize, min: usize, kern: &mut Cells) -> Vec<Block> {
        let k = Kernels::detect();
        let mut sc = Scanner::new(SliceSource(data));
        let (mut ll, mut counts, mut tt) = (Vec::new(), [0u32; 256], TVector::new());
        let (mut syms, mut walked, mut out) = (Vec::new(), Vec::new(), Vec::new());
        let mut blocks = Vec::new();
        let mut i = 0;
        while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            if ll.len() >= min {
                if i % every == 0 {
                    let n = ll.len();
                    build(&ll, &counts, &mut tt);
                    walked.clear();
                    walk(&tt, b.orig_ptr, &mut walked);
                    let mut recs = Vec::new();
                    records(&ll, &mut recs);
                    // every byte wrong before the writer runs: a byte left unwritten is seen
                    out.clear();
                    out.extend(walked.iter().map(|&x| !x));
                    kern.0.slots(n, &recs, b.orig_ptr);
                    let (word, len, _) = kern.0.induce_cells::<false>();
                    kern.0.write_cells(word, len, n, &mut out);
                    assert!(out == walked, "the cells' bytes differ from the walk's");
                    kern.0.slots(n, &recs, b.orig_ptr);
                    let cells = kern.0.induce_cells::<true>().2;
                    blocks.push(Block {
                        n,
                        p: b.orig_ptr,
                        recs,
                        cells,
                    });
                }
                i += 1;
            }
            syms = b.syms;
        }
        blocks
    }

    /// The order stage alone
    #[inline(always)]
    pub fn order(kern: &mut Cells, b: &Block) {
        kern.0.slots(b.n, &b.recs, b.p);
    }

    /// The induction, on the order `slots` just made: (the cycle's word, its length)
    #[inline(always)]
    pub fn induce_step(kern: &mut Cells) -> (u32, u32) {
        let (w, l, _) = kern.0.induce_cells::<false>();
        (w, l)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 6 {
        eprintln!("usage: cells-step-counters slots|step FILE EVERY MIN REPS");
        std::process::exit(2);
    }
    let step = match args[1].as_str() {
        "slots" => false,
        "step" => true,
        m => {
            eprintln!("unknown mode {m}: slots or step");
            std::process::exit(2);
        }
    };
    let data = std::fs::read(&args[2]).expect("read FILE");
    let every: usize = args[3].parse().expect("EVERY");
    let min: usize = args[4].parse().expect("MIN");
    let reps: usize = args[5].parse().expect("REPS");
    assert!(every >= 1 && reps >= 1);

    let t = Instant::now();
    let mut kern = kernel::Cells::default();
    let blocks = kernel::load(&data, every, min, &mut kern);
    let load_s = t.elapsed().as_secs_f64();
    assert!(!blocks.is_empty(), "no block admitted");

    let t = Instant::now();
    let (mut induce_ns, mut slots_ns, mut fold) = (0u128, 0u128, 0u64);
    for _ in 0..reps {
        for b in &blocks {
            let t0 = Instant::now();
            kernel::order(&mut kern, b);
            let t1 = Instant::now();
            if step {
                let (w, l) = black_box(kernel::induce_step(&mut kern));
                fold = fold
                    .wrapping_mul(31)
                    .wrapping_add(((w as u64) << 32) | l as u64);
            }
            let t2 = Instant::now();
            slots_ns += (t1 - t0).as_nanos();
            induce_ns += (t2 - t1).as_nanos();
        }
    }
    let loop_s = t.elapsed().as_secs_f64();
    if !step {
        induce_ns = 0;
    }

    let rows: usize = blocks.iter().map(|b| b.n).sum();
    let records: usize = blocks.iter().map(|b| b.recs.len()).sum();
    let cells: u64 = blocks.iter().map(|b| b.cells).sum();
    println!(
        "{{\"mode\":\"{}\",\"blocks\":{},\"rows\":{rows},\"records\":{records},\"cells\":{cells},\"reps\":{reps},\"every\":{every},\"min\":{min},\"load_s\":{load_s:.6},\"loop_s\":{loop_s:.6},\"slots_ns\":{slots_ns},\"induce_ns\":{induce_ns},\"fold\":{fold}}}",
        args[1],
        blocks.len()
    );
}
