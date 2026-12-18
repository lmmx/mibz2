//! `distillate probe`: the latencies a machine model needs, measured on the machine it runs on.
//!
//! - **Clock**: a chain of dependent register-register `add`s, one cycle each on every x86-64
//!   core of the last fifteen years, timed against the wall clock: the core's actual frequency,
//!   turbo included. (Add-immediate chains do not serve: Golden Cove's renamer folds them, which
//!   made this VM look like 10.5 GHz.)
//! - **Load-to-use latency** at a range of working-set sizes: a single pointer chase through one
//!   64-byte line in each of the buffer's lines, visited in a random cyclic order (so no
//!   prefetcher can predict it), 4 KiB pages. Reported in ns and in cycles at the measured clock.
//!
//! Each figure is the minimum of several repetitions: the machine's own latency, not its noise.

use std::time::Instant;

#[cfg(target_arch = "x86_64")]
fn add_chain(reps: u64) -> u64 {
    let mut x: u64 = 0;
    let y: u64 = std::hint::black_box(3);
    for _ in 0..reps {
        // 64 dependent adds of a register the assembler cannot see
        unsafe {
            std::arch::asm!(
                ".rept 64", "add {0}, {1}", ".endr",
                inout(reg) x,
                in(reg) y,
                options(nomem, nostack, pure),
            );
        }
    }
    x
}

/// GHz: 64 × `reps` dependent adds over the wall time they take
pub fn clock() -> f64 {
    let reps = 20_000_000u64;
    let mut best = f64::MAX;
    for _ in 0..7 {
        let t = Instant::now();
        let x = add_chain(std::hint::black_box(reps));
        let s = t.elapsed().as_secs_f64();
        std::hint::black_box(x);
        best = best.min(s);
    }
    (64 * reps) as f64 / best / 1e9
}

fn splitmix(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// ns a load when chasing one random cycle through every line of a `bytes`-sized buffer
pub fn chase(bytes: usize, seed: u64) -> f64 {
    let lines = bytes / 64;
    let stride = 8; // u64s a line
    let mut order: Vec<usize> = (0..lines).collect();
    let mut s = seed;
    for i in (1..lines).rev() {
        let j = (splitmix(&mut s) % (i as u64 + 1)) as usize;
        order.swap(i, j);
    }
    let mut buf = vec![0u64; lines * stride];
    for k in 0..lines {
        buf[order[k] * stride] = (order[(k + 1) % lines] * stride) as u64;
    }
    let steps = (lines * 4).max(4_000_000);
    let mut best = f64::MAX;
    for _ in 0..5 {
        // warm: one full cycle
        let mut p = 0usize;
        for _ in 0..lines {
            p = buf[p] as usize;
        }
        let t = Instant::now();
        for _ in 0..steps {
            p = buf[p] as usize;
        }
        let s = t.elapsed().as_secs_f64();
        std::hint::black_box(p);
        best = best.min(s);
    }
    best / steps as f64 * 1e9
}

pub fn run() {
    let ghz = clock();
    println!("# clock: {ghz:.3} GHz (dependent adds)");
    println!("bytes\tns\tcycles");
    for kib in [16usize, 24, 32, 40, 48, 64, 128, 256, 384, 512, 640, 768, 1024, 1280, 1536, 2048, 3072, 4096, 6144, 8192, 16 << 10, 32 << 10, 128 << 10, 512 << 10] {
        let ns = chase(kib << 10, kib as u64);
        println!("{}\t{ns:.2}\t{:.1}", kib << 10, ns * ghz);
    }
}
