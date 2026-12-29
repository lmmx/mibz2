//! One fresh decode of FILE through `BzReader::parallel`, read to EOF in 4 MiB reads as
//! examples/ab.rs's `mibz2` arm reads it, then dropped; the call's wall, and with `trace` the
//! scanner's critical path: when its first input came, its window copies, its reading, its
//! waits, and the tail after its last block.
//!
//! probe FILE THREADS [WORKERS]
use std::io::Read;
use std::time::Instant;

use mibz2::{BzReader, Kernels};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let threads: usize = a[2].parse().unwrap();
    let workers: Option<usize> = a.get(3).map(|w| w.parse().unwrap());
    #[cfg(feature = "trace")]
    mibz2::trace::set_level(1);
    #[cfg(feature = "trace")]
    mibz2::trace::mark(mibz2::trace::Kind::ThreadStart, 0);
    let mut buf = vec![0u8; 4 << 20];
    let t0 = Instant::now();
    let f = std::fs::File::open(&a[1]).unwrap();
    let mut r = match workers {
        None => BzReader::parallel(f, threads),
        Some(w) => BzReader::parallel_workers(f, w, 4 * w, Kernels::detect(), true),
    };
    let (mut n, mut sum) = (0u64, 0u64);
    let mut first = None;
    loop {
        let k = r.read(&mut buf).unwrap();
        if k == 0 {
            break;
        }
        first.get_or_insert_with(|| t0.elapsed());
        n += k as u64;
        // (a cheap order-sensitive digest: the harness's hash is not what is timed here)
        for w in buf[..k].chunks_exact(8) {
            sum = sum.rotate_left(5) ^ u64::from_le_bytes(w.try_into().unwrap());
        }
    }
    let eof = t0.elapsed();
    if std::env::var_os("PROBE_FORGET").is_some() {
        std::mem::forget(r);
        println!("wall {:.3} bytes {n} sum {sum:016x}", eof.as_secs_f64() * 1e3);
        return;
    }
    drop(r);
    let wall = t0.elapsed();
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
    print!(
        "wall {:.3} eof {:.3} first {:.3} bytes {n} sum {sum:016x}",
        ms(wall),
        ms(eof),
        ms(first.unwrap_or_default())
    );
    #[cfg(feature = "trace")]
    report();
    println!();
}

#[cfg(feature = "trace")]
fn report() {
    use mibz2::trace::{self, Kind::*};
    let ts = trace::take();
    let t0 = ts.iter().flat_map(|t| t.marks.iter()).map(|m| m.ns).min().unwrap_or(0);
    let at = |ns: u64| (ns - t0) as f64 / 1e6;
    let mut last_end = 0f64;
    let mut dec = 0f64;
    let (mut scan_end, mut first_in) = (0f64, None);
    let (mut inwait, mut maint, mut slot, mut read) = (0f64, 0f64, 0f64, 0f64);
    let mut n_workers = 0;
    for t in &ts {
        let scanner = t.marks.iter().any(|m| matches!(m.kind, Issued));
        let mut start = 0;
        let mut worked = false;
        for (i, m) in t.marks.iter().enumerate() {
            match m.kind {
                DecodeStart => start = m.ns,
                DecodeEnd => {
                    worked = true;
                    dec += (m.ns - start) as f64 / 1e6;
                    last_end = last_end.max(at(m.ns));
                }
                _ => {}
            }
            if !scanner {
                continue;
            }
            let Some(next) = t.marks.get(i + 1) else { continue };
            let d = (next.ns - m.ns) as f64 / 1e6;
            match m.kind {
                InputWait => inwait += d,
                InputGot => {
                    first_in.get_or_insert(at(m.ns));
                    maint += d;
                }
                SlotWait => slot += d,
                SlotGot | Window | InputEnd => read += d,
                _ => {}
            }
            if matches!(m.kind, Enqueued) {
                scan_end = at(m.ns);
            }
        }
        n_workers += usize::from(worked);
    }
    print!(" workers {n_workers} first_in {:.3} inwait {inwait:.3} maint {maint:.3} slot {slot:.3} read {read:.3} scan_end {scan_end:.3} last_dec {last_end:.3} dec {dec:.3}", first_in.unwrap_or(0.0));
}
