//! `forward-fallback`: every public decode API sends a text's blocks through the forward table when
//! enough of them are inverted at once, and gives the bytes, or the refusal, the sequential decoder
//! gives without it. The input is one of the
//! repository's texts, eight times over: the registered text guard, byte for byte.
//!
//!     cargo test --release --features forward-fallback,kernel-hits --test forward_fallback
#![cfg(all(
    feature = "forward-fallback",
    feature = "kernel-hits",
    target_arch = "x86_64"
))]

use std::io::{Cursor, Read};
use std::sync::Mutex;

use mibz2::kernel_hits::{self, Site};
use mibz2::{BzReader, Kernels};

/// The counters and the crossover are process-wide
static ONE: Mutex<()> = Mutex::new(());

/// One stream, nine blocks
fn text() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"
    ))
    .unwrap()
}

type Decoded = Result<Vec<u8>, ()>;

fn read(mut r: impl Read) -> Decoded {
    let mut v = Vec::new();
    r.read_to_end(&mut v).map(|_| v).map_err(|_| ())
}

/// Each API's output, with the blocks it inverted through the forward table
fn every_api(z: &[u8], threads: usize) -> Vec<(&'static str, Decoded, u64)> {
    let count = |name, f: &dyn Fn() -> Decoded| {
        kernel_hits::reset();
        let got = f();
        (name, got, kernel_hits::get(Site::ForwardFallback))
    };
    vec![
        count("decode", &|| mibz2::decode(z).map_err(|_| ())),
        count("decode_parallel", &|| {
            mibz2::decode_parallel(z, threads).map_err(|_| ())
        }),
        count("BzReader::new", &|| {
            read(BzReader::new(Cursor::new(z.to_vec())))
        }),
        count("BzReader::parallel", &|| {
            read(BzReader::parallel(Cursor::new(z.to_vec()), threads))
        }),
        count("BzReader::parallel_in_memory", &|| {
            read(BzReader::parallel_in_memory(z.to_vec(), threads))
        }),
    ]
}

#[test]
fn text_takes_the_forward_table_in_every_api() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    mibz2::set_fallback_crossover(0);
    let k = Kernels::detect();
    let z = text().repeat(8);
    let mut want = Vec::new();
    bzip2::read::MultiBzDecoder::new(&z[..])
        .read_to_end(&mut want)
        .unwrap();
    for threads in [2, 4, 10] {
        for (name, got, hits) in every_api(&z, threads) {
            eprintln!("{name}, {threads} threads: {hits} blocks");
            assert!(got.as_deref() == Ok(&want[..]), "{name}, {threads} threads");
            // (its eight short last blocks may go elsewhere)
            let full = want.len() as u64 / 900_000 - 8;
            assert!(!k.avx2() || hits >= full, "{name}: {hits} of {full}");
        }
    }
}

/// The blocks of `z` inverted through the forward table by both parallel APIs
fn hits(z: &[u8], threads: usize) -> (u64, u64) {
    let all = every_api(z, threads);
    let of = |api| all.iter().find(|x| x.0 == api).unwrap().2;
    (of("decode_parallel"), of("BzReader::parallel"))
}

/// The table follows the blocks inverted at once, not the threads asked: a stream of one block, or
/// one thread, keeps the ordinary table whatever the count. (That many threads reach the crossover rests
/// on the scheduler, so only the forced ends are asserted)
#[test]
fn few_blocks_at_once_keep_the_ordinary_table() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let shipped = mibz2::FALLBACK_CROSSOVER;
    let z = text().repeat(8);
    mibz2::set_fallback_crossover(shipped);
    assert_eq!(hits(&z, 1), (0, 0));
    assert_eq!(hits(&z, 2), (0, 0));
    assert_eq!(hits(&z, 3), (0, 0));
    eprintln!("10 threads: {:?} blocks", hits(&z, 10));
    mibz2::set_fallback_crossover(usize::MAX);
    assert_eq!(hits(&z, 10), (0, 0));
}

#[test]
fn damaged_text_is_refused_alike_in_every_api() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    mibz2::set_fallback_crossover(0);
    let z = text();
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for case in 0..24 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let mut bad = z.to_vec();
        let at = 4 + (x as usize % (bad.len() - 4));
        if case % 4 == 0 {
            bad.truncate(at);
        } else {
            bad[at] ^= 1 << (case % 8);
        }
        let mut want = Vec::new();
        let want = bzip2::read::MultiBzDecoder::new(&bad[..])
            .read_to_end(&mut want)
            .map(|_| want)
            .map_err(|_| ());
        for (name, got, _) in every_api(&bad, 4) {
            assert!(got == want, "{name}, case {case}, byte {at}");
        }
    }
}
