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
//!
//! **Under load** (`probe KIB[,KIB...]` beside `load`): the same chase at chosen sizes, minimum
//! and median, while other cores, each pinned by the caller, run `load`: eight independent
//! chases through a private buffer (8 lanes of dependent loads in flight, as Open's walk keeps),
//! sized to miss L2 and hit L3. That is how an L3 access's latency changes with the number of
//! busy cores, the input research/distillate step 5 found missing.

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

/// a random cyclic order through every line of a `bytes`-sized buffer, as `chase` builds it:
/// `buf[i]` is the index of the next line's first word
fn cycle(bytes: usize, seed: u64) -> Vec<u64> {
    let lines = bytes / 64;
    let stride = 8;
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
    buf
}

/// `chase`, but every repetition's time kept: (minimum, median) ns a load over `reps`
/// repetitions of `steps` dependent loads each, after one warming cycle
pub fn chase_spread(bytes: usize, seed: u64, reps: usize) -> (f64, f64) {
    let buf = cycle(bytes, seed);
    let lines = bytes / 64;
    let steps = (lines * 4).max(2_000_000);
    let mut p = 0usize;
    for _ in 0..lines {
        p = buf[p] as usize;
    }
    let mut v = Vec::with_capacity(reps);
    for _ in 0..reps {
        let t = Instant::now();
        for _ in 0..steps {
            p = buf[p] as usize;
        }
        v.push(t.elapsed().as_secs_f64() / steps as f64 * 1e9);
        std::hint::black_box(p);
    }
    v.sort_by(f64::total_cmp);
    (v[0], v[v.len() / 2])
}

/// The load a busy core puts on the shared cache: `CHAINS` (8) independent pointer chases at once
/// through one random cycle of a private `bytes`-sized buffer, as Open's walk keeps 8 lanes of
/// dependent loads in flight, for `seconds` or until `stop` exists. Returns (loads, seconds).
pub fn load(bytes: usize, seed: u64, seconds: f64, stop: Option<&std::path::Path>) -> (u64, f64) {
    const CHAINS: usize = 8;
    let buf = cycle(bytes, seed);
    let lines = bytes / 64;
    // the chains start evenly spaced along the cycle (walking it once also warms the buffer)
    let mut p = [0usize; CHAINS];
    let mut at = 0usize;
    for x in p.iter_mut() {
        *x = at;
        for _ in 0..lines / CHAINS {
            at = buf[at] as usize;
        }
    }
    let t = Instant::now();
    let mut n = 0u64;
    let mut round = 0u64;
    while t.elapsed().as_secs_f64() < seconds {
        round += 1;
        if round.is_multiple_of(64) && stop.is_some_and(|s| s.exists()) {
            break;
        }
        for _ in 0..4096 {
            for x in p.iter_mut() {
                *x = buf[*x] as usize;
            }
        }
        n += 4096 * CHAINS as u64;
    }
    std::hint::black_box(p);
    (n, t.elapsed().as_secs_f64())
}

/// `distillate load KIB SECONDS [SEED [STOPFILE]]`: one busy core (run pinned by the caller)
/// until SECONDS pass or STOPFILE exists, then one line, its loads and ns a load per chain
pub fn run_load(kib: usize, seconds: f64, seed: u64, stop: Option<&std::path::Path>) {
    let (n, s) = load(kib << 10, seed, seconds, stop);
    println!("load\t{}\t{n}\t{s:.3}\t{:.2}", kib << 10, s / (n as f64 / 8.0) * 1e9);
}

/// `distillate probe KIB[,KIB...] [REPS]`: the clock, then the minimum and median latency at
/// each size, for a run beside busy cores (the caller starts and pins them)
pub fn run_sizes(kibs: &[usize], reps: usize) {
    let ghz = clock();
    println!("# clock: {ghz:.3} GHz (dependent adds)");
    println!("bytes\tns_min\tns_median\tcycles_min\tcycles_median");
    for &kib in kibs {
        let (lo, med) = chase_spread(kib << 10, kib as u64, reps);
        println!("{}\t{lo:.2}\t{med:.2}\t{:.1}\t{:.1}", kib << 10, lo * ghz, med * ghz);
    }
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
