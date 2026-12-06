#![forbid(unsafe_code)]
// (the hash is examples/ab.rs `Hash` verbatim, so its chunking stays as ab writes it)
#![allow(clippy::chunks_exact_to_as_chunks)]
//! The physical i9 screen's child: `ab run --arms ARM@THIS` spawns
//! `THIS child ARM THREADS FILE`, and this prints one JSON record in `ab child`'s shape
//! (`wall`, `cpu`, `rss_kb`, `out`, `hash`, `err`, plus `kernel_calls` and `plan`).
//!
//! Every arm is production's decoder with only its lazy kernel replaced
//! (`BzReader::parallel_lazy_as::<K>`, production's plan, trim and window), except at one
//! thread, where it is one lazy worker of `K` (`parallel_workers_with::<K>(r, 1, 4)`) as the
//! #2484 probe measured it. `K` is wrapped in `Counted`, which forwards every call and counts
//! the kernel's invocations, so a record proves the kernel under test actually ran.
//!
//! Arms (registration: README.md):
//! - `ship-open`, `ship-open-aa`: shipped `mibz2::bwt::OpenCells` (the second an in-executable
//!   A/A control: identical code under another name);
//! - `opt-narrow`: #2484's matched reimplementation, `OptOpenCells<SHIP_ORIG_NARROW>`;
//! - `opt-aos6fp`: #2484's candidate, `OptOpenCells<SHIP_AOS6FP_U128>` (Aos6Hot +
//!   1 KiB u128 PerChFull);
//! - `opt-aos6fp-lpair`, `opt-aos6fp-allpair`: #2484's sibling endpoints `Aos6FastPerCh(1)` and
//!   `Aos6FastPerCh(2)` (the variant's arms, README record).
//!
//! `check FILE..` decodes every file with every arm at 1, 4 and 10 threads and compares the
//! output hash and length with libbzip2-independent `mibz2::decode`'s (untimed).

use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use a6b_selective_intern_and_overlay_compose::ship_open_adapter::{
    OptOpenCells, SHIP_AOS6FP_ALLPAIR, SHIP_AOS6FP_LPAIR, SHIP_AOS6FP_U128, SHIP_ORIG_NARROW,
};
use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::runs::Runs;
use mibz2::Kernels;

static CALLS: AtomicU64 = AtomicU64::new(0);

/// `K` with every `InverseBwt` call forwarded and counted
#[derive(Default)]
struct Counted<K>(K);

impl<K: InverseBwt> InverseBwt for Counted<K> {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        CALLS.fetch_add(1, Ordering::Relaxed);
        self.0.invert(ll, counts, orig_ptr, out)
    }
    fn wants_checkpoints(&self) -> bool {
        self.0.wants_checkpoints()
    }
    fn invert_checkpointed(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        checkpoints: &[[u32; 256]],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        CALLS.fetch_add(1, Ordering::Relaxed);
        self.0
            .invert_checkpointed(ll, counts, checkpoints, orig_ptr, out)
    }
    fn invert_in_place(&mut self, ll: &mut Vec<u8>, counts: &[u32; 256], orig_ptr: u32) -> bool {
        CALLS.fetch_add(1, Ordering::Relaxed);
        self.0.invert_in_place(ll, counts, orig_ptr)
    }
    fn reads_runs(&self) -> bool {
        self.0.reads_runs()
    }
    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> bool {
        CALLS.fetch_add(1, Ordering::Relaxed);
        self.0.invert_runs(r, n, orig_ptr, out, k)
    }
}

const ARMS: [&str; 6] = [
    "ship-open",
    "ship-open-aa",
    "opt-narrow",
    "opt-aos6fp",
    "opt-aos6fp-lpair",
    "opt-aos6fp-allpair",
];

/// `ab`'s output hash (examples/ab.rs `Hash`, without its optional SHA-256): 4 lanes of a
/// multiply-rotate over 8-byte words, the same however the bytes are cut into reads
struct Hash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
}

