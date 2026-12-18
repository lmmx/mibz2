//! (throwaway worktree only; research/distillate/recorder) One worker decoding one block over
//! and over, for counting on real hardware what `step5.py` projected: the worker's whole decode
//! (front end, construction, walk, RLE1, CRC) with one `Scratch` reused from decode to decode,
//! warm, as `kernel_trace.rs`'s second decode is. Several copies, each pinned to its own core by
//! the caller and each given a different block, are the n workers sharing the L3.
//!
//! `KERNEL` is replaced with the tag's worker kernel by the recipe, as `kernel_trace.sh` does.
//! Uses only API that is the same from v0.5.0 to master (`stream::Scanner`, `decode_block`,
//! `Scratch`, `Kernels::detect`).
//!
//!   open_load ONE.bz2 SECONDS START_UNIX_MS
//!
//! Reads the one-block stream, decodes it once (warm-up, the reference output), sleeps until
//! START_UNIX_MS, then decodes it again and again until SECONDS have passed, and checks the last
//! output against the reference (once, so the check adds no traffic to the loop). SECONDS = 0
//! does the setup alone, for subtracting it from a counted run. Prints one line: `decodes N out_bytes B per_decode_bytes P seconds S`.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type K = mibz2::bwt::KERNEL;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let seconds: f64 = a[2].parse().unwrap();
    let start_ms: u128 = a[3].parse().unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let Event::Block { symbols: b, .. } = sc.next(Vec::new()).unwrap() else { panic!("no block") };
    let mut s = Scratch::<K>::default();
    let mut reference = Vec::new();
    decode_block(&b, k, &mut s, &mut reference).unwrap();
    let mut out = Vec::with_capacity(reference.len() + 64);
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    if start_ms > now_ms {
        std::thread::sleep(Duration::from_millis((start_ms - now_ms) as u64));
    }
    let (mut n, mut bytes) = (0u64, 0u64);
    let t = Instant::now();
    if seconds > 0.0 {
        let limit = Duration::from_secs_f64(seconds);
        while t.elapsed() < limit {
            out.clear();
            decode_block(&b, k, &mut s, &mut out).unwrap();
            n += 1;
            bytes += out.len() as u64;
        }
    }
    let el = t.elapsed().as_secs_f64();
    // checked once, after the loop, so the comparison's reads do not join the counted traffic
    assert!(n == 0 || out == reference, "the last decode differs from the reference");
    println!("decodes {n} out_bytes {bytes} per_decode_bytes {} seconds {el:.6}", reference.len());
}
