//! `just bench-recalibrate-0524`'s arms
//! (docs/journal/2026-12-02-recalibration-0524-registration.md, on master 4806dd53): at each
//! cell, the arm the run names as the shipped trim is the decoder the default builds on the
//! measured i9 there (`StreamDecoder::new` under `with_machine`), in its worker count, its
//! window and its kernel, pinned one CPU a core (`Machine::pinned_i9`) or unpinned
//! (`ten_core`); and the arm it names as the untrimmed plan is the decoder the
//! plan builds there (`Plan::for_threads`, `StreamDecoder::planned`). The neighbours are the
//! shipped arm but for one worker more or fewer, 4 blocks a worker; the sweep's lazy 7, 8, 9
//! and 10 workers at 4 blocks a worker differ from each other in one worker at a time, and its
//! ten workers at the trim's window (10/40) differ from the plan's (10/4T) in the window alone;
//! and nine workers at 3 blocks a worker (9/27) differ from nine at 4 a worker (9/36) in the
//! window alone.
use mibz2::parallel::{with_machine, Machine, Plan};
use mibz2::{Kernels, StreamDecoder};

/// This machine's kernels: the trims hold only with both AVX2 and CLMUL
fn kernels() -> Kernels {
    Kernels::detect()
}

/// An arm's decoder as `ab` builds it: `mibz2-occ-N-S` lazy, `mibz2-oce-N-S` eager
fn arm(name: &str) -> StreamDecoder {
    let (lazy, rest) = match name.strip_prefix("mibz2-occ-") {
        Some(r) => (true, r),
        None => (
            false,
            name.strip_prefix("mibz2-oce-").expect("an occupancy arm"),
        ),
    };
    let (n, s) = rest.split_once('-').expect("N-S");
    StreamDecoder::workers(n.parse().unwrap(), s.parse().unwrap(), kernels(), lazy)
}

fn shape(d: &StreamDecoder) -> (usize, u64, bool) {
    (d.threads(), d.window(), d.is_lazy())
}

/// (pinned, threads asked, the shipped arm, the untrimmed plan's arm)
const CELLS: [(bool, usize, &str, &str); 11] = [
    // lazy 6/24 pinned at 10 from 0.5.37 (its second §5c sweep; 7/28 to 0.5.36)
    (true, 10, "mibz2-occ-6-24", "mibz2-occ-10-40"),
    (true, 8, "mibz2-occ-6-24", "mibz2-occ-8-32"),
    // lazy at 6 from 0.5.7 (#642), pinned and unpinned; the plan there is still eager
    (true, 6, "mibz2-occ-5-20", "mibz2-oce-6-24"),
    // lazy 3/12 pinned at 4 from 0.5.26 (#3312; eager 3/12 to 0.5.25); the plan there is eager
    (true, 4, "mibz2-occ-3-12", "mibz2-oce-4-16"),
    // lazy unpinned at 4 from 0.5.8 (#678), the plan's four workers; the plan there is eager
    (false, 4, "mibz2-occ-4-16", "mibz2-oce-4-16"),
    (false, 6, "mibz2-occ-6-24", "mibz2-oce-6-24"),
    (false, 8, "mibz2-occ-8-32", "mibz2-occ-8-32"),
    // unpinned at exactly 10 threads: lazy 6/24 (`shared_workers_at`, the 0.5.35 §5c sweep);
    // at exactly 12, lazy 7/28 (the 0.5.37 §5c sweep); at every other count from 11, lazy 8/32
    // (`shared_workers(10)`, journal §76)
    (false, 10, "mibz2-occ-6-24", "mibz2-occ-10-40"),
    (false, 12, "mibz2-occ-7-28", "mibz2-occ-10-48"),
    (false, 16, "mibz2-occ-8-32", "mibz2-occ-10-64"),
    (false, 20, "mibz2-occ-8-32", "mibz2-occ-10-80"),
];

#[test]
fn the_shipped_and_untrimmed_arms_are_the_defaults() {
    // the trims are the measured i9's alone, on Linux x86-64 with both kernels
    let k = kernels();
    if !(cfg!(all(target_os = "linux", target_arch = "x86_64")) && k.avx2() && k.clmul()) {
        return;
    }
    for (pinned, t, shipped, untrimmed) in CELLS {
        let m = || {
            if pinned {
                Machine::of(10, 2, 20 << 20).pinned(t)
            } else {
                Machine::of(10, 2, 20 << 20)
            }
        };
        let prod = with_machine(m(), || StreamDecoder::new(t, 4 * t, k));
        let plan = with_machine(m(), || {
            StreamDecoder::planned(Plan::for_threads(t), 4 * t, k)
        });
        let (s, u) = (arm(shipped), arm(untrimmed));
        assert_eq!(
            shape(&prod),
            shape(&s),
            "{pinned} {t}: the default is {shipped}"
        );
        assert_eq!(
            shape(&plan),
            shape(&u),
            "{pinned} {t}: the plan is {untrimmed}"
        );
        for d in [prod, plan, s, u] {
            d.close();
        }
    }
}

