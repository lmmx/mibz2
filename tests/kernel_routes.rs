//! Which kernels each public decode API executes on the default build, at the i9-10900K's cell
//! (10 cores, 2 SMT threads a core, 10 threads, every CPU allowed, no quota): release-0-5-35's
//! routing check for the S* composition (retained-ranks, atlas-elim-bm8, atlas-settle-v6,
//! atlas-magic-avx2). Needs `--features kernel-hits`, an x86-64 Linux CPU with AVX2 and CLMUL
//! (as the i9's dispatch does), and the Wikidata sample at `MIBZ2_WIKIDATA` (bench/wikidata.json's
//! corpus); otherwise it is skipped. Run single-threaded: the counters are process-wide.
//!
//!     MIBZ2_WIKIDATA=wikidata.bz2 cargo test --release --features kernel-hits \
//!         --test kernel_routes -- --nocapture --test-threads 1
#![cfg(feature = "kernel-hits")]

use std::io::{BufRead, Cursor};

use mibz2::kernel_hits::{self, Site};
use mibz2::parallel::{observe_builds, with_machine, Machine};
use mibz2::{BzReader, Kernels};

const THREADS: usize = 10;

fn corpus() -> Option<Vec<u8>> {
    let k = Kernels::detect();
    if !(cfg!(all(target_os = "linux", target_arch = "x86_64")) && k.avx2() && k.clmul()) {
        eprintln!("kernel_routes: skipped (needs x86-64 Linux with AVX2 and CLMUL)");
        return None;
    }
    let Ok(path) = std::env::var("MIBZ2_WIKIDATA") else {
        eprintln!("kernel_routes: skipped (MIBZ2_WIKIDATA unset)");
        return None;
    };
    Some(std::fs::read(path).expect("MIBZ2_WIKIDATA"))
}

/// Drain through `fill_buf` (lent blocks), returning a content fingerprint and the length
fn drain_lent<R: BufRead>(mut r: R) -> (u64, usize) {
    let (mut h, mut n) = (0xcbf2_9ce4_8422_2325u64, 0usize);
    loop {
        let b = r.fill_buf().unwrap();
        if b.is_empty() {
            return (h, n);
        }
        for &x in b {
            h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
        }
        let l = b.len();
        n += l;
        r.consume(l);
    }
}

fn fingerprint(v: &[u8]) -> (u64, usize) {
    drain_lent(Cursor::new(v))
}

fn report(api: &str) -> Vec<(&'static str, u64)> {
    let s = kernel_hits::snapshot();
    eprintln!("== {api}");
    for (name, n) in &s {
        eprintln!("   {name:22} {n}");
    }
    s
}

