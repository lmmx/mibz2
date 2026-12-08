//! Census and pricing of the count-candidate route on every block of a .bz2 input.
//!
//!     taskset -c 0 cargo run --release -- wikidata.bz2 [REPS] > blocks.csv
//!
//! Per block: the shipped scan, `mtf::mtf`, `bwt::build`, `bwt::walk` and `rle::unrle` give the
//! decoded bytes, checked against the block CRC. The route's count edges are then checked
//! against the full reference walk (exact row and value of every count), its reference bytes
//! against the shipped walk's, and its predicted decoded length (n − counts + Σ values) against
//! the shipped unrle output. Only then is each arm timed: the minimum of REPS (default 7)
//! single-thread repetitions, thread CPU clock, each arm on warm data as the decoder would
//! meet it right after the stage before.

use std::hint::black_box;

use count_candidate_route::{
    acquire, psi_table, reference, runs_from_column, Index, PsiTable, Run,
};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{bwt, crc, mtf, rle, Kernels};

fn thread_cpu_ns() -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    unsafe extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: a valid out-pointer to a C timespec
    unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

fn min_ns(reps: usize, mut f: impl FnMut()) -> u64 {
    let mut best = u64::MAX;
    for _ in 0..reps {
        let t = thread_cpu_ns();
        f();
        best = best.min(thread_cpu_ns() - t);
    }
    best
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .get(1)
        .expect("usage: count-candidate-route FILE.bz2 [REPS]");
    let reps: usize = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(7);
    let data = std::fs::read(path).unwrap();
    let k = Kernels::detect();

    println!(
        "block,n,r,q,cyclic_quarts,candidates,links,chains,psi_steps,rank_queries,counts,nonunit,\
         count_sum,extra_gaps,out_len,unrle_ns,walk_ns,runs_ns,index_ns,search_ns,table_ns"
    );
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut tt = bwt::TVector::default();
    let mut pre = Vec::new();
    let mut out = Vec::new();
    let mut runs: Vec<Run> = Vec::new();
    let mut scratch = Vec::new();
    let mut block = 0u64;
    loop {
        let symbols = match sc.next(std::mem::take(&mut syms)).expect("scan") {
            Event::Block { symbols, .. } => symbols,
            Event::Done => break,
        };
        let n = mtf::mtf(&symbols, &mut ll, &mut counts, k).expect("mtf");
        let col = &ll[..n];
        bwt::build(col, &counts, &mut tt);
        pre.clear();
        bwt::walk(&tt, symbols.orig_ptr, &mut pre);
        out.clear();
        rle::unrle(&pre, &mut out, k).expect("unrle");
        assert_eq!(crc::crc32(&out, k), symbols.crc, "block {block} CRC");

        runs_from_column(col, &mut runs);
        let ix = Index::build(&runs, n as u32, symbols.orig_ptr);
        let rep = acquire(&ix, &mut scratch).expect("acquire");
        let (ref_bytes, exact) = reference(&ix).expect("one LF orbit");
        assert_eq!(
            ref_bytes, pre,
            "block {block}: reference walk against shipped walk"
        );
        assert_eq!(rep.count_edges, exact, "block {block}: count edges");
        let predicted = n as u64 - rep.counts + rep.count_sum;
        assert_eq!(predicted, out.len() as u64, "block {block}: decoded length");
        let mut psi = Vec::new();
        let first = psi_table(col, &mut psi);
        let tab = PsiTable {
            tt: &psi,
            first,
            primary: symbols.orig_ptr,
        };
        {
            let mut p = Vec::with_capacity(n);
            let mut row = symbols.orig_ptr as usize;
            for _ in 0..n {
                row = (psi[row] >> 8) as usize;
                p.push(psi[row] as u8);
            }
            assert_eq!(
                p, pre,
                "block {block}: the probe's Psi table walks as the shipped table"
            );
        }
        let rep_t = acquire(&tab, &mut scratch).expect("acquire over the table");
        assert_eq!(rep_t, rep, "block {block}: table arm");
        let q = counts.iter().filter(|&&c| c > 0).count();

        let out_cap = out.len();
        let unrle_ns = min_ns(reps, || {
            out.clear();
            out.reserve(out_cap);
            rle::unrle(black_box(&pre), &mut out, k).unwrap();
            black_box(&out);
        });
        let walk_ns = min_ns(reps, || {
            pre.clear();
            bwt::walk(black_box(&tt), symbols.orig_ptr, &mut pre);
            black_box(&pre);
        });
        let runs_ns = min_ns(reps, || {
            runs_from_column(black_box(col), &mut runs);
            black_box(&runs);
        });
        let index_ns = min_ns(reps, || {
            black_box(Index::build(black_box(&runs), n as u32, symbols.orig_ptr));
        });
        let search_ns = min_ns(reps, || {
            black_box(acquire(black_box(&ix), &mut scratch).unwrap());
        });
        let table_ns = min_ns(reps, || {
            black_box(acquire(black_box(&tab), &mut scratch).unwrap());
        });
        println!(
            "{block},{n},{},{q},{},{},{},{},{},{},{},{},{},{},{},{unrle_ns},{walk_ns},{runs_ns},{index_ns},{search_ns},{table_ns}",
            runs.len(),
            rep.cyclic,
            rep.physical,
            rep.links,
            rep.chains,
            rep.psi_steps,
            rep.rank_queries,
            rep.counts,
            rep.nonunit,
            rep.count_sum,
            rep.extra_gaps,
            out.len(),
        );
        syms = symbols.syms;
        block += 1;
    }
}