#[test]
fn the_neighbours_differ_in_one_worker() {
    for (shipped, fewer, more) in [
        ("mibz2-occ-7-28", "mibz2-occ-6-24", "mibz2-occ-8-32"),
        ("mibz2-occ-6-24", "mibz2-occ-5-20", "mibz2-occ-7-28"),
        ("mibz2-occ-5-20", "mibz2-occ-4-16", "mibz2-occ-6-24"),
        ("mibz2-oce-3-12", "mibz2-oce-2-8", "mibz2-oce-4-16"),
        ("mibz2-occ-3-12", "mibz2-occ-2-8", "mibz2-occ-4-16"),
        ("mibz2-oce-4-16", "mibz2-oce-3-12", "mibz2-oce-5-20"),
        ("mibz2-occ-4-16", "mibz2-occ-3-12", "mibz2-occ-5-20"),
        ("mibz2-occ-8-32", "mibz2-occ-7-28", "mibz2-occ-9-36"),
        ("mibz2-occ-9-36", "mibz2-occ-8-32", "mibz2-occ-10-40"),
    ] {
        let (s, f, m) = (arm(shipped), arm(fewer), arm(more));
        let (n, w, lazy) = shape(&s);
        assert_eq!(shape(&f), (n - 1, w - 4, lazy), "{fewer}");
        assert_eq!(shape(&m), (n + 1, w + 4, lazy), "{more}");
        for d in [s, f, m] {
            d.close();
        }
    }
}

/// The other kernel at a cell's shipped count (`mibz2-occ-N-S` beside `mibz2-oce-N-S`) differs
/// from the shipped arm in its kernel alone: the lazy kernel at the eager cell (pinned 4), and
/// the plan's eager kernel at unpinned 6 and unpinned 4, where the shipped trim is lazy
#[test]
fn the_kernel_arms_differ_in_the_kernel() {
    for (eager, lazy) in [
        ("mibz2-oce-3-12", "mibz2-occ-3-12"),
        ("mibz2-oce-4-16", "mibz2-occ-4-16"),
        ("mibz2-oce-6-24", "mibz2-occ-6-24"),
    ] {
        let (e, l) = (arm(eager), arm(lazy));
        let ((n, w, el), (ln, lw, ll)) = (shape(&e), shape(&l));
        assert_eq!((n, w, el, ll), (ln, lw, false, true), "{eager} {lazy}");
        e.close();
        l.close();
    }
}

/// Ten lazy workers at the trim's window, 4 blocks a worker (`mibz2-occ-10-40`), beside the
/// plan's at 12, 16 and 20 threads, 4 blocks a thread asked (`mibz2-occ-10-48`, `-64`, `-80`):
/// the same workers and kernel, the window alone differing. Likewise nine lazy workers at 3
/// blocks a worker (`mibz2-occ-9-27`) beside nine at 4 (`mibz2-occ-9-36`). Every one of them
/// keeps the same ready cap (`READY_BYTES`, 12 MiB); no arm changes it
#[test]
fn the_window_arms_differ_in_the_window() {
    assert_eq!(mibz2::parallel::READY_BYTES, 12 << 20);
    let trim = arm("mibz2-occ-10-40");
    assert_eq!(shape(&trim), (10, 40, true));
    for (plan, t) in [
        ("mibz2-occ-10-48", 12),
        ("mibz2-occ-10-64", 16),
        ("mibz2-occ-10-80", 20),
    ] {
        let p = arm(plan);
        assert_eq!(shape(&p), (10, 4 * t as u64, true), "{plan}");
        p.close();
    }
    trim.close();
    let (nine27, nine36) = (arm("mibz2-occ-9-27"), arm("mibz2-occ-9-36"));
    assert_eq!(shape(&nine27), (9, 27, true), "mibz2-occ-9-27");
    assert_eq!(shape(&nine36), (9, 36, true), "mibz2-occ-9-36");
    nine27.close();
    nine36.close();
}
