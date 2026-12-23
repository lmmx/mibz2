//! Timing, differential, and census driver appended to private staged builds of `src/lib.rs`.
//! Timed binaries carry only a single relaxed atomic store on direct grant.
#![forbid(unsafe_code)]

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

pub(super) static WIDTH: AtomicUsize = AtomicUsize::new(0);

#[cfg(census_monoid)]
static COUNTS: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];

#[allow(dead_code)]
#[inline]
pub(super) fn log(idx: usize, val: usize) {
    #[cfg(census_monoid)]
    COUNTS[idx].fetch_add(val, Relaxed);
    let _ = (idx, val);
}

pub(super) fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("read input");
    let service = args[2] == "service";
    let threads = if service { 10 } else { 4 };
    let call = || {
        let t0 = Instant::now();
        let out = crate::decode_parallel(&data, threads);
        (out, t0.elapsed().as_nanos())
    };
    let (out, ns) = if service {
        crate::parallel::with_machine(crate::parallel::Machine::service_target(), call)
    } else {
        assert_eq!(args[2], "native");
        call()
    };
    let width = WIDTH.load(Relaxed);

    #[cfg(census_monoid)]
    {
        let names = [
            "plans",
            "deferred_blocks",
            "deferred_raw_bytes",
            "deferred_expanded_bytes",
            "deferred_u16_pages",
            "deferred_edits",
            "raw_fallback_blocks",
            "raw_fallback_bytes",
            "fast_handoffs",
            "queued_handoffs",
            "fast4_codes",
            "inert1_codes",
            "lit1_codes",
            "slow_codes",
            "placed_bytes",
            "buf_pre_bytes_written",
        ];
        for (name, c) in names.iter().zip(&COUNTS) {
            eprintln!("{name}\t{}", c.load(Relaxed));
        }
    }

    match out {
        Ok(v) if args[3] == "dump" => {
            eprintln!("width\t{width}");
            std::io::stdout().lock().write_all(&v).unwrap();
        }
        Ok(v) => {
            assert_eq!(args[3], "time");
            let mut words = v.chunks_exact(8);
            let sum = words
                .by_ref()
                .map(|w| u64::from_le_bytes(w.try_into().unwrap()))
                .fold(0u64, u64::wrapping_add);
            let mut tail = [0u8; 8];
            let rem = words.remainder();
            tail[..rem.len()].copy_from_slice(rem);
            let sum = sum.wrapping_add(u64::from_le_bytes(tail));
            println!("{width}\t{ns}\t{}\t{sum:016x}", v.len());
        }
        Err(err) => {
            assert_eq!(args[3], "error");
            assert_eq!(width, 0);
            println!("{err:?}");
        }
    }
}
