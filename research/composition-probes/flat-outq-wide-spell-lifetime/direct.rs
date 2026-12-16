//! Appended to a private copy of lib.rs. Only a single relaxed store per
//! accepted whole output is present in the binaries used for timing.
#![forbid(unsafe_code)]
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

pub(super) static WIDTH: AtomicUsize = AtomicUsize::new(0);
#[cfg(census_direct)]
static COUNTS: [AtomicUsize; 12] = [const { AtomicUsize::new(0) }; 12];
#[inline]
pub(super) fn log(n: usize, value: usize) {
    #[cfg(census_direct)]
    COUNTS[n].fetch_add(value, Relaxed);
    let _ = (n, value);
}

pub(super) fn main() {
    let a = std::env::args().collect::<Vec<_>>();
    let data = std::fs::read(&a[1]).unwrap();
    let service = a[2] == "service";
    let threads = if service { 10 } else { 4 };
    let call = || {
        let t = Instant::now();
        let out = crate::decode_parallel(&data, threads);
        (out, t.elapsed().as_nanos())
    };
    let (out, ns) = if service {
        crate::parallel::with_machine(crate::parallel::Machine::service_target(), call)
    } else {
        assert_eq!(a[2], "native");
        call()
    };
    let width = WIDTH.load(Relaxed);
    #[cfg(census_direct)]
    {
        let names = [
            "plans",
            "raw",
            "edits",
            "gap",
            "osf",
            "osf_raw",
            "settled",
            "late_scan",
            "late_crc",
            "projected",
            "projected_raw",
            "placed",
        ];
        for (key, value) in names.iter().zip(&COUNTS) {
            eprintln!("{}\t{}", key, value.load(Relaxed));
        }
    }
    match out {
        Ok(v) if a[3] == "dump" => {
            eprintln!("width\t{width}");
            std::io::stdout().lock().write_all(&v).unwrap();
        }
        Ok(v) => {
            assert_eq!(a[3], "time");
            let mut words = v.chunks_exact(8);
            let sum = words
                .by_ref()
                .map(|w| u64::from_le_bytes(w.try_into().unwrap()))
                .fold(0, u64::wrapping_add);
            let mut tail = [0; 8];
            let rem = words.remainder();
            tail[..rem.len()].copy_from_slice(rem);
            let sum = sum.wrapping_add(u64::from_le_bytes(tail));
            println!("{width}\t{ns}\t{}\t{sum:016x}", v.len());
        }
        Err(err) => {
            assert_eq!(a[3], "error");
            assert_eq!(width, 0);
            println!("{:?}", err);
        }
    }
}
