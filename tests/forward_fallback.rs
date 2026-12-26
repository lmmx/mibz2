//! `forward-fallback`: every public decode API sends a text's blocks through the forward table, and
//! gives the bytes, or the refusal, the sequential decoder gives without it. The input is the
//! repository's own registered text guard, eight texts end to end.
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

/// The counters are process-wide
static ONE: Mutex<()> = Mutex::new(());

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
    let k = Kernels::detect();
    let z = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/research/composition-probes/whole-pool-parallel-copy/text-x8.bz2"
    ))
    .unwrap();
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

#[test]
fn damaged_text_is_refused_alike_in_every_api() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let z = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/research/composition-probes/whole-pool-parallel-copy/text-x8.bz2"
    ))
    .unwrap();
    // one of its eight streams
    let z = &z[..z.len() / 8];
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
