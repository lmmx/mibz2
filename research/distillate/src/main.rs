//! Recorded distillates of mibz2 kernels.
//!
//!   distillate walk DUMP REF OUT.dstl [SOURCE]
//!   distillate lackey LACKEY.log MARK0 MARK1 MARK2 OUT.dstl
//!   distillate probe                      (this machine's clock and load latencies)
//!   distillate probe KIB[,KIB...] [REPS]  (the clock, min and median latency at those sizes)
//!   distillate load KIB SECONDS [SEED [STOP]]  (one busy core: 8 chases through KIB until
//!                                         SECONDS pass or the file STOP exists)
//!
//! Replays Open's settled walk (src/tour.rs, a recorded copy of the decoder's) on the inputs
//! the recorder hook dumped (recorder/), checks it, and writes its access log in the `dstl 1`
//! format (research/projectors/FORMAT.md). The checks, all of which must pass:
//! - the copy's outcome and CRC-32 equal the decoder's on the same inputs;
//! - the copy's output is byte-identical to the decoder's settled walk (the dump's `out` after);
//! - and to REF, the block's output from `decode_block` (a route that walks without the fused
//!   settlement), whose CRC the decoder checked against the stored one.
mod dump;
mod lackey;
mod log;
mod probe;
mod tour;

use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() == 2 && a[1] == "probe" {
        probe::run();
        return;
    }
    if (a.len() == 3 || a.len() == 4) && a[1] == "probe" {
        let kibs: Vec<usize> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
        probe::run_sizes(&kibs, a.get(3).map_or(5, |x| x.parse().unwrap()));
        return;
    }
    if (4..=6).contains(&a.len()) && a[1] == "load" {
        let stop = a.get(5).map(std::path::Path::new);
        probe::run_load(a[2].parse().unwrap(), a[3].parse().unwrap(), a.get(4).map_or(7, |x| x.parse().unwrap()), stop);
        return;
    }
    if a.len() == 7 && a[1] == "lackey" {
        // distillate lackey LACKEY.log MARK0 MARK1 MARK2 OUT.dstl
        let m = |i: usize| u64::from_str_radix(a[i].trim_start_matches("0x"), 16).unwrap();
        let c = lackey::convert(Path::new(&a[2]), [m(3), m(4), m(5)]);
        let mut per = [0u64; 4];
        for r in &c.log.recs {
            per[usize::from(r.stage)] += 1;
        }
        eprintln!("records by stage (before front walk after): {per:?}; instructions {:?}", c.instructions);
        c.log.write(Path::new(&a[6])).unwrap();
        return;
    }
    if a.len() < 5 || a[1] != "walk" {
        eprintln!("usage: distillate walk DUMP REF OUT.dstl [SOURCE]");
        std::process::exit(2);
    }
    let d = dump::Dump::read(Path::new(&a[2]));
    let reference = std::fs::read(&a[3]).unwrap();
    let source = a.get(5).cloned().unwrap_or_else(|| "unknown".into());
    assert!(d.pred.is_none() && d.extra.is_empty(), "the tour is not eligible for this block");
    let out_bytes = d.cap_out.max(d.cap_out_before).max(d.out_after.len() as u64);
    let t0 = std::time::Instant::now();
    let r = tour::walk_settle(tour::Input {
        n: d.n,
        root: d.mark,
        bits: d.bits,
        links: d.edges.clone(),
        slots: &d.inline16,
        widths: &d.lens,
        long: &d.spelling,
        out: d.out_before.clone(),
        base_links: d.ptr_edges,
        base_slots: d.ptr_inline16,
        base_widths: d.ptr_lens,
        base_long: d.ptr_spelling,
        base_out: d.ptr_out,
        out_bytes,
        base_next: d.ptr_next_page,
    });
    let secs = t0.elapsed().as_secs_f64();
    let (kind, crc) = match r.outcome {
        tour::Outcome::NotApplied => (0, 0),
        tour::Outcome::Finished(c) => (1, c),
        tour::Outcome::RetryFromRuns => (2, 0),
    };
    let same_outcome = kind == d.outcome && crc == d.crc;
    let same_walk = r.out == d.out_after;
    let same_ref = kind == 1 && r.out == reference;
    let realloc = d.ptr_out_before != d.ptr_out;
    eprintln!(
        "n {} m {} bits {} pages {} outcome {kind} crc {crc:08x} (decoder {} {:08x}) settles {} with runs {} evacuated at record {:?}",
        d.n, d.m, d.bits, r.num_pages, d.outcome, d.crc, r.settles, r.run_settles, r.evacuated_at
    );
    eprintln!(
        "byte-exact: outcome+crc {same_outcome}, settled walk {same_walk} ({} bytes), decode_block {same_ref}; out moved during the walk: {realloc}; {} records in {secs:.2} s",
        r.out.len(),
        r.log.recs.len()
    );
    // one TSV line on stdout: dump, n, m, bits, pages, outcome, crc, decoder's crc, settles,
    // settles with runs, first evacuation record, bytes out, records, byte-exact
    println!(
        "{}\t{}\t{}\t{}\t{}\t{kind}\t{crc:08x}\t{:08x}\t{}\t{}\t{}\t{}\t{}\t{}",
        Path::new(&a[2]).file_stem().unwrap().to_string_lossy(),
        d.n, d.m, d.bits, r.num_pages, d.crc, r.settles, r.run_settles,
        r.evacuated_at.map_or("-".into(), |e| e.to_string()), r.out.len(), r.log.recs.len(),
        same_outcome && same_walk && same_ref
    );
    if !(same_outcome && same_walk && same_ref) {
        eprintln!("FAILED: the recorded copy differs from the decoder");
        std::process::exit(1);
    }
    let mut log = r.log;
    log.meta("kernel", "open-walk-settle: Arena::try_walk_settle (src/open/out_tail_tour.rs), recorded copy research/distillate/src/tour.rs");
    log.meta("source", &source);
    log.meta("input", format!("{} n {} m {} bits {} mark {}", a[2], d.n, d.m, d.bits, d.mark));
    log.meta("check", format!("byte-exact against the decoder's settled walk and decode_block ({} bytes); outcome and CRC {crc:08x} equal", r.out.len()));
    log.meta("addresses", "the decoder's own buffers (pointers dumped by the hook); stack arrays at a synthetic page-aligned base");
    log.meta("pages", r.num_pages);
    if let Some(e) = r.evacuated_at {
        log.meta("evacuated_at_record", e);
    }
    log.meta("settles", format!("{} ({} with RLE1 runs)", r.settles, r.run_settles));
    log.write(Path::new(&a[4])).unwrap();
}