impl Hash {
    fn new() -> Self {
        Hash {
            h: [1, 2, 3, 4],
            tail: [0; 32],
            nt: 0,
            n: 0,
        }
    }
    #[inline]
    fn block(&mut self, b: &[u8]) {
        for (i, w) in b.chunks_exact(8).enumerate() {
            let w = u64::from_le_bytes(w.try_into().unwrap());
            self.h[i] = (self.h[i] ^ w)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .rotate_left(31);
        }
    }
    fn update(&mut self, mut b: &[u8]) {
        self.n += b.len() as u64;
        if self.nt > 0 {
            let k = (32 - self.nt).min(b.len());
            self.tail[self.nt..self.nt + k].copy_from_slice(&b[..k]);
            self.nt += k;
            b = &b[k..];
            if self.nt < 32 {
                return;
            }
            let t = self.tail;
            self.block(&t);
            self.nt = 0;
        }
        let mut c = b.chunks_exact(32);
        for x in &mut c {
            self.block(x);
        }
        let r = c.remainder();
        self.tail[..r.len()].copy_from_slice(r);
        self.nt = r.len();
    }
    fn finish(&self) -> String {
        let mut x = self.n;
        for (i, h) in self.h.iter().enumerate() {
            x = (x ^ h.rotate_left(i as u32 * 16)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        }
        for &b in &self.tail[..self.nt] {
            x = (x ^ b as u64).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        }
        format!("{x:016x}")
    }
}

/// Every byte of `r` through `h`, through `ab`'s 4 MiB read buffer
fn drain(mut r: impl Read, h: &mut Hash) -> Result<(), String> {
    let mut buf = vec![0u8; 4 << 20];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => h.update(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn run<K: InverseBwt + 'static>(threads: usize, path: &str, h: &mut Hash) -> Result<(), String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if threads == 1 {
        drain(
            mibz2::BzReader::parallel_workers_with::<Counted<K>>(
                f,
                1,
                mibz2::parallel::SLOTS_PER_THREAD,
                Kernels::detect(),
            ),
            h,
        )
    } else {
        drain(
            mibz2::BzReader::parallel_lazy_as::<Counted<K>>(f, threads),
            h,
        )
    }
}

fn decode(arm: &str, threads: usize, path: &str, h: &mut Hash) -> Result<(), String> {
    match arm {
        "ship-open" | "ship-open-aa" => run::<OpenCells>(threads, path, h),
        "opt-narrow" => run::<OptOpenCells<SHIP_ORIG_NARROW>>(threads, path, h),
        "opt-aos6fp" => run::<OptOpenCells<SHIP_AOS6FP_U128>>(threads, path, h),
        "opt-aos6fp-lpair" => run::<OptOpenCells<SHIP_AOS6FP_LPAIR>>(threads, path, h),
        "opt-aos6fp-allpair" => run::<OptOpenCells<SHIP_AOS6FP_ALLPAIR>>(threads, path, h),
        _ => Err(format!("unknown arm {arm}")),
    }
}

/// This process's (CPU seconds, user + system, every thread's, exited ones included; peak
/// RSS KiB): `getrusage(RUSAGE_SELF)`, as `ab child` reads them
fn usage() -> (f64, i64) {
    use nix::sys::resource::{getrusage, UsageWho};
    match getrusage(UsageWho::RUSAGE_SELF) {
        Ok(u) => {
            let t = |tv: nix::sys::time::TimeVal| tv.tv_sec() as f64 + tv.tv_usec() as f64 * 1e-6;
            (t(u.user_time()) + t(u.system_time()), u.max_rss())
        }
        Err(_) => (0.0, 0),
    }
}

fn child(arm: &str, threads: usize, path: &str) {
    let mut h = Hash::new();
    let t0 = Instant::now();
    let res = decode(arm, threads, path, &mut h);
    let wall = t0.elapsed().as_secs_f64();
    let (cpu, rss) = usage();
    let calls = CALLS.load(Ordering::Relaxed);
    let mut err = res.err().unwrap_or_default().replace('"', "'");
    if err.is_empty() && calls == 0 && h.n > 0 {
        err = "kernel under test never ran".into();
    }
    let plan = if threads == 1 {
        "workers_with(1)"
    } else {
        "parallel_lazy_as"
    };
    println!(
        "{{\"wall\":{wall:.4},\"cpu\":{cpu:.4},\"rss_kb\":{rss},\"out\":{},\"hash\":\"{}\",\"kernel_calls\":{calls},\"plan\":\"{plan}\",\"err\":\"{err}\"}}",
        h.n,
        h.finish()
    );
}

fn check(files: &[String]) -> i32 {
    let mut bad = 0;
    for path in files {
        let data = std::fs::read(path).expect("read");
        let want = match mibz2::decode(&data) {
            Ok(v) => {
                let mut h = Hash::new();
                h.update(&v);
                Some((h.finish(), h.n))
            }
            Err(_) => None,
        };
        for arm in ARMS {
            for t in [1usize, 4, 10] {
                CALLS.store(0, Ordering::Relaxed);
                let mut h = Hash::new();
                let res = decode(arm, t, path, &mut h);
                let got = res.as_ref().ok().map(|_| (h.finish(), h.n));
                let ok = got == want && (want.is_none() || CALLS.load(Ordering::Relaxed) > 0);
                println!(
                    "{} {path} {arm} t={t} got={got:?} want={want:?} calls={} err={:?}",
                    if ok { "PASS" } else { "FAIL" },
                    CALLS.load(Ordering::Relaxed),
                    res.err()
                );
                bad += usize::from(!ok);
            }
        }
    }
    println!("check: {bad} failure(s)");
    i32::from(bad > 0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("child") if args.len() == 4 => {
            child(&args[1], args[2].parse().expect("threads"), &args[3])
        }
        Some("check") => std::process::exit(check(&args[1..])),
        _ => {
            eprintln!("usage: a6b-aos6fp-ship-i9 child ARM THREADS FILE | check FILE..");
            std::process::exit(2)
        }
    }
}