#[test]
fn shipped_routes_and_their_sstar_kernels() {
    let Some(data) = corpus() else { return };
    let i9 = Machine::of(10, 2, 20 << 20);

    // the factorial's engine (bench-factorial-v5-i9's clock): par_fused with recycled buffers
    kernel_hits::reset();
    let mut want = (0xcbf2_9ce4_8422_2325u64, 0usize);
    mibz2::pooled::par_fused::decode_into_with_stats(&data, THREADS, |s| {
        for &x in s {
            want.0 = (want.0 ^ x as u64).wrapping_mul(0x100_0000_01b3);
        }
        want.1 += s.len();
    })
    .unwrap();
    assert_eq!(want.1, 209_700_196);
    let factorial = report("factorial engine: pooled::par_fused::decode_into_with_stats");

    // decode_parallel: fresh output; at the cell, the direct contiguous route (no decoder built)
    kernel_hits::reset();
    let (whole, built) = with_machine(i9.clone(), || {
        observe_builds(|| mibz2::decode_parallel(&data, THREADS))
    });
    assert!(
        built.is_empty(),
        "decode_parallel built a stream decoder: {built:?}"
    );
    assert_eq!(fingerprint(&whole.unwrap()), want);
    let direct = report("decode_parallel (direct contiguous route)");

    // BzReader::parallel_in_memory through fill_buf: the par_fused pool (no stream decoder)
    kernel_hits::reset();
    let got = with_machine(i9.clone(), || {
        let r = BzReader::parallel_in_memory(data.clone(), THREADS);
        assert!(
            r.parallel_decoder().is_none(),
            "the in-memory reader is not the par_fused pool"
        );
        drain_lent(r)
    });
    assert_eq!(got, want);
    let lent = report("BzReader::parallel_in_memory, lent (par_fused pool)");

    // BzReader::parallel through fill_buf: the stream decoder's 6 lazy OpenCells workers
    kernel_hits::reset();
    let got = with_machine(i9.clone(), || {
        let r = BzReader::parallel(Cursor::new(data.clone()), THREADS);
        let d = r
            .parallel_decoder()
            .expect("the streaming reader built no stream decoder");
        // (6 lazy workers at exactly 10 unpinned threads: the 0.5.35 §5c sweep's retune)
        assert!(
            d.is_lazy() && d.threads() == 6,
            "streaming route is not 6 lazy workers"
        );
        drain_lent(r)
    });
    assert_eq!(got, want);
    let stream = report("BzReader::parallel, lent (stream decoder)");

    let get = |s: &[(&str, u64)], site: Site| {
        let name = kernel_hits::SITES
            .iter()
            .find(|(x, _)| *x == site)
            .unwrap()
            .1;
        s.iter().find(|(n, _)| *n == name).unwrap().1
    };
    // What each route runs (true) or does not (false), on Wikidata x1 at this cell.
    // decode_parallel captures every Open block as a Program for the deferred interval tour
    // (placed::contiguous). R builds them (`program-ranks`), from ranks the MTF front queued
    // (`front-ranks`); without those features R is skipped there (RankSkipProgram). Program::emit
    // checks its CRC per tile with crc::update_with, not settle-v6, so S does not run; B builds
    // the blocks' inverse BWT and M finds the block boundaries. The
    // streaming reader finds blocks with its sequential scanner (stream::Scanner): it has no
    // magic scan for M to replace. A routing change must update this table.
    type Row<'a> = (&'a str, &'a [(&'static str, u64)], [bool; 4]);
    let ranks = cfg!(feature = "program-ranks");
    let expect: [Row; 4] = [
        ("factorial engine", &factorial, [true, true, true, true]),
        ("decode_parallel", &direct, [ranks, true, false, true]),
        ("parallel_in_memory lent", &lent, [true, true, true, true]),
        (
            "parallel (streaming) lent",
            &stream,
            [true, true, true, false],
        ),
    ];
    let kernels = [
        ("retained-ranks", Site::RankBuilt),
        ("atlas-elim-bm8", Site::ElimBm8),
        ("atlas-settle-v6", Site::SettleV6Avx2),
        ("atlas-magic-avx2", Site::MagicAvx2),
    ];
    let mut wrong = Vec::new();
    for (api, s, runs) in expect {
        for ((kernel, site), want) in kernels.iter().zip(runs) {
            let n = get(s, *site);
            if (n > 0) != want {
                wrong.push(format!(
                    "{api}: {kernel} {} ({n} hits)",
                    if want {
                        "expected, never ran"
                    } else {
                        "ran, not expected"
                    }
                ));
            }
        }
    }
    // The Open blocks. What the MTF front queues (`front-ranks` on decode_parallel, `settled-ranks`
    // elsewhere) is built without `construct_capped`, which counts `OpenConstruct`
    let settled = cfg!(feature = "settled-ranks");
    let open = if settled {
        get(&factorial, Site::RankBuilt)
    } else {
        get(&factorial, Site::OpenConstruct)
    };
    assert!(open > 0);
    if !cfg!(feature = "front-ranks") {
        assert_eq!(get(&direct, Site::OpenConstruct), open);
    }
    assert_eq!(
        get(&direct, Site::ProgramCaptured),
        open,
        "an Open block on decode_parallel missed the deferred tour"
    );
    let (built, skipped) = if ranks { (open, 0) } else { (0, open) };
    assert_eq!(get(&direct, Site::RankBuilt), built);
    assert_eq!(get(&direct, Site::RankSkipProgram), skipped);
    assert_eq!(get(&direct, Site::ElimBm8), open);
    for s in [&factorial, &lent, &stream] {
        assert_eq!(get(s, Site::ProgramCaptured), 0);
        assert_eq!(
            get(s, Site::RankBuilt),
            open,
            "an Open block missed retained-ranks"
        );
        if settled {
            assert!(
                get(s, Site::OpenConstruct) * 10 < open,
                "the front declined a tenth of the Open blocks"
            );
        } else {
            assert_eq!(get(s, Site::OpenConstruct), open);
        }
        assert_eq!(get(s, Site::WalkSettleIneligible), 0);
    }
    for s in [&factorial, &direct, &lent, &stream] {
        assert_eq!(get(s, Site::RankFallback), 0);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Malformed input on the S* routes at the same cell: the Wikidata sample with one byte
/// damaged, at offsets spread over the stream (headers, Huffman tables, payloads, CRCs).
/// `decode_parallel` must return the sequential decoder's exact result (bytes or error);
/// each reader must fail exactly when it does, and otherwise deliver the same bytes.
#[test]
fn damaged_streams_match_the_sequential_decoder_at_the_cell() {
    let Some(data) = corpus() else { return };
    let i9 = Machine::of(10, 2, 20 << 20);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for case in 0..12 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let mut bad = data.clone();
        let at = 4 + (x as usize % (bad.len() - 4));
        bad[at] ^= 1 << (case % 8);
        let want = mibz2::decode(&bad);
        let got = with_machine(i9.clone(), || mibz2::decode_parallel(&bad, THREADS));
        assert_eq!(got, want, "decode_parallel, byte {at} damaged");
        let lent = |r: Box<dyn BufRead>| -> Result<Vec<u8>, ()> {
            let mut r = r;
            let mut out = Vec::new();
            loop {
                let b = r.fill_buf().map_err(|_| ())?;
                if b.is_empty() {
                    return Ok(out);
                }
                out.extend_from_slice(b);
                let l = b.len();
                r.consume(l);
            }
        };
        let want = want.map_err(|_| ());
        let inmem = with_machine(i9.clone(), || {
            lent(Box::new(BzReader::parallel_in_memory(bad.clone(), THREADS)))
        });
        assert_eq!(inmem, want, "parallel_in_memory, byte {at} damaged");
        let stream = with_machine(i9.clone(), || {
            lent(Box::new(BzReader::parallel(
                Cursor::new(bad.clone()),
                THREADS,
            )))
        });
        assert_eq!(stream, want, "parallel (streaming), byte {at} damaged");
        eprintln!(
            "case {case}: byte {at}: {}",
            if want.is_ok() { "decodes" } else { "refused" }
        );
    }
}
