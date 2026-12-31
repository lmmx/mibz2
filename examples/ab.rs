//! An interleaved A/B harness for whole decoders: each run is one process decoding one
//! file from disk, end to end (headers, Huffman, MTF, the T-vector, the walk and its
//! joining, RLE1, CRCs), its output hashed so every arm's bytes are compared.
//!
//! ```text
//! ab gen DIR [SCALE]                 the crate's corpora (tests/common), libbzip2 -9, into DIR;
//!                                     text from the pinned tree (`bench_corpora`), its SHA-256 printed
//! ab validate --arms ARM[,ARM...]    check support in this build (or in each ARM@EXE build)
//! ab validate run OUT.jsonl [options] FILE..  validate the run arguments without opening
//!                                            the output or inputs, settling or decoding
//! ab run OUT.jsonl [options] FILE..  time the arms on each file; one JSON line a run
//!     --arms a,b,c     arms (default mibz2,pbz2,lbzip2); ARM@EXE runs ARM in another
//!                      build of this harness (a baseline commit's, or bench/alternatives'),
//!                      so builds compare in the same process shape
//!     --threads 1,4    thread counts (1-thread runs are pinned to one CPU, so a
//!                      decoder's helper threads share its core)
//!     --rounds N       rounds (default 5); each round runs every arm once per file and
//!                      thread count, the arms' order rotated a step each round and
//!                      reversed every other cycle of rounds (`arm_order`): over 2 × arms
//!                      rounds, each arm runs in each position equally often
//!     --round-start N  the first round's global id (default 0): rounds N..N+rounds run, with
//!                      `arm_order` and --cap read at the global id, so a run resumed with
//!                      --round-start N continues exactly the order of one long run from its
//!                      round N (a cooperative batch, bench/coop_measure.py)
//!     --cap ARM=N,..   run ARM (as given in --arms) in the first N rounds only (global ids)
//!     --pin CPU        the CPU 1-thread runs are pinned to (default 1)
//!     --spread         pin a run of T threads, where the machine has at least T physical
//!                      cores, to one CPU on each of T cores (its first SMT sibling), so 2
//!                      threads on CI's 2-core runners are two cores' worth, never one
//!                      core's two siblings; more threads than cores run unpinned
//!     --max-busy C     before each run, wait until the other processes keep at most C
//!                      cores busy (default 1.5; sampled over 2 s while nothing of ours runs)
//!     --settle S       that sample's length in seconds (default 2; CI's runners, which
//!                      run nothing else, take a shorter one). `--settle 0` (bench 3.10.0)
//!                      sleeps before no run: the gate reads the other processes from the
//!                      runs themselves, over up to the latest 2 s of this invocation's runs
//!                      since its last sample (each run's busy jiffies less the child's CPU and
//!                      the held spinner's; a CPU's own share where the run left it free or
//!                      had that one CPU, and what no CPU accounts for, such as anything on
//!                      an unpinned run's CPUs, counted as one CPU's), and the instantaneous
//!                      runnable count. Only
//!                      before the first run, or when that window or count shows the others
//!                      busy, does it take the 2 s sample above (and wait as above). Never a
//!                      gap shorter than 2 s: 0.2 s lands in the clock's ramp-down
//!                      (docs/notebook/2026-11-28-i9-clock-modes-verdict.md). Each record
//!                      carries `gate`: {kind window|sample, settle_s, span_s, runs,
//!                      procs_running, why}
//!     --settle-at T=S,..
//!                      a different settle S at T threads (bench 3.10.0): pause only in the
//!                      cells that need it, e.g. `--settle 0 --settle-at 20=2`
//!     --machine-state  also record, beside each run, its cycles and instructions and the
//!                      clock and package temperature before and after (`machine`: off by
//!                      default, recorded and never judged)
//!     --sysfs-state    only the parent's half of `--machine-state`: the clock, governor,
//!                      EPP, turbo and package temperature read from sysfs before each run
//!                      is spawned and after it exits, with their timestamps. The child is
//!                      untouched: no counters, no CPU-set sampling, `AB_MACHINE_STATE`
//!                      cleared (bench 3.5.0; recorded and never judged)
//!     --cores T=N,..   pin a run of T threads to every CPU (every SMT sibling) of the
//!                      first N cores (`cores_list`): `--cores 8=4,10=10` runs 8 threads on
//!                      4 whole cores of the i9, 10 on all ten, so the affinity is whole
//!                      cores, as an unpinned process's is; refused where the affinity has
//!                      fewer than N cores, and beside --unpinned; other thread counts are
//!                      placed as without it (--spread's, say)
//!     --unpinned       run every run, whatever its threads (1 included), on every online
//!                      CPU (`taskset -c` with the explicit list, recorded as the record's
//!                      `cpus`), so an unpinned record names its CPUs rather than `all`
//!                      (inherited affinity); refused beside --spread, --pin or --hold-cpu
//!     --hold-cpu N|auto
//!                      hold one CPU busy around each run (bench 3.8.0; off by default, and
//!                      for workstation runs: an idle machine starts a decode in a slow mode,
//!                      cold-start/20261110T102700Z): a spinner, a thread of this process
//!                      pinned to CPU N, started and seen running there before the settle
//!                      gate, held through the decode until the child is reaped, then stopped
//!                      and joined (on an error or a panic too; as a thread it dies with this
//!                      process). `auto` takes the last CPU of the last core the run's CPUs
//!                      leave free, else a CPU the run doesn't use (an SMT sibling), else
//!                      the last CPU (`pick_hold`); `overlap` records whether its core shares
//!                      a CPU with the run's (always so for an unpinned run). The gate and
//!                      `others_busy` take the spinner's own CPU off (its raw readings kept),
//!                      and its CPU is never the decoder's. Never passed to the child, so an
//!                      ARM@EXE build without the option runs as before. Recorded as
//!                      `held_spinner`: {cpu, auto, overlap, decoder_cpus, owner, cpu_s,
//!                      pre_busy_raw, pre_one_raw, others_busy_raw}
//!     --hold-max-threads T
//!                      hold only around runs of at most T threads (default: every run)
//!     --prespin-ms MS  spin every CPU this process may use for MS ms (one thread pinned to
//!                      each, all to a shared deadline; the held spinner's CPU left out) just
//!                      before each child is spawned, so no decode starts from an idle machine
//!                      (bench 3.9.0; off by default, and for workstation runs at or above the
//!                      knee: bench-clock-mechanism found the decode at 10 workers at the low
//!                      clock in 90% of runs after 0.2 s of idle, 40% after 1 s, and none
//!                      after a 100 ms spin). Parent-only, never passed to the child. Recorded
//!                      as `prespin`: {ms, cpus, pin_failed, wall_s}; with --machine-state
//!                      each run's `cycles_per_ref` is its clock against the reference clock
//! ab summary OUT.jsonl [--ref ARM]   best and median wall and CPU, peak RSS, and paired
//!                                    ratios against ARM (geometric mean, 95% CI over rounds)
//! ab child ARM THREADS FILE [--hold-cpu N|auto]
//!                                    one run (what `run` spawns, never with the option).
//!                                    `--hold-cpu`, for a driver spawning the child itself:
//!                                    the child holds its own spinner thread, started before
//!                                    the sampler and the counters and stopped before its CPU
//!                                    is read, that CPU taken off the decode's and left out
//!                                    of the per-thread split; `auto` picks against the CPUs
//!                                    the child may run on (`held_spinner`, owner `child`)
//! ab env                             the machine as the runs see it, one JSON line: the
//!                                    CPUs allowed, their physical cores, the cgroup's CPU
//!                                    quota, and whether the run-queue counter counts
//!                                    (and `machine`: the cpufreq driver, governor, EPP,
//!                                    turbo, and what perf can count). Active: it spins
//!                                    2 x CPUs threads for 0.3 s and opens perf counters
//! ab env --facts                     passive: the same machine facts read from procfs,
//!                                    sysfs and sched_getaffinity alone, no spin thread and
//!                                    no perf counter opened; the CPUs allowed (the
//!                                    affinity and Cpus_allowed_list, which must agree), the
//!                                    cores, and the CPU quota of the process's effective
//!                                    cgroup hierarchy, every ancestor read (v1 or v2):
//!                                    established unlimited, a limit, or unknown with why
//!                                    (`facts`; bench 3.5.0)
//! ab settle [--seconds N] [--interval S]
//!                                    untimed: sample the clock and the package temperature
//!                                    until they hold within a registered tolerance or N
//!                                    seconds pass, one JSON line (`machine::settle`)
//! ab sample [--count N] [--interval S]
//!                                    untimed and read-only: exactly N readings of the
//!                                    machine's state (default 10), S seconds apart (default
//!                                    1), one JSON line each, whatever they read; it never
//!                                    stops early, waits for nothing and never fails
//!                                    (`machine::sample`)
//! ab telemetry-check                 untimed: the machine-state recorder's failure paths
//!                                    (a failed enable or disable, a missing counter,
//!                                    multiplexing, the user-only fallback) and coverage
//!                                    (inheritance, the region), one JSON line a case;
//!                                    exits 1 if any case FAILs (`machine::check`)
//! ```
//!
//! Arms, block-parallel unless said:
//!
//! - `mibz2` (this build: `BzReader::new`, or `BzReader::parallel`, the cooperative
//!   policy's plan since it became the default), `mibz2-scalar` (the portable kernels),
//!   `mibz2-workers` (THREADS workers of a block each, `Plan::Workers`: the decoder before
//!   the policy, 2 blocks in flight a worker), `mibz2-workers-w` (the same plan with the
//!   default's window, `parallel::SLOTS_PER_THREAD` blocks a worker: below 6 physical
//!   cores, exactly what `mibz2` runs);
//! - `mibz2-coop2`, `-coop3`, `-coop4` (the cooperative decoder, `bwt::Cooperative`:
//!   THREADS cores as THREADS / K teams of K, `BzReader::parallel_planned`, 2 blocks in
//!   flight a team), `mibz2-team2`, `-team3`, `-team4` (the same plans with the default's
//!   window, `parallel::SLOTS_PER_THREAD` blocks a team) and
//!   `mibz2-auto` (the cooperative policy's plan for THREADS, `Plan::for_threads`: today's
//!   workers below 6 physical cores, else teams of 2 capped by the L3);
//! - `mibz2-pipe2`, `-pipe3`, `-pipe4` (research: the pipelined team,
//!   `BzReader::parallel_pipelined`, its leader's RLE1, CRC and next move-to-front overlapped
//!   with its helpers' build and walk: THREADS / K teams of K in the teamK arms' window);
//! - `mibz2-pipe2-park`, `-pipe3-park`, `-pipe4-park`, and the same with `-spin2k`,
//!   `-small` and `-both` (research: a pipeK arm with its levers,
//!   `BzReader::parallel_pipelined_levers`: `park`, its waits for the build's end parking
//!   after the same 4,096 spins; `spin2k`, those waits yielding after 2,000 spins, the
//!   spin-budget control; `small`, its leader staging on after a block below `MIN_COOP`;
//!   `both`, park and small together), each its pipeK arm's plan and window;
//! - `pbz2` (pbz2 0.2.0, a dev-dependency only: `DecoderReader`, or
//!   `ParallelDecoder::with_threads`);
//! - `libbzip2` (libbzip2 1.0.8, C, the bzip2 crate's bundled source: `MultiBzDecoder`),
//!   single-threaded;
//! - `lbzip2` (`lbzip2 -dc -nT`) and `indexed_bzip2` (bench/ib.py: indexed_bzip2's
//!   `IndexedBzip2File(parallelization=T)`), programs whose output is read through a pipe
//!   and hashed here, their CPU and peak RSS their own (an interpreter's start left out);
//! - in bench/alternatives' build of this harness only (`cfg(mibz2_alternatives)`: crates
//!   with dependencies of their own, kept out of this crate's dev-dependencies):
//!   `libbz2-rs` (libbz2-rs-sys, the Rust port of libbzip2, through the bzip2 crate 0.6:
//!   `MultiBzDecoder`), single-threaded; `lbzip2-rs` (the `lbzip2` crate:
//!   `StreamingBz2Read`, on the CPUs it may run on); `fbz` (`fbz::Reader`, `threads: T`);
//!   `bz2ngrs` (Softleif's Rust port of bz2-ng: `DecompressReader`), single-threaded;
//!   `bz2ngrs-oneshot` (`Decoder::decompress_all_to_vec` on the file read whole), beside
//!   `mibz2-oneshot` (`mibz2::decode` likewise), so the readers' cost shows apart;
//! - `mibz2-whole` (`mibz2::decode_parallel` on the file read whole: the shipped whole-output
//!   path, each block placed at its offset and written there by copier threads),
//!   `mibz2-whole-firsttouch` (the same decoder with the previous assembly, #3294's: a helper
//!   first-touches the output ahead of the reader, which copies every block:
//!   `whole-output-parallel-placement-production`) and `mibz2-whole-append` (the same decoder
//!   with the assembly before that, every block appended on the reader with
//!   `extend_from_slice` into `Vec::with_capacity(4 x input)`): `decode-parallel-prefault-output`;
//! - `mibz2-inmem` and `mibz2-inmem-lent` (`BzReader::parallel_in_memory` on the file read whole,
//!   read through `Read` or each block lent through `fill_buf`: the public in-memory reader,
//!   0.5.27 on), beside `mibz2-mem` and `mibz2-mem-lent` (`BzReader::parallel` over the same
//!   bytes in memory, likewise): its matched reference; and `mibz2-mem-stream`
//!   (`BzReader::parallel_with` at `parallel`'s own window over the same bytes): the stream
//!   decoder at its shipped trim, whatever `parallel` dispatches to. Their `last_byte_s - read_s` is the
//!   reader's own span, the input already in memory (bench-release-in-memory);
//! - `bz2ng` (bz2-ng's C `bzip2 -dc`, the program AB_BZ2NG names: bench/compete.sh builds
//!   it), single-threaded;
//! - `DECODER-whole`, for each other decoder above (bench 3.11.0): the same decoder giving its
//!   whole output in one `Vec`, beside `mibz2-whole`, with the same spans (`api_s` is the figure
//!   to compare). In process, the file is read first (`read_s`), then the crate's own
//!   whole-output call where it has one (`pbz2::decompress` at 1 thread, `fbz::decompress`,
//!   `lbzip2`'s `decompress_parallel_uncapped`, `bz2ngrs`'s `decompress_all_to_vec`), else its
//!   reader's `read_to_end` (libbzip2, libbz2-rs, pbz2 in parallel). A program's `api_s` runs
//!   from its spawn (indexed_bzip2's from its ready line) to its pipe's last byte in the
//!   `Vec`, so it includes the program reading the file.
//!
//! A single-threaded arm runs once a round on each file, at the fewest threads, and the
//! summaries pair that run with the reference's at every thread count.
//!
//! Recorded a run: wall (the decode, from opening the file to the last byte read), CPU
//! (user + sys, of every thread of the process: `getrusage`'s RUSAGE_SELF, and
//! RUSAGE_CHILDREN for a program's arm), peak RSS, output bytes and hash; each busy
//! thread's CPU and the threads' summed run-queue wait (time runnable but not running,
//! /proc's schedstat); and around it, the CPUs the run was given, the 1-minute load, the
//! cores the other processes kept busy during the run (the machine's busy time less the
//! run's own CPU), the steal, and the cgroup's CPU throttling and the CPU pressure stall
//! time (PSI) over the run, where the kernel has them (null where not).
//! With `--machine-state` only (bench 3.3.0; the `machine` module): the run's cycles,
//! instructions and task clock (perf, inherited by its threads, enabled one after another
//! just before the wall's clock starts and disabled one after another just after it stops:
//! `perf_skew_ns` bounds the difference), cycles over the task clock, and the clock, governor, EPP,
//! turbo and package temperature before and after it; each null with a reason where it
//! can't be read.
//!
//! **Each thread's CPU is sampled from /proc every 10 ms** (and once more after the last
//! byte is read, before an in-process decoder is dropped), so a thread that ends between
//! samples loses at most about 10 ms, against the clock ticks' own 10 ms. Before bench
//! 3.0.0 the sampling was every 50 ms: mibz2's workers end when the jobs run out, before
//! the reader's last block, and lost up to 50 ms each, 0.1-0.35 s a run uncounted in the
//! per-thread split (never in the CPU total, which is the kernel's). The split's shortfall
//! against the total stays in the record, as the report's unattributed CPU. The sampler
//! is the harness's, not the decode's: it moves itself off the CPUs a run is pinned to
//! (onto the machine's others, where there are any: `sampler_cpus`), so it never preempts
//! a pinned decode, and its own CPU (RUSAGE_THREAD, exact: `sampler_s`) is left out of
//! the run's CPU. `AB_SAMPLE_MS` sets its interval (0: none, to measure its cost). A
//! 1-thread run of an in-process arm has no sampler: its split is its own thread's CPU
//! (RUSAGE_THREAD), and anything else its process spent shows as unattributed.
//!
//! **The child's record is schema `ab-child/2`** (bench 3.6.0): beside its figures, `out`
//! and `hash`, and `err` (the error's text, empty on success), it carries `schema`, and
//! `err_kind` and `err_block` (a decoder error's kind and block, from the reader's
//! `mibz2::Error`; both null on success, or where the error carries no block). A decoder
//! error is reported in the record, and the child exits normally. For untimed checks only,
//! never set by `ab run`: `AB_SHA256=1` adds `sha256`, a SHA-256 of the output (null
//! without it), and `AB_READ_BUF=BYTES` sets the read buffer (4 MiB without it).
//!
//! **Phase spans** (claim whole-output-timing-fidelity; owner direction 14 December 2026,
//! benchmark fidelity): `wall` is unchanged, one region from before the decode to after
//! the output is verified, and keeps its meaning in every scorer and recorded bundle.
//! Inside it, on the same clock and only for in-process arms that mark them, the record
//! adds: for the whole-output arms (`mibz2-whole`, `mibz2-whole-firsttouch`, `mibz2-whole-append`, `mibz2-oneshot`)
//! and, with `last_byte_s` as well, the in-memory reader arms (`mibz2-inmem`, `mibz2-inmem-lent`, `mibz2-mem`, `mibz2-mem-lent`)
//! `read_s` (reading the compressed file whole), `api_s` (the decode call alone, to its
//! return with every output byte in one `Vec`) and `verify_s` (the harness's serial hash
//! of that `Vec`, single-threaded, after the call returned); and for the streaming arms
//! `last_byte_s` (from the region's start to the read that returned end of file: the
//! consumer's hash, overlapped with the decode, inside it; the reader's drop and every
//! later teardown after it). `read_s + api_s` is the public API's return latency on a
//! file read whole, `verify_s` the verification the whole-output arms pay serially and the
//! streaming arms overlap, and `wall` the total elapsed. A comparison of architectures
//! names its boundary: `wall` against `wall` (each consumer's verification inside), or a
//! whole arm's `read_s + api_s` against a streaming arm's `last_byte_s` less its consumer's
//! hash, never a mixture; no span replaces `wall` as a throughput figure. Absent for
//! program arms and for arms that do not mark them.

#[path = "../tests/common/mod.rs"]
mod common;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Default)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14], // ru_maxrss (KiB) first
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    fn sched_setaffinity(pid: i32, size: usize, mask: *const u64) -> i32;
    fn sched_getaffinity(pid: i32, size: usize, mask: *mut u64) -> i32;
    fn sched_getcpu() -> i32;
}

/// (CPU seconds, peak RSS in KiB) of this process (who 0), its waited-for children (-1)
/// or the calling thread (1, RUSAGE_THREAD)
fn rusage(who: i32) -> (f64, i64) {
    let mut r = Rusage::default();
    // SAFETY: a plain out-parameter of the size the kernel writes (struct rusage, LP64)
    unsafe { getrusage(who, &mut r) };
    let t = |tv: [i64; 2]| tv[0] as f64 + tv[1] as f64 * 1e-6;
    (t(r.utime) + t(r.stime), r.rest[0])
}

/// (voluntary, involuntary) context switches of this process (who 0), every thread's,
/// live and exited, summed (`machine`'s per-run telemetry, bench 3.4.0)
fn ctx_switches() -> (i64, i64) {
    let mut r = Rusage::default();
    // SAFETY: a plain out-parameter of the size the kernel writes (struct rusage, LP64)
    unsafe { getrusage(0, &mut r) };
    // (ru_nvcsw and ru_nivcsw: the last two of the 14 longs after the two timevals)
    (r.rest[12], r.rest[13])
}

/// A streaming 64-bit hash of the output (4 lanes of a multiply-rotate over 8-byte
/// words; the same however the bytes are cut into reads)
struct Hash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
    /// with `AB_SHA256=1` only (untimed checks): a SHA-256 of the same stream, beside the
    /// 64-bit hash, for byte-exact identity
    sha: Option<Sha256>,
}

impl Hash {
    fn new() -> Self {
        Hash {
            h: [1, 2, 3, 4],
            tail: [0; 32],
            nt: 0,
            n: 0,
            sha: std::env::var("AB_SHA256")
                .is_ok_and(|v| v == "1")
                .then(Sha256::new),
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
        if let Some(s) = &mut self.sha {
            s.update(b);
        }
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

/// SHA-256 (FIPS 180-4), streaming: a byte-exact output identity for untimed checks, only
/// with `AB_SHA256=1` (never set by a timed run)
struct Sha256 {
    st: [u32; 8],
    buf: [u8; 64],
    nb: usize,
    len: u64,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    fn new() -> Self {
        Sha256 {
            st: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            nb: 0,
            len: 0,
        }
    }

    fn compress(st: &mut [u32; 8], b: &[u8]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(b[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *st;
        for (&k, &wi) in Self::K.iter().zip(w.iter()) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k)
                .wrapping_add(wi);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in st.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *x = x.wrapping_add(y);
        }
    }

    fn update(&mut self, mut b: &[u8]) {
        self.len += b.len() as u64;
        if self.nb > 0 {
            let k = (64 - self.nb).min(b.len());
            self.buf[self.nb..self.nb + k].copy_from_slice(&b[..k]);
            self.nb += k;
            b = &b[k..];
            if self.nb < 64 {
                return;
            }
            let t = self.buf;
            Self::compress(&mut self.st, &t);
            self.nb = 0;
        }
        let mut c = b.chunks_exact(64);
        for x in &mut c {
            Self::compress(&mut self.st, x);
        }
        let r = c.remainder();
        self.buf[..r.len()].copy_from_slice(r);
        self.nb = r.len();
    }

    fn hex(&self) -> String {
        let mut st = self.st;
        let mut tail = self.buf[..self.nb].to_vec();
        tail.push(0x80);
        while tail.len() % 64 != 56 {
            tail.push(0);
        }
        tail.extend_from_slice(&(self.len * 8).to_be_bytes());
        for blk in tail.chunks_exact(64) {
            Self::compress(&mut st, blk);
        }
        st.iter().map(|x| format!("{x:08x}")).collect()
    }
}

/// Move the calling thread (the sampler) off the CPUs its process is pinned to, onto the
/// machine's other online CPUs, so it never preempts a pinned decode: the CPUs it moved
/// to, or None where there are none (a run on every CPU) or the kernel refuses
fn off_the_pin() -> Option<String> {
    let status = std::fs::read_to_string("/proc/thread-self/status").ok()?;
    let pinned = cpu_list(
        status
            .lines()
            .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))?,
    );
    let online = cpu_list(&std::fs::read_to_string("/sys/devices/system/cpu/online").ok()?);
    let others: Vec<usize> = online.into_iter().filter(|c| !pinned.contains(c)).collect();
    if others.is_empty() || others.iter().any(|&c| c >= 1024) {
        return None;
    }
    let mut mask = [0u64; 16];
    for &c in &others {
        mask[c / 64] |= 1 << (c % 64);
    }
    // SAFETY: a cpu_set_t of 1024 bits, read by the kernel; pid 0 is the calling thread
    let ok = unsafe { sched_setaffinity(0, std::mem::size_of_val(&mask), mask.as_ptr()) } == 0;
    ok.then(|| {
        others
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",")
    })
}

/// Each thread, by its id: its name, its CPU (ticks) and its run-queue wait (ns: time
/// runnable, waiting for a CPU). Keyed by the id alone, the name read with the CPU from
/// the same `stat`: a name read apart can come back empty as a thread ends, and before
/// bench 3.0.0 that made a second entry for the same thread, counted twice
type Seen = BTreeMap<u32, (String, u64, u64)>;

/// A run's threads, as `Threads::finish` gives them: how many were busy, each one's CPU
/// ("name=seconds ..."), their summed run-queue wait, the sampler's own CPU (seconds,
/// exact) and the CPUs it ran on ("pinned": the run's own)
type Busy = (usize, String, f64, f64, String);

/// Each thread's CPU and run-queue wait of process `pid`, sampled every 10 ms until `stop`,
/// the last sample of each thread kept (both only grow)
struct Threads {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    seen: std::sync::Arc<std::sync::Mutex<Seen>>,
    /// the sampler: its own CPU seconds (RUSAGE_THREAD) and the CPUs it ran on, when it
    /// could leave the run's pinned CPUs
    handle: Option<std::thread::JoinHandle<(f64, Option<String>)>>,
    pid: u32,
    /// the CPUs seen (`--machine-state` only)
    cpus: Option<SeenCpus>,
}

/// A schedstat file's run-queue wait (its second field, ns), 0 where it can't be read
fn run_delay(path: &std::path::Path) -> u64 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse().ok())
        .unwrap_or(0)
}

/// The CPUs the sampler saw a run's threads on (`--machine-state` only): each thread's last
/// CPU (/proc stat's field 39) at each sample, the sampler's own left out. A sample, not an
/// account: a thread can run on a CPU between two samples and never be seen there
type SeenCpus = std::sync::Arc<std::sync::Mutex<std::collections::BTreeSet<u32>>>;

fn sample_tasks(pid: u32, seen: &std::sync::Mutex<Seen>, cpus: Option<&SeenCpus>) {
    let Ok(dir) = std::fs::read_dir(format!("/proc/{pid}/task")) else {
        return;
    };
    let mut m = seen.lock().unwrap();
    for e in dir.flatten() {
        let Ok(st) = std::fs::read_to_string(e.path().join("stat")) else {
            continue;
        };
        // "tid (name) state ...": fields after the ")" of the name, state 3rd, utime 14th,
        // stime 15th
        let (Some((head, rest)), Ok(tid)) = (
            st.rsplit_once(')'),
            e.file_name().to_string_lossy().parse::<u32>(),
        ) else {
            continue;
        };
        let name = head.split_once('(').map_or("", |x| x.1);
        let f: Vec<&str> = rest.split_whitespace().collect();
        let ticks = f.get(11).and_then(|u| u.parse::<u64>().ok()).unwrap_or(0)
            + f.get(12).and_then(|u| u.parse::<u64>().ok()).unwrap_or(0);
        let wait = run_delay(&e.path().join("schedstat"));
        if let Some(c) = cpus {
            if name != "sampler" && name != "held-spinner" {
                if let Some(cpu) = f.get(36).and_then(|x| x.parse::<u32>().ok()) {
                    c.lock().unwrap().insert(cpu);
                }
            }
        }
        // (the latest name: a new thread has its parent's until it names itself)
        let v = m.entry(tid).or_insert_with(|| (String::new(), 0, 0));
        if !name.is_empty() {
            v.0 = name.to_string();
        }
        v.1 = v.1.max(ticks);
        v.2 = v.2.max(wait);
    }
}

impl Threads {
    /// The sampler, every AB_SAMPLE_MS milliseconds (default 10; 0: no sampler at all, so
    /// its cost to the decode can itself be measured: no split, no run-queue wait)
    fn watch(pid: u32, see_cpus: bool) -> Threads {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = std::sync::Arc::new(std::sync::Mutex::new(BTreeMap::new()));
        let cpus: Option<SeenCpus> = see_cpus.then(Default::default);
        let (s, m, c) = (stop.clone(), seen.clone(), cpus.clone());
        let every: u64 = std::env::var("AB_SAMPLE_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10);
        // (the decode's clock starts only once the sampler has left the pinned CPUs: until
        // it moves, it shares the decode's CPU, which cost a 12 ms run about 1 ms)
        let (moved, ready) = std::sync::mpsc::sync_channel::<()>(1);
        let handle = (every > 0).then(|| {
            std::thread::Builder::new()
                .name("sampler".into())
                .spawn(move || {
                    let away = off_the_pin();
                    let _ = moved.send(());
                    while !s.load(std::sync::atomic::Ordering::Relaxed) {
                        sample_tasks(pid, &m, c.as_ref());
                        std::thread::sleep(Duration::from_millis(every));
                    }
                    (rusage(1).0, away)
                })
                .unwrap()
        });
        if handle.is_some() {
            let _ = ready.recv();
        }
        Threads {
            stop,
            seen,
            handle,
            pid,
            cpus,
        }
    }
    /// The set the sampler fills with the CPUs it sees (`--machine-state` only), read after
    /// `finish`
    fn cpu_set(&self) -> Option<SeenCpus> {
        self.cpus.clone()
    }
    /// A sample now (an in-process decoder's, once its last byte is read and before it is
    /// dropped, while its threads are still there to read)
    fn sample(&self) {
        if self.handle.is_some() {
            sample_tasks(self.pid, &self.seen, self.cpus.as_ref());
        }
    }
    /// The threads that ran (more than 2% of the busiest's CPU), and each one's CPU
    /// seconds, busiest first (the sampler left out; "main" is the thread reading the
    /// decoder and hashing its output); every thread's run-queue wait, summed, in
    /// seconds; and the sampler's own CPU seconds
    fn finish(mut self, own: bool) -> Busy {
        let Some(handle) = self.handle.take() else {
            return (0, String::new(), 0.0, 0.0, "off".into());
        };
        if own {
            sample_tasks(self.pid, &self.seen, self.cpus.as_ref());
        }
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let (sampler, away) = handle.join().unwrap();
        let m = self.seen.lock().unwrap();
        let runq = m
            .values()
            .filter(|x| x.0 != "sampler" && x.0 != "held-spinner")
            .map(|x| x.2 as f64 * 1e-9)
            .sum();
        // (in this process, the thread whose id is the process's is the reading thread)
        let mut v: Vec<(u64, String)> = m
            .iter()
            .filter(|(_, x)| x.0 != "sampler" && x.0 != "held-spinner")
            .map(|(&tid, x)| {
                let main = own && tid == self.pid;
                (
                    x.1,
                    if main {
                        "main".to_string()
                    } else {
                        x.0.clone()
                    },
                )
            })
            .collect();
        v.sort_by(|a, b| b.cmp(a));
        let top = v.first().map_or(0, |x| x.0);
        let busy: Vec<String> = v
            .iter()
            .filter(|x| x.0 * 50 > top)
            .map(|(t, k)| format!("{k}={:.2}", *t as f64 / HZ))
            .collect();
        let away = away.unwrap_or_else(|| "pinned".into());
        (busy.len(), busy.join(" "), runq, sampler, away)
    }
}

/// `--hold-cpu`'s choice: a CPU number, or `auto` (`pick_hold`)
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Cpu(usize),
    Auto,
}

impl Hold {
    fn parse(v: &str) -> Hold {
        match v {
            "auto" => Hold::Auto,
            n => Hold::Cpu(n.parse().unwrap_or_else(|_| {
                eprintln!("ab: --hold-cpu takes a CPU number or `auto`, not {n:?}");
                std::process::exit(2)
            })),
        }
    }
}

/// `--hold-cpu auto`'s CPU, given the allowed CPUs grouped by core (`cores`) and the CPUs
/// the decoder may run on: the last CPU of the last core the decoder can't use at all; else
/// the last CPU the decoder can't use (an SMT sibling of one of its CPUs); else the last of
/// the decoder's own. With whether the held CPU's core shares a CPU with the decoder's
fn pick_hold(cores: &[Vec<usize>], decoder: &[usize]) -> Option<(usize, bool)> {
    let free_core = cores
        .iter()
        .rev()
        .find(|c| !c.iter().any(|x| decoder.contains(x)));
    if let Some(&cpu) = free_core.and_then(|c| c.last()) {
        return Some((cpu, false));
    }
    let all: Vec<usize> = cores.iter().flatten().copied().collect();
    if let Some(&cpu) = all.iter().rev().find(|x| !decoder.contains(x)) {
        return Some((cpu, true));
    }
    all.last().map(|&cpu| (cpu, true))
}

/// Whether CPU `cpu`'s core (`siblings`: its thread_siblings_list, itself where unread)
/// shares a CPU with the decoder's
fn hold_overlaps(cpu: usize, siblings: &[usize], decoder: &[usize]) -> bool {
    decoder.contains(&cpu) || siblings.iter().any(|x| decoder.contains(x))
}

/// The pre-spin (bench 3.9.0, `--prespin-ms`): one thread of this process pinned to each CPU in
/// `cpus` (the held spinner's left out: it is busy already), every one spinning until a shared
/// deadline `ms` after the start, all joined before it returns, so the machine is warm the
/// moment the child is spawned. bench-clock-mechanism (#145, 25 November) found the decode at
/// 10 workers ran at the low clock in 90% of decodes after 0.2 s of idle and 40% after 1 s,
/// and in none after this spin (and none back to back). Returns the CPUs spun on, those whose
/// pinning failed (each then spun wherever the kernel put it), and the spin's wall in seconds.
fn prespin(cpus: &[usize], ms: u64) -> (usize, usize, f64) {
    let t0 = Instant::now();
    let until = t0 + Duration::from_millis(ms);
    let handles: Vec<_> = cpus
        .iter()
        .map(|&cpu| {
            std::thread::Builder::new()
                .name("prespin".into())
                .spawn(move || {
                    let pinned = cpu < 1024 && {
                        let mut mask = [0u64; 16];
                        mask[cpu / 64] |= 1 << (cpu % 64);
                        // SAFETY: a cpu_set_t of 1024 bits, read by the kernel; pid 0 is the
                        // calling thread
                        let rc = unsafe {
                            sched_setaffinity(0, std::mem::size_of_val(&mask), mask.as_ptr())
                        };
                        rc == 0
                    };
                    // (a plain increment, as the held spinner's, the clock read every 4,096)
                    let mut x = 0u64;
                    while Instant::now() < until {
                        for _ in 0..4096 {
                            x = std::hint::black_box(x.wrapping_add(1));
                        }
                    }
                    pinned
                })
        })
        .collect();
    let mut failed = 0;
    let mut spun = 0;
    for h in handles {
        match h.map(|h| h.join()) {
            Ok(Ok(true)) => spun += 1,
            Ok(Ok(false)) => {
                spun += 1;
                failed += 1
            }
            _ => failed += 1,
        }
    }
    (spun, failed, t0.elapsed().as_secs_f64())
}

/// The held spinner (bench 3.8.0, W1 of docs/journal/2026-11-10-next-experiments.md): one
/// thread of the process that holds it, pinned to one CPU and spinning there, so the machine
/// never goes wholly idle around a decode (cold-start/20261110T102700Z: a decode started
/// after the machine went idle ran at about 2.1× the wall; one spinner held throughout kept
/// 30 of 30 runs fast). A thread, never a process: it can't outlive its owner. It is started,
/// and its affinity and CPU confirmed, before the settle gate; stopped and joined after the
/// child is reaped, or on drop (an error, a panic). Its CPU is its own (`cpu_s`), never the
/// decoder's.
struct Held {
    cpu: usize,
    auto: bool,
    overlap: bool,
    /// the CPUs the decoder may run on, as the choice saw them
    decoder: String,
    tid: u32,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    handle: Option<std::thread::JoinHandle<f64>>,
}

impl Held {
    /// The spinner on `cpu`, once it runs there (Err: the kernel refused the CPU, or the
    /// thread wasn't seen on it within a second)
    fn start(cpu: usize, auto: bool, overlap: bool) -> Result<Held, String> {
        if cpu >= 1024 {
            return Err(format!("CPU {cpu} is beyond a 1024-bit CPU set"));
        }
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let s = stop.clone();
        let (tx, rx) = std::sync::mpsc::sync_channel::<Result<u32, String>>(1);
        let handle = std::thread::Builder::new()
            .name("held-spinner".into())
            .spawn(move || {
                let ready = (|| {
                    let mut mask = [0u64; 16];
                    mask[cpu / 64] |= 1 << (cpu % 64);
                    // SAFETY: a cpu_set_t of 1024 bits, read or written by the kernel; pid 0
                    // is the calling thread
                    if unsafe { sched_setaffinity(0, std::mem::size_of_val(&mask), mask.as_ptr()) }
                        != 0
                    {
                        return Err(format!(
                            "sched_setaffinity to CPU {cpu}: {}",
                            std::io::Error::last_os_error()
                        ));
                    }
                    let mut got = [0u64; 16];
                    // SAFETY: as above
                    if unsafe {
                        sched_getaffinity(0, std::mem::size_of_val(&got), got.as_mut_ptr())
                    } < 0
                    {
                        return Err(format!(
                            "sched_getaffinity: {}",
                            std::io::Error::last_os_error()
                        ));
                    }
                    if got != mask {
                        return Err(format!("the affinity read back is not CPU {cpu} alone"));
                    }
                    let t = Instant::now();
                    // SAFETY: no arguments; the CPU the calling thread runs on
                    while unsafe { sched_getcpu() } != cpu as i32 {
                        if t.elapsed() > Duration::from_secs(1) {
                            return Err(format!("not seen running on CPU {cpu} within 1 s"));
                        }
                        std::thread::yield_now();
                    }
                    // (/proc/thread-self is "PID/task/TID")
                    std::fs::read_link("/proc/thread-self")
                        .ok()
                        .and_then(|p| p.file_name()?.to_str()?.parse().ok())
                        .ok_or_else(|| "no thread id from /proc/thread-self".to_string())
                })();
                let ok = ready.is_ok();
                let _ = tx.send(ready);
                // (a plain increment, as bench/cold_start_spin.c's `hold`, the stop flag read
                // every 4,096 of them)
                let mut x = 0u64;
                while ok && !s.load(std::sync::atomic::Ordering::Relaxed) {
                    for _ in 0..4096 {
                        x = std::hint::black_box(x.wrapping_add(1));
                    }
                }
                rusage(1).0
            })
            .map_err(|e| format!("spawning the spinner: {e}"))?;
        let mut held = Held {
            cpu,
            auto,
            overlap,
            decoder: String::new(),
            tid: 0,
            stop,
            handle: Some(handle),
        };
        match rx.recv() {
            Ok(Ok(tid)) => {
                held.tid = tid;
                Ok(held)
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Err("the spinner ended before it was ready".into()),
        }
    }

    /// `hold` for a decoder on the CPUs `decoder`, among `cores` (`online_cores`)
    fn for_decoder(hold: Hold, cores: &[Vec<usize>], decoder: &[usize]) -> Result<Held, String> {
        let (cpu, auto, overlap) = match hold {
            Hold::Cpu(cpu) => {
                let sib = std::fs::read_to_string(format!(
                    "/sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list"
                ))
                .map(|s| cpu_list(&s))
                .unwrap_or_default();
                (cpu, false, hold_overlaps(cpu, &sib, decoder))
            }
            Hold::Auto => {
                let (cpu, overlap) =
                    pick_hold(cores, decoder).ok_or("no CPU to hold: none allowed")?;
                (cpu, true, overlap)
            }
        };
        let mut held = Held::start(cpu, auto, overlap)?;
        held.decoder = decoder
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",");
        Ok(held)
    }

    /// Its CPU so far, in ticks (/proc's utime + stime)
    fn ticks(&self) -> u64 {
        std::fs::read_to_string(format!("/proc/self/task/{}/stat", self.tid))
            .ok()
            .and_then(|st| {
                let f: Vec<u64> = st
                    .rsplit_once(')')?
                    .1
                    .split_whitespace()
                    .skip(11)
                    .take(2)
                    .filter_map(|x| x.parse().ok())
                    .collect();
                (f.len() == 2).then(|| f[0] + f[1])
            })
            .unwrap_or(0)
    }

    /// Stop it and wait for it: its own CPU seconds (RUSAGE_THREAD, exact)
    fn stop(mut self) -> f64 {
        self.halt()
    }

    fn halt(&mut self) -> f64 {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        self.handle.take().map_or(0.0, |h| h.join().unwrap_or(0.0))
    }

    /// The record's `held_spinner` fields before its CPU is known
    fn facts(&self) -> String {
        format!(
            "\"cpu\":{},\"auto\":{},\"overlap\":{},\"decoder_cpus\":\"{}\"",
            self.cpu, self.auto, self.overlap, self.decoder
        )
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.halt();
    }
}

/// An occupancy arm's workers and blocks in flight: `mibz2-occ-N-S`, N and S at least 1
fn occ_arm(arm: &str) -> Option<(usize, usize)> {
    counts(arm.strip_prefix("mibz2-occ-")?)
}

/// An eager occupancy arm's workers and blocks in flight: `mibz2-oce-N-S`, N and S at least 1
fn oce_arm(arm: &str) -> Option<(usize, usize)> {
    counts(arm.strip_prefix("mibz2-oce-")?)
}

/// `N-S`, N and S at least 1
fn counts(ns: &str) -> Option<(usize, usize)> {
    let (n, s) = ns.split_once('-')?;
    let (n, s): (usize, usize) = (n.parse().ok()?, s.parse().ok()?);
    (n >= 1 && s >= 1).then_some((n, s))
}

#[cfg(test)]
mod occ_arm_tests {
    use super::{occ_arm, oce_arm};

    #[test]
    fn occupancy_arms_parse() {
        assert_eq!(occ_arm("mibz2-occ-8-32"), Some((8, 32)));
        assert_eq!(occ_arm("mibz2-occ-6-24"), Some((6, 24)));
        assert_eq!(occ_arm("mibz2-occ-2-8"), Some((2, 8)));
        assert_eq!(occ_arm("mibz2-occ-5-20"), Some((5, 20)));
        assert_eq!(occ_arm("mibz2-occ-4-16"), Some((4, 16)));
        assert_eq!(oce_arm("mibz2-oce-5-20"), Some((5, 20)));
        assert_eq!(oce_arm("mibz2-oce-7-28"), Some((7, 28)));
        assert_eq!(occ_arm("mibz2-oce-5-20"), None);
        assert_eq!(oce_arm("mibz2-occ-5-20"), None);
        assert_eq!(oce_arm("mibz2-oce-0-20"), None);
        assert_eq!(oce_arm("mibz2-oce-5-20-1"), None);
        for bad in [
            "mibz2-occ-9",
            "mibz2-occ-0-36",
            "mibz2-occ-9-0",
            "mibz2-occ-x-36",
            "mibz2-occ--36",
            "mibz2-occ-9-36-1",
            "mibz2",
        ] {
            assert_eq!(occ_arm(bad), None, "{bad}");
        }
    }
}

/// A census reading: thread `tid` is now called `name`. The latest name wins: a new thread
/// carries its parent's name (`ab`) until it names itself, and a reading can fall between
fn census_saw(seen: &mut BTreeMap<u64, String>, tid: u64, name: &str) {
    seen.insert(tid, name.trim().to_string());
}

#[cfg(test)]
mod json_field_tests {
    use super::*;

    #[test]
    fn a_nested_field_of_the_same_name_is_not_read() {
        let rec = r#"{"threads":10,"note":"a \"cpu\":7 text","held_spinner":{"cpu":19,"cpu_s":2.1},"wall":0.138,"cpu":0.9824,"err":""}"#;
        assert_eq!(json_f(rec, "cpu"), 0.9824);
        assert_eq!(json_f(rec, "wall"), 0.138);
        assert_eq!(json_str(rec, "err").as_deref(), Some(""));
        assert!(json_f(rec, "cpu_s").is_nan());
        let plain = r#"{"wall":0.5,"cpu":0.5,"rss_kb":1}"#;
        assert_eq!(json_f(plain, "cpu"), 0.5);
        assert_eq!(json_f(plain, "rss_kb"), 1.0);
    }
}

#[cfg(test)]
mod child_record_tests {
    use super::*;

    fn sha(chunks: &[&[u8]]) -> String {
        let mut s = Sha256::new();
        for c in chunks {
            s.update(c);
        }
        s.hex()
    }

    /// FIPS 180-4's vectors, and the same bytes however they are cut into reads
    #[test]
    fn sha256_known_answers_and_any_cut() {
        assert_eq!(
            sha(&[b""]),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha(&[b"abc"]),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let two = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(
            sha(&[two]),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let million = vec![b'a'; 1_000_000];
        let want = "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0";
        assert_eq!(sha(&[&million]), want);
        let cuts: Vec<&[u8]> = million
            .chunks(63)
            .chain(std::iter::once(&b""[..]))
            .collect();
        assert_eq!(sha(&cuts), want);
        let (a, b) = million.split_at(64);
        let (b, c) = b.split_at(1);
        assert_eq!(sha(&[a, b, c]), want);
    }

    /// A decoder error's kind and block, and nulls where there is none
    #[test]
    fn the_error_identity() {
        *ERR_ID.lock().unwrap() = None;
        assert_eq!(
            err_id_json(),
            ",\"schema\":\"ab-child/2\",\"err_kind\":null,\"err_block\":null"
        );
        let e = mibz2::Error {
            kind: mibz2::ErrorKind::BlockCrc {
                stored: 1,
                computed: 2,
            },
            block: Some(41),
            bit: Some(80),
        };
        record_err_id(&std::io::Error::from(e));
        assert_eq!(
            err_id_json(),
            ",\"schema\":\"ab-child/2\",\"err_kind\":\"BlockCrc\",\"err_block\":41"
        );
        let e = mibz2::Error::new(mibz2::ErrorKind::Truncated);
        record_err_id(&std::io::Error::from(e));
        assert_eq!(
            err_id_json(),
            ",\"schema\":\"ab-child/2\",\"err_kind\":\"Truncated\",\"err_block\":null"
        );
        // an error that is not the decoder's leaves the identity as it was
        record_err_id(&std::io::Error::other("a reader's own"));
        assert!(err_id_json().contains("Truncated"));
        *ERR_ID.lock().unwrap() = None;
    }

    #[test]
    fn the_read_buffer() {
        assert_eq!(read_buf(None), 4 << 20);
        assert_eq!(read_buf(Some("4096")), 4096);
        assert_eq!(read_buf(Some("0")), 4 << 20);
        assert_eq!(read_buf(Some("x")), 4 << 20);
    }
}

#[cfg(test)]
mod census_tests {
    use super::*;

    #[test]
    fn a_thread_renamed_after_its_first_reading_counts_by_its_own_name() {
        let mut seen = BTreeMap::new();
        census_saw(&mut seen, 7, "ab\n");
        census_saw(&mut seen, 8, "mibz2-0\n");
        census_saw(&mut seen, 7, "mibz2-coop-1\n");
        census_saw(&mut seen, 8, "mibz2-0\n");
        let names: Vec<&str> = seen.values().map(String::as_str).collect();
        assert_eq!(names, ["mibz2-coop-1", "mibz2-0"]);
    }
}

/// The names of every thread a child process runs, read from outside it, by its parent, every
/// AB_CENSUS_MS milliseconds (default 5) until it exits: the same observer for every arm,
/// whichever build the child is. Only names: a thread's CPU is the child's own report
struct Census {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    handle: std::thread::JoinHandle<BTreeMap<u64, String>>,
}

impl Census {
    fn watch(pid: u32) -> Census {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let s = stop.clone();
        let every: u64 = std::env::var("AB_CENSUS_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(5)
            .max(1);
        let handle = std::thread::Builder::new()
            .name("census".into())
            .spawn(move || {
                let mut seen = BTreeMap::new();
                let dir = format!("/proc/{pid}/task");
                while !s.load(std::sync::atomic::Ordering::Relaxed) {
                    let Ok(tasks) = std::fs::read_dir(&dir) else {
                        break;
                    };
                    for t in tasks.flatten() {
                        let Some(tid) = t.file_name().to_str().and_then(|x| x.parse().ok()) else {
                            continue;
                        };
                        if let Ok(name) = std::fs::read_to_string(t.path().join("comm")) {
                            census_saw(&mut seen, tid, &name);
                        }
                    }
                    std::thread::sleep(Duration::from_millis(every));
                }
                seen
            })
            .unwrap();
        Census { stop, handle }
    }

    /// Every thread seen, by name, sorted (one entry a thread)
    fn finish(self) -> String {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let seen: BTreeMap<u64, String> = self.handle.join().unwrap_or_default();
        let mut names: Vec<String> = seen.into_values().map(|n| n.replace('"', "'")).collect();
        names.sort_unstable();
        names.join(" ")
    }
}

/// Every byte of `r` through `h`; `last` runs after the last byte, while `r` (and a
/// decoder's threads) still lives
// research only (`moonshot`): the vendored #2489 emitters, at this crate's root because their
// modules name each other as `crate::emitters` and `crate::ship_open` (forbid(unsafe_code))
#[cfg(feature = "moonshot")]
#[forbid(unsafe_code)]
#[allow(dead_code, unused_imports, clippy::all)]
#[rustfmt::skip]
#[path = "../research/composition-probes/cycle-tape-emitter-i9/src/emitters.rs"]
mod emitters;
#[cfg(feature = "moonshot")]
#[forbid(unsafe_code)]
#[allow(dead_code, unused_imports, clippy::all)]
#[rustfmt::skip]
#[path = "../research/composition-probes/cycle-tape-emitter-i9/src/ship_open/mod.rs"]
mod ship_open;

/// The cycle-tape transfer arms (`cells-workers-*`): one plan, five inverse BWTs
#[cfg(feature = "moonshot")]
mod cycle_tape {
    use super::{drain, CycleDefault, CycleWorkers, Hash};
    use crate::emitters::{EMIT_CHUNK8, EMIT_COUPLED4, EMIT_TAPE8_V2, MODE_PACKED16, MODE_SPLIT16};
    use crate::ship_open::FactorCells;
    use mibz2::bwt::{InverseBwt, OpenCells};
    use mibz2::{BzReader, Kernels};

    fn run<I: InverseBwt + 'static>(
        f: Box<dyn std::io::Read + Send>,
        threads: usize,
        h: &mut Hash,
        last: &dyn Fn(),
    ) -> Result<(), String> {
        let t = threads.max(1);
        drain(
            BzReader::parallel_workers_with::<I>(f, t, 4 * t, Kernels::detect()),
            h,
            last,
        )
    }

    pub(super) fn decode(
        arm: CycleWorkers,
        f: Box<dyn std::io::Read + Send>,
        threads: usize,
        h: &mut Hash,
        last: &dyn Fn(),
    ) -> Result<(), String> {
        match arm {
            // the shipped OpenCells, twice: the A/A control
            CycleWorkers::ShippedA | CycleWorkers::ShippedB => {
                run::<OpenCells>(f, threads, h, last)
            }
            // the probe's own copy of the shipped coupled four-lane emitter (E0_W0): the
            // vendoring control
            CycleWorkers::Coupled4Copy => {
                run::<FactorCells<EMIT_COUPLED4, MODE_SPLIT16>>(f, threads, h, last)
            }
            // decoupled K=8 chase + slab leaf at zero extra heap (E1_W0)
            CycleWorkers::Chunk8Split16 => {
                run::<FactorCells<EMIT_CHUNK8, MODE_SPLIT16>>(f, threads, h, last)
            }
            // cycle-tape decoupled direct-to-out emission with packed 16-byte words (E2v2_W1)
            CycleWorkers::CycletapePacked16 => {
                run::<FactorCells<EMIT_TAPE8_V2, MODE_PACKED16>>(f, threads, h, last)
            }
        }
    }

    /// The default-plan arms (`cells-default-*`, claim
    /// decoder-composition--cycle-tape-i9-l3-crossover): production's own decoder at
    /// `threads` (`BzReader::parallel_lazy_as`: `Plan::for_threads`, its window and, on the
    /// measured i9, its trimmed lazy workers), with the lazy kernel replaced by the emitter.
    /// Where production's decoder is not lazy workers, `parallel_lazy_as` builds production's
    /// own decoder, so such a cell compares nothing.
    pub(super) fn decode_default(
        arm: CycleDefault,
        f: Box<dyn std::io::Read + Send>,
        threads: usize,
        h: &mut Hash,
        last: &dyn Fn(),
    ) -> Result<(), String> {
        let t = threads.max(1);
        match arm {
            // the shipped lazy kernel by this route: production's decoder rebuilt, the
            // identity control against the `mibz2` arm
            CycleDefault::Open => drain(BzReader::parallel_lazy_as::<OpenCells>(f, t), h, last),
            // decoupled K=8 chase + slab leaf at zero extra heap (E1_W0)
            CycleDefault::Chunk8Split16 => drain(
                BzReader::parallel_lazy_as::<FactorCells<EMIT_CHUNK8, MODE_SPLIT16>>(f, t),
                h,
                last,
            ),
            // cycle-tape V2 with packed 16-byte words (E2v2_W1)
            CycleDefault::CycletapePacked16 => drain(
                BzReader::parallel_lazy_as::<FactorCells<EMIT_TAPE8_V2, MODE_PACKED16>>(f, t),
                h,
                last,
            ),
        }
    }
}

fn drain(mut r: impl Read, h: &mut Hash, last: &dyn Fn()) -> Result<(), String> {
    // (`AB_READ_BUF=BYTES`, untimed checks only: read-buffer variants of an exact-error
    // check; unset, the 4 MiB every run has always read with)
    let mut buf = vec![0u8; read_buf(std::env::var("AB_READ_BUF").ok().as_deref())];
    loop {
        match r.read(&mut buf) {
            Ok(0) => {
                marks().last_byte = Some(Instant::now());
                last();
                return Ok(());
            }
            Ok(n) => h.update(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                record_err_id(&e);
                return Err(e.to_string());
            }
        }
    }
}

/// The phase marks of one in-process run (`read_s`, `api_s`, `verify_s`, `last_byte_s`:
/// the header's *Phase spans*): the region's start, set by the child just before its clock
/// starts, then each mark as the arm passes it. Main thread only; a mark costs one
/// `Instant::now()`.
#[derive(Clone, Copy, Default)]
struct Marks {
    start: Option<Instant>,
    read: Option<Instant>,
    api: Option<Instant>,
    verified: Option<Instant>,
    last_byte: Option<Instant>,
}

static MARKS: std::sync::Mutex<Marks> = std::sync::Mutex::new(Marks {
    start: None,
    read: None,
    api: None,
    verified: None,
    last_byte: None,
});

fn marks() -> std::sync::MutexGuard<'static, Marks> {
    MARKS.lock().unwrap_or_else(|p| p.into_inner())
}

impl Marks {
    /// The record's phase fields (each with a leading comma), empty where none was marked.
    /// Spans are differences of marks taken in order on one clock, so a whole arm's
    /// `read_s + api_s + verify_s` never exceeds the `wall` measured around them
    fn json(&self) -> String {
        let span = |a: Option<Instant>, b: Option<Instant>| match (a, b) {
            (Some(a), Some(b)) => Some(b.saturating_duration_since(a).as_secs_f64()),
            _ => None,
        };
        let mut out = String::new();
        for (name, v) in [
            ("read_s", span(self.start, self.read)),
            ("api_s", span(self.read, self.api)),
            ("verify_s", span(self.api, self.verified)),
            ("last_byte_s", span(self.start, self.last_byte)),
        ] {
            if let Some(v) = v {
                out += &format!(",\"{name}\":{v:.6}");
            }
        }
        out
    }
}

/// A `.concat` input: a descriptor whose lines each name a file (relative to the working
/// directory), the input their bytes in order, so a multi-member corpus (Wikidata x4: four
/// copies of `corpora/wikidata.bz2`) is pinned by its descriptor and its member's digest
/// without a copy on disk. Any other path is the file itself. Only the streaming arms read
/// one (`open_input`, members chained as the decoder reads). An arm that reads its input
/// whole takes one prepared file, never a `.concat`: joining the members inside the timed
/// region cost bench-general-dispatch-i9's candidate 2.4-4.1% at 4 and 6 cores against a
/// baseline reading one file (bench-general-dispatch-x4-i9), so a recipe joins them before
/// the run and gives every arm the joined file (`decode` fails on, and names, a `.concat` read whole).
fn concat_members(path: &str) -> std::io::Result<Option<Vec<String>>> {
    if !path.ends_with(".concat") {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path)?;
    let members: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    if members.is_empty() || members.iter().any(|m| m.ends_with(".concat")) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("{path}: a .concat names one or more files, none of them a .concat"),
        ));
    }
    Ok(Some(members))
}

/// The input at `path`, streamed (`concat_members`)
fn open_input(path: &str) -> std::io::Result<Box<dyn Read + Send>> {
    match concat_members(path)? {
        None => Ok(Box::new(std::fs::File::open(path)?)),
        Some(members) => {
            let mut r: Box<dyn Read + Send> = Box::new(std::io::empty());
            for m in members {
                r = Box::new(r.chain(std::fs::File::open(m)?));
            }
            Ok(r)
        }
    }
}

/// A whole-output arm's run, marked: the file read whole, the decode call, then the
/// serial hash of its output
fn whole(
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
    call: impl FnOnce(&[u8]) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    marks().read = Some(Instant::now());
    let out = call(&data)?;
    marks().api = Some(Instant::now());
    h.update(&out);
    marks().verified = Some(Instant::now());
    last();
    Ok(())
}

/// Another decoder's whole output in one `Vec` (`DECODER-whole`), marked as `whole` marks
/// mibz2's: the file read whole, the decode, then the serial hash. Its own whole-output call
/// where the crate has one, else its reader's `read_to_end`
fn other_whole(
    arm: OtherWhole,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    fn to_end(mut r: impl Read) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        r.read_to_end(&mut out).map_err(|e| e.to_string())?;
        Ok(out)
    }
    match arm {
        // (`ParallelDecoder` keeps its input, so it is given the file's bytes, not lent them)
        OtherWhole::Pbz2 if threads > 1 => {
            let data = std::fs::read(path).map_err(|e| e.to_string())?;
            marks().read = Some(Instant::now());
            let input = std::io::Cursor::new(data);
            let out = to_end(pbz2::ParallelDecoder::with_threads(input, threads))?;
            marks().api = Some(Instant::now());
            h.update(&out);
            marks().verified = Some(Instant::now());
            last();
            Ok(())
        }
        OtherWhole::Pbz2 => whole(path, h, last, |d| {
            pbz2::decompress(d).map_err(|e| e.to_string())
        }),
        OtherWhole::Libbzip2 => whole(path, h, last, |d| {
            to_end(bzip2::read::MultiBzDecoder::new(d))
        }),
        #[cfg(mibz2_alternatives)]
        OtherWhole::Libbz2Rs => whole(path, h, last, |d| {
            to_end(bzip2_rs::read::MultiBzDecoder::new(d))
        }),
        #[cfg(mibz2_alternatives)]
        OtherWhole::Lbzip2Rs => whole(path, h, last, |d| {
            lbzip2::parallel::decompress_parallel_uncapped(d).map_err(|e| format!("{e:?}"))
        }),
        #[cfg(mibz2_alternatives)]
        OtherWhole::Bz2ngrs => whole(path, h, last, |d| {
            bz2ngrs::Decoder::new()
                .decompress_all_to_vec(d, usize::MAX)
                .map_err(|e| e.to_string())
        }),
        #[cfg(mibz2_alternatives)]
        OtherWhole::Fbz => whole(path, h, last, |d| {
            let opts = fbz::DecodeOptions {
                format: fbz::DecodeFormat::Bzip2,
                threads,
                ..Default::default()
            };
            fbz::decompress(d, opts).map_err(|e| e.to_string())
        }),
    }
}

/// An in-memory reader arm's run (`mibz2-inmem`, `mibz2-inmem-lent`, `mibz2-mem`,
/// `mibz2-mem-lent`), marked: the file read whole into memory (`read_s`), then the reader built
/// over it and drained to its last byte (`last_byte_s`), every byte hashed as it is delivered.
/// `last_byte_s - read_s` is the in-memory reader's own span: construction, decoding and
/// delivery of every byte, with the input already in memory.
fn in_memory(
    arm: InMemory,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    use std::io::Cursor;
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    marks().read = Some(Instant::now());
    match arm {
        InMemory::Inmem => drain(mibz2::BzReader::parallel_in_memory(data, threads), h, last),
        InMemory::InmemLent => {
            drain_lent(mibz2::BzReader::parallel_in_memory(data, threads), h, last)
        }
        InMemory::Mem => drain(
            mibz2::BzReader::parallel(Cursor::new(data), threads),
            h,
            last,
        ),
        InMemory::MemLent => drain_lent(
            mibz2::BzReader::parallel(Cursor::new(data), threads),
            h,
            last,
        ),
        InMemory::MemStream => drain(
            mibz2::BzReader::parallel_with(
                Cursor::new(data),
                threads,
                mibz2::parallel::SLOTS_PER_THREAD * threads.max(1),
                mibz2::Kernels::detect(),
            ),
            h,
            last,
        ),
    }
}

/// The output file of a `to_file` run, removed once the child has printed its record, so
/// neither the run's wall nor its CPU includes the unlink
static TO_FILE_OUT: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// An end-to-end arm's run (`mibz2-file`, `mibz2-file-inmem`, `mibz2-file-whole`): decode the
/// `.bz2` file at `path` and write every output byte to a new file, as a user's "decompress
/// this file to that file" does, each byte hashed as it is written. The output goes beside
/// the input (or into `AB_OUT_DIR`), on the same filesystem, through the page cache: it is
/// written and closed inside the timed region but not synced to the device (`fsync` would
/// time the disk, not the decoder). Streaming and in-memory copy through one 4 MiB buffer,
/// as `drain` reads; whole-output writes its Vec once. The file is removed after the record.
fn to_file(
    arm: ToFile,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    let dir = std::env::var_os("AB_OUT_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::path::Path::new(path)
                .parent()
                .map(std::path::Path::to_path_buf)
        })
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| ".".into());
    let out_path = dir.join(format!(".ab-out-{}.tmp", std::process::id()));
    *TO_FILE_OUT.lock().unwrap() = Some(out_path.clone());
    let mut out = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
    fn copy(mut r: impl Read, out: &mut std::fs::File, h: &mut Hash) -> Result<(), String> {
        let mut buf = vec![0u8; 4 << 20];
        loop {
            match r.read(&mut buf) {
                Ok(0) => return Ok(()),
                Ok(n) => {
                    h.update(&buf[..n]);
                    out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => {
                    record_err_id(&e);
                    return Err(e.to_string());
                }
            }
        }
    }
    match arm {
        ToFile::Stream => {
            let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
            copy(mibz2::BzReader::parallel(f, threads), &mut out, h)?;
        }
        ToFile::Inmem => {
            let data = std::fs::read(path).map_err(|e| e.to_string())?;
            marks().read = Some(Instant::now());
            copy(
                mibz2::BzReader::parallel_in_memory(data, threads),
                &mut out,
                h,
            )?;
        }
        ToFile::Whole => {
            let data = std::fs::read(path).map_err(|e| e.to_string())?;
            marks().read = Some(Instant::now());
            let v = mibz2::decode_parallel(&data, threads).map_err(|e| e.to_string())?;
            marks().api = Some(Instant::now());
            h.update(&v);
            out.write_all(&v).map_err(|e| e.to_string())?;
        }
    }
    drop(out);
    marks().last_byte = Some(Instant::now());
    last();
    Ok(())
}

/// `drain`, each block lent through `fill_buf` and hashed where the reader holds it
fn drain_lent(mut r: impl std::io::BufRead, h: &mut Hash, last: &dyn Fn()) -> Result<(), String> {
    loop {
        let n = match r.fill_buf() {
            Ok([]) => {
                marks().last_byte = Some(Instant::now());
                last();
                return Ok(());
            }
            Ok(b) => {
                h.update(b);
                b.len()
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                record_err_id(&e);
                return Err(e.to_string());
            }
        };
        r.consume(n);
    }
}

#[cfg(test)]
mod marks_tests {
    use super::*;

    /// A whole arm's spans are consecutive and lie inside the region; unmarked spans are
    /// left out, and nothing is added for an arm that marks nothing
    #[test]
    fn whole_spans_partition_inside_wall() {
        assert_eq!(Marks::default().json(), "");
        let t0 = Instant::now();
        let m = Marks {
            start: Some(t0),
            read: Some(t0 + Duration::from_millis(3)),
            api: Some(t0 + Duration::from_millis(50)),
            verified: Some(t0 + Duration::from_millis(80)),
            last_byte: None,
        };
        let j = format!("{{\"wall\":0.081{}}}", m.json());
        let (r, a, v) = (
            json_f(&j, "read_s"),
            json_f(&j, "api_s"),
            json_f(&j, "verify_s"),
        );
        assert!((r - 0.003).abs() < 1e-9 && (a - 0.047).abs() < 1e-9 && (v - 0.030).abs() < 1e-9);
        assert!(r + a + v <= json_f(&j, "wall"));
        assert!(!j.contains("last_byte_s"));
        let s = Marks {
            start: Some(t0),
            last_byte: Some(t0 + Duration::from_millis(7)),
            ..Marks::default()
        };
        assert_eq!(s.json(), ",\"last_byte_s\":0.007000");
    }

    /// The whole-output arms mark read, return and verification in order, with the output
    /// hashed exactly as before (the spans add nothing to the hash)
    #[test]
    fn whole_marks_in_order() {
        let dir = std::env::temp_dir().join(format!("ab-marks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.bin");
        std::fs::write(&path, b"abc").unwrap();
        let t0 = Instant::now();
        marks().start = Some(t0);
        let mut h = Hash::new();
        whole(path.to_str().unwrap(), &mut h, &|| (), |d| Ok(d.repeat(40))).unwrap();
        let m = *marks();
        *marks() = Marks::default();
        let (r, a, v) = (m.read.unwrap(), m.api.unwrap(), m.verified.unwrap());
        assert!(t0 <= r && r <= a && a <= v);
        let mut g = Hash::new();
        g.update(&b"abc".repeat(40));
        assert_eq!((h.n, h.finish()), (g.n, g.finish()));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// The read buffer's size: `AB_READ_BUF`'s, where it is a positive number, else 4 MiB
fn read_buf(v: Option<&str>) -> usize {
    v.and_then(|v| v.parse().ok())
        .filter(|&n: &usize| n > 0)
        .unwrap_or(4 << 20)
}

/// The decoder's error, as the child's record reports it apart from its text: its kind's
/// name and its block (`mibz2::Error`'s, where the reader's error carries one), so that an
/// untimed check can compare an expected error exactly (record schema `ab-child/2`)
static ERR_ID: std::sync::Mutex<Option<(String, Option<u64>)>> = std::sync::Mutex::new(None);

fn record_err_id(e: &std::io::Error) {
    if let Some(d) = e.get_ref().and_then(|x| x.downcast_ref::<mibz2::Error>()) {
        let name = format!("{:?}", d.kind);
        let name = name
            .split(['(', ' ', '{'])
            .next()
            .unwrap_or_default()
            .to_string();
        *ERR_ID.lock().unwrap_or_else(|p| p.into_inner()) = Some((name, d.block));
    }
}

/// `,"err_kind":…,"err_block":…` for the child's record (null where there is none)
fn err_id_json() -> String {
    let mut s = String::from(",\"schema\":\"ab-child/2\"");
    s += &match ERR_ID.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        Some((k, b)) => format!(
            ",\"err_kind\":\"{k}\",\"err_block\":{}",
            b.map_or("null".into(), |b| b.to_string())
        ),
        None => ",\"err_kind\":null,\"err_block\":null".into(),
    };
    s
}

/// Decoding routes compiled into this harness. CLI spellings are resolved at the boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    Decode(Decoder),
    Program(Program),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decoder {
    Mibz2,
    Scalar,
    WorkersEager,
    WorkersLazy,
    WorkersLazycells,
    WorkersOpen,
    W12,
    WorkersW12,
    Pbz2,
    Libbzip2,
    Whole,
    WholeFirsttouch,
    WholeAppend,
    Oneshot,
    #[cfg(feature = "pooled-division")]
    Pooled,
    #[cfg(feature = "pooled-division")]
    PooledW,
    #[cfg(feature = "pooled-division")]
    PlacedW,
    #[cfg(feature = "pooled-division")]
    PlacedWBulk,
    #[cfg(feature = "memory-lever")]
    WorkersWLazy,
    #[cfg(feature = "memory-lever")]
    WorkersWNt,
    #[cfg(mibz2_alternatives)]
    Libbz2Rs,
    #[cfg(mibz2_alternatives)]
    Lbzip2Rs,
    #[cfg(mibz2_alternatives)]
    Bz2ngrs,
    #[cfg(mibz2_alternatives)]
    Bz2ngrsOneshot,
    #[cfg(mibz2_alternatives)]
    Fbz,
    OtherWhole(OtherWhole),
    Planned(Schedule),
    Pipe(usize, PipeMode),
    InMemory(InMemory),
    ToFile(ToFile),
    Occupancy {
        workers: usize,
        slots: usize,
    },
    /// the same fixed workers on the eager kernel: `mibz2-oce-N-S`
    OccupancyEager {
        workers: usize,
        slots: usize,
    },
    #[cfg(feature = "moonshot")]
    CycleWorkers(CycleWorkers),
    #[cfg(feature = "moonshot")]
    CycleDefault(CycleDefault),
}

/// Another decoder's whole output in one `Vec` (`DECODER-whole`), in process
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OtherWhole {
    Pbz2,
    Libbzip2,
    #[cfg(mibz2_alternatives)]
    Libbz2Rs,
    #[cfg(mibz2_alternatives)]
    Lbzip2Rs,
    #[cfg(mibz2_alternatives)]
    Bz2ngrs,
    #[cfg(mibz2_alternatives)]
    Fbz,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Schedule {
    Auto,
    Workers,
    WorkersWindow,
    Coop(usize),
    Team(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PipeMode {
    Plain,
    Park,
    Small,
    Both,
    Spin2k,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Program {
    Lbzip2,
    Bz2ng,
    IndexedBzip2,
    Lbzip2Whole,
    Bz2ngWhole,
    IndexedBzip2Whole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InMemory {
    Inmem,
    InmemLent,
    Mem,
    MemLent,
    /// `mibz2-mem-stream`: `BzReader::parallel_with` at `parallel`'s own window
    MemStream,
}

/// The end-to-end file-to-file arms (`to_file`): which public API decodes the file
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToFile {
    /// `mibz2-file`: `BzReader::parallel` over the opened file, copied out as it is read
    Stream,
    /// `mibz2-file-inmem`: the file read whole, `BzReader::parallel_in_memory`, copied out
    Inmem,
    /// `mibz2-file-whole`: the file read whole, `decode_parallel`, the Vec written out
    Whole,
}

#[cfg(feature = "moonshot")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CycleWorkers {
    ShippedA,
    ShippedB,
    Coupled4Copy,
    Chunk8Split16,
    CycletapePacked16,
}

#[cfg(feature = "moonshot")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CycleDefault {
    Open,
    Chunk8Split16,
    CycletapePacked16,
}

/// `ARM+general` and `ARM+older`: an in-process arm decoded under
/// `mibz2::parallel::with_general_from`, 1 (the general dispatch rule at every core count)
/// or `usize::MAX` (the older route everywhere: the plan's decoder and the stream route),
/// so one build measures the rule against the route it replaces at core counts below its
/// thresholds. The arm without a suffix is the shipped dispatch.
fn route_of(name: &str) -> (&str, Option<usize>) {
    if let Some(base) = name.strip_suffix("+general") {
        (base, Some(1))
    } else if let Some(base) = name.strip_suffix("+older") {
        (base, Some(usize::MAX))
    } else {
        (name, None)
    }
}

/// This child's route (`route_of`), set once from its arm's name
static ROUTE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

impl std::str::FromStr for Arm {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let (base, route) = route_of(name);
        let arm = Self::parse_base(base)?;
        match (arm, route) {
            (Self::Program(_), Some(_)) => Err(format!(
                "{name:?}: a route suffix applies to in-process arms only"
            )),
            _ => Ok(arm),
        }
    }
}

impl Arm {
    fn parse_base(name: &str) -> Result<Self, String> {
        let decoder = match name {
            "mibz2" => Decoder::Mibz2,
            "mibz2-scalar" => Decoder::Scalar,
            "mibz2-workers-eager" => Decoder::WorkersEager,
            "mibz2-workers-lazy" => Decoder::WorkersLazy,
            "mibz2-workers-lazycells" => Decoder::WorkersLazycells,
            "mibz2-workers-open" => Decoder::WorkersOpen,
            "mibz2-w12" => Decoder::W12,
            "mibz2-workers-w12" => Decoder::WorkersW12,
            "pbz2" => Decoder::Pbz2,
            "libbzip2" => Decoder::Libbzip2,
            "mibz2-whole" => Decoder::Whole,
            "mibz2-whole-firsttouch" => Decoder::WholeFirsttouch,
            "mibz2-whole-append" => Decoder::WholeAppend,
            "mibz2-oneshot" => Decoder::Oneshot,
            #[cfg(feature = "pooled-division")]
            "mibz2-pooled" => Decoder::Pooled,
            #[cfg(feature = "pooled-division")]
            "mibz2-pooled-w" => Decoder::PooledW,
            #[cfg(feature = "pooled-division")]
            "mibz2-placed-w" => Decoder::PlacedW,
            #[cfg(feature = "pooled-division")]
            "mibz2-placed-w-bulk" => Decoder::PlacedWBulk,
            #[cfg(feature = "memory-lever")]
            "mibz2-workers-w-lazy" => Decoder::WorkersWLazy,
            #[cfg(feature = "memory-lever")]
            "mibz2-workers-w-nt" => Decoder::WorkersWNt,
            #[cfg(mibz2_alternatives)]
            "libbz2-rs" => Decoder::Libbz2Rs,
            #[cfg(mibz2_alternatives)]
            "lbzip2-rs" => Decoder::Lbzip2Rs,
            #[cfg(mibz2_alternatives)]
            "bz2ngrs" => Decoder::Bz2ngrs,
            #[cfg(mibz2_alternatives)]
            "bz2ngrs-oneshot" => Decoder::Bz2ngrsOneshot,
            #[cfg(mibz2_alternatives)]
            "fbz" => Decoder::Fbz,
            "pbz2-whole" => Decoder::OtherWhole(OtherWhole::Pbz2),
            "libbzip2-whole" => Decoder::OtherWhole(OtherWhole::Libbzip2),
            #[cfg(mibz2_alternatives)]
            "libbz2-rs-whole" => Decoder::OtherWhole(OtherWhole::Libbz2Rs),
            #[cfg(mibz2_alternatives)]
            "lbzip2-rs-whole" => Decoder::OtherWhole(OtherWhole::Lbzip2Rs),
            #[cfg(mibz2_alternatives)]
            "bz2ngrs-whole" => Decoder::OtherWhole(OtherWhole::Bz2ngrs),
            #[cfg(mibz2_alternatives)]
            "fbz-whole" => Decoder::OtherWhole(OtherWhole::Fbz),
            "mibz2-auto" => Decoder::Planned(Schedule::Auto),
            "mibz2-workers" => Decoder::Planned(Schedule::Workers),
            "mibz2-workers-w" => Decoder::Planned(Schedule::WorkersWindow),
            "mibz2-coop2" => Decoder::Planned(Schedule::Coop(2)),
            "mibz2-team2" => Decoder::Planned(Schedule::Team(2)),
            "mibz2-coop3" => Decoder::Planned(Schedule::Coop(3)),
            "mibz2-team3" => Decoder::Planned(Schedule::Team(3)),
            "mibz2-coop4" => Decoder::Planned(Schedule::Coop(4)),
            "mibz2-team4" => Decoder::Planned(Schedule::Team(4)),
            "mibz2-pipe2" => Decoder::Pipe(2, PipeMode::Plain),
            "mibz2-pipe2-park" => Decoder::Pipe(2, PipeMode::Park),
            "mibz2-pipe2-small" => Decoder::Pipe(2, PipeMode::Small),
            "mibz2-pipe2-both" => Decoder::Pipe(2, PipeMode::Both),
            "mibz2-pipe2-spin2k" => Decoder::Pipe(2, PipeMode::Spin2k),
            "mibz2-pipe3" => Decoder::Pipe(3, PipeMode::Plain),
            "mibz2-pipe3-park" => Decoder::Pipe(3, PipeMode::Park),
            "mibz2-pipe3-small" => Decoder::Pipe(3, PipeMode::Small),
            "mibz2-pipe3-both" => Decoder::Pipe(3, PipeMode::Both),
            "mibz2-pipe3-spin2k" => Decoder::Pipe(3, PipeMode::Spin2k),
            "mibz2-pipe4" => Decoder::Pipe(4, PipeMode::Plain),
            "mibz2-pipe4-park" => Decoder::Pipe(4, PipeMode::Park),
            "mibz2-pipe4-small" => Decoder::Pipe(4, PipeMode::Small),
            "mibz2-pipe4-both" => Decoder::Pipe(4, PipeMode::Both),
            "mibz2-pipe4-spin2k" => Decoder::Pipe(4, PipeMode::Spin2k),
            "lbzip2" => return Ok(Self::Program(Program::Lbzip2)),
            "bz2ng" => return Ok(Self::Program(Program::Bz2ng)),
            "indexed_bzip2" => return Ok(Self::Program(Program::IndexedBzip2)),
            "lbzip2-whole" => return Ok(Self::Program(Program::Lbzip2Whole)),
            "bz2ng-whole" => return Ok(Self::Program(Program::Bz2ngWhole)),
            "indexed_bzip2-whole" => return Ok(Self::Program(Program::IndexedBzip2Whole)),
            "mibz2-inmem" => Decoder::InMemory(InMemory::Inmem),
            "mibz2-inmem-lent" => Decoder::InMemory(InMemory::InmemLent),
            "mibz2-mem" => Decoder::InMemory(InMemory::Mem),
            "mibz2-mem-lent" => Decoder::InMemory(InMemory::MemLent),
            "mibz2-mem-stream" => Decoder::InMemory(InMemory::MemStream),
            "mibz2-file" => Decoder::ToFile(ToFile::Stream),
            "mibz2-file-inmem" => Decoder::ToFile(ToFile::Inmem),
            "mibz2-file-whole" => Decoder::ToFile(ToFile::Whole),
            #[cfg(feature = "moonshot")]
            "cells-workers-shipped-a" => Decoder::CycleWorkers(CycleWorkers::ShippedA),
            #[cfg(feature = "moonshot")]
            "cells-workers-shipped-b" => Decoder::CycleWorkers(CycleWorkers::ShippedB),
            #[cfg(feature = "moonshot")]
            "cells-workers-coupled4-copy" => Decoder::CycleWorkers(CycleWorkers::Coupled4Copy),
            #[cfg(feature = "moonshot")]
            "cells-workers-chunk8-split16" => Decoder::CycleWorkers(CycleWorkers::Chunk8Split16),
            #[cfg(feature = "moonshot")]
            "cells-workers-cycletape-packed16" => {
                Decoder::CycleWorkers(CycleWorkers::CycletapePacked16)
            }
            #[cfg(feature = "moonshot")]
            "cells-default-open" => Decoder::CycleDefault(CycleDefault::Open),
            #[cfg(feature = "moonshot")]
            "cells-default-chunk8-split16" => Decoder::CycleDefault(CycleDefault::Chunk8Split16),
            #[cfg(feature = "moonshot")]
            "cells-default-cycletape-packed16" => {
                Decoder::CycleDefault(CycleDefault::CycletapePacked16)
            }
            _ => match (occ_arm(name), oce_arm(name)) {
                (Some((workers, slots)), _) => Decoder::Occupancy { workers, slots },
                (_, Some((workers, slots))) => Decoder::OccupancyEager { workers, slots },
                _ => return Err(format!("unknown arm {name:?} in this build of the harness")),
            },
        };
        Ok(Self::Decode(decoder))
    }
}

impl Arm {
    /// Single-threaded arms run once per round, at the smallest requested count.
    fn parallel(self) -> bool {
        match self {
            Self::Program(Program::Bz2ng | Program::Bz2ngWhole)
            | Self::Decode(
                Decoder::Libbzip2 | Decoder::Oneshot | Decoder::OtherWhole(OtherWhole::Libbzip2),
            ) => false,
            #[cfg(mibz2_alternatives)]
            Self::Decode(
                Decoder::Libbz2Rs
                | Decoder::Bz2ngrs
                | Decoder::Bz2ngrsOneshot
                | Decoder::OtherWhole(OtherWhole::Libbz2Rs | OtherWhole::Bz2ngrs),
            ) => false,
            _ => true,
        }
    }
}

/// An arm that is another program writing the decoded bytes to stdout, read through a
/// pipe and hashed here: lbzip2's CLI, and indexed_bzip2 through Python (bench/ib.py, run
/// from the repository's root; AB_PYTHON the interpreter that has it, default python3).
/// The flag: the program starts an interpreter first, and says when it is ready to
/// decode, and the CPU it took to get there, in a first line ("ready SECONDS")
fn program(arm: Program, threads: usize, path: &str) -> (Command, bool) {
    let t = threads.to_string();
    match arm {
        Program::Lbzip2 | Program::Lbzip2Whole => {
            let mut c = Command::new("lbzip2");
            c.args(["-dc", "-n", &t, path]);
            (c, false)
        }
        Program::Bz2ng | Program::Bz2ngWhole => {
            let mut c = Command::new(std::env::var("AB_BZ2NG").unwrap_or_else(|_| "bz2ng".into()));
            c.args(["-dc", path]);
            (c, false)
        }
        Program::IndexedBzip2 | Program::IndexedBzip2Whole => {
            let mut c =
                Command::new(std::env::var("AB_PYTHON").unwrap_or_else(|_| "python3".into()));
            c.args(["bench/ib.py", &t, path]);
            (c, true)
        }
    }
}

/// `decode_parallel`'s shipped assembly before `whole-output-parallel-placement-production`
/// (master cc340637's src/whole.rs, #3294's first-touch: one helper first-touches the output
/// a piece ahead of the reader, which copies every block), verbatim but for the policy tuple,
/// through the public API (the `mibz2-whole-firsttouch` arm)
mod first_touch {
    use std::mem::MaybeUninit;
    use std::sync::mpsc::sync_channel;

    /// The blocks, in order, as `next(spent)` yields them (`spent` is the previous block's
    /// buffer, given back for reuse; empty the first time), assembled into one `Vec`. `None` ends
    /// the output; an error ends it and is returned, with no bytes.
    pub fn assemble(
        shape: (usize, usize, usize, usize),
        mut next: impl FnMut(Vec<u8>) -> Option<Result<Vec<u8>, mibz2::Error>>,
    ) -> Result<Vec<u8>, mibz2::Error> {
        let (first, piece, ahead, page) = shape;
        let piece = piece.max(1);
        let page = page.max(1);
        let mut out: Vec<u8> = Vec::new();
        let mut carry: Vec<u8> = Vec::new();
        let mut carry_at = 0usize;
        loop {
            // (an epoch ends full, len == capacity, or at the end of the output)
            let want = if out.capacity() == 0 {
                first.max(1)
            } else {
                out.capacity()
            };
            out.reserve(want);
            let len = out.len();
            let (n, end) = fill_epoch(
                out.spare_capacity_mut(),
                &mut next,
                &mut carry,
                &mut carry_at,
                piece,
                ahead,
                page,
            );
            // SAFETY: `fill_epoch` returns `n` only after it has written every one of the first
            // `n` elements of the spare capacity it was given, which starts at index `len` of
            // `out`'s allocation: the helper hands the spare capacity over as consecutive
            // `chunks_mut(piece)` from its start, in order, through a FIFO channel with one
            // sender; the reader takes the next piece only once the current one is exhausted,
            // and writes each piece from its start with no gap (`write_into`), adding each
            // write's length to `n` (`fill_epoch`'s invariant: `n` is the length of the written
            // prefix). So `n <= spare.len() = capacity - len`, and the elements `len..len + n`
            // are initialised. The borrow of the spare capacity ended when `fill_epoch`
            // returned, the helper having been joined by its scope.
            unsafe { out.set_len(len + n) };
            if let Some(r) = end {
                r?;
                break;
            }
        }
        // the over-reservation, and any touched but unused tail, go back (mremap shrink)
        out.shrink_to_fit();
        Ok(out)
    }

    /// `src` written over the start of `dst` (`dst.len() >= src.len()`). Safe code: the loop is
    /// recognised as a `memcpy` (`write_copy_of_slice` is not stable at the crate's MSRV).
    #[inline]
    fn write_into(dst: &mut [MaybeUninit<u8>], src: &[u8]) {
        for (d, s) in dst.iter_mut().zip(src) {
            *d = MaybeUninit::new(*s);
        }
    }

    /// One epoch: the blocks (from the rest of `carry`, at `carry_at`) copied into `spare` from
    /// its start, while a helper thread first-touches `spare` a piece at a time ahead of the
    /// copies. Returns the length of the prefix of `spare` written, and the output's end (or
    /// error) if it was reached; otherwise the epoch is full and `carry` keeps what is left.
    fn fill_epoch(
        spare: &mut [MaybeUninit<u8>],
        next: &mut dyn FnMut(Vec<u8>) -> Option<Result<Vec<u8>, mibz2::Error>>,
        carry: &mut Vec<u8>,
        carry_at: &mut usize,
        piece: usize,
        ahead: usize,
        page: usize,
    ) -> (usize, Option<Result<(), mibz2::Error>>) {
        // invariant: `written` is the length of the prefix of `spare` written by `write_into`
        let mut written = 0usize;
        let mut end: Option<Result<(), mibz2::Error>> = None;
        std::thread::scope(|s| {
            let (tx, rx) = sync_channel::<&mut [MaybeUninit<u8>]>(ahead);
            s.spawn(move || {
                for p in spare.chunks_mut(piece) {
                    for b in p.iter_mut().step_by(page) {
                        // the page's first touch, and its fault, are taken here
                        *b = MaybeUninit::new(0);
                    }
                    if tx.send(p).is_err() {
                        return; // the reader is done with this epoch
                    }
                }
            });
            let mut cur: &mut [MaybeUninit<u8>] = &mut [];
            'blocks: loop {
                // the rest of the current block first, then the next one
                while *carry_at < carry.len() {
                    if cur.is_empty() {
                        match rx.recv() {
                            Ok(p) => cur = p,
                            // every piece taken: the epoch is full; carry keeps the rest
                            Err(_) => break 'blocks,
                        }
                    }
                    let src = &carry[*carry_at..];
                    let k = cur.len().min(src.len());
                    let (dst, rest) = std::mem::take(&mut cur).split_at_mut(k);
                    write_into(dst, &src[..k]);
                    cur = rest;
                    *carry_at += k;
                    written += k;
                }
                // the spent block's buffer goes back to the decoder for reuse
                match next(std::mem::take(carry)) {
                    None => {
                        end = Some(Ok(()));
                        break;
                    }
                    Some(Err(e)) => {
                        end = Some(Err(e));
                        break;
                    }
                    Some(Ok(b)) => {
                        *carry = b;
                        *carry_at = 0;
                    }
                }
            }
            drop(rx); // the helper stops at its next send
        });
        (written, end)
    }
}

/// The `mibz2-whole-firsttouch` arm: master cc340637's `decode_parallel` (its decoder, and
/// `Shape::for_input`'s policy: 4 x input first epoch, 1 MiB pieces, 2 ahead, 4 KiB pages)
fn whole_first_touch(data: &[u8], threads: usize) -> Result<Vec<u8>, mibz2::Error> {
    let dec = mibz2::StreamDecoder::new(
        threads,
        mibz2::parallel::SLOTS_PER_THREAD * threads.max(1),
        mibz2::Kernels::detect(),
    );
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let shape = (data.len().saturating_mul(4).max(1 << 20), 1 << 20, 2, 4096);
        let res = first_touch::assemble(shape, |spent| dec.read_block(spent).transpose());
        dec.cancel();
        res
    })
}

/// `decode_parallel`'s shipped assembly before `decode-parallel-prefault-output` (master
/// bee9c2e0's body, verbatim), through the public API: each block appended on the reader thread, whole,
/// its buffer given back for the next (the `mibz2-whole-append` arm)
fn whole_append(data: &[u8], threads: usize) -> Result<Vec<u8>, mibz2::Error> {
    let dec = mibz2::StreamDecoder::new(
        threads,
        mibz2::parallel::SLOTS_PER_THREAD * threads.max(1),
        mibz2::Kernels::detect(),
    );
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        let res = loop {
            match dec.read_block(spent) {
                Ok(None) => break Ok(()),
                Ok(Some(b)) => {
                    out.extend_from_slice(&b);
                    spent = b;
                }
                Err(e) => break Err(e),
            }
        };
        dec.cancel();
        res
    })?;
    Ok(out)
}

/// An in-process arm's decode of the file at `path`, every byte through `h`, `last` run
/// after its last byte (`drain`)
fn decode(
    arm: Decoder,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    let run = match ROUTE.get() {
        Some(&from) => {
            mibz2::parallel::with_general_from(from, || decode_routed(arm, threads, path, h, last))
        }
        None => decode_routed(arm, threads, path, h, last),
    };
    // (an arm that reads its input whole read a `.concat`'s descriptor, not its members:
    // `concat_members`)
    run.map_err(|e| {
        if path.ends_with(".concat") {
            format!(
                "{e} ({path}: only a streaming arm reads a .concat; an arm that reads its \
                 input whole takes one prepared file, joined before the run)"
            )
        } else {
            e
        }
    })
}

/// `decode`, under whatever route this child runs (`ROUTE`)
fn decode_routed(
    arm: Decoder,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    let open = || open_input(path).map_err(|e| e.to_string());
    match arm {
        Decoder::Mibz2 if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),
        Decoder::Mibz2 => drain(mibz2::BzReader::parallel(open()?, threads), h, last),
        Decoder::Scalar if threads == 1 => drain(
            mibz2::BzReader::with_kernels(open()?, mibz2::Kernels::scalar()),
            h,
            last,
        ),
        Decoder::Scalar => drain(
            mibz2::BzReader::parallel_with(open()?, threads, 2 * threads, mibz2::Kernels::scalar()),
            h,
            last,
        ),
        // the cooperative decoder (bwt::Cooperative): THREADS cores as THREADS / K teams of
        // K, or as the policy plans THREADS (`Plan::for_threads`)
        Decoder::Planned(schedule) => {
            use mibz2::parallel::Plan;
            let plan = match schedule {
                Schedule::Auto => Plan::for_threads(threads),
                Schedule::Workers | Schedule::WorkersWindow => Plan::Workers(threads),
                Schedule::Coop(k) | Schedule::Team(k) => Plan::Teams {
                    teams: (threads / k).max(1),
                    k,
                },
            };
            // Coop keeps two blocks in flight per team. Team and WorkersWindow use
            // the default window, so their worker plan is the only difference.
            let slots_per_worker =
                if matches!(schedule, Schedule::Team(_) | Schedule::WorkersWindow) {
                    mibz2::parallel::SLOTS_PER_THREAD
                } else {
                    2
                };
            let slots = slots_per_worker * plan.workers();
            drain(
                mibz2::BzReader::parallel_planned(open()?, plan, slots, mibz2::Kernels::detect()),
                h,
                last,
            )
        }
        // workers of a block each with one Cells kernel whatever the thread count, where
        // `mibz2-workers-w` takes the plan's choice (lazy letters from `LAZY_FROM_THREADS`):
        // a slot for every letter (`-eager`), or lazy letters (`-lazy`). The plan and the
        // window are `mibz2-workers-w`'s, so the two differ in the kernel alone
        Decoder::WorkersEager | Decoder::WorkersLazy => drain(
            mibz2::BzReader::parallel_workers(
                open()?,
                threads,
                mibz2::parallel::SLOTS_PER_THREAD * threads,
                mibz2::Kernels::detect(),
                arm == Decoder::WorkersLazy,
            ),
            h,
            last,
        ),
        // the open kernel's port (#145 CHECKPOINT 7004759994): `-lazy` above is the shipped lazy
        // route, `OpenCells` (the open kernel on `LazyCells`' admitted blocks); these are its
        // kernel-only neighbours, the plan and window `-lazy`'s: `LazyCells` alone, as 0.5.6
        // shipped it (`-lazycells`), and the open kernel on every run-route block, ungated
        // (`-open`, `ForcedOpenCells`)
        Decoder::WorkersLazycells => drain(
            mibz2::BzReader::parallel_workers_with::<mibz2::bwt::LazyCells>(
                open()?,
                threads,
                mibz2::parallel::SLOTS_PER_THREAD * threads,
                mibz2::Kernels::detect(),
            ),
            h,
            last,
        ),
        Decoder::WorkersOpen => drain(
            mibz2::BzReader::parallel_workers_with::<mibz2::bwt::ForcedOpenCells>(
                open()?,
                threads,
                mibz2::parallel::SLOTS_PER_THREAD * threads,
                mibz2::Kernels::detect(),
            ),
            h,
            last,
        ),
        // the 12-byte rules arms (#145, the Coordinator's ruling on LOG 6925645704): lazy
        // letters with each rule stored in 12 bytes (`bwt::W12LazyCells`). `mibz2-w12` is
        // production's decoder, plan and window, with that kernel wherever the plan runs lazy
        // workers (`BzReader::parallel_lazy_as`); `mibz2-workers-w12` is `mibz2-workers-lazy`
        // with that kernel. Each differs from its reference in the kernel alone
        Decoder::W12 => drain(
            mibz2::BzReader::parallel_lazy_as::<mibz2::bwt::W12LazyCells>(open()?, threads),
            h,
            last,
        ),
        Decoder::WorkersW12 => drain(
            mibz2::BzReader::parallel_workers_with::<mibz2::bwt::W12LazyCells>(
                open()?,
                threads,
                mibz2::parallel::SLOTS_PER_THREAD * threads,
                mibz2::Kernels::detect(),
            ),
            h,
            last,
        ),
        // the equal-core whole-block pool (research, `pooled-division` feature;
        // pooled-division-equal-cores-i9): the file read whole, then every block read and
        // decoded from a magic finder's candidates by `threads - 1` workers
        // (`mibz2-pooled`) or `threads` (`mibz2-pooled-w`) beside this thread, which follows
        // the chain; the bytes copied through a 4 MiB buffer into `h`, as `drain` does
        #[cfg(feature = "pooled-division")]
        Decoder::Pooled | Decoder::PooledW => {
            let data = std::fs::read(path).map_err(|e| e.to_string())?;
            let workers = if arm == Decoder::Pooled {
                threads.saturating_sub(1).max(1)
            } else {
                threads
            };
            let mut buf = vec![0u8; 4 << 20];
            let mut n = 0;
            mibz2::pooled::decode_pooled_with(&data, threads, workers, |mut b: &[u8]| {
                while !b.is_empty() {
                    let k = (buf.len() - n).min(b.len());
                    buf[n..n + k].copy_from_slice(&b[..k]);
                    n += k;
                    b = &b[k..];
                    if n == buf.len() {
                        h.update(&buf);
                        n = 0;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
            h.update(&buf[..n]);
            last();
            Ok(())
        }
        // direct placement (research, `pooled-division` feature; decoder-composition lead 0
        // P2, research/composition-probes/pool-direct-placement/): `mibz2-pooled-w`'s pool,
        // finder, chain and consumer, each block undone straight from its worker's scratch
        // into its final offset in an output ring (`placed.rs`; at most 4 blocks pending a
        // worker), the ring 32 MiB (`mibz2-placed-w`) or 1 GiB, every output line distinct
        // up to that size (`mibz2-placed-w-bulk`, the bulk `decode_into` cell). A run that
        // falls back to production's decoder is refused, so the timed path is the placement
        #[cfg(feature = "pooled-division")]
        Decoder::PlacedW | Decoder::PlacedWBulk => {
            let data = std::fs::read(path).map_err(|e| e.to_string())?;
            let ring = if arm == Decoder::PlacedW {
                32 << 20
            } else {
                1 << 30
            };
            let mut buf = vec![0u8; 4 << 20];
            let mut n = 0;
            let stats = mibz2::placed::decode_placed_with(
                &data,
                threads,
                threads,
                ring,
                4,
                |mut b: &[u8]| {
                    while !b.is_empty() {
                        let k = (buf.len() - n).min(b.len());
                        buf[n..n + k].copy_from_slice(&b[..k]);
                        n += k;
                        b = &b[k..];
                        if n == buf.len() {
                            h.update(&buf);
                            n = 0;
                        }
                    }
                },
            )
            .map_err(|e| e.to_string())?;
            // (a fallback is production's decoder, not the placed pool: never timed as it)
            if stats.fallback {
                return Err("the placed pool fell back to decode_parallel".into());
            }
            h.update(&buf[..n]);
            last();
            Ok(())
        }
        // the memory-lever experiment's two arms (research, `memory-lever` feature; #145
        // QUEUED 6901989466): `mibz2-workers-w` with Cells' lazy letters, or with its rules
        // staged and stored past the cache. The plan and the window are `mibz2-workers-w`'s,
        // so an arm differs from it in the kernel alone
        #[cfg(feature = "memory-lever")]
        Decoder::WorkersWLazy | Decoder::WorkersWNt => drain(
            mibz2::BzReader::parallel_lever(
                open()?,
                threads,
                mibz2::parallel::SLOTS_PER_THREAD * threads,
                mibz2::Kernels::detect(),
                arm == Decoder::WorkersWLazy,
            ),
            h,
            last,
        ),
        // the pipelined team (research, `StreamDecoder::pipelined`): THREADS cores as
        // THREADS / K teams of K, as the teamK arms, and their window (SLOTS_PER_THREAD a
        // team), so a pipeK arm differs from its teamK arm in the pipeline alone
        Decoder::Pipe(k, mode) => {
            let teams = (threads / k).max(1);
            let slots = mibz2::parallel::SLOTS_PER_THREAD * teams;
            let kernels = mibz2::Kernels::detect();
            let reader = match mode {
                PipeMode::Plain => {
                    mibz2::BzReader::parallel_pipelined(open()?, teams, k, slots, kernels)
                }
                PipeMode::Park | PipeMode::Small | PipeMode::Both | PipeMode::Spin2k => {
                    let levers = mibz2::parallel::Levers {
                        park: matches!(mode, PipeMode::Park | PipeMode::Both),
                        small: matches!(mode, PipeMode::Small | PipeMode::Both),
                        spin2k: mode == PipeMode::Spin2k,
                    };
                    mibz2::BzReader::parallel_pipelined_levers(
                        open()?,
                        teams,
                        k,
                        slots,
                        kernels,
                        levers,
                    )
                }
            };
            drain(reader, h, last)
        }
        Decoder::Pbz2 if threads == 1 => drain(pbz2::DecoderReader::new(open()?), h, last),
        Decoder::Pbz2 => drain(
            pbz2::ParallelDecoder::with_threads(open()?, threads),
            h,
            last,
        ),
        // libbzip2 1.0.8 (C: the bzip2 crate's bundled source, the tests' oracle), one
        // stream after another, as `bzip2 -dc` and Python's bz2 decode a file
        Decoder::Libbzip2 => drain(bzip2::read::MultiBzDecoder::new(open()?), h, last),
        // (bench/alternatives' build of this harness only)
        #[cfg(mibz2_alternatives)]
        Decoder::Libbz2Rs => drain(bzip2_rs::read::MultiBzDecoder::new(open()?), h, last),
        // (no thread count: it takes the CPUs this process may run on, so a 1-thread
        // run's pin decides)
        #[cfg(mibz2_alternatives)]
        Decoder::Lbzip2Rs => drain(
            lbzip2::reader::StreamingBz2Read::new(open()?).map_err(|e| format!("{e:?}"))?,
            h,
            last,
        ),
        // (one stream after another, as `MultiBzDecoder`)
        #[cfg(mibz2_alternatives)]
        Decoder::Bz2ngrs => drain(bz2ngrs::DecompressReader::new(open()?), h, last),
        // (the file read whole, then decoded into one growing Vec: no reader between)
        #[cfg(mibz2_alternatives)]
        Decoder::Bz2ngrsOneshot => {
            let data = std::fs::read(path).map_err(|e| e.to_string())?;
            let out = bz2ngrs::Decoder::new()
                .decompress_all_to_vec(&data, usize::MAX)
                .map_err(|e| e.to_string())?;
            h.update(&out);
            last();
            Ok(())
        }
        Decoder::Whole => whole(path, h, last, |d| {
            mibz2::decode_parallel(d, threads).map_err(|e| e.to_string())
        }),
        Decoder::WholeFirsttouch => whole(path, h, last, |d| {
            whole_first_touch(d, threads).map_err(|e| e.to_string())
        }),
        Decoder::WholeAppend => whole(path, h, last, |d| {
            whole_append(d, threads).map_err(|e| e.to_string())
        }),
        Decoder::Oneshot => whole(path, h, last, |d| {
            mibz2::decode(d).map_err(|e| e.to_string())
        }),
        Decoder::OtherWhole(other) => other_whole(other, threads, path, h, last),
        // the public in-memory reader (BzReader::parallel_in_memory, 0.5.27 on) and its matched
        // reference, BzReader::parallel over the same bytes in memory: each read through
        // `Read` (as `mibz2` reads) or lent through `fill_buf` (`-lent`); `in_memory`
        Decoder::InMemory(mode) => in_memory(mode, threads, path, h, last),
        Decoder::ToFile(mode) => to_file(mode, threads, path, h, last),
        #[cfg(mibz2_alternatives)]
        Decoder::Fbz => {
            let opts = fbz::DecodeOptions {
                format: fbz::DecodeFormat::Bzip2,
                threads,
                ..Default::default()
            };
            drain(
                fbz::Reader::open(path, opts).map_err(|e| e.to_string())?,
                h,
                last,
            )
        }
        // fixed-worker occupancy arms: production's lazy workers (`mibz2-workers-lazy`'s
        // route) with N workers and S blocks in flight whatever the thread count asked, so a
        // pinned 8-core cell and a pinned 10-core cell run the same workers on the same blocks
        // (`fallback-walk-footprint`; carried from `bench/recalibrate-0520`)
        Decoder::Occupancy { workers, slots } => drain(
            mibz2::BzReader::parallel_workers(
                open()?,
                workers,
                slots,
                mibz2::Kernels::detect(),
                true,
            ),
            h,
            last,
        ),
        Decoder::OccupancyEager { workers, slots } => drain(
            mibz2::BzReader::parallel_workers(
                open()?,
                workers,
                slots,
                mibz2::Kernels::detect(),
                false,
            ),
            h,
            last,
        ),
        // research only (`moonshot`): the decoupled Open emitters of the emitter-interaction
        // probe (#2489), vendored unchanged under research/composition-probes/cycle-tape-emitter-i9/
        // and swapped in as the parallel workers' inverse BWT, every arm with the same plan
        // (`threads` eager workers, 4 blocks a worker in flight), so that only the Open kernel's
        // emission differs (claim decoder-composition--cycle-tape-emitter-i9)
        #[cfg(feature = "moonshot")]
        Decoder::CycleWorkers(mode) => cycle_tape::decode(mode, open()?, threads, h, last),
        #[cfg(feature = "moonshot")]
        Decoder::CycleDefault(mode) => cycle_tape::decode_default(mode, open()?, threads, h, last),
    }
}

/// A program's run: the result, the wall time, its busy threads, and the CPU it spent
/// before it was ready to decode. `keep`: its output gathered whole in one `Vec` before it is
/// hashed, and marked (`DECODER-whole`)
fn piped(
    mut cmd: Command,
    ready: bool,
    keep: bool,
    h: &mut Hash,
) -> (Result<(), String>, f64, Busy, f64) {
    let mut t0 = Instant::now();
    let mut p = match cmd.stdout(Stdio::piped()).spawn() {
        Ok(p) => p,
        Err(e) => {
            return (
                Err(format!("{cmd:?}: {e}")),
                0.0,
                (0, String::new(), 0.0, 0.0, String::new()),
                0.0,
            )
        }
    };
    let w = Threads::watch(p.id(), false);
    let mut out = p.stdout.take().unwrap();
    let mut startup = Ok(0.0);
    if ready {
        let mut line = Vec::new();
        let mut b = [0u8];
        while out.read(&mut b).is_ok_and(|n| n == 1) && b[0] != b'\n' {
            line.push(b[0]);
        }
        let line = String::from_utf8_lossy(&line).to_string();
        startup = line
            .strip_prefix("ready ")
            .and_then(|s| s.trim().parse::<f64>().ok())
            .ok_or_else(|| format!("no ready line ({line:?})"));
        t0 = Instant::now();
    }
    let r = if keep {
        // (the program reads the file itself, so nothing is read before the call)
        (marks().start, marks().read) = (Some(t0), Some(t0));
        let mut whole = Vec::new();
        out.read_to_end(&mut whole)
            .map(|_| {
                marks().api = Some(Instant::now());
                h.update(&whole);
                marks().verified = Some(Instant::now());
            })
            .map_err(|e| e.to_string())
    } else {
        drain(out, h, &|| ())
    };
    let threads = w.finish(false);
    let st = p.wait().unwrap();
    let wall = t0.elapsed().as_secs_f64();
    let r = r.and(startup.clone().map(|_| ())).and_then(|()| {
        if st.success() {
            Ok(())
        } else {
            Err(format!("{:?}: {st}", cmd.get_program()))
        }
    });
    (r, wall, threads, startup.unwrap_or(0.0))
}

fn child(arm: Arm, threads: usize, path: &str, hold: Option<Hold>) {
    // (`ab child ... --hold-cpu`, for a driver that spawns the child itself: the spinner is
    // this process's thread, started first, before the sampler and the counters, and its CPU
    // taken off the decode's. `ab run --hold-cpu` holds its own and never passes the option)
    let held = hold.map(|h| {
        let decoder: Vec<usize> = cores().into_iter().flatten().collect();
        Held::for_decoder(h, &online_cores(), &decoder).unwrap_or_else(|e| {
            eprintln!("ab child: --hold-cpu: {e}");
            std::process::exit(2)
        })
    });
    // (the `walk-stats` feature only: `AB_WALK_STATS=FILE` writes the walks' records there
    // once the child is done, never during the decode)
    #[cfg(feature = "walk-stats")]
    struct WalkStats;
    #[cfg(feature = "walk-stats")]
    impl Drop for WalkStats {
        fn drop(&mut self) {
            if let Ok(path) = std::env::var("AB_WALK_STATS") {
                let lines = mibz2::walk_stats::take();
                std::fs::write(&path, lines.join("\n") + "\n").expect("AB_WALK_STATS");
            }
        }
    }
    #[cfg(feature = "walk-stats")]
    let _walk_stats = WalkStats;
    let mut h = Hash::new();
    let is_program = matches!(arm, Arm::Program(_));
    // (`ab run --machine-state` only: the counters, opened before and read after the timed
    // region, enabled and disabled at its edges; None leaves every path as it was)
    let counted = machine::requested();
    let mut perf = None;
    // (with the counters: the region's affinity, context switches and the CPUs seen)
    let mut region: Option<machine::Region> = None;
    let (res, wall, (nthreads, per_thread, runq, sampler, sampler_cpus), startup) = match arm {
        Arm::Program(kind) => {
            let (cmd, ready) = program(kind, threads, path);
            if counted {
                perf = Some(machine::Perf::skipped("not counted for a program's arm"));
            }
            let keep = matches!(
                kind,
                Program::Lbzip2Whole | Program::Bz2ngWhole | Program::IndexedBzip2Whole
            );
            piped(cmd, ready, keep, &mut h)
        }
        // (a 1-thread in-process run has one thread to account for, so no sampler at all:
        // reading another thread's /proc entries cost a 12 ms run up to 17% (#69). Its split
        // is its own thread's CPU, RUSAGE_THREAD, and its run-queue wait its own schedstat)
        Arm::Decode(decoder) if threads == 1 => {
            perf = counted.then(machine::Perf::open);
            if let Some(p) = &perf {
                region = Some(machine::Region::start(None));
                p.enable();
            }
            let t0 = Instant::now();
            marks().start = Some(t0);
            let res = decode(decoder, threads, path, &mut h, &|| ());
            let wall = t0.elapsed().as_secs_f64();
            if let Some(p) = &perf {
                p.disable();
            }
            if let Some(r) = &mut region {
                r.stop();
            }
            let wait = run_delay(std::path::Path::new("/proc/thread-self/schedstat")) as f64 * 1e-9;
            let main = format!("main={:.2}", rusage(1).0);
            (res, wall, (1, main, wait, 0.0, "none".into()), 0.0)
        }
        Arm::Decode(decoder) => {
            let w = Threads::watch(std::process::id(), counted);
            let seen_cpus = w.cpu_set();
            // (opened after the sampler starts, so it is never counted)
            perf = counted.then(machine::Perf::open);
            if let Some(p) = &perf {
                region = Some(machine::Region::start(seen_cpus));
                p.enable();
            }
            let t0 = Instant::now();
            marks().start = Some(t0);
            let res = decode(decoder, threads, path, &mut h, &|| w.sample());
            let wall = t0.elapsed().as_secs_f64();
            if let Some(p) = &perf {
                p.disable();
            }
            if let Some(r) = &mut region {
                r.stop();
            }
            (res, wall, w.finish(true), 0.0)
        }
    };
    // (stopped, and its CPU known, before the process's CPU is read)
    let held = held.map(|h| (h.facts(), h.stop()));
    let (cpu_self, rss_self) = rusage(0);
    let (cpu_kids, rss_kids) = rusage(-1);
    // (a program's arm: its own peak RSS, and its CPU with this process's hashing, less
    // its interpreter's start; every arm's less the sampler's own, which is ours)
    let rss = if is_program { rss_kids } else { rss_self };
    let err = res.err().unwrap_or_default().replace('"', "'");
    let perf = perf.map(machine::Perf::finish).unwrap_or_default()
        + &region.map(machine::Region::json).unwrap_or_default();
    let (held, held_s) = held.map_or((String::new(), 0.0), |(facts, s)| {
        (
            format!(",\"held_spinner\":{{{facts},\"owner\":\"child\",\"cpu_s\":{s:.4}}}"),
            s,
        )
    });
    // (research only, the `dose` feature: the build's dose and the blocks it dosed)
    #[cfg(feature = "dose")]
    let held = format!(
        "{held},\"dose_mb\":{},\"dose_kind\":\"{}\",\"dose_blocks\":{}",
        mibz2::dose::DOSE_MB,
        mibz2::dose::DOSE_KIND.name(),
        mibz2::dose::blocks()
    );
    // (research only, the `phase-counters` feature: the pass's per-phase sums, or null
    // where no pass was set)
    #[cfg(feature = "phase-counters")]
    let held = format!("{held},\"phase\":{}", mibz2::phase::report());
    // (the phase spans, where the arm marked them: the header's *Phase spans*)
    let held = held + &marks().json();
    println!(
        "{{\"wall\":{wall:.4},\"cpu\":{:.4},\"rss_kb\":{rss},\"out\":{},\"hash\":\"{}\",\"threads_busy\":{nthreads},\"thread_cpu\":\"{per_thread}\",\"runq_s\":{runq:.4},\"sampler_s\":{sampler:.4},\"sampler_cpus\":\"{sampler_cpus}\"{perf}{held}{},\"err\":\"{err}\"}}",
        cpu_self + cpu_kids - startup - sampler - held_s,
        h.n,
        h.finish(),
        err_id_json()
            + &h.sha
                .as_ref()
                .map_or(",\"sha256\":null".into(), |s| format!(",\"sha256\":\"{}\"", s.hex()))
    );
    // (a `to_file` run's output, removed after its record: never timed)
    if let Some(out) = TO_FILE_OUT.lock().unwrap().take() {
        let _ = std::fs::remove_file(out);
    }
}

/// (busy, steal, total) jiffies over all CPUs
fn stat() -> (u64, u64, u64) {
    let s = std::fs::read_to_string("/proc/stat").unwrap();
    let f: Vec<u64> = s
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    // user nice system idle iowait irq softirq steal
    let busy = f[0] + f[1] + f[2] + f[5] + f[6] + f[7];
    (busy, f[7], f[..8].iter().sum())
}

fn load1() -> f64 {
    std::fs::read_to_string("/proc/loadavg")
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

const HZ: f64 = 100.0;

/// Busy jiffies of each CPU, by its number
fn per_cpu() -> Vec<(usize, u64)> {
    let s = std::fs::read_to_string("/proc/stat").unwrap();
    s.lines()
        .filter(|l| l.starts_with("cpu") && l.as_bytes().get(3).is_some_and(u8::is_ascii_digit))
        .map(|l| {
            let mut it = l.split_whitespace();
            let cpu = it.next().unwrap()[3..].parse().unwrap();
            let f: Vec<u64> = it.map(|x| x.parse().unwrap()).collect();
            (cpu, f[0] + f[1] + f[2] + f[5] + f[6] + f[7])
        })
        .collect()
}

/// Cores the other processes keep busy, over `secs` while nothing of ours runs: in all,
/// and the busiest single CPU's share. With a held spinner (`--hold-cpu`), its own CPU over
/// the same window is taken off its CPU's share, so the known helper doesn't hold the gate
/// shut; then also the raw readings, the spinner's CPU left in
fn others_busy(secs: f64, held: Option<&Held>) -> (f64, f64, Option<(f64, f64)>) {
    let a = per_cpu();
    let h0 = held.map(Held::ticks);
    let t = Instant::now();
    std::thread::sleep(Duration::from_secs_f64(secs));
    let b = per_cpu();
    let h1 = held.map(Held::ticks);
    let dt = t.elapsed().as_secs_f64() * HZ;
    let mut each: Vec<(usize, f64)> = a
        .iter()
        .zip(&b)
        .map(|((c, x), (_, y))| (*c, y.saturating_sub(*x) as f64 / dt))
        .collect();
    let sum_max = |e: &[(usize, f64)]| {
        (
            e.iter().map(|x| x.1).sum::<f64>(),
            e.iter().map(|x| x.1).fold(0.0, f64::max),
        )
    };
    let raw = sum_max(&each);
    let Some(((h, x), y)) = held.zip(h0).zip(h1) else {
        return (raw.0, raw.1, None);
    };
    let spun = y.saturating_sub(x) as f64 / dt;
    for e in each.iter_mut().filter(|e| e.0 == h.cpu) {
        e.1 = (e.1 - spun).max(0.0);
    }
    let (busy, one) = sum_max(&each);
    (busy, one, Some(raw))
}

/// The busy gate's sample, in seconds, wherever `--settle 0` takes one (before an
/// invocation's first run, or when its window shows the others busy): never shorter, so the
/// gate never leaves an idle gap in the clock's ramp-down (0.2 s: the i9 clock-modes verdict)
const GATE_SAMPLE_S: f64 = 2.0;

/// `--settle-at T=S,..`: a settle of S seconds at T threads (bench 3.10.0)
fn parse_settle_at(spec: &str) -> Result<BTreeMap<usize, f64>, String> {
    let mut out = BTreeMap::new();
    for part in spec.split(',').filter(|p| !p.is_empty()) {
        let (t, v) = part
            .split_once('=')
            .ok_or_else(|| format!("--settle-at expects THREADS=SECONDS, not {part:?}"))?;
        let t: usize = t
            .trim()
            .parse()
            .map_err(|_| format!("--settle-at: bad thread count in {part:?}"))?;
        let v: f64 = v
            .trim()
            .parse()
            .map_err(|_| format!("--settle-at: bad seconds in {part:?}"))?;
        if t == 0 || !(v.is_finite() && v >= 0.0) {
            return Err(format!(
                "--settle-at: {part:?} needs threads >= 1 and seconds >= 0"
            ));
        }
        if out.insert(t, v).is_some() {
            return Err(format!("--settle-at names {t} threads twice"));
        }
    }
    Ok(out)
}

/// The runnable tasks at this instant (/proc/stat's procs_running, this reader among them)
fn procs_running() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/stat").ok()?;
    s.lines()
        .find_map(|l| l.strip_prefix("procs_running "))
        .and_then(|v| v.trim().parse().ok())
}

/// One run as the `--settle 0` gate sees the other processes: its span, the CPU seconds the
/// others took over it (all busy jiffies less the child's CPU and the held spinner's), each
/// CPU's own others-seconds where they are attributable (a CPU the run left free, less the
/// held spinner's seconds on its own CPU, or the run's one CPU less the child's CPU), and the
/// others-seconds no CPU accounts for: those on the run's own CPUs, which is all of them when
/// the run is unpinned or as wide as the machine. The gate treats that remainder as if it sat
/// on one CPU, so a competitor sharing the run's CPUs is caught as the 2 s sample would
#[derive(Debug, Clone, PartialEq)]
struct BusyObs {
    span: f64,
    others_s: f64,
    per_cpu: Vec<(usize, f64)>,
    unseen_s: f64,
}

impl BusyObs {
    fn of(
        span: f64,
        others_s: f64,
        before: &[(usize, u64)],
        after: &[(usize, u64)],
        mask: &[usize],
        child_cpu: f64,
        held: Option<(usize, f64)>,
    ) -> BusyObs {
        let mut per_cpu = Vec::new();
        for (c, x) in before {
            let Some((_, y)) = after.iter().find(|(d, _)| d == c) else {
                continue;
            };
            let secs = y.saturating_sub(*x) as f64 / HZ;
            if !mask.contains(c) {
                let spun = held.filter(|h| h.0 == *c).map_or(0.0, |h| h.1);
                per_cpu.push((*c, (secs - spun).max(0.0)));
            } else if mask.len() == 1 {
                per_cpu.push((*c, (secs - child_cpu).max(0.0)));
            }
        }
        let seen: f64 = per_cpu.iter().map(|(_, x)| x).sum();
        BusyObs {
            span,
            others_s,
            per_cpu,
            unseen_s: (others_s - seen).max(0.0),
        }
    }
}

/// `--settle 0`'s window: the latest runs of this invocation since its last sample, the
/// oldest dropped while the rest still cover `GATE_SAMPLE_S`
#[derive(Debug, Default)]
struct BusyWindow {
    runs: std::collections::VecDeque<BusyObs>,
}

impl BusyWindow {
    fn push(&mut self, o: BusyObs) {
        if !(o.span.is_finite() && o.span > 0.0) {
            return;
        }
        self.runs.push_back(o);
        while self.runs.len() > 1 && self.span() - self.runs[0].span >= GATE_SAMPLE_S {
            self.runs.pop_front();
        }
    }
    fn clear(&mut self) {
        self.runs.clear();
    }
    fn span(&self) -> f64 {
        self.runs.iter().map(|o| o.span).sum()
    }
    fn len(&self) -> usize {
        self.runs.len()
    }
    /// Ok((cores the others kept busy, the busiest CPU's share)) when the window has runs,
    /// they show the others within `max_busy` and no CPU over half (the others no CPU
    /// accounts for counted as one CPU), and the instantaneous runnable count (this reader
    /// less) is at most twice `max_busy`; else why the gate must sample
    fn judge(&self, max_busy: f64, procs: Option<u64>) -> Result<(f64, f64), String> {
        let span = self.span();
        if self.runs.is_empty() || span <= 0.0 {
            return Err("first run".into());
        }
        let busy = self.runs.iter().map(|o| o.others_s).sum::<f64>() / span;
        let mut each: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for o in &self.runs {
            for &(c, x) in &o.per_cpu {
                let e = each.entry(c).or_default();
                e.0 += x;
                e.1 += o.span;
            }
        }
        let unseen = self.runs.iter().map(|o| o.unseen_s).sum::<f64>() / span;
        let one = each
            .values()
            .filter(|(_, s)| *s > 0.0)
            .map(|(x, s)| x / s)
            .fold(unseen, f64::max);
        if busy > max_busy || one > 0.5 {
            return Err(format!(
                "the window's others keep {busy:.2} cores busy, one CPU {one:.2}"
            ));
        }
        if let Some(p) = procs {
            let others = p.saturating_sub(1) as f64;
            if others > 2.0 * max_busy {
                return Err(format!("{others:.0} other tasks runnable now"));
            }
        }
        Ok((busy, one))
    }
}

/// A CPU list ("0-3,6"), as sysfs and /proc write them
fn cpu_list(s: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for part in s.trim().split(',').filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                if let (Ok(a), Ok(b)) = (a.parse::<usize>(), b.parse::<usize>()) {
                    out.extend(a..=b);
                }
            }
            None => out.extend(part.parse::<usize>().ok()),
        }
    }
    out
}

/// The CPUs this process may run on (its Cpus_allowed_list), grouped by physical core
/// (sysfs's thread_siblings_list), each core's CPUs in order, the cores in order of their
/// first CPU; a CPU whose siblings can't be read is a core of its own
fn cores() -> Vec<Vec<usize>> {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let allowed = status
        .lines()
        .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))
        .map(cpu_list)
        .unwrap_or_else(|| {
            (0..std::thread::available_parallelism().map_or(1, |n| n.get())).collect()
        });
    group(&allowed, |c| {
        std::fs::read_to_string(format!(
            "/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list"
        ))
        .ok()
        .map(|s| cpu_list(&s))
    })
}

/// The online CPUs grouped by physical core, as `cores` groups the allowed ones: where
/// `--hold-cpu auto` looks, since the spinner may run beyond the CPUs a decoder is pinned to
fn online_cores() -> Vec<Vec<usize>> {
    let online = std::fs::read_to_string("/sys/devices/system/cpu/online")
        .map(|s| cpu_list(&s))
        .unwrap_or_default();
    if online.is_empty() {
        return cores();
    }
    group(&online, |c| {
        std::fs::read_to_string(format!(
            "/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list"
        ))
        .ok()
        .map(|s| cpu_list(&s))
    })
}

/// The allowed CPUs grouped by core, given each CPU's siblings (None: a core of its own)
fn group(allowed: &[usize], siblings: impl Fn(usize) -> Option<Vec<usize>>) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for &c in allowed {
        let sib = siblings(c).unwrap_or_else(|| vec![c]);
        let mut core: Vec<usize> = sib.into_iter().filter(|x| allowed.contains(x)).collect();
        if !core.contains(&c) {
            core = vec![c];
        }
        if !out.contains(&core) {
            out.push(core);
        }
    }
    out.sort();
    out
}

/// `ab run --unpinned`'s CPUs: every online CPU, in order, as one `taskset -c` list; None if
/// there are none
fn unpinned_list(online: &[Vec<usize>]) -> Option<String> {
    let mut cpus: Vec<usize> = online.iter().flatten().copied().collect();
    cpus.sort_unstable();
    cpus.dedup();
    (!cpus.is_empty()).then(|| {
        cpus.iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",")
    })
}

/// Why `ab run` refuses `--unpinned` beside another placement option, or None
fn unpinned_refusal(
    unpinned: bool,
    spread: bool,
    pinned_to: bool,
    held: bool,
) -> Option<&'static str> {
    if !unpinned {
        None
    } else if spread {
        Some("--unpinned and --spread: a run is pinned or it is not")
    } else if pinned_to {
        Some("--unpinned and --pin: --unpinned runs 1-thread runs unpinned too")
    } else if held {
        Some("--unpinned and --hold-cpu: an unpinned decode may run on any CPU, so no CPU is free to hold")
    } else {
        None
    }
}

/// `--spread`'s CPUs for `t` threads: the first CPU of each of the first `t` cores, where
/// there are at least `t` (and `t` > 1); None runs unpinned
/// `--cores`'s CPUs for a run on `n` cores: every CPU of the first `n` cores, None where
/// there are fewer
fn cores_list(cores: &[Vec<usize>], n: usize) -> Option<String> {
    (n > 0 && n <= cores.len()).then(|| {
        cores[..n]
            .iter()
            .flatten()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",")
    })
}

/// `--cores T=N,..`: each thread count's cores
fn parse_cores(spec: &str) -> Result<std::collections::BTreeMap<usize, usize>, String> {
    spec.split(',')
        .map(|pair| {
            let (t, n) = pair
                .split_once('=')
                .ok_or_else(|| format!("--cores {pair:?}: THREADS=CORES"))?;
            let t: usize = t
                .parse()
                .map_err(|_| format!("--cores {pair:?}: THREADS"))?;
            let n: usize = n.parse().map_err(|_| format!("--cores {pair:?}: CORES"))?;
            if t == 0 || n == 0 {
                return Err(format!("--cores {pair:?}: positive counts"));
            }
            Ok((t, n))
        })
        .collect()
}

fn spread_list(cores: &[Vec<usize>], t: usize) -> Option<String> {
    (t > 1 && t <= cores.len()).then(|| {
        cores[..t]
            .iter()
            .map(|c| c[0].to_string())
            .collect::<Vec<_>>()
            .join(",")
    })
}

/// The cgroup's CPU throttling so far: (periods throttled, time throttled in µs), from
/// cpu.stat (cgroup v2's `throttled_usec`, or v1's cpu controller's `throttled_time` in
/// ns); None where neither complete counter pair can be read
fn throttled() -> Option<(u64, u64)> {
    let cg = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    let mut paths = Vec::new();
    for l in cg.lines() {
        let mut f = l.splitn(3, ':');
        let (id, ctl, path) = (f.next()?, f.next()?, f.next()?);
        if id == "0" && ctl.is_empty() {
            paths.push((format!("/sys/fs/cgroup{path}/cpu.stat"), 1));
        } else if ctl.split(',').any(|c| c == "cpu") {
            paths.push((format!("/sys/fs/cgroup/{ctl}{path}/cpu.stat"), 1000));
        }
    }
    for (p, per_us) in paths {
        let Ok(st) = std::fs::read_to_string(&p) else {
            continue;
        };
        if let Some(counters) = parse_throttled_stat(&st, per_us) {
            return Some(counters);
        }
    }
    None
}

/// Both fields must be observed: an absent or malformed time is not measured zero.
fn parse_throttled_stat(st: &str, per_us: u64) -> Option<(u64, u64)> {
    let get = |k: &str| {
        st.lines()
            .find_map(|l| l.strip_prefix(k)?.trim().parse::<u64>().ok())
    };
    let count = get("nr_throttled ")?;
    let time = get("throttled_usec ").or_else(|| get("throttled_time ").map(|ns| ns / per_us))?;
    Some((count, time))
}

/// The CPU pressure stall time so far (µs: some task runnable and waiting for a CPU,
/// /proc/pressure/cpu's `some total`); None without PSI. A stall here is waiting for a
/// CPU, never a core waiting on memory: none says nothing about cache or memory contention
fn psi_cpu() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/pressure/cpu").ok()?;
    let l = s.lines().find(|l| l.starts_with("some"))?;
    l.split_whitespace()
        .find_map(|f| f.strip_prefix("total=")?.parse().ok())
}

/// A JSON number, or null
/// A timestamp or null
fn opt_ns(v: &Result<u128, String>) -> String {
    v.as_ref().map_or("null".into(), |x| x.to_string())
}

fn opt(v: Option<f64>) -> String {
    v.map_or("null".into(), |x| format!("{x:.3}"))
}

thread_local! {
    /// The spin threads `env_line` has started on this thread (`facts`'s test reads it: the
    /// passive path must start none, the active one does)
    static SPIN_SPAWNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `ab env`: the machine as a run sees it, one JSON line. The run-queue counter is
/// checked, not assumed: twice as many threads as CPUs spin for 0.3 s, and it counts if
/// their summed wait is at least a quarter of their summed time off a CPU (most of it
/// should be wait); a counter that reads zero there is never read as no wait. Active: the
/// spin loads every CPU, and `machine`'s `perf` field opens (and closes) perf counters.
/// `ab env --facts` (`facts`) is the passive reading
fn env_line() -> String {
    let cores = cores();
    let ncpu: usize = cores.iter().map(Vec::len).sum();
    let quota = std::fs::read_to_string("/sys/fs/cgroup/cpu.max")
        .ok()
        .and_then(|s| {
            let mut f = s.split_whitespace();
            let (q, p) = (f.next()?, f.next()?.parse::<f64>().ok()?);
            Some(if q == "max" {
                None
            } else {
                Some(q.parse::<f64>().ok()? / p)
            })
        })
        .or_else(|| {
            let q: f64 = std::fs::read_to_string("/sys/fs/cgroup/cpu/cpu.cfs_quota_us")
                .ok()?
                .trim()
                .parse()
                .ok()?;
            let p: f64 = std::fs::read_to_string("/sys/fs/cgroup/cpu/cpu.cfs_period_us")
                .ok()?
                .trim()
                .parse()
                .ok()?;
            Some(if q < 0.0 { None } else { Some(q / p) })
        });
    let spin = 2 * ncpu.max(1);
    let t0 = Instant::now();
    let hs: Vec<_> = (0..spin)
        .map(|_| {
            SPIN_SPAWNS.with(|n| n.set(n.get() + 1));
            std::thread::spawn(move || {
                let t = Instant::now();
                let mut x = 0u64;
                while t.elapsed() < Duration::from_millis(300) {
                    x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                }
                std::hint::black_box(x);
                let st = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
                let f: Vec<u64> = st
                    .split_whitespace()
                    .filter_map(|x| x.parse().ok())
                    .collect();
                (
                    t.elapsed().as_secs_f64(),
                    f.first().copied(),
                    f.get(1).copied(),
                )
            })
        })
        .collect();
    let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    let _ = t0;
    let off: f64 = r
        .iter()
        .map(|(w, on, _)| w - on.unwrap_or(0) as f64 * 1e-9)
        .sum();
    let wait: f64 = r.iter().map(|(_, _, w)| w.unwrap_or(0) as f64 * 1e-9).sum();
    let counts = r.iter().all(|x| x.2.is_some()) && off > 0.0 && wait >= 0.25 * off;
    let list = |v: &[usize]| {
        v.iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let line = format!(
        "{{\"cpus\":{ncpu},\"cores\":{},\"core_cpus\":[{}],\"cpu_quota\":{},\"throttling\":{},\"psi_cpu\":{},\"runq\":{{\"counts\":{counts},\"spin_threads\":{spin},\"off_cpu_s\":{off:.3},\"wait_s\":{wait:.3}}}}}",
        cores.len(),
        cores.iter().map(|c| format!("\"{}\"", list(c))).collect::<Vec<_>>().join(","),
        match quota {
            Some(Some(q)) => format!("{q:.2}"),
            _ => "null".into(),
        },
        throttled().is_some(),
        psi_cpu().is_some(),
    );
    machine::extend_env(&line)
}

/// `ab env --facts` (bench 3.5.0; docs/journal/2026-11-09-run-fed-leader.md §R11): the
/// machine facts a preflight needs, read passively. Procfs, sysfs, cgroupfs and
/// `sched_getaffinity` only: no thread is started, nothing spins, and no perf counter is
/// opened (`machine`'s `perf` field is null, "not probed"). Every fact is established or
/// null with why; nothing is defaulted.
///
/// - **The CPUs allowed** (`cpus_allowed`): `sched_getaffinity` and `/proc/self/status`'s
///   `Cpus_allowed_list`, each read strictly, and they must agree; `cpus` is their count.
/// - **The cores** (`cores`, `core_cpus`): the allowed CPUs grouped by
///   `thread_siblings_list`, every one of them read (a CPU whose siblings can't be read is
///   no core of its own here: the count is null).
/// - **The CPU quota** (`cpu_quota`): of this process's effective cgroup hierarchy, as
///   `mibz2::parallel::cpu_quota` establishes it on `perf/service-guarded` (#302: Unlimited,
///   Cpus or Unknown, fail closed), ported here with cgroup v1 covered too: the hierarchy
///   that holds the `cpu` controller (a v1 one, where any v1 hierarchy names it, else the
///   unified v2 one), the process's cgroup in it, then every directory up to the mount
///   point, each level's limit parsed strictly and the tightest kept; the mount point must
///   be the hierarchy's true root (v2: no `cgroup.type`; v1: its `release_agent`, which only
///   a hierarchy's root has). Anything not so established is `unknown`, with why.
mod facts {
    use std::path::{Path, PathBuf};

    use super::machine::js;

    extern "C" {
        fn sched_getaffinity(pid: i32, size: usize, mask: *mut u64) -> i32;
    }

    /// A cgroup's CPU quota, as `cpu_quota` establishes it
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum Quota {
        /// established: no limit on this process's cgroup or any ancestor, up to and
        /// including the hierarchy's true root
        Unlimited,
        /// established: the tightest limit on the way up is this many CPUs' time
        Cpus(f64),
        /// not established: the preflight refuses
        Unknown,
    }

    /// The quota with what established it: the hierarchy, every level read, or why not
    pub struct QuotaFacts {
        pub quota: Quota,
        pub hierarchy: Option<&'static str>,
        pub levels: Vec<String>,
        pub why: Option<String>,
    }

    impl QuotaFacts {
        pub fn json(&self) -> String {
            let (state, cpus) = match self.quota {
                Quota::Unlimited => ("unlimited", "null".to_string()),
                Quota::Cpus(c) => ("limited", format!("{c}")),
                Quota::Unknown => ("unknown", "null".to_string()),
            };
            format!(
                "{{\"state\":\"{state}\",\"cpus\":{cpus},\"hierarchy\":{},\"levels\":[{}],\"why\":{}}}",
                self.hierarchy.map_or("null".into(), js),
                self.levels.iter().map(|l| js(l)).collect::<Vec<_>>().join(","),
                self.why.as_deref().map_or("null".into(), js),
            )
        }
    }

    fn unknown(hierarchy: Option<&'static str>, why: impl Into<String>) -> QuotaFacts {
        QuotaFacts {
            quota: Quota::Unknown,
            hierarchy,
            levels: Vec::new(),
            why: Some(why.into()),
        }
    }

    /// The tree read from: `/` live, a fake tree in tests. Paths are absolute, as procfs
    /// and the mount table write them
    pub struct Root(PathBuf);

    impl Root {
        pub fn at(p: impl AsRef<Path>) -> Root {
            Root(p.as_ref().to_path_buf())
        }
        fn path(&self, abs: &str) -> PathBuf {
            self.0.join(abs.trim_start_matches('/'))
        }
        fn read(&self, abs: &str) -> std::io::Result<String> {
            std::fs::read_to_string(self.path(abs))
        }
        fn is_dir(&self, abs: &str) -> bool {
            self.path(abs).is_dir()
        }
        fn is_file(&self, abs: &str) -> bool {
            self.path(abs).is_file()
        }
    }

    /// A cgroup path from /proc/self/cgroup, accepted only plain and absolute
    fn plain(path: &str) -> bool {
        path.starts_with('/') && !path.contains("..") && !path.contains(' ') && !path.contains('\\')
    }

    /// This process's CPU quota, established or `Unknown` with why (Linux only)
    pub fn cpu_quota(r: &Root) -> QuotaFacts {
        if !cfg!(target_os = "linux") {
            return unknown(None, "not Linux");
        }
        let cg = match r.read("/proc/self/cgroup") {
            Ok(s) => s,
            Err(e) => return unknown(None, format!("/proc/self/cgroup: {e}")),
        };
        let mut v1 = Vec::new();
        for l in cg.lines().filter(|l| !l.is_empty()) {
            let mut f = l.splitn(3, ':');
            let (Some(_), Some(ctl), Some(path)) = (f.next(), f.next(), f.next()) else {
                return unknown(None, format!("/proc/self/cgroup: an unparsable line {l:?}"));
            };
            if ctl.split(',').any(|c| c == "cpu") {
                v1.push(path.to_string());
            }
        }
        let (hier, got) = match v1.as_slice() {
            [] => ("v2", v2(r, &cg)),
            [path] => ("v1", self::v1(r, path)),
            _ => {
                return unknown(
                    Some("v1"),
                    "several cgroup v1 entries name the cpu controller",
                )
            }
        };
        match got {
            Ok((quota, levels)) => QuotaFacts {
                quota,
                hierarchy: Some(hier),
                levels,
                why: None,
            },
            Err(why) => unknown(Some(hier), why),
        }
    }

    /// The directories from the mount point down to the process's cgroup
    fn levels(root: &str, point: &str, path: &str) -> Result<Vec<String>, String> {
        if root.contains('\\') || point.contains('\\') || !point.starts_with('/') {
            return Err(format!(
                "an escaped or relative mount ({root:?} at {point:?})"
            ));
        }
        let rel = if root == "/" {
            path
        } else {
            let r = path.strip_prefix(root).ok_or_else(|| {
                format!("the cgroup {path:?} is not under the mount's root {root:?}")
            })?;
            if !(r.is_empty() || r.starts_with('/')) {
                return Err(format!(
                    "the cgroup {path:?} is not under the mount's root {root:?}"
                ));
            }
            r
        };
        let point = point.trim_end_matches('/');
        let point = if point.is_empty() { "/" } else { point };
        let mut out = vec![point.to_string()];
        let mut at = point.trim_end_matches('/').to_string();
        for part in rel.split('/').filter(|p| !p.is_empty()) {
            at = format!("{at}/{part}");
            out.push(at.clone());
        }
        Ok(out)
    }

    /// The one mount of `fstype` whose super options satisfy `want`: (root, mount point)
    fn one_mount(
        r: &Root,
        fstype: &str,
        want: impl Fn(&str) -> bool,
    ) -> Result<(String, String), String> {
        let info = r
            .read("/proc/self/mountinfo")
            .map_err(|e| format!("/proc/self/mountinfo: {e}"))?;
        let mut found = info.lines().filter_map(|l| {
            let (pre, post) = l.split_once(" - ")?;
            let mut p = post.split_whitespace();
            let (t, _src, opts) = (p.next()?, p.next()?, p.next().unwrap_or(""));
            (t == fstype && want(opts)).then_some(pre)
        });
        let pre = found.next().ok_or_else(|| format!("no {fstype} mount"))?;
        if found.next().is_some() {
            return Err(format!("several {fstype} mounts"));
        }
        let f: Vec<&str> = pre.split_whitespace().collect();
        match (f.get(3), f.get(4)) {
            (Some(root), Some(point)) => Ok((root.to_string(), point.to_string())),
            _ => Err(format!("an unparsable {fstype} mount")),
        }
    }

    /// Positive decimal, strictly (no sign, no space)
    fn pos(t: &str) -> Option<u64> {
        (!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
            .then(|| t.parse::<u64>().ok())
            .flatten()
            .filter(|&n| n > 0)
    }

    /// The tighter of two established quotas
    fn tighter(a: Quota, b: Quota) -> Quota {
        match (a, b) {
            (Quota::Cpus(x), Quota::Cpus(y)) => Quota::Cpus(x.min(y)),
            (Quota::Unlimited, b) => b,
            (a, _) => a,
        }
    }

    /// A v2 `cpu.max`, strictly: one line, `max PERIOD` or `QUOTA PERIOD`
    pub fn parse_cpu_max(s: &str) -> Quota {
        let line = s.strip_suffix('\n').unwrap_or(s);
        match line.split(' ').collect::<Vec<_>>().as_slice() {
            [q, p] => match (pos(p), *q) {
                (Some(_), "max") => Quota::Unlimited,
                (Some(p), q) => pos(q).map_or(Quota::Unknown, |q| Quota::Cpus(q as f64 / p as f64)),
                (None, _) => Quota::Unknown,
            },
            _ => Quota::Unknown,
        }
    }

    /// cgroup v2, as #302's `cpu_quota_of`: the one `0::` entry and the one `cgroup2` mount
    fn v2(r: &Root, cg: &str) -> Result<(Quota, Vec<String>), String> {
        use std::io::ErrorKind::NotFound;
        let mut entries = cg.lines().filter_map(|l| l.strip_prefix("0::"));
        let path = entries
            .next()
            .ok_or("no cgroup v2 entry and no v1 cpu controller")?
            .trim()
            .to_string();
        if entries.next().is_some() || !plain(&path) {
            return Err(format!("an ambiguous or escaped cgroup v2 entry {path:?}"));
        }
        let (root, point) = one_mount(r, "cgroup2", |_| true)?;
        let levels = levels(&root, &point, &path)?;
        let mut q = Quota::Unlimited;
        for dir in &levels {
            if !r.is_dir(dir) {
                return Err(format!("{dir}: not a directory"));
            }
            let f = format!("{}/cpu.max", dir.trim_end_matches('/'));
            match r.read(&f) {
                Ok(text) => match parse_cpu_max(&text) {
                    Quota::Unknown => return Err(format!("{f} reads {text:?}")),
                    b => q = tighter(q, b),
                },
                // (the cpu controller not enabled at that level: no limit there)
                Err(e) if e.kind() == NotFound => {}
                Err(e) => return Err(format!("{f}: {e}")),
            }
        }
        let top = format!("{}/cgroup.type", levels[0].trim_end_matches('/'));
        match r.read(&top) {
            Err(e) if e.kind() == NotFound => Ok((q, levels)),
            Ok(_) => Err(format!(
                "{top} exists: the mount is a cgroup below the hierarchy's root, whose ancestors can't be read"
            )),
            Err(e) => Err(format!("{top}: {e}")),
        }
    }

    /// cgroup v1: the hierarchy holding the cpu controller, its bandwidth files at every
    /// level (`cpu.cfs_quota_us`, -1 for none, and `cpu.cfs_period_us`), each required
    fn v1(r: &Root, path: &str) -> Result<(Quota, Vec<String>), String> {
        let path = path.trim();
        if !plain(path) {
            return Err(format!("an escaped cgroup v1 entry {path:?}"));
        }
        let (root, point) = one_mount(r, "cgroup", |o| o.split(',').any(|x| x == "cpu"))?;
        let levels = levels(&root, &point, path)?;
        let mut q = Quota::Unlimited;
        for dir in &levels {
            if !r.is_dir(dir) {
                return Err(format!("{dir}: not a directory"));
            }
            let d = dir.trim_end_matches('/');
            let read = |name: &str| -> Result<String, String> {
                let f = format!("{d}/{name}");
                let s = r.read(&f).map_err(|e| format!("{f}: {e}"))?;
                Ok(s.strip_suffix('\n').unwrap_or(&s).to_string())
            };
            let (quota, period) = (read("cpu.cfs_quota_us")?, read("cpu.cfs_period_us")?);
            let p =
                pos(&period).ok_or_else(|| format!("{d}/cpu.cfs_period_us reads {period:?}"))?;
            let here = if quota == "-1" {
                Quota::Unlimited
            } else {
                Quota::Cpus(
                    pos(&quota).ok_or_else(|| format!("{d}/cpu.cfs_quota_us reads {quota:?}"))?
                        as f64
                        / p as f64,
                )
            };
            q = tighter(q, here);
        }
        let top = format!("{}/release_agent", levels[0].trim_end_matches('/'));
        if r.is_file(&top) {
            Ok((q, levels))
        } else {
            Err(format!(
                "no {top}: the mount is not the hierarchy's root, whose ancestors can't be read"
            ))
        }
    }

    /// A CPU list ("0-3,6"), strictly: every part a CPU or an ascending range, at least one
    pub fn cpu_list(s: &str) -> Option<Vec<usize>> {
        let n = |t: &str| {
            (!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
                .then(|| t.parse::<usize>().ok())
                .flatten()
        };
        let mut out = Vec::new();
        for part in s.trim().split(',') {
            match part.split_once('-') {
                Some((a, b)) => {
                    let (a, b) = (n(a)?, n(b)?);
                    if a > b {
                        return None;
                    }
                    out.extend(a..=b);
                }
                None => out.push(n(part)?),
            }
        }
        out.sort_unstable();
        let len = out.len();
        out.dedup();
        (len == out.len() && !out.is_empty()).then_some(out)
    }

    /// This process's CPU affinity mask (`sched_getaffinity`), as CPU ids
    pub fn affinity() -> Result<Vec<usize>, String> {
        let mut mask = [0u64; 64];
        // SAFETY: an out-parameter of the size given (4096 CPUs' bits)
        let rc = unsafe { sched_getaffinity(0, std::mem::size_of_val(&mask), mask.as_mut_ptr()) };
        if rc < 0 {
            return Err(format!(
                "sched_getaffinity failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        let cpus: Vec<usize> = (0..mask.len() * 64)
            .filter(|&c| mask[c / 64] >> (c % 64) & 1 == 1)
            .collect();
        if cpus.is_empty() {
            return Err("sched_getaffinity: an empty mask".into());
        }
        Ok(cpus)
    }

    /// The CPUs allowed: the affinity mask and Cpus_allowed_list, which must agree
    pub fn allowed(r: &Root, mask: Result<Vec<usize>, String>) -> Result<Vec<usize>, String> {
        let mask = mask?;
        let status = r
            .read("/proc/self/status")
            .map_err(|e| format!("/proc/self/status: {e}"))?;
        let line = status
            .lines()
            .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))
            .ok_or("no Cpus_allowed_list in /proc/self/status")?;
        let listed =
            cpu_list(line).ok_or_else(|| format!("Cpus_allowed_list reads {:?}", line.trim()))?;
        if listed != mask {
            return Err(format!(
                "Cpus_allowed_list ({} CPUs) and sched_getaffinity ({} CPUs) disagree",
                listed.len(),
                mask.len()
            ));
        }
        Ok(listed)
    }

    /// The allowed CPUs grouped by core, every CPU's siblings read
    pub fn cores(r: &Root, allowed: &[usize]) -> Result<Vec<Vec<usize>>, String> {
        let mut sib = std::collections::BTreeMap::new();
        for &c in allowed {
            let f = format!("/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list");
            let s = r.read(&f).map_err(|e| format!("{f}: {e}"))?;
            let v = cpu_list(&s).ok_or_else(|| format!("{f} reads {:?}", s.trim()))?;
            if !v.contains(&c) {
                return Err(format!("{f} does not list cpu{c} itself"));
            }
            sib.insert(c, v);
        }
        Ok(super::group(allowed, |c| sib.get(&c).cloned()))
    }

    /// The facts line, from the tree `r` and the affinity mask given
    pub fn line(
        r: &Root,
        mask: Result<Vec<usize>, String>,
        throttling: bool,
        psi: bool,
        machine: &str,
    ) -> String {
        let ids = |v: &[usize]| v.iter().map(usize::to_string).collect::<Vec<_>>().join(",");
        let allowed = allowed(r, mask);
        let cores = allowed
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|a| cores(r, a));
        let mut f = vec!["\"facts\":\"ab env --facts/1\"".to_string()];
        match &allowed {
            Ok(a) => {
                f.push(format!("\"cpus\":{}", a.len()));
                f.push(format!("\"cpus_allowed\":[{}]", ids(a)));
            }
            Err(why) => {
                f.push(format!(
                    "\"cpus\":null,\"cpus_allowed\":null,\"cpus_allowed_why\":{}",
                    js(why)
                ));
            }
        }
        match &cores {
            Ok(c) => {
                f.push(format!("\"cores\":{}", c.len()));
                let cc: Vec<String> = c.iter().map(|x| js(&ids(x))).collect();
                f.push(format!("\"core_cpus\":[{}]", cc.join(",")));
            }
            Err(why) => f.push(format!(
                "\"cores\":null,\"core_cpus\":null,\"cores_why\":{}",
                js(why)
            )),
        }
        f.push(format!("\"cpu_quota\":{}", cpu_quota(r).json()));
        f.push(format!("\"throttling\":{throttling},\"psi_cpu\":{psi}"));
        f.push("\"spin_threads\":0,\"perf_probed\":false".into());
        f.push(format!("\"machine\":{machine}"));
        format!("{{{}}}", f.join(","))
    }

    /// `ab env --facts`, live
    pub fn live() -> String {
        let machine = super::machine::Sysfs::live()
            .env_json("\"perf\":null,\"perf_why\":\"not probed: ab env --facts opens no counter\"");
        line(
            &Root::at("/"),
            affinity(),
            super::throttled().is_some(),
            super::psi_cpu().is_some(),
            &machine,
        )
    }
    // (the end of mod facts: its test reads the text above for what it must not call)
}

/// A top-level field of a one-line JSON record, as text. Only the record's own fields are
/// read: a nested object's field of the same name (`held_spinner`'s `cpu`, the CPU it held)
/// is skipped, as are strings.
fn json_str(line: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\":");
    let b = line.as_bytes();
    let (mut depth, mut in_str, mut esc, mut at) = (0usize, false, false, None);
    for (j, &c) in b.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            continue;
        }
        match c {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            b'"' => {
                if depth == 1 && line[j..].starts_with(&k) {
                    at = Some(j + k.len());
                    break;
                }
                in_str = true;
            }
            _ => {}
        }
    }
    let rest = &line[at?..];
    if let Some(r) = rest.strip_prefix('"') {
        Some(r[..r.find('"')?].to_string())
    } else {
        let end = rest.find([',', '}']).unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

fn json_f(line: &str, key: &str) -> f64 {
    json_str(line, key)
        .and_then(|s| s.parse().ok())
        .unwrap_or(f64::NAN)
}

/// The label is preserved verbatim in rows, caps and summaries. An alternate
/// executable owns its parser, including feature-gated or branch-local routes.
struct RunArm<'a> {
    label: &'a str,
    name: &'a str,
    executable: Option<&'a str>,
    parallel: bool,
}

const VALIDATE_SERIAL: &str = "ab validate/1 serial";
const VALIDATE_PARALLEL: &str = "ab validate/1 parallel";

impl<'a> RunArm<'a> {
    fn parse(label: &'a str) -> Result<Self, String> {
        let (name, executable, parallel) = match label.split_once('@') {
            Some((name, exe)) if !name.is_empty() && !exe.is_empty() => {
                let output = Command::new(exe)
                    .args(["validate", "--arms", name])
                    .output()
                    .map_err(|e| format!("cannot validate {label:?}: {e}"))?;
                let reply = String::from_utf8_lossy(&output.stdout);
                let parallel = match (output.status.success(), reply.trim_end()) {
                    (true, VALIDATE_SERIAL) => false,
                    (true, VALIDATE_PARALLEL) => true,
                    _ => {
                        let error = String::from_utf8_lossy(&output.stderr);
                        return Err(format!(
                            "cannot validate {label:?}: {exe:?} did not accept the arm ({})\n{}",
                            output.status,
                            error.trim_end()
                        ));
                    }
                };
                (name, Some(exe), parallel)
            }
            Some(_) => return Err(format!("expected ARM@EXE, got {label:?}")),
            None => (label, None, label.parse::<Arm>()?.parallel()),
        };
        Ok(Self {
            label,
            name,
            executable,
            parallel,
        })
    }
}

fn configuration_error(command: &str, error: String) -> ! {
    eprintln!("ab {command}: {error}");
    std::process::exit(2);
}

fn requested_arms(spec: &str) -> Result<Vec<RunArm<'_>>, String> {
    spec.split(',').map(RunArm::parse).collect()
}

fn validate(args: &[String]) {
    if args.first().map(String::as_str) == Some("run") {
        run(&args[1..], true);
        return;
    }
    let [flag, spec] = args else {
        configuration_error("validate", "usage: ab validate --arms ARM[,ARM...]".into());
    };
    if flag != "--arms" {
        configuration_error("validate", "usage: ab validate --arms ARM[,ARM...]".into());
    }
    let arms = requested_arms(spec).unwrap_or_else(|e| configuration_error("validate", e));
    for arm in arms {
        println!(
            "{}",
            if arm.parallel {
                VALIDATE_PARALLEL
            } else {
                VALIDATE_SERIAL
            }
        );
    }
}

fn run(args: &[String], validate_only: bool) {
    let command = if validate_only { "validate run" } else { "run" };
    let out_path = args
        .first()
        .unwrap_or_else(|| configuration_error(command, "expected OUT.jsonl".into()));
    let mut arm_spec = "mibz2,pbz2,lbzip2";
    let mut threads = vec![1usize, 4];
    let mut rounds = 5;
    let mut round_start = 0usize;
    let mut max_busy = 1.5;
    let mut settle: f64 = 2.0;
    let mut settle_at: BTreeMap<usize, f64> = BTreeMap::new();
    let mut pin = "1".to_string();
    let mut spread = false;
    let mut whole_cores = std::collections::BTreeMap::new();
    let mut unpinned = false;
    let mut pinned_to = false;
    let mut machine_state = false;
    let mut sysfs_state = false;
    let mut hold: Option<Hold> = None;
    let mut hold_max = usize::MAX;
    let mut prespin_ms = 0u64;
    let mut capped: BTreeMap<String, usize> = BTreeMap::new();
    let mut files = Vec::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--arms" => {
                arm_spec = &args[i + 1];
                i += 1;
            }
            "--threads" => {
                threads = args[i + 1].split(',').map(|x| x.parse().unwrap()).collect();
                i += 1;
            }
            "--rounds" => {
                rounds = args[i + 1].parse().unwrap();
                i += 1;
            }
            "--round-start" => {
                round_start = args[i + 1].parse().unwrap();
                i += 1;
            }
            "--pin" => {
                pin = args[i + 1].clone();
                pinned_to = true;
                i += 1;
            }
            "--spread" => spread = true,
            "--cores" => {
                whole_cores = parse_cores(args.get(i + 1).map_or("", String::as_str))
                    .unwrap_or_else(|e| configuration_error(command, e));
                i += 1;
            }
            "--unpinned" => unpinned = true,
            "--machine-state" => machine_state = true,
            "--sysfs-state" => sysfs_state = true,
            "--hold-cpu" => {
                hold = Some(Hold::parse(&args[i + 1]));
                i += 1;
            }
            "--hold-max-threads" => {
                hold_max = args[i + 1].parse().unwrap();
                i += 1;
            }
            "--prespin-ms" => {
                prespin_ms = args[i + 1].parse().unwrap();
                i += 1;
            }
            "--max-busy" => {
                max_busy = args[i + 1].parse().unwrap();
                i += 1;
            }
            "--settle" => {
                settle = args[i + 1].parse().unwrap();
                i += 1;
            }
            "--settle-at" => {
                settle_at = parse_settle_at(&args[i + 1])
                    .unwrap_or_else(|e| configuration_error(command, e));
                i += 1;
            }
            "--cap" => {
                for c in args[i + 1].split(',') {
                    let (arm, n) = c.split_once('=').expect("--cap ARM=ROUNDS,..");
                    capped.insert(arm.to_string(), n.parse().unwrap());
                }
                i += 1;
            }
            f => files.push(f.to_string()),
        }
        i += 1;
    }
    let arms = requested_arms(arm_spec).unwrap_or_else(|e| configuration_error(command, e));
    for label in capped.keys() {
        if !arms.iter().any(|arm| arm.label == label) {
            configuration_error(command, format!("--cap names unrequested arm {label:?}"));
        }
    }
    if threads.contains(&0) {
        configuration_error(command, "--threads must be positive".into());
    }
    if !(settle.is_finite() && settle >= 0.0) {
        configuration_error(
            command,
            format!("--settle must be 0 or more seconds, not {settle}"),
        );
    }
    if let Some(e) = unpinned_refusal(unpinned, spread, pinned_to, hold.is_some()) {
        configuration_error(command, e.into());
    }
    if !whole_cores.is_empty() && unpinned {
        configuration_error(
            command,
            "--cores beside --unpinned: a run has one placement".into(),
        );
    }
    {
        let have = cores().len();
        for (t, n) in &whole_cores {
            if *n > have {
                configuration_error(
                    command,
                    format!("--cores {t}={n}: the affinity has {have} cores"),
                );
            }
        }
    }
    if validate_only {
        println!(
            "ab validate: {} arm(s) for {threads:?}: {arm_spec}",
            arms.len()
        );
        return;
    }
    // (--unpinned: every run on every online CPU, named explicitly)
    let all = unpinned.then(|| {
        unpinned_list(&online_cores()).unwrap_or_else(|| {
            eprintln!("ab run: --unpinned: no online CPU");
            std::process::exit(2)
        })
    });
    let me = std::env::current_exe().unwrap();
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out_path)
        .unwrap();
    let fewest = threads.iter().copied().min().unwrap_or(1);
    // (--spread: a run of t threads, where there are t cores, on each core's first CPU)
    let cores = cores();
    let online = hold.map(|_| online_cores()).unwrap_or_default();
    let spread_cpus = |t: usize| match whole_cores.get(&t) {
        Some(&n) => cores_list(&cores, n),
        None => spread.then(|| spread_list(&cores, t)).flatten(),
    };
    // (--settle 0: the others measured over this invocation's own latest runs)
    let mut window = BusyWindow::default();
    for round in rounds_of(round_start, rounds) {
        for file in &files {
            for &t in &threads {
                for arm in arm_order(round, arms.len()).into_iter().map(|i| &arms[i]) {
                    // A single-threaded arm runs at the fewest threads, a capped arm
                    // in its first rounds only.
                    let RunArm {
                        label,
                        name,
                        executable,
                        parallel,
                    } = *arm;
                    if (!parallel && t != fewest) || capped.get(label).is_some_and(|&n| round >= n)
                    {
                        continue;
                    }
                    let waited = Instant::now();
                    let cpus = if let Some(list) = &all {
                        Some(list.clone())
                    } else if t == 1 {
                        Some(pin.clone())
                    } else {
                        spread_cpus(t)
                    };
                    let mask: Vec<usize> = match &cpus {
                        Some(list) => cpu_list(list),
                        None => cores.iter().flatten().copied().collect(),
                    };
                    // (--hold-cpu: the spinner, this process's own thread, held from before
                    // the gate until the child is reaped; never passed to the child, so an
                    // ARM@EXE build without the option runs as before)
                    let held = match hold.filter(|_| t <= hold_max) {
                        Some(h) => match Held::for_decoder(h, &online, &mask) {
                            Ok(x) => Some(x),
                            Err(e) => {
                                eprintln!("ab run: --hold-cpu: {e}");
                                std::process::exit(2);
                            }
                        },
                        None => None,
                    };
                    // (and no CPU more than half busy: a 1-thread run is pinned to one, and
                    // a pinned job of someone else's would share it. The held spinner's own
                    // CPU is taken off, its raw readings kept)
                    // (--settle 0, or 0 at this count by --settle-at: no sample while the
                    // window of this invocation's latest runs, and the runnable count, show
                    // the others quiet; else the 2 s sample, never a shorter gap)
                    let st = settle_at.get(&t).copied().unwrap_or(settle);
                    let procs = procs_running();
                    let judged = (st == 0.0).then(|| window.judge(max_busy, procs));
                    let (busy, one, raw, sampled_s, gate_why) = match judged {
                        Some(Ok((busy, one))) => (busy, one, None, 0.0, None),
                        judged => {
                            let len = if st == 0.0 { GATE_SAMPLE_S } else { st };
                            let why = judged.and_then(Result::err);
                            if let Some(w) = &why {
                                eprintln!("  gate: {w}; sampling {len} s");
                            }
                            window.clear();
                            let (mut busy, mut one, mut raw) = others_busy(len, held.as_ref());
                            while busy > max_busy || one > 0.5 {
                                eprintln!("  waiting: others keep {busy:.2} cores busy, one CPU {one:.2} (load {:.2})", load1());
                                std::thread::sleep(Duration::from_secs(20));
                                (busy, one, raw) = others_busy(len, held.as_ref());
                            }
                            (
                                busy,
                                one,
                                raw,
                                len,
                                Some(why.unwrap_or_else(|| {
                                    if st == 0.0 {
                                        "first run".into()
                                    } else {
                                        "settle".into()
                                    }
                                })),
                            )
                        }
                    };
                    let gate_json = format!(
                        "\"gate\":{{\"kind\":\"{}\",\"settle_s\":{st},\"span_s\":{:.3},\"runs\":{},\"procs_running\":{},\"why\":{}}},",
                        if gate_why.is_some() { "sample" } else { "window" },
                        if gate_why.is_some() { sampled_s } else { window.span() },
                        if gate_why.is_some() { 0 } else { window.len() },
                        procs.map_or("null".into(), |p| p.to_string()),
                        gate_why.map_or("null".into(), |w| format!("\"{w}\""))
                    );
                    let exe = executable.map_or(me.as_os_str(), std::ffi::OsStr::new);
                    let mut cmd = match &cpus {
                        Some(list) => {
                            let mut c = Command::new("taskset");
                            c.args(["-c", list]).arg(exe);
                            c
                        }
                        None => Command::new(exe),
                    };
                    cmd.args(["child", name, &t.to_string(), file]);
                    // (--machine-state: the child counts its cycles, and the clock and the
                    // package temperature are read before and after, outside the run's
                    // other readings; without it the variable is cleared, so an inherited
                    // one never turns the counters on. --sysfs-state: the parent's readings
                    // alone, the child exactly as without either flag)
                    let sysfs = (machine_state || sysfs_state).then(machine::Sysfs::live);
                    if machine_state {
                        cmd.env(machine::ENV, "1");
                    } else {
                        cmd.env_remove(machine::ENV);
                    }
                    let state_pre = sysfs.as_ref().map(|s| s.state(&mask).json());
                    let waited_s = waited.elapsed().as_secs_f64() - sampled_s;
                    // (--prespin-ms: every CPU this process may use spun until a shared
                    // deadline, the held spinner's CPU left out, then the child spawned at
                    // once; never passed to the child, so an ARM@EXE build runs as before)
                    let prespun = (prespin_ms > 0).then(|| {
                        let held_cpu = held.as_ref().map(|h| h.cpu);
                        let all: Vec<usize> = cores
                            .iter()
                            .flatten()
                            .copied()
                            .filter(|&c| Some(c) != held_cpu)
                            .collect();
                        let (spun, failed, wall) = prespin(&all, prespin_ms);
                        format!(
                            "\"prespin\":{{\"ms\":{prespin_ms},\"cpus\":{spun},\"pin_failed\":{failed},\"wall_s\":{wall:.4}}},"
                        )
                    });
                    let t_spawn = machine::unix_ns();
                    let load = load1();
                    let spun0 = held.as_ref().map(Held::ticks);
                    let mask_cpus = per_cpu();
                    let (b0, s0, tot0) = stat();
                    let (th0, psi0) = (throttled(), psi_cpu());
                    let w0 = Instant::now();
                    // (every arm's child is watched alike from here, whatever build it is:
                    // the names of the threads it runs, read from /proc, for the plan. A
                    // child's own figures, wall, CPU and RSS among them, are its own)
                    let child = cmd
                        .stdout(std::process::Stdio::piped())
                        .stderr(std::process::Stdio::inherit())
                        .spawn()
                        .unwrap();
                    let census = Census::watch(child.id());
                    let o = child.wait_with_output().unwrap();
                    let observed = census.finish();
                    // (how it ended, the signal's number included: `termination`, bench 3.5.0)
                    let term = Term::of(o.status);
                    let span = w0.elapsed().as_secs_f64();
                    let t_exit = machine::unix_ns();
                    let (b1, s1, tot1) = stat();
                    let (th1, psi1) = (throttled(), psi_cpu());
                    // (the spinner's CPU over the run, taken off the others' busy cores)
                    let spun = spun0
                        .zip(held.as_ref().map(Held::ticks))
                        .map_or(0.0, |(a, b)| b.saturating_sub(a) as f64 / HZ);
                    let state = match (&sysfs, state_pre) {
                        (Some(s), Some(pre)) => format!(
                            "\"machine_pre\":{pre},\"t_spawn_unix_ns\":{},\"t_exit_unix_ns\":{},\"machine_post\":{},",
                            opt_ns(&t_spawn),
                            opt_ns(&t_exit),
                            s.state(&mask).json()
                        ),
                        _ => String::new(),
                    };
                    let throttle = th0.zip(th1).map(|(a, b)| (b.0 - a.0, b.1 - a.1));
                    let psi_ms = psi0.zip(psi1).map(|(a, b)| (b - a) as f64 / 1000.0);
                    let line = String::from_utf8_lossy(&o.stdout);
                    let line = line.trim();
                    // (the record's tail: the termination, then the child's own fields)
                    let fields = format!(
                        "{},{}",
                        term.json(),
                        line.strip_prefix('{').unwrap_or("\"broken\":1}")
                    );
                    let cpu = json_f(line, "cpu");
                    let others_raw = ((b1 - b0) as f64 / HZ - cpu).max(0.0) / span;
                    let others = ((b1 - b0) as f64 / HZ - cpu - spun).max(0.0) / span;
                    window.push(BusyObs::of(
                        span,
                        ((b1 - b0) as f64 / HZ - cpu - spun).max(0.0),
                        &mask_cpus,
                        &per_cpu(),
                        &mask,
                        cpu,
                        held.as_ref().map(|h| (h.cpu, spun)),
                    ));
                    let held_json = held.map_or(String::new(), |h| {
                        let facts = h.facts();
                        let (raw_busy, raw_one) = raw.unwrap_or((busy, one));
                        format!(
                            "\"held_spinner\":{{{facts},\"owner\":\"run\",\"cpu_s\":{:.4},\"pre_busy_raw\":{raw_busy:.2},\"pre_one_raw\":{raw_one:.2},\"others_busy_raw\":{others_raw:.2}}},",
                            h.stop()
                        )
                    });
                    let steal = 100.0 * (s1 - s0) as f64 / (tot1 - tot0).max(1) as f64;
                    let base = std::path::Path::new(file)
                        .file_stem()
                        .unwrap()
                        .to_string_lossy()
                        .to_string();
                    let rec = format!(
                        "{{\"round\":{round},\"corpus\":\"{base}\",\"threads\":{t},\"arm\":\"{label}\",\"parallel\":{},\"cpus\":\"{}\",\"load1\":{load:.2},\"others_busy\":{others:.2},\"pre_busy\":{busy:.2},\"steal_pct\":{steal:.1},\"throttled_n\":{},\"throttled_ms\":{},\"psi_cpu_ms\":{},\"waited_s\":{:.0},{gate_json}\"observed_threads\":\"{observed}\",{held_json}{}{state}{}",
                        parallel,
                        cpus.as_deref().unwrap_or("all"),
                        opt(throttle.map(|x| x.0 as f64)),
                        opt(throttle.map(|x| x.1 as f64 / 1000.0)),
                        opt(psi_ms),
                        waited_s,
                        prespun.unwrap_or_default(),
                        fields
                    );
                    eprintln!(
                        "r{round} {base:<12} t={t} {label:<16} wall {:>7.3} cpu {:>7.3} rss {:>5.0}MB others {others:.2} steal {steal:.1}% {}",
                        json_f(line, "wall"),
                        cpu,
                        json_f(line, "rss_kb") / 1024.0,
                        json_str(line, "err").unwrap_or_default()
                    );
                    writeln!(out, "{rec}").unwrap();
                    out.flush().unwrap();
                }
            }
        }
    }
}

/// How a run's child ended (bench 3.5.0): success, a nonzero exit code, or the signal that
/// killed it. Recorded in every run's record (`termination`), so output written before a
/// failure is never taken for a run that succeeded
#[derive(Debug, Clone, Copy, PartialEq)]
enum Term {
    Success,
    Code(i32),
    Signal(i32),
    /// neither a code nor a signal (not on Unix): never success
    Unknown,
}

impl Term {
    fn of(status: std::process::ExitStatus) -> Term {
        use std::os::unix::process::ExitStatusExt;
        match (status.code(), status.signal()) {
            (Some(0), _) => Term::Success,
            (Some(c), _) => Term::Code(c),
            (None, Some(s)) => Term::Signal(s),
            (None, None) => Term::Unknown,
        }
    }
    /// The record's field: `"termination":"success"`, `"exit N"`, `"signal N"` or `"unknown"`
    fn json(self) -> String {
        let t = match self {
            Term::Success => "success".to_string(),
            Term::Code(c) => format!("exit {c}"),
            Term::Signal(s) => format!("signal {s}"),
            Term::Unknown => "unknown".to_string(),
        };
        format!("\"termination\":\"{t}\"")
    }
}

/// The global ids of a run's rounds: `rounds` of them from `start` (`--round-start`), so
/// consecutive runs whose starts follow on each other's ends make exactly one long run's
/// rounds, and every round-dependent choice (`arm_order`, `--cap`) reads the global id
fn rounds_of(start: usize, rounds: usize) -> std::ops::Range<usize> {
    start..start + rounds
}

/// The arms' order in round `round` (indices into the arms): rotated a step each round,
/// and reversed in every other cycle of `n` rounds, so that over 2n rounds each arm runs
/// in each position equally often. (Before bench 3.0.0 the order was reversed in every
/// other round, which with 2 arms undid the rotation: head ran first in every round of
/// every pull request's bench.)
fn arm_order(round: usize, n: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    if n == 0 {
        return order;
    }
    order.rotate_left(round % n);
    if (round / n) % 2 == 1 {
        order.reverse();
    }
    order
}

/// The two-sided 95% t quantile for `df` degrees of freedom
fn t95(df: usize) -> f64 {
    const T: [f64; 30] = [
        12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.160,
        2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086, 2.080, 2.074, 2.069, 2.064, 2.060, 2.056,
        2.052, 2.048, 2.045, 2.042,
    ];
    if df == 0 {
        f64::NAN
    } else {
        T.get(df - 1).copied().unwrap_or(1.96)
    }
}

/// The geometric mean of paired ratios and its 95% interval
fn ratio_ci(r: &[f64]) -> (f64, f64, f64) {
    let l: Vec<f64> = r.iter().map(|x| x.ln()).collect();
    let n = l.len() as f64;
    let m = l.iter().sum::<f64>() / n;
    let sd = (l.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    let h = t95(l.len() - 1) * sd / n.sqrt();
    (m.exp(), (m - h).exp(), (m + h).exp())
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn summary(args: &[String]) {
    let text = std::fs::read_to_string(&args[0]).unwrap();
    let reference = args
        .iter()
        .position(|a| a == "--ref")
        .map(|i| args[i + 1].clone());
    // (corpus, threads) -> arm -> round -> line
    let mut by: BTreeMap<(String, u64), BTreeMap<String, BTreeMap<u64, String>>> = BTreeMap::new();
    let mut arm_order: Vec<String> = Vec::new();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let all_threads: std::collections::BTreeSet<u64> =
        lines.iter().map(|l| json_f(l, "threads") as u64).collect();
    for l in &lines {
        let arm = json_str(l, "arm").unwrap();
        if !arm_order.contains(&arm) {
            arm_order.push(arm.clone());
        }
        // (a single-threaded arm's run stands at every thread count)
        let t = json_f(l, "threads") as u64;
        let at: Vec<u64> = if json_str(l, "parallel").as_deref() == Some("false") {
            all_threads.iter().copied().collect()
        } else {
            vec![t]
        };
        for t in at {
            by.entry((json_str(l, "corpus").unwrap(), t))
                .or_default()
                .entry(arm.clone())
                .or_default()
                .insert(json_f(l, "round") as u64, l.to_string());
        }
    }
    let reference = reference.unwrap_or_else(|| arm_order[0].clone());
    for ((corpus, t), arms) in &by {
        let ref_runs = arms.get(&reference);
        let ref_hash = ref_runs
            .and_then(|r| r.values().next())
            .and_then(|l| json_str(l, "hash"));
        let out_mb = ref_runs
            .and_then(|r| r.values().next())
            .map_or(f64::NAN, |l| json_f(l, "out") / 1e6);
        println!("\n### {corpus}, {t} thread{} ({out_mb:.0} MB out; ratios: arm / {reference}, paired by round)\n", if *t == 1 { "" } else { "s" });
        println!("| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |");
        println!("|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|");
        for arm in arm_order.iter().filter(|a| arms.contains_key(*a)) {
            let runs = &arms[arm];
            let col = |k: &str| runs.values().map(|l| json_f(l, k)).collect::<Vec<f64>>();
            let (mut w, mut c, mut r, mut o) =
                (col("wall"), col("cpu"), col("rss_kb"), col("others_busy"));
            let best = |v: &[f64]| v.iter().cloned().fold(f64::MAX, f64::min);
            let errs: Vec<String> = runs
                .values()
                .filter_map(|l| json_str(l, "err"))
                .filter(|e| !e.is_empty())
                .collect();
            let same = runs.values().all(|l| json_str(l, "hash") == ref_hash) && errs.is_empty();
            let pair = |k: &str| {
                let rr: Vec<f64> = runs
                    .iter()
                    .filter_map(|(round, l)| {
                        ref_runs?.get(round).map(|rl| json_f(l, k) / json_f(rl, k))
                    })
                    .collect();
                if arm == &reference {
                    "1".to_string()
                } else if rr.len() >= 2 {
                    let (g, lo, hi) = ratio_ci(&rr);
                    format!("{g:.3} [{lo:.3}, {hi:.3}]")
                } else {
                    "-".into()
                }
            };
            // (a single-threaded arm's 1-thread runs, at another thread count)
            let serial = runs
                .values()
                .next()
                .is_some_and(|l| json_f(l, "threads") as u64 != *t);
            println!(
                "| {arm}{} | {} | {:.3} | {:.3} | {:.3} | {:.3} | {:.0} MB | {} | {} | {:.2} | {} |",
                if serial { " (single-threaded: its 1-thread runs)" } else { "" },
                runs.len(),
                best(&w),
                median(&mut w),
                best(&c),
                median(&mut c),
                median(&mut r) / 1024.0,
                pair("wall"),
                pair("cpu"),
                median(&mut o),
                if same {
                    "yes".to_string()
                } else {
                    format!("NO {errs:?}")
                }
            );
        }
    }
}

fn gen(args: &[String]) {
    let dir = std::path::Path::new(&args[0]);
    let scale: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(8);
    std::fs::create_dir_all(dir).unwrap();
    let (corpora, source) = common::bench_corpora(scale);
    if let Err(why) = &source {
        eprintln!("ab gen: warning: the pinned bench text is unreadable, so text is this checkout's tree: {why}");
    }
    for (name, data) in corpora {
        if name == "text" {
            let mut s = Sha256::new();
            s.update(&data);
            let source = source.as_ref().unwrap_or_else(|e| e);
            eprintln!(
                "text source: {source}, {} bytes, sha256 {}",
                data.len(),
                s.hex()
            );
        }
        let z = common::compress(&data, 9);
        let p = dir.join(format!("{}.bz2", name.replace(' ', "")));
        // (a new file: never written through a hard link to someone else's)
        let _ = std::fs::remove_file(&p);
        std::fs::write(&p, &z).unwrap();
        eprintln!("{}: {} -> {} bytes", p.display(), data.len(), z.len());
    }
}

fn main() {
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| a != "--bench")
        .collect();
    match args.first().map(String::as_str) {
        Some("child") => {
            let hold = match args.get(4).map(String::as_str) {
                Some("--hold-cpu") => Some(Hold::parse(args.get(5).map_or("", String::as_str))),
                Some(a) => panic!("ab child: unknown argument {a}"),
                None => None,
            };
            let arm = args[1].parse().unwrap_or_else(|e| configuration_error("child", e));
            if let (_, Some(from)) = route_of(&args[1]) {
                ROUTE.set(from).unwrap();
            }
            child(arm, args[2].parse().unwrap(), &args[3], hold)
        }
        Some("run") => run(&args[1..], false),
        Some("validate") => validate(&args[1..]),
        Some("summary") => summary(&args[1..]),
        Some("gen") => gen(&args[1..]),
        // `ab cores-list N`: every CPU of the affinity's first N cores, as `--cores` takes
        // them (a recipe's ARM@child.sh restricts its child with it); exit 2 if fewer
        Some("cores-list") => {
            let n: usize = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(0);
            match cores_list(&cores(), n) {
                Some(list) => println!("{list}"),
                None => {
                    eprintln!("ab cores-list: the affinity has {} cores, not {n}", cores().len());
                    std::process::exit(2)
                }
            }
        }
        Some("env") => match args.get(1).map(String::as_str) {
            None => println!("{}", env_line()),
            Some("--facts") if args.len() == 2 => println!("{}", facts::live()),
            Some(a) => panic!("ab env: unknown argument {a} (ab env [--facts])"),
        },
        Some("settle") => {
            let cpus: Vec<usize> = cores().into_iter().flatten().collect();
            machine::settle(&args[1..], &cpus)
        }
        Some("sample") => {
            let cpus: Vec<usize> = cores().into_iter().flatten().collect();
            machine::sample(&args[1..], &cpus)
        }
        Some("telemetry-check") => std::process::exit(machine::check()),
        _ => eprintln!("usage: ab gen DIR [SCALE] | ab validate --arms ARM[,ARM...] | ab validate run OUT.jsonl [RUN OPTIONS] | ab run OUT.jsonl [--arms a,b] [--threads 1,4] [--rounds N] [--round-start N] [--settle S] [--machine-state | --sysfs-state] [--hold-cpu N|auto [--hold-max-threads T]] [--prespin-ms MS] FILE.. | ab summary OUT.jsonl [--ref ARM] | ab child ARM T FILE [--hold-cpu N|auto] | ab env | ab settle [--seconds N] [--interval S] | ab sample [--count N] [--interval S] | ab telemetry-check"),
    }
}

/// The machine's state beside a run (bench 3.3.0): recorded, never judged. Opt-in: `ab run
/// --machine-state` reads it, and sets AB_MACHINE_STATE=1 on each child so the child counts
/// its cycles; without the flag the parent clears that variable on its children, and
/// neither the record nor any timed path changes.
///
/// - **The child's counters** (`Perf`): `perf_event_open` on this process (pid 0, any CPU),
///   inherited by every thread and process it starts after the open, each counter opened
///   disabled before the timed region, enabled just before its clock starts, disabled just
///   after it stops, and read after that: hardware cycles and instructions, and the software
///   task clock (the counted threads' CPU time over the same region). Cycles count user and
///   kernel mode where `perf_event_paranoid` allows it (at most 1, or root), else user mode
///   only (`perf_scope` says which). The sampler thread of a parallel run is started before
///   the counters open, so it is never counted. A program's arm is not counted (its process
///   is spawned inside the region, beside the sampler, and its start-up can't be separated).
///   The effective clock is cycles over the task clock (GHz), null where a counter was
///   multiplexed (counted less than the whole region).
/// - **The clock and the package temperature** (`Sysfs`), read by the parent before the run
///   starts and after it ends, outside every reading of the run: the mean `scaling_cur_freq`
///   over the run's CPUs, each cpufreq policy's governor and energy-performance preference
///   (over the policies holding the run's CPUs), the turbo state, and the package
///   temperature.
///
/// Added in bench 3.4.0, so each observation says when, over what and in which units:
/// - beside each sysfs reading, its time (`t_unix_ns`, CLOCK_REALTIME, at the reading's
///   start, and `read_s`, how long it took), each CPU's own `scaling_cur_freq` in kHz by CPU
///   id (`cpu_khz`, a policy's requested or reported frequency, which the kernel documents
///   may not be the hardware's), each policy's id, CPUs, driver, governor and EPP
///   (`policies`), and the ACPI platform profile; the run's `t_spawn_unix_ns` and
///   `t_exit_unix_ns`, so each reading's distance from the run is explicit;
/// - in the child: reference cycles (`ref_cycles`, a constant-rate count, so cycles over
///   them is the counted threads' clock against that reference), each counter's raw time
///   enabled and running (`perf_times_ns`, never scaled), its coverage (`perf_coverage`), the
///   CPUs the child may run on (`cpus_allowed`), the context switches across the region
///   (`ctxsw_voluntary`, `ctxsw_involuntary`: the whole process's, the sampler's included)
///   and the CPUs the sampler saw its threads on (`cpus_seen`: a sample, not an account);
/// - `eff_ghz` is null where cycles were counted in user mode only, since the task clock's
///   scope then isn't shown to match; and null where cycles or the task clock was
///   multiplexed. Only those two decide it: instructions' and reference cycles' validity is
///   their own (`perf_multiplexed`). Cycles over `eff_ghz` gives back the task clock: it is
///   no independent frequency correction;
/// - `cycles_per_ref` (bench 3.9.0): cycles over reference cycles, null unless both are whole
///   (never multiplexed). Times the reference clock's frequency, it is the counted threads'
///   clock while they ran, independent of the task clock: the per-decode clock that the
///   "record and decompose" standard (journal §81) reads;
/// - every failed enable or disable is recorded (`perf_ctl_errors`, with its errno), and
///   that counter's value is null with the failure as its reason;
/// - the counters are enabled, and disabled, one after another (`perf_skew_ns`: how long each
///   sequence took, and the order), so their boundaries differ by up to that much;
/// - `ab sample`: a fixed number of readings at a fixed interval, judging nothing;
/// - `ab telemetry-check`: the recorder's failure paths and coverage, untimed.
///
/// Every field is null with a `_why` beside it where it can't be read: never a guess.
mod machine {
    use std::path::{Path, PathBuf};

    /// Set on a child by `ab run --machine-state`: the child counts its cycles
    pub const ENV: &str = "AB_MACHINE_STATE";

    /// Whether this child was asked to count its cycles
    pub fn requested() -> bool {
        std::env::var(ENV).is_ok_and(|v| !v.is_empty() && v != "0")
    }

    /// A JSON string literal
    pub fn js(s: &str) -> String {
        let mut o = String::with_capacity(s.len() + 2);
        o.push('"');
        for c in s.chars() {
            match c {
                '"' => o.push_str("\\\""),
                '\\' => o.push_str("\\\\"),
                c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                c => o.push(c),
            }
        }
        o.push('"');
        o
    }

    /// `"key":value` and, where there's no value, `"key_why":reason` beside a null
    fn field<T>(key: &str, v: &Result<T, String>, show: impl Fn(&T) -> String) -> String {
        match v {
            Ok(x) => format!("\"{key}\":{}", show(x)),
            Err(why) => format!("\"{key}\":null,\"{key}_why\":{}", js(why)),
        }
    }

    // ---------------------------------------------------------------------------------
    // sysfs

    /// The sysfs (and procfs) tree the state is read from: `/` live, a fake tree in tests
    pub struct Sysfs {
        root: PathBuf,
    }

    /// The machine's state at one moment, each reading or why there's none
    pub struct State {
        /// when the reading began (ns since the Unix epoch, CLOCK_REALTIME), and how long
        /// it took (s): a reading is of its moment, not of the run beside it
        pub t_unix_ns: Result<u128, String>,
        pub read_s: f64,
        /// each CPU's own scaling_cur_freq (kHz, as sysfs gives it), by CPU id: the policy's
        /// last requested or reported frequency, which the kernel documents may not be the
        /// hardware's actual frequency
        pub cpu_khz: Vec<(usize, Result<u64, String>)>,
        /// each cpufreq policy holding any of the CPUs, by id, with its own settings
        pub policies: Vec<Policy>,
        /// the ACPI platform profile, where the firmware has one
        pub platform_profile: Result<String, String>,
        /// the mean scaling_cur_freq (MHz) and how many of the CPUs it is over (bench 3.3.0;
        /// a mean over the allowed CPUs at one moment, not a workload's frequency)
        pub freq_mhz: Result<(f64, usize), String>,
        pub governor: Result<String, String>,
        pub epp: Result<String, String>,
        /// turbo allowed, and the file that says so
        pub turbo: Result<(bool, String), String>,
        /// °C, and where it was read
        pub pkg_temp_c: Result<(f64, String), String>,
    }

    /// One cpufreq policy's identity and settings, each read raw or why not
    pub struct Policy {
        /// its directory's name (`policy0`)
        pub id: String,
        /// affected_cpus (else related_cpus), as sysfs lists them
        pub cpus: Result<String, String>,
        pub driver: Result<String, String>,
        pub governor: Result<String, String>,
        pub epp: Result<String, String>,
    }

    impl Policy {
        fn json(&self) -> String {
            let f = [
                format!("\"policy\":{}", js(&self.id)),
                field("cpus", &self.cpus, |x| js(x)),
                field("driver", &self.driver, |x| js(x)),
                field("governor", &self.governor, |x| js(x)),
                field("epp", &self.epp, |x| js(x)),
            ];
            format!("{{{}}}", f.join(","))
        }
    }

    /// The time now, ns since the Unix epoch, or why not
    pub fn unix_ns() -> Result<u128, String> {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .map_err(|e| format!("the clock reads before the epoch: {e}"))
    }

    impl State {
        pub fn json(&self) -> String {
            let khz: Vec<String> = self
                .cpu_khz
                .iter()
                .map(|(c, v)| {
                    format!(
                        "\"{c}\":{}",
                        v.as_ref().map_or("null".into(), |x| x.to_string())
                    )
                })
                .collect();
            let khz_why: Vec<String> = self
                .cpu_khz
                .iter()
                .filter_map(|(c, v)| v.as_ref().err().map(|w| format!("\"{c}\":{}", js(w))))
                .collect();
            let policies: Vec<String> = self.policies.iter().map(Policy::json).collect();
            let mut raw = vec![
                field("t_unix_ns", &self.t_unix_ns, |x| x.to_string()),
                format!("\"read_s\":{:.6}", self.read_s),
                format!("\"cpu_khz\":{{{}}}", khz.join(",")),
            ];
            if !khz_why.is_empty() {
                raw.push(format!("\"cpu_khz_why\":{{{}}}", khz_why.join(",")));
            }
            raw.push(format!("\"policies\":[{}]", policies.join(",")));
            raw.push(field("platform_profile", &self.platform_profile, |x| js(x)));
            let mut f = vec![
                field("freq_mhz", &self.freq_mhz, |x| format!("{:.1}", x.0)),
                field("governor", &self.governor, |x| js(x)),
                field("epp", &self.epp, |x| js(x)),
                field("turbo", &self.turbo, |x| x.0.to_string()),
                field("pkg_temp_c", &self.pkg_temp_c, |x| format!("{:.1}", x.0)),
            ];
            if let Ok((_, n)) = &self.freq_mhz {
                f.insert(1, format!("\"freq_cpus\":{n}"));
            }
            if let Ok((_, src)) = &self.turbo {
                f.push(format!("\"turbo_src\":{}", js(src)));
            }
            if let Ok((_, src)) = &self.pkg_temp_c {
                f.push(format!("\"temp_src\":{}", js(src)));
            }
            f.extend(raw);
            format!("{{{}}}", f.join(","))
        }
    }

    impl Sysfs {
        pub fn live() -> Self {
            Sysfs::at("/")
        }
        pub fn at(root: impl AsRef<Path>) -> Self {
            Sysfs {
                root: root.as_ref().to_path_buf(),
            }
        }
        fn path(&self, rel: &str) -> PathBuf {
            self.root.join(rel.trim_start_matches('/'))
        }
        fn read(&self, rel: &str) -> Option<String> {
            std::fs::read_to_string(self.path(rel))
                .ok()
                .map(|s| s.trim().to_string())
        }
        /// The entries of a directory whose names start with `prefix`, in numeric order of
        /// what follows it (policy2 before policy10)
        fn numbered(&self, dir: &str, prefix: &str) -> Vec<String> {
            let mut v: Vec<(u64, String)> = std::fs::read_dir(self.path(dir))
                .map(|d| {
                    d.filter_map(|e| {
                        let n = e.ok()?.file_name().to_string_lossy().to_string();
                        Some((n.strip_prefix(prefix)?.parse().ok()?, n))
                    })
                    .collect()
                })
                .unwrap_or_default();
            v.sort();
            v.into_iter().map(|x| x.1).collect()
        }

        /// The mean scaling_cur_freq over `cpus`, in MHz, and how many it is over
        pub fn freq_mhz(&self, cpus: &[usize]) -> Result<(f64, usize), String> {
            let khz: Vec<f64> = cpus
                .iter()
                .filter_map(|c| {
                    self.read(&format!(
                        "sys/devices/system/cpu/cpu{c}/cpufreq/scaling_cur_freq"
                    ))?
                    .parse()
                    .ok()
                })
                .collect();
            if khz.is_empty() {
                return Err(format!(
                    "no cpufreq/scaling_cur_freq for any of the {} CPUs (no cpufreq driver: a VM or container)",
                    cpus.len()
                ));
            }
            Ok((
                khz.iter().sum::<f64>() / khz.len() as f64 / 1000.0,
                khz.len(),
            ))
        }

        /// The cpufreq policies holding any of `cpus` (every policy where None)
        pub fn policies(&self, cpus: Option<&[usize]>) -> Vec<String> {
            let dir = "sys/devices/system/cpu/cpufreq";
            self.numbered(dir, "policy")
                .into_iter()
                .filter(|p| {
                    let Some(cpus) = cpus else { return true };
                    let held = self
                        .read(&format!("{dir}/{p}/affected_cpus"))
                        .or_else(|| self.read(&format!("{dir}/{p}/related_cpus")))
                        .map(|s| {
                            s.split_whitespace()
                                .flat_map(super::cpu_list)
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    held.iter().any(|c| cpus.contains(c))
                })
                .collect()
        }

        /// A policy attribute over the policies holding `cpus`: its one value, or each
        /// distinct value with how many policies have it ("powersave (6), performance (2)")
        pub fn policy_attr(&self, cpus: Option<&[usize]>, attr: &str) -> Result<String, String> {
            let ps = self.policies(cpus);
            if ps.is_empty() {
                return Err("no cpufreq policies (sys/devices/system/cpu/cpufreq/policy*)".into());
            }
            let mut seen: Vec<(String, usize)> = Vec::new();
            for p in &ps {
                let v = self
                    .read(&format!("sys/devices/system/cpu/cpufreq/{p}/{attr}"))
                    .unwrap_or_else(|| "absent".into());
                match seen.iter_mut().find(|x| x.0 == v) {
                    Some(x) => x.1 += 1,
                    None => seen.push((v, 1)),
                }
            }
            if seen.len() == 1 && seen[0].0 == "absent" {
                return Err(format!("no {attr} in any of {} cpufreq policies", ps.len()));
            }
            Ok(if seen.len() == 1 {
                seen.remove(0).0
            } else {
                seen.iter()
                    .map(|(v, n)| format!("{v} ({n})"))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
        }

        /// Whether turbo (boost) is allowed: intel_pstate's no_turbo, else cpufreq's boost
        pub fn turbo(&self) -> Result<(bool, String), String> {
            if let Some(v) = self.read("sys/devices/system/cpu/intel_pstate/no_turbo") {
                return Ok((v == "0", format!("intel_pstate/no_turbo={v}")));
            }
            if let Some(v) = self.read("sys/devices/system/cpu/cpufreq/boost") {
                return Ok((v == "1", format!("cpufreq/boost={v}")));
            }
            Err("neither intel_pstate/no_turbo nor cpufreq/boost".into())
        }

        /// The package temperature (°C; the hottest package's, where there are several):
        /// a thermal zone of type x86_pkg_temp, else hwmon's coretemp "Package id N", else
        /// k10temp's Tctl (AMD's nearest)
        pub fn pkg_temp_c(&self) -> Result<(f64, String), String> {
            let milli = |s: Option<String>| s?.parse::<f64>().ok().map(|m| m / 1000.0);
            let mut best: Option<(f64, String)> = None;
            let keep = |best: &mut Option<(f64, String)>, t: f64, src: String| {
                if best.as_ref().map_or(true, |b| t > b.0) {
                    *best = Some((t, src));
                }
            };
            let tz = "sys/class/thermal";
            for z in self.numbered(tz, "thermal_zone") {
                if self.read(&format!("{tz}/{z}/type")).as_deref() == Some("x86_pkg_temp") {
                    if let Some(t) = milli(self.read(&format!("{tz}/{z}/temp"))) {
                        keep(&mut best, t, format!("{z} (x86_pkg_temp)"));
                    }
                }
            }
            if best.is_none() {
                let hw = "sys/class/hwmon";
                for h in self.numbered(hw, "hwmon") {
                    let name = self.read(&format!("{hw}/{h}/name")).unwrap_or_default();
                    let want = |label: &str| match name.as_str() {
                        "coretemp" => label.starts_with("Package id"),
                        "k10temp" => label == "Tctl",
                        _ => false,
                    };
                    for i in 1..=64 {
                        let Some(label) = self.read(&format!("{hw}/{h}/temp{i}_label")) else {
                            continue;
                        };
                        if want(&label) {
                            if let Some(t) = milli(self.read(&format!("{hw}/{h}/temp{i}_input"))) {
                                keep(&mut best, t, format!("{h} ({name} {label})"));
                            }
                        }
                    }
                }
            }
            best.ok_or_else(|| {
                "no x86_pkg_temp thermal zone and no coretemp or k10temp hwmon".into()
            })
        }

        /// Each CPU's own scaling_cur_freq (kHz), or why not
        pub fn cpu_khz(&self, cpus: &[usize]) -> Vec<(usize, Result<u64, String>)> {
            cpus.iter()
                .map(|&c| {
                    let rel = format!("sys/devices/system/cpu/cpu{c}/cpufreq/scaling_cur_freq");
                    let v = match self.read(&rel) {
                        Some(x) => x.parse().map_err(|_| format!("{rel} reads {x:?}")),
                        None => Err(format!("no {rel}")),
                    };
                    (c, v)
                })
                .collect()
        }

        /// Each policy holding any of `cpus`, its identity and settings read raw
        pub fn policy_list(&self, cpus: &[usize]) -> Vec<Policy> {
            let dir = "sys/devices/system/cpu/cpufreq";
            let get = |p: &str, attr: &str| -> Result<String, String> {
                self.read(&format!("{dir}/{p}/{attr}"))
                    .ok_or_else(|| format!("no {dir}/{p}/{attr}"))
            };
            self.policies(Some(cpus))
                .into_iter()
                .map(|p| Policy {
                    cpus: get(&p, "affected_cpus").or_else(|_| get(&p, "related_cpus")),
                    driver: get(&p, "scaling_driver"),
                    governor: get(&p, "scaling_governor"),
                    epp: get(&p, "energy_performance_preference"),
                    id: p,
                })
                .collect()
        }

        /// The state over the run's CPUs
        pub fn state(&self, cpus: &[usize]) -> State {
            let t0 = std::time::Instant::now();
            let t_unix_ns = unix_ns();
            let mut st = self.state_at(cpus, t_unix_ns);
            st.read_s = t0.elapsed().as_secs_f64();
            st
        }

        fn state_at(&self, cpus: &[usize], t_unix_ns: Result<u128, String>) -> State {
            State {
                t_unix_ns,
                read_s: 0.0,
                cpu_khz: self.cpu_khz(cpus),
                policies: self.policy_list(cpus),
                platform_profile: self
                    .read("sys/firmware/acpi/platform_profile")
                    .ok_or_else(|| "no sys/firmware/acpi/platform_profile".to_string()),
                freq_mhz: self.freq_mhz(cpus),
                governor: self.policy_attr(Some(cpus), "scaling_governor"),
                epp: self.policy_attr(Some(cpus), "energy_performance_preference"),
                turbo: self.turbo(),
                pkg_temp_c: self.pkg_temp_c(),
            }
        }

        /// `ab env`'s static fields, over every policy: the cpufreq driver, governor, EPP,
        /// turbo, and perf's availability (`perf`: what `Perf::open` would count here)
        pub fn env_json(&self, perf: &str) -> String {
            let driver = self
                .policies(None)
                .first()
                .and_then(|p| {
                    self.read(&format!(
                        "sys/devices/system/cpu/cpufreq/{p}/scaling_driver"
                    ))
                })
                .ok_or_else(|| "no cpufreq policy's scaling_driver".to_string());
            let paranoid = self
                .read("proc/sys/kernel/perf_event_paranoid")
                .and_then(|s| s.parse::<i64>().ok())
                .ok_or_else(|| "no /proc/sys/kernel/perf_event_paranoid".to_string());
            let f = [
                field("cpufreq_driver", &driver, |x| js(x)),
                field(
                    "governor",
                    &self.policy_attr(None, "scaling_governor"),
                    |x| js(x),
                ),
                field(
                    "epp",
                    &self.policy_attr(None, "energy_performance_preference"),
                    |x| js(x),
                ),
                field("turbo", &self.turbo(), |x| x.0.to_string()),
                field("perf_event_paranoid", &paranoid, |x| x.to_string()),
                perf.to_string(),
            ];
            format!("{{{}}}", f.join(","))
        }
    }

    /// `ab env`'s line with the machine's static fields added as `"machine":{...}`
    pub fn extend_env(line: &str) -> String {
        let fields = Sysfs::live().env_json(&Perf::probe());
        match line.trim_end().strip_suffix('}') {
            Some(head) => format!("{head},\"machine\":{fields}}}"),
            None => line.to_string(),
        }
    }

    // ---------------------------------------------------------------------------------
    // the settle check

    /// `ab settle`'s registered tolerance: the clock (the mean over the allowed CPUs) within
    /// SETTLE_FREQ_REL of its window's mean, and the package temperature within
    /// SETTLE_TEMP_C (max - min), over the last SETTLE_WINDOW samples
    pub const SETTLE_FREQ_REL: f64 = 0.03;
    pub const SETTLE_TEMP_C: f64 = 2.0;
    pub const SETTLE_WINDOW: usize = 5;

    /// Whether a window of readings is settled (None: nothing readable to judge by). A
    /// reading absent from the whole window is left out; one absent in part of it is not
    /// settled
    pub fn settled(freqs: &[Option<f64>], temps: &[Option<f64>]) -> Option<bool> {
        let steady = |v: &[Option<f64>], ok: &dyn Fn(f64, f64, f64) -> bool| -> Option<bool> {
            if v.len() < SETTLE_WINDOW || v.iter().all(Option::is_none) {
                return if v.iter().all(Option::is_none) {
                    None
                } else {
                    Some(false)
                };
            }
            let w = &v[v.len() - SETTLE_WINDOW..];
            if w.iter().any(Option::is_none) {
                return Some(false);
            }
            let w: Vec<f64> = w.iter().flatten().copied().collect();
            let (lo, hi) = w
                .iter()
                .fold((f64::MAX, f64::MIN), |a, &x| (a.0.min(x), a.1.max(x)));
            let mean = w.iter().sum::<f64>() / w.len() as f64;
            Some(ok(lo, hi, mean))
        };
        let f = steady(freqs, &|lo, hi, m| {
            (hi - m).abs().max((m - lo).abs()) <= SETTLE_FREQ_REL * m
        });
        let t = steady(temps, &|lo, hi, _| hi - lo <= SETTLE_TEMP_C);
        match (f, t) {
            (None, None) => None,
            (a, b) => Some(a.unwrap_or(true) && b.unwrap_or(true)),
        }
    }

    /// `ab settle [--seconds N] [--interval S]`: untimed; samples the clock and the package
    /// temperature every S seconds (default 1) until settled or N seconds pass (default
    /// 120), and prints one JSON line. It never fails a run: a caller decides what to do
    pub fn settle(args: &[String], cpus: &[usize]) {
        let mut seconds = 120.0;
        let mut interval = 1.0;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--seconds" => seconds = args[i + 1].parse().expect("--seconds N"),
                "--interval" => interval = args[i + 1].parse().expect("--interval S"),
                a => panic!("ab settle: unknown argument {a}"),
            }
            i += 2;
        }
        let s = Sysfs::live();
        let t0 = std::time::Instant::now();
        let (mut freqs, mut temps) = (Vec::new(), Vec::new());
        let mut last = s.state(cpus);
        let verdict = loop {
            freqs.push(last.freq_mhz.as_ref().ok().map(|x| x.0));
            temps.push(last.pkg_temp_c.as_ref().ok().map(|x| x.0));
            let v = settled(&freqs, &temps);
            if v != Some(false) || t0.elapsed().as_secs_f64() + interval > seconds {
                break v;
            }
            std::thread::sleep(std::time::Duration::from_secs_f64(interval));
            last = s.state(cpus);
        };
        let why = match verdict {
            None => {
                ",\"settled_why\":\"neither the clock nor the package temperature can be read\""
            }
            Some(false) => ",\"settled_why\":\"timed out\"",
            Some(true) => "",
        };
        println!(
            "{{\"settled\":{}{why},\"waited_s\":{:.1},\"samples\":{},\"state\":{},\"tolerance\":{{\"freq_rel\":{SETTLE_FREQ_REL},\"temp_c\":{SETTLE_TEMP_C},\"window\":{SETTLE_WINDOW},\"interval_s\":{interval}}},\"timeout_s\":{seconds}}}",
            verdict.map_or("null".into(), |v| v.to_string()),
            t0.elapsed().as_secs_f64(),
            freqs.len(),
            last.json(),
        );
    }

    /// `ab sample [--count N] [--interval S]`: untimed and read-only. Exactly N readings of
    /// the state over the allowed CPUs (default 10), S seconds apart (default 1), one JSON
    /// line each, whatever they read. Unlike `settle` it judges nothing: it never stops
    /// early, never waits for a condition, and never fails, so its length is fixed before
    /// it starts (bench 3.4.0)
    pub fn sample(args: &[String], cpus: &[usize]) {
        let mut count: usize = 10;
        let mut interval = 1.0;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--count" => count = args[i + 1].parse().expect("--count N"),
                "--interval" => interval = args[i + 1].parse().expect("--interval S"),
                a => panic!("ab sample: unknown argument {a}"),
            }
            i += 2;
        }
        let s = Sysfs::live();
        let list = cpus
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        for k in 0..count {
            if k > 0 {
                std::thread::sleep(std::time::Duration::from_secs_f64(interval));
            }
            println!(
                "{{\"sample\":{k},\"count\":{count},\"interval_s\":{interval},\"cpus\":\"{list}\",\"state\":{}}}",
                s.state(cpus).json()
            );
        }
    }

    /// The child's timed region beside its counters (`--machine-state` only): the CPUs it
    /// may run on, its context switches across the region, and the CPUs the sampler saw
    /// its threads on (bench 3.4.0)
    pub struct Region {
        allowed: Result<String, String>,
        ctx0: (i64, i64),
        ctx: Option<(i64, i64)>,
        cpus: Option<super::SeenCpus>,
    }

    impl Region {
        /// Just before the counters are enabled
        pub fn start(cpus: Option<super::SeenCpus>) -> Region {
            let allowed = std::fs::read_to_string("/proc/self/status")
                .map_err(|e| format!("/proc/self/status: {e}"))
                .and_then(|s| {
                    s.lines()
                        .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))
                        .map(|v| v.trim().to_string())
                        .ok_or_else(|| "no Cpus_allowed_list in /proc/self/status".into())
                });
            Region {
                allowed,
                ctx0: super::ctx_switches(),
                ctx: None,
                cpus,
            }
        }
        /// Just after they are disabled
        pub fn stop(&mut self) {
            let c = super::ctx_switches();
            self.ctx = Some((c.0 - self.ctx0.0, c.1 - self.ctx0.1));
        }
        /// The record's fields: a leading comma, then the allowed CPUs, the context
        /// switches (voluntary, involuntary) and the CPUs seen
        pub fn json(self) -> String {
            let ctx = self
                .ctx
                .ok_or_else(|| "the region was not stopped".to_string());
            let seen = match &self.cpus {
                Some(c) => {
                    let c = c.lock().unwrap();
                    if c.is_empty() {
                        Err("the sampler saw no thread on any CPU".to_string())
                    } else {
                        Ok(c.iter().map(u32::to_string).collect::<Vec<_>>().join(","))
                    }
                }
                None => Err("no sampler (a 1-thread run, pinned to its allowed CPU)".into()),
            };
            let f = [
                field("cpus_allowed", &self.allowed, |x| js(x)),
                field("ctxsw_voluntary", &ctx, |x| x.0.to_string()),
                field("ctxsw_involuntary", &ctx, |x| x.1.to_string()),
                field("cpus_seen", &seen, |x| js(x)),
            ];
            format!(",{}", f.join(","))
        }
    }

    // ---------------------------------------------------------------------------------
    // the child's counters

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    const SYS_PERF_EVENT_OPEN: Option<i64> = Some(298);
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    const SYS_PERF_EVENT_OPEN: Option<i64> = Some(241);
    #[cfg(not(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )))]
    const SYS_PERF_EVENT_OPEN: Option<i64> = None;

    extern "C" {
        // (libc's own signatures: the descriptors are read and closed through std's File)
        fn syscall(num: std::ffi::c_long, ...) -> std::ffi::c_long;
        fn ioctl(fd: std::ffi::c_int, request: std::ffi::c_ulong, ...) -> std::ffi::c_int;
    }

    const TYPE_HARDWARE: u64 = 0;
    const TYPE_SOFTWARE: u64 = 1;
    const HW_CPU_CYCLES: u64 = 0;
    const HW_INSTRUCTIONS: u64 = 1;
    const HW_REF_CPU_CYCLES: u64 = 9;
    const SW_TASK_CLOCK: u64 = 1;
    const IOC_ENABLE: u64 = 0x2400;
    const IOC_DISABLE: u64 = 0x2401;

    /// A descriptor as a File, which closes it when dropped
    ///
    /// # Safety
    /// `fd` is open, owned by the caller, and never used or closed again after this
    unsafe fn owned(fd: i32) -> std::fs::File {
        use std::os::fd::FromRawFd;
        unsafe { std::fs::File::from_raw_fd(fd) }
    }

    /// One counter: an open descriptor, or why it couldn't be opened
    type Counter = Result<i32, String>;

    /// The child's counters, or why there are none
    pub struct Perf {
        cycles: Counter,
        instructions: Counter,
        /// reference cycles: counted at a constant rate whatever the core's clock (bench
        /// 3.4.0); cycles over them is the counted threads' clock over that reference
        ref_cycles: Counter,
        task_clock: Counter,
        /// "user+kernel" or "user"
        scope: &'static str,
        /// each failed enable or disable: (counter, request, errno), in order (bench 3.4.0;
        /// a counter whose control failed is invalid, whatever it reads)
        ctl: std::cell::RefCell<Vec<(&'static str, &'static str, i32)>>,
        /// how long the enables, and the disables, took from the first counter's to the
        /// last's (ns): the counters' boundaries are that far apart, at most
        skew_ns: std::cell::Cell<(Option<u64>, Option<u64>)>,
    }

    /// The counters, in the order they are enabled and disabled
    const ORDER: [&str; 4] = ["task_clock", "ref_cycles", "instructions", "cycles"];

    /// One counter's reading: its raw value, time enabled and time running (ns)
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Reading {
        pub value: u64,
        pub enabled: u64,
        pub running: u64,
    }

    /// Where a counter's reading failed (D066): it couldn't be opened here (UNAVAILABLE in
    /// the check), or it was opened and then its enable, disable or read failed (INCOMPLETE)
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Stage {
        Open,
        Control,
        Read,
    }

    /// A failed reading: its stage and its reason
    #[derive(Clone, Debug, PartialEq)]
    pub struct Fault {
        pub stage: Stage,
        pub why: String,
    }

    /// A counter's reading, or where and why it failed
    pub type Got = Result<Reading, Fault>;

    fn fault(stage: Stage, why: impl Into<String>) -> Fault {
        Fault {
            stage,
            why: why.into(),
        }
    }

    impl Reading {
        /// Whether it counted the whole of the time it was enabled (not multiplexed)
        pub fn whole(&self) -> bool {
            self.enabled > 0 && self.running == self.enabled
        }
    }

    /// Cycles over the task clock (GHz), or why there's no matched ratio. Only the two
    /// counters it divides decide it: instructions' validity is its own (`perf_multiplexed`,
    /// `perf_ctl_errors`), and any use of them with cycles needs it separately. Note that
    /// this ratio isn't an independent correction: cycles over it gives back the task clock
    /// The counted threads' clock against the reference clock (bench 3.9.0): cycles over
    /// reference cycles, both whole (never multiplexed) and counted in the same mode. Times the
    /// reference clock's frequency (the nominal, e.g. 3.7 GHz on the i9-10900K) it is the
    /// clock in GHz while they ran: the per-decode clock the "record and decompose" standard
    /// (journal §81) reads
    pub fn cycles_per_ref(
        cy: &Result<Reading, String>,
        rc: &Result<Reading, String>,
    ) -> Result<f64, String> {
        match (cy, rc) {
            (Err(e), _) => Err(format!("no cycles: {e}")),
            (_, Err(e)) => Err(format!("no reference cycles: {e}")),
            (Ok(c), Ok(r)) if !c.whole() || !r.whole() => Err(format!(
                "multiplexed: cycles counted {:.1}% and reference cycles {:.1}% of their enabled time",
                share(c),
                share(r)
            )),
            (Ok(c), Ok(r)) if r.value > 0 => Ok(c.value as f64 / r.value as f64),
            _ => Err("no reference cycles counted".into()),
        }
    }

    pub fn eff_ghz(
        cy: &Result<Reading, String>,
        tc: &Result<Reading, String>,
        user_only: bool,
    ) -> Result<f64, String> {
        match (cy, tc) {
            (Err(e), _) => Err(format!("no cycles: {e}")),
            (_, Err(e)) => Err(format!("no task clock: {e}")),
            // (the task clock's exclusion of kernel time isn't established, so a user-mode
            // cycle count over it is no matched ratio)
            _ if user_only => Err(
                "cycles counted in user mode only, and the task clock is not shown to be: no matched ratio"
                    .into(),
            ),
            (Ok(c), Ok(t)) if !c.whole() || !t.whole() => Err(format!(
                "multiplexed: cycles counted {:.1}% and the task clock {:.1}% of their enabled time",
                share(c),
                share(t)
            )),
            (Ok(c), Ok(t)) if t.value > 0 => Ok(c.value as f64 / t.value as f64),
            _ => Err("no task clock".into()),
        }
    }

    fn share(r: &Reading) -> f64 {
        if r.enabled == 0 {
            0.0
        } else {
            100.0 * r.running as f64 / r.enabled as f64
        }
    }

    /// What an errno from perf_event_open means here
    fn why(errno: i32, paranoid: &str) -> String {
        match errno {
            1 | 13 => format!("perf_event_open not permitted (perf_event_paranoid={paranoid})"),
            2 | 95 => {
                "no such event here (no hardware PMU: a VM or container without a virtual PMU)"
                    .into()
            }
            38 => "perf_event_open not implemented by this kernel".into(),
            e => format!("perf_event_open failed (errno {e})"),
        }
    }

    thread_local! {
        /// Every `perf_event_open` this thread has attempted through `open` (`facts`'s test
        /// reads it: the passive path must attempt none, the active one does)
        pub static PERF_OPENS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    fn open(kind: u64, config: u64, user_only: bool) -> Result<i32, i32> {
        PERF_OPENS.with(|n| n.set(n.get() + 1));
        let Some(nr) = SYS_PERF_EVENT_OPEN else {
            return Err(38);
        };
        // struct perf_event_attr, its first 64 bytes (PERF_ATTR_SIZE_VER0), the rest zero:
        // type and size, config, sample period and type (none), read_format (the total
        // times enabled and running, so a multiplexed count shows), then the flags:
        // disabled, inherit, exclude_kernel where user only, exclude_hv
        let mut attr = [0u64; 8];
        attr[0] = kind | (64 << 32);
        attr[1] = config;
        attr[4] = 1 | 2;
        attr[5] = 1 | 2 | if user_only { 1 << 5 } else { 0 } | 1 << 6;
        // SAFETY: the attribute is a valid perf_event_attr of the size it declares; pid 0,
        // any CPU, no group, close-on-exec (PERF_FLAG_FD_CLOEXEC)
        let fd = unsafe {
            syscall(
                nr as std::ffi::c_long,
                attr.as_ptr(),
                0i64,
                -1i64,
                -1i64,
                8u64,
            )
        };
        if fd < 0 {
            Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0))
        } else {
            Ok(fd as i32)
        }
    }

    impl Perf {
        /// The counters, opened disabled: user and kernel mode where allowed, else user only
        pub fn open() -> Perf {
            Perf::open_events(
                (TYPE_HARDWARE, HW_CPU_CYCLES),
                (TYPE_HARDWARE, HW_INSTRUCTIONS),
                (TYPE_HARDWARE, HW_REF_CPU_CYCLES),
            )
        }
        /// `open` with the events counted as cycles and instructions given (a test counts
        /// software events in their place, where there's no hardware PMU)
        fn open_events(cyc: (u64, u64), ins: (u64, u64), refc: (u64, u64)) -> Perf {
            Perf::open_mode(cyc, ins, refc, false)
        }
        /// `open_events`, in user mode only where `user_only` (the fallback, forced: `ab
        /// telemetry-check` exercises it on a machine that would count both modes)
        fn open_mode(cyc: (u64, u64), ins: (u64, u64), refc: (u64, u64), user_only: bool) -> Perf {
            let paranoid = std::fs::read_to_string("/proc/sys/kernel/perf_event_paranoid")
                .map_or("unreadable".into(), |s| s.trim().to_string());
            let first = if user_only {
                Err(13)
            } else {
                open(cyc.0, cyc.1, false)
            };
            let (cycles, scope) = match first {
                Ok(fd) => (Ok(fd), "user+kernel"),
                Err(1 | 13) => (
                    open(cyc.0, cyc.1, true).map_err(|e| why(e, &paranoid)),
                    "user",
                ),
                Err(e) => (Err(why(e, &paranoid)), "user+kernel"),
            };
            let user = scope == "user";
            let (instructions, ref_cycles, task_clock) = if cycles.is_ok() {
                (
                    open(ins.0, ins.1, user).map_err(|e| why(e, &paranoid)),
                    open(refc.0, refc.1, user).map_err(|e| why(e, &paranoid)),
                    open(TYPE_SOFTWARE, SW_TASK_CLOCK, user).map_err(|e| why(e, &paranoid)),
                )
            } else {
                let no = cycles.as_ref().err().cloned().unwrap_or_default();
                (
                    Err(format!("not opened: cycles {no}")),
                    Err(format!("not opened: cycles {no}")),
                    Err(format!("not opened: cycles {no}")),
                )
            };
            Perf {
                cycles,
                instructions,
                ref_cycles,
                task_clock,
                scope,
                ctl: Default::default(),
                skew_ns: Default::default(),
            }
        }
        /// A child that wasn't asked to count, or can't (a program's arm): every field null
        pub fn skipped(reason: &str) -> Perf {
            Perf {
                cycles: Err(reason.into()),
                instructions: Err(reason.into()),
                ref_cycles: Err(reason.into()),
                task_clock: Err(reason.into()),
                scope: "user+kernel",
                ctl: Default::default(),
                skew_ns: Default::default(),
            }
        }
        fn counter(&self, name: &str) -> &Counter {
            match name {
                "task_clock" => &self.task_clock,
                "ref_cycles" => &self.ref_cycles,
                "instructions" => &self.instructions,
                _ => &self.cycles,
            }
        }
        /// The request on every open counter, in ORDER; each failure kept, with its errno.
        /// Returns how long it took from the first ioctl's start to the last's end
        fn each(&self, req: u64) -> Option<u64> {
            let op = if req == IOC_ENABLE {
                "enable"
            } else {
                "disable"
            };
            let mut first = None;
            for name in ORDER {
                let Ok(fd) = self.counter(name) else { continue };
                first.get_or_insert_with(std::time::Instant::now);
                // SAFETY: an open perf event descriptor; the request takes no argument
                let r = unsafe { ioctl(*fd, req as std::ffi::c_ulong, 0u64) };
                if r != 0 {
                    let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                    self.ctl.borrow_mut().push((name, op, errno));
                }
            }
            first.map(|t| t.elapsed().as_nanos() as u64)
        }
        /// Just before the timed region's clock starts
        #[inline]
        pub fn enable(&self) {
            let s = self.each(IOC_ENABLE);
            self.skew_ns.set((s, self.skew_ns.get().1));
        }
        /// Just after it stops
        #[inline]
        pub fn disable(&self) {
            let s = self.each(IOC_DISABLE);
            self.skew_ns.set((self.skew_ns.get().0, s));
        }
        /// The record's fields (after `disable`), the descriptors closed: a leading comma,
        /// then cycles, instructions, the task clock (s), the scope, the least share of
        /// the region a counter ran for, and the effective clock (GHz)
        pub fn finish(self) -> String {
            self.collect().1
        }
        /// `finish`, with each counter's reading beside the record's fields: cycles,
        /// instructions, reference cycles and the task clock, in that order
        #[allow(clippy::type_complexity)]
        pub fn collect(self) -> (Vec<(&'static str, Got)>, String) {
            let ctl = self.ctl.take();
            let failed = |name: &str| -> Option<String> {
                let v: Vec<String> = ctl
                    .iter()
                    .filter(|x| x.0 == name)
                    .map(|x| format!("{} failed (errno {})", x.1, x.2))
                    .collect();
                (!v.is_empty()).then(|| v.join(", "))
            };
            let get = |name: &str| -> Got {
                let fd = *self
                    .counter(name)
                    .as_ref()
                    .map_err(|e| fault(Stage::Open, e.clone()))?;
                // SAFETY: an open perf event descriptor this Perf owns, taken once: the File
                // closes it when dropped
                let mut file = unsafe { owned(fd) };
                // (a counter whose enable or disable failed is invalid, whatever it reads)
                if let Some(why) = failed(name) {
                    return Err(fault(Stage::Control, format!("its {why}")));
                }
                // (the value, time enabled and time running: read_format 3)
                let mut raw = [0u8; 24];
                std::io::Read::read_exact(&mut file, &mut raw)
                    .map_err(|e| fault(Stage::Read, format!("reading the counter: {e}")))?;
                let w = |i: usize| u64::from_ne_bytes(raw[8 * i..8 * i + 8].try_into().unwrap());
                Ok(Reading {
                    value: w(0),
                    enabled: w(1),
                    running: w(2),
                })
            };
            let got = [
                ("cycles", get("cycles")),
                ("instructions", get("instructions")),
                ("ref_cycles", get("ref_cycles")),
                ("task_clock", get("task_clock")),
            ];
            let why = |g: &Got| g.clone().map_err(|f| f.why);
            let (cy, ins, rc, tc) = (
                why(&got[0].1),
                why(&got[1].1),
                why(&got[2].1),
                why(&got[3].1),
            );
            let all = [
                ("cycles", &cy),
                ("instructions", &ins),
                ("ref_cycles", &rc),
                ("task_clock", &tc),
            ];
            let running = all
                .iter()
                .filter_map(|r| r.1.as_ref().ok().map(|x| share(x) / 100.0))
                .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.min(x))));
            let eff = eff_ghz(&cy, &tc, self.scope == "user");
            let measured = self.cycles.is_ok();
            let mut f = vec![
                field("cycles", &cy, |x| x.value.to_string()),
                field("instructions", &ins, |x| x.value.to_string()),
                field("ref_cycles", &rc, |x| x.value.to_string()),
                field("task_clock_s", &tc, |x| {
                    format!("{:.4}", x.value as f64 * 1e-9)
                }),
            ];
            if measured {
                f.push(format!("\"perf_scope\":\"{}\"", self.scope));
                // (each counter's time enabled and time running, ns, raw: never scaled; a
                // value is the raw count, never scaled up for multiplexing)
                let t = |r: &Result<Reading, String>| {
                    r.as_ref()
                        .map_or("null".into(), |x| format!("[{},{}]", x.enabled, x.running))
                };
                f.push(format!(
                    "\"perf_times_ns\":{{\"cycles\":{},\"instructions\":{},\"ref_cycles\":{},\"task_clock\":{}}}",
                    t(&cy),
                    t(&ins),
                    t(&rc),
                    t(&tc)
                ));
                let mux: Vec<String> = all
                    .iter()
                    .filter(|r| r.1.as_ref().is_ok_and(|x| !x.whole()))
                    .map(|r| js(r.0))
                    .collect();
                f.push(format!("\"perf_multiplexed\":[{}]", mux.join(",")));
                let errs: Vec<String> = ctl
                    .iter()
                    .map(|x| {
                        format!(
                            "{{\"counter\":\"{}\",\"op\":\"{}\",\"errno\":{}}}",
                            x.0, x.1, x.2
                        )
                    })
                    .collect();
                f.push(format!("\"perf_ctl_errors\":[{}]", errs.join(",")));
                let (se, sd) = self.skew_ns.get();
                let ns = |v: Option<u64>| v.map_or("null".into(), |x| x.to_string());
                f.push(format!(
                    "\"perf_skew_ns\":{{\"enable\":{},\"disable\":{},\"order\":\"{}\"}}",
                    ns(se),
                    ns(sd),
                    ORDER.join(",")
                ));
                f.push("\"perf_coverage\":\"the opening thread and every thread it starts after the counters open (inherited), each followed on any CPU; not threads started before (the sampler)\"".into());
            }
            f.push(format!(
                "\"perf_running\":{}",
                running.map_or("null".into(), |x| format!("{x:.6}"))
            ));
            f.push(field("eff_ghz", &eff, |x| format!("{x:.3}")));
            let per_ref = cycles_per_ref(&cy, &rc);
            f.push(field("cycles_per_ref", &per_ref, |x| format!("{x:.4}")));
            (got.into_iter().collect(), format!(",{}", f.join(",")))
        }
        /// `ab env`'s `perf` field: what the counters would count here
        pub fn probe() -> String {
            let p = Perf::open();
            let r = match &p.cycles {
                Ok(_) => format!(
                    "\"perf\":{{\"cycles\":true,\"scope\":\"{}\",\"instructions\":{},\"ref_cycles\":{},\"task_clock\":{}}}",
                    p.scope,
                    p.instructions.is_ok(),
                    p.ref_cycles.is_ok(),
                    p.task_clock.is_ok()
                ),
                Err(e) => format!("\"perf\":{{\"cycles\":false,\"why\":{}}}", js(e)),
            };
            for fd in [&p.task_clock, &p.ref_cycles, &p.instructions, &p.cycles]
                .into_iter()
                .flatten()
            {
                // SAFETY: an open descriptor this Perf owns, closed once (by the File's drop)
                drop(unsafe { owned(*fd) });
            }
            r
        }
    }

    // ---------------------------------------------------------------------------------
    // the recorder's own check (bench 3.4.0; its specification:
    // docs/journal/2026-11-09-telemetry-check-registration.md)

    /// This thread's own (user, system) CPU seconds, RUSAGE_THREAD, or why not: a failed
    /// call is an error, never a zero
    pub fn thread_times() -> Result<(f64, f64), String> {
        let mut r = crate::Rusage::default();
        // SAFETY: a plain out-parameter of the size the kernel writes (struct rusage, LP64)
        let rc = unsafe { crate::getrusage(1, &mut r) };
        if rc != 0 {
            return Err(format!(
                "getrusage(RUSAGE_THREAD) failed (errno {})",
                std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
            ));
        }
        let t = |tv: [i64; 2]| tv[0] as f64 + tv[1] as f64 * 1e-6;
        Ok((t(r.utime), t(r.stime)))
    }

    /// The wall-time bound on each spin: whatever its CPU budget, a spin gives up after this
    /// long, and its case is INCOMPLETE (a machine too busy to give it the CPU, or failed
    /// accounting, never a pass)
    pub const SPIN_DEADLINE: std::time::Duration = std::time::Duration::from_secs(10);

    /// Spin for `ms` of this thread's own CPU time, checked, within SPIN_DEADLINE of wall
    /// time
    pub fn spin(ms: u64) -> Result<(), String> {
        let deadline = std::time::Instant::now() + SPIN_DEADLINE;
        let cpu = || thread_times().map(|t| t.0 + t.1);
        let t0 = cpu()?;
        let mut x = 0u64;
        while cpu()? - t0 < ms as f64 * 1e-3 {
            if std::time::Instant::now() > deadline {
                return Err(format!(
                    "{ms} ms of CPU not reached within {} s of wall time",
                    SPIN_DEADLINE.as_secs()
                ));
            }
            for _ in 0..10_000 {
                x = std::hint::black_box(x.wrapping_add(1));
            }
        }
        Ok(())
    }

    const SW_CPU_CLOCK: u64 = 0;
    const SW: (u64, u64) = (TYPE_SOFTWARE, SW_TASK_CLOCK);

    /// One case's line: its name, its status, what it saw, and its fields. The statuses:
    /// PASS (the property checked holds), FAIL (it doesn't: the recorder is wrong here),
    /// OBSERVED (a behaviour shown, with nothing it is checked against), UNAVAILABLE (the
    /// events it needs can't be opened here, with why) and INCOMPLETE (it started but
    /// couldn't finish validly: a failed control or read, multiplexing, a deadline)
    fn case(name: &str, status: &str, detail: &str, fields: &str) -> String {
        format!(
            "{{\"case\":{},\"status\":\"{status}\",\"detail\":{},\"fields\":{{{}}}}}",
            js(name),
            js(detail),
            fields.trim_start_matches(',')
        )
    }

    /// A reading's JSON: raw value, enabled and running, or null with its reason
    fn reading_json(name: &str, r: &Got) -> String {
        match r {
            Ok(x) => format!(
                "\"{name}\":{{\"value\":{},\"enabled_ns\":{},\"running_ns\":{}}}",
                x.value, x.enabled, x.running
            ),
            Err(e) => format!(
                "\"{name}\":null,\"{name}_why\":{},\"{name}_stage\":\"{:?}\"",
                js(&e.why),
                e.stage
            ),
        }
    }

    /// The case statuses' exit code: 1 if any FAILs, else 3 if any is INCOMPLETE, else 0
    pub fn exit_code(statuses: &[&str]) -> i32 {
        if statuses.contains(&"FAIL") {
            1
        } else if statuses.contains(&"INCOMPLETE") {
            3
        } else {
            0
        }
    }

    /// The per-counter inheritance witness: counts with the work in a thread started inside
    /// the region (`inside`) against the same work in a thread started before the counters
    /// open (`before`), with the opener idle in both. A counter passes only if both readings
    /// are valid and whole, and `inside` is at least ten times `before` (and nonzero):
    /// removing that counter's inheritance makes `inside` the opener's idle count, and fails
    pub fn inherit_status(inside: &Got, before: &Got) -> (&'static str, String) {
        // (both regions' faults first: a control or read failure after a successful open is
        // INCOMPLETE, whichever region it is in and whatever the other shows; only then an
        // event that couldn't be opened is UNAVAILABLE)
        let faults: Vec<(&str, &Fault)> = [("inside", inside), ("before", before)]
            .into_iter()
            .filter_map(|(k, r)| r.as_ref().err().map(|f| (k, f)))
            .collect();
        let say = |fs: &[(&str, &Fault)]| {
            fs.iter()
                .map(|(k, f)| format!("{k}: {:?}: {}", f.stage, f.why))
                .collect::<Vec<_>>()
                .join("; ")
        };
        if faults.iter().any(|(_, f)| f.stage != Stage::Open) {
            return ("INCOMPLETE", say(&faults));
        }
        if !faults.is_empty() {
            return ("UNAVAILABLE", say(&faults));
        }
        let (Ok(a), Ok(b)) = (inside, before) else {
            unreachable!("no faults, so both readings are valid")
        };
        if !a.whole() || !b.whole() {
            (
                "INCOMPLETE",
                "multiplexed: the counts don't cover their enabled time".into(),
            )
        } else if a.value > 0 && a.value >= 10 * b.value.max(1) {
            (
                "PASS",
                format!(
                    "{} counted with the work in a thread started in the region, {} with it in a thread started before",
                    a.value, b.value
                ),
            )
        } else {
            (
                "FAIL",
                format!(
                    "{} counted with the work in a thread started in the region, {} with it in a thread started before: no inheritance shown",
                    a.value, b.value
                ),
            )
        }
    }

    /// The live multiplexing case's status, from the record's readings and its fields
    /// (D066): any control or read failure on an opened counter is INCOMPLETE, before
    /// multiplexing is judged; a counter that couldn't be opened is left out. Then: no
    /// multiplexed counter is OBSERVED ("not exercised"), never a pass; a multiplexed
    /// counter is PASS only if the record lists it and eff_ghz follows its rule
    pub fn multiplex_status(rs: &[(&'static str, Got)], f: &str) -> (&'static str, String) {
        let broken: Vec<String> = rs
            .iter()
            .filter_map(|(n, r)| match r {
                Err(x) if x.stage != Stage::Open => Some(format!("{n}: {:?}: {}", x.stage, x.why)),
                _ => None,
            })
            .collect();
        if !broken.is_empty() {
            return (
                "INCOMPLETE",
                format!("a control or read failed: {}", broken.join("; ")),
            );
        }
        let partial: Vec<&str> = rs
            .iter()
            .filter(|r| r.1.as_ref().is_ok_and(|x| !x.whole()))
            .map(|r| r.0)
            .collect();
        if partial.is_empty() {
            return (
                "OBSERVED",
                "multiplexing not exercised: every valid counter ran its whole enabled time".into(),
            );
        }
        let mux = f
            .split_once("\"perf_multiplexed\":[")
            .and_then(|x| x.1.split_once(']'))
            .map_or("", |x| x.0);
        let listed = partial.iter().all(|n| mux.contains(&format!("\"{n}\"")));
        let divides = partial.iter().any(|n| *n == "cycles" || *n == "task_clock");
        if listed && (!divides || f.contains("\"eff_ghz\":null")) {
            (
                "PASS",
                format!(
                    "multiplexed: {}; the record lists them and eff_ghz follows",
                    partial.join(", ")
                ),
            )
        } else {
            (
                "FAIL",
                format!(
                    "multiplexed: {}; the record doesn't say so",
                    partial.join(", ")
                ),
            )
        }
    }

    /// One inheritance region: `before` true runs the work (80 ms of CPU) in a thread
    /// started before the counters open, else in one started inside the region; the opener
    /// only waits. The readings, or why the region couldn't be run
    #[allow(clippy::type_complexity)]
    fn inherit_region(
        open: &dyn Fn() -> Perf,
        before: bool,
    ) -> Result<Vec<(&'static str, Got)>, String> {
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let early = before.then(|| {
            std::thread::spawn(move || {
                wait.recv().map_err(|_| "never started".to_string())?;
                spin(80)
            })
        });
        let p = open();
        if let Err(e) = p.cycles.clone() {
            drop(go);
            if let Some(h) = early {
                let _ = h.join();
            }
            return Ok(p
                .collect()
                .0
                .into_iter()
                .map(|(n, _)| (n, Err(fault(Stage::Open, e.clone()))))
                .collect());
        }
        p.enable();
        let r = match early {
            Some(h) => {
                let _ = go.send(());
                h.join()
            }
            None => std::thread::spawn(|| spin(80)).join(),
        };
        p.disable();
        let readings = p.collect().0;
        r.map_err(|_| "the worker panicked".to_string())??;
        Ok(readings)
    }

    /// `ab telemetry-check`: one JSON line a case (statuses at `case`), then exit 1 if any
    /// case FAILs, else 3 if any is INCOMPLETE, else 0. Every case is bounded: each spin by
    /// SPIN_DEADLINE, the whole check by the recipe's outer timeout
    pub fn check() -> i32 {
        let mut statuses: Vec<&'static str> = Vec::new();
        let mut out = |status: &'static str, line: String| {
            statuses.push(status);
            println!("{line}");
        };

        // control-failure: a descriptor that isn't a perf event's, so its enable and disable
        // fail; that counter must be invalid, the rest valid
        {
            let mut p = Perf::open_events(SW, (TYPE_SOFTWARE, SW_CPU_CLOCK), SW);
            if let Err(e) = &p.cycles {
                let e = e.clone();
                drop(p.finish());
                out(
                    "UNAVAILABLE",
                    case("control-failure", "UNAVAILABLE", &e, ""),
                );
            } else {
                use std::os::fd::IntoRawFd;
                if let Ok(fd) = &p.instructions {
                    // SAFETY: an open descriptor this Perf owns, replaced below, closed once
                    drop(unsafe { owned(*fd) });
                }
                p.instructions = std::fs::File::open("/dev/null")
                    .map(|f| f.into_raw_fd())
                    .map_err(|e| e.to_string());
                p.enable();
                let s = spin(5);
                p.disable();
                let f = p.finish();
                let ok = f.contains(
                    "\"instructions\":null,\"instructions_why\":\"its enable failed (errno",
                ) && f.contains("disable failed (errno")
                    && f.contains("{\"counter\":\"instructions\",\"op\":\"enable\"")
                    && f.contains("{\"counter\":\"instructions\",\"op\":\"disable\"")
                    && !f.contains("\"cycles\":null");
                let (st, d) = match s {
                    Err(e) => ("INCOMPLETE", e),
                    Ok(()) if ok => (
                        "PASS",
                        "a failed enable and disable are recorded, and only that counter is invalid"
                            .into(),
                    ),
                    Ok(()) => (
                        "FAIL",
                        "a failed enable or disable was not recorded as such".into(),
                    ),
                };
                out(st, case("control-failure", st, &d, &f));
            }
        }

        // missing-counter
        {
            let p = Perf::open_events(
                (TYPE_HARDWARE, 0xfff0),
                (TYPE_HARDWARE, 0xfff1),
                (TYPE_HARDWARE, 0xfff2),
            );
            p.enable();
            p.disable();
            let f = p.finish();
            let ok = [
                "cycles",
                "instructions",
                "ref_cycles",
                "task_clock_s",
                "eff_ghz",
                "cycles_per_ref",
            ]
            .iter()
            .all(|k| f.contains(&format!("\"{k}\":null,\"{k}_why\":\"")))
                && f.contains("\"perf_running\":null")
                && !f.contains("perf_scope");
            let st = if ok { "PASS" } else { "FAIL" };
            out(
                st,
                case(
                    "missing-counter",
                    st,
                    "an event that can't be opened: every field null with its reason, never zero",
                    &f,
                ),
            );
        }

        // multiplex-predicate
        {
            let r = |value, running| Reading {
                value,
                enabled: 1_000,
                running,
            };
            let a = eff_ghz(&Ok(r(2_000, 500)), &Ok(r(1_000, 1_000)), false);
            let b = eff_ghz(&Ok(r(4_000, 1_000)), &Ok(r(1_000, 500)), false);
            let c = eff_ghz(&Ok(r(4_000, 1_000)), &Ok(r(1_000, 1_000)), false);
            let d = eff_ghz(&Ok(r(4_000, 1_000)), &Ok(r(1_000, 1_000)), true);
            let ok = a.as_ref().is_err_and(|e| e.starts_with("multiplexed"))
                && b.as_ref().is_err_and(|e| e.starts_with("multiplexed"))
                && c == Ok(4.0)
                && d.as_ref().is_err_and(|e| e.contains("user mode only"));
            let st = if ok { "PASS" } else { "FAIL" };
            let q = |x: &Result<f64, String>| js(&format!("{x:?}"));
            out(
                st,
                case(
                    "multiplex-predicate",
                    st,
                    "eff_ghz: null for multiplexed cycles or task clock, and in user mode only",
                    &format!(
                        "\"a\":{},\"b\":{},\"c\":{},\"d\":{}",
                        q(&a),
                        q(&b),
                        q(&c),
                        q(&d)
                    ),
                ),
            );
        }

        // multiplex-live: 24 more cycle counters, each opened and enabled with its result
        // checked; whether the record's counters were in fact multiplexed, and if so that
        // the record says so
        {
            let p = Perf::open();
            if let Err(e) = &p.cycles {
                let e = format!("no hardware cycles: {e}");
                drop(p.finish());
                out("UNAVAILABLE", case("multiplex-live", "UNAVAILABLE", &e, ""));
            } else {
                let user = p.scope == "user";
                let attempted = 24;
                let opened: Vec<i32> = (0..attempted)
                    .filter_map(|_| open(TYPE_HARDWARE, HW_CPU_CYCLES, user).ok())
                    .collect();
                let enabled = opened
                    .iter()
                    // SAFETY: an open perf event descriptor; the request takes no argument
                    .filter(|fd| unsafe { ioctl(**fd, IOC_ENABLE as std::ffi::c_ulong, 0u64) } == 0)
                    .count();
                p.enable();
                let s = spin(50);
                p.disable();
                for fd in &opened {
                    // SAFETY: an open descriptor owned here, closed once
                    drop(unsafe { owned(*fd) });
                }
                let (rs, f) = p.collect();
                let counts = format!(
                    "{attempted} extra cycle counters attempted, {} opened, {enabled} enabled",
                    opened.len()
                );
                let (st, d) = match s {
                    Err(e) => ("INCOMPLETE", format!("{counts}; {e}")),
                    Ok(()) => {
                        let (st, d) = multiplex_status(&rs, &f);
                        (st, format!("{counts}; {d}"))
                    }
                };
                out(st, case("multiplex-live", st, &d, &f));
            }
        }

        // user-only-fallback: the fallback forced; no matched ratio may be claimed
        {
            let p = Perf::open_mode(SW, (TYPE_SOFTWARE, SW_CPU_CLOCK), SW, true);
            if let Err(e) = &p.cycles {
                let e = e.clone();
                drop(p.finish());
                out(
                    "UNAVAILABLE",
                    case("user-only-fallback", "UNAVAILABLE", &e, ""),
                );
            } else {
                p.enable();
                let s = spin(5);
                p.disable();
                let f = p.finish();
                let ok = f.contains("\"perf_scope\":\"user\"")
                    && f.contains(
                        "\"eff_ghz\":null,\"eff_ghz_why\":\"cycles counted in user mode only",
                    );
                let (st, d) = match s {
                    Err(e) => ("INCOMPLETE", e),
                    Ok(()) if ok => (
                        "PASS",
                        "the fallback forced: scope user, no matched ratio claimed".into(),
                    ),
                    Ok(()) => (
                        "FAIL",
                        "the forced fallback claimed a ratio or lost its scope".into(),
                    ),
                };
                out(st, case("user-only-fallback", st, &d, &f));
            }
        }

        // task-clock-modes: a task clock in user mode only beside one in both modes, over
        // syscall-heavy work, every control and read checked, with this thread's own user
        // and system time over the same work. A ratio only from two valid, whole readings
        {
            let pu = Perf::open_mode(SW, (TYPE_SOFTWARE, SW_CPU_CLOCK), SW, true);
            let pa = Perf::open_mode(SW, (TYPE_SOFTWARE, SW_CPU_CLOCK), SW, false);
            if pu.cycles.is_err() || pa.cycles.is_err() || pa.scope != "user+kernel" {
                let why = match (&pu.cycles, &pa.cycles) {
                    (Err(e), _) | (_, Err(e)) => e.clone(),
                    _ => "a both-mode task clock is not permitted here".into(),
                };
                drop(pu.finish());
                drop(pa.finish());
                out(
                    "UNAVAILABLE",
                    case("task-clock-modes", "UNAVAILABLE", &why, ""),
                );
            } else {
                let t0 = thread_times();
                pu.enable();
                pa.enable();
                let deadline = std::time::Instant::now() + SPIN_DEADLINE;
                let mut work: Result<(), String> = Ok(());
                match std::fs::File::open("/dev/zero") {
                    Err(e) => work = Err(format!("/dev/zero: {e}")),
                    Ok(mut z) => {
                        let mut b = [0u8; 64];
                        loop {
                            match (thread_times(), t0.clone()) {
                                (Ok(t), Ok(s)) if (t.0 + t.1) - (s.0 + s.1) >= 0.05 => break,
                                (Err(e), _) | (_, Err(e)) => {
                                    work = Err(e.clone());
                                    break;
                                }
                                _ => {}
                            }
                            if std::time::Instant::now() > deadline {
                                work = Err("50 ms of CPU not reached within the deadline".into());
                                break;
                            }
                            if let Err(e) = std::io::Read::read(&mut z, &mut b) {
                                work = Err(format!("reading /dev/zero: {e}"));
                                break;
                            }
                        }
                    }
                }
                pa.disable();
                pu.disable();
                let t1 = thread_times();
                let (ru, fu) = pu.collect();
                let (ra, fa) = pa.collect();
                let (u, a) = (ru[0].1.clone(), ra[0].1.clone());
                let times = match (&t0, &t1) {
                    (Ok(s), Ok(e)) => Ok((e.0 - s.0, e.1 - s.1)),
                    (Err(x), _) | (_, Err(x)) => Err(x.clone()),
                };
                let fields = format!(
                    "{},{},{},\"user_only_record\":{{{}}},\"both_record\":{{{}}}",
                    reading_json("user_only", &u),
                    reading_json("both", &a),
                    match &times {
                        Ok((us, ss)) =>
                            format!("\"thread_user_s\":{us:.4},\"thread_system_s\":{ss:.4}"),
                        Err(e) => format!("\"thread_user_s\":null,\"thread_times_why\":{}", js(e)),
                    },
                    fu.trim_start_matches(','),
                    fa.trim_start_matches(',')
                );
                let (st, d) = match (&work, &u, &a, &times) {
                    (Err(e), ..) => ("INCOMPLETE", e.clone()),
                    (_, Err(e), _, _) | (_, _, Err(e), _) => {
                        ("INCOMPLETE", format!("{:?}: {}", e.stage, e.why))
                    }
                    (_, _, _, Err(e)) => ("INCOMPLETE", e.clone()),
                    // (both nonzero, as registered: over 50 ms of this thread's CPU, a zero
                    // either way is no reading of the flag)
                    (_, Ok(x), Ok(y), _)
                        if !x.whole() || !y.whole() || x.value == 0 || y.value == 0 =>
                    {
                        (
                            "INCOMPLETE",
                            "a reading was multiplexed or zero: no ratio".into(),
                        )
                    }
                    (_, Ok(x), Ok(y), Ok((us, ss))) => {
                        let r = x.value as f64 / y.value as f64;
                        let sys = ss / (us + ss).max(1e-9);
                        let reading = if sys < 0.2 {
                            "too little kernel time to say anything of the user-only flag"
                        } else if r > 0.9 {
                            "consistent with this kernel's task clock not excluding kernel time"
                        } else {
                            "consistent with the user-only task clock excluding kernel time"
                        };
                        (
                            "OBSERVED",
                            format!("the user-only task clock read {r:.3} of the both-mode one, over work {:.0}% in system time: {reading}", 100.0 * sys),
                        )
                    }
                };
                out(st, case("task-clock-modes", st, &d, &fields));
            }
        }

        // region-task-clock: the task clock (software) counts 80 ms in a thread started in
        // the region and 20 ms in the opener, none of 120 ms outside the region, none of a
        // thread started before the counters open. The task clock only: the hardware
        // counters' region coverage is not validated here
        {
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (go, wait) = std::sync::mpsc::channel::<()>();
            let s2 = stop.clone();
            let early = std::thread::spawn(move || -> Result<(), String> {
                if wait.recv().is_err() {
                    return Ok(());
                }
                while !s2.load(std::sync::atomic::Ordering::Relaxed) {
                    spin(5)?;
                }
                Ok(())
            });
            let p = Perf::open_events(SW, (TYPE_SOFTWARE, SW_CPU_CLOCK), SW);
            if let Err(e) = &p.cycles {
                let e = e.clone();
                drop(go);
                let _ = early.join();
                drop(p.finish());
                out(
                    "UNAVAILABLE",
                    case("region-task-clock", "UNAVAILABLE", &e, ""),
                );
            } else {
                let mut s = spin(60);
                p.enable();
                let _ = go.send(());
                let inner = std::thread::spawn(|| spin(80)).join();
                let own = spin(20);
                p.disable();
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
                let bg = early.join();
                let after = spin(60);
                for r in [
                    inner.unwrap_or_else(|_| Err("panicked".into())),
                    own,
                    bg.unwrap_or_else(|_| Err("panicked".into())),
                    after,
                ] {
                    if s.is_ok() {
                        s = r;
                    }
                }
                let (rs, f) = p.collect();
                let tc = rs[3].1.clone();
                let (st, d) = match (&s, &tc) {
                    (Err(e), _) => ("INCOMPLETE", e.clone()),
                    (_, Err(e)) => ("INCOMPLETE", format!("{:?}: {}", e.stage, e.why)),
                    (_, Ok(x)) if !x.whole() => ("INCOMPLETE", "multiplexed".into()),
                    (_, Ok(x)) => {
                        let v = x.value as f64 * 1e-9;
                        let st = if (0.090..0.130).contains(&v) {
                            "PASS"
                        } else {
                            "FAIL"
                        };
                        (st, format!("the task clock read {v:.4} s: 0.100 expected (80 ms in a thread started in the region, 20 ms in the opener), none of the 120 ms outside it, none of the thread started before. The task clock only: the hardware counters' region coverage is not validated here"))
                    }
                };
                out(st, case("region-task-clock", st, &d, &f));
            }
        }

        // inheritance, each counter on its own: software events, then the real counters
        for (mode, hw) in [("software", false), ("hardware", true)] {
            let open = move || {
                if hw {
                    Perf::open()
                } else {
                    Perf::open_events(SW, (TYPE_SOFTWARE, SW_CPU_CLOCK), SW)
                }
            };
            let (inside, before) = (inherit_region(&open, false), inherit_region(&open, true));
            match (inside, before) {
                (Err(e), _) | (_, Err(e)) => {
                    out(
                        "INCOMPLETE",
                        case(&format!("inheritance-{mode}"), "INCOMPLETE", &e, ""),
                    );
                }
                (Ok(a), Ok(b)) => {
                    for ((name, ra), (_, rb)) in a.iter().zip(b.iter()) {
                        let (st, d) = inherit_status(ra, rb);
                        let what = if hw {
                            (*name).to_string()
                        } else {
                            format!("{name} (a software stand-in)")
                        };
                        out(
                            st,
                            case(
                                &format!("inheritance-{mode}-{name}"),
                                st,
                                &format!("{what}: {d}"),
                                &format!(
                                    "{},{}",
                                    reading_json("inside", ra),
                                    reading_json("before", rb)
                                ),
                            ),
                        );
                    }
                }
            }
        }
        exit_code(&statuses)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn cycles_per_ref_whole_counts_only() {
            let r = |value, running| Reading {
                value,
                enabled: 1_000,
                running,
            };
            assert_eq!(
                cycles_per_ref(&Ok(r(4_910, 1_000)), &Ok(r(3_700, 1_000))),
                Ok(4_910.0 / 3_700.0)
            );
            assert!(cycles_per_ref(&Ok(r(4_910, 500)), &Ok(r(3_700, 1_000)))
                .is_err_and(|e| e.starts_with("multiplexed")));
            assert!(cycles_per_ref(&Ok(r(4_910, 1_000)), &Ok(r(3_700, 999)))
                .is_err_and(|e| e.starts_with("multiplexed")));
            assert!(cycles_per_ref(&Ok(r(4_910, 1_000)), &Err("no PMU".into()))
                .is_err_and(|e| e.contains("no reference cycles")));
            assert!(cycles_per_ref(&Ok(r(4_910, 1_000)), &Ok(r(0, 1_000))).is_err());
        }

        /// A fake tree under the test's own directory, removed when dropped
        struct Tree(PathBuf);
        impl Tree {
            fn new(name: &str) -> Tree {
                let p =
                    std::env::temp_dir().join(format!("ab-machine-{}-{name}", std::process::id()));
                let _ = std::fs::remove_dir_all(&p);
                std::fs::create_dir_all(&p).unwrap();
                Tree(p)
            }
            fn put(&self, rel: &str, v: &str) -> &Self {
                let p = self.0.join(rel);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, format!("{v}\n")).unwrap();
                self
            }
        }
        impl Drop for Tree {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        fn intel(t: &Tree) {
            for c in 0..4 {
                t.put(
                    &format!("sys/devices/system/cpu/cpu{c}/cpufreq/scaling_cur_freq"),
                    &format!("{}", 4_000_000 + 100_000 * c),
                );
                let p = format!("sys/devices/system/cpu/cpufreq/policy{c}");
                t.put(&format!("{p}/affected_cpus"), &c.to_string())
                    .put(
                        &format!("{p}/scaling_governor"),
                        if c < 3 { "powersave" } else { "performance" },
                    )
                    .put(
                        &format!("{p}/energy_performance_preference"),
                        "balance_performance",
                    )
                    .put(&format!("{p}/scaling_driver"), "intel_pstate");
            }
            t.put("sys/devices/system/cpu/intel_pstate/no_turbo", "0")
                .put("sys/class/thermal/thermal_zone0/type", "acpitz")
                .put("sys/class/thermal/thermal_zone0/temp", "99000")
                .put("sys/class/thermal/thermal_zone1/type", "x86_pkg_temp")
                .put("sys/class/thermal/thermal_zone1/temp", "71000")
                .put("proc/sys/kernel/perf_event_paranoid", "2")
                .put("sys/firmware/acpi/platform_profile", "balanced");
        }

        #[test]
        fn reads_an_intel_tree() {
            let t = Tree::new("intel");
            intel(&t);
            let s = Sysfs::at(&t.0);
            let (mhz, n) = s.freq_mhz(&[1, 2]).unwrap();
            assert_eq!((mhz, n), (4150.0, 2));
            assert_eq!(s.policies(Some(&[1, 2])), vec!["policy1", "policy2"]);
            assert_eq!(
                s.policy_attr(Some(&[0, 1]), "scaling_governor").unwrap(),
                "powersave"
            );
            assert_eq!(
                s.policy_attr(None, "scaling_governor").unwrap(),
                "powersave (3), performance (1)"
            );
            assert_eq!(
                s.policy_attr(Some(&[3]), "energy_performance_preference")
                    .unwrap(),
                "balance_performance"
            );
            assert_eq!(s.turbo().unwrap(), (true, "intel_pstate/no_turbo=0".into()));
            // the package zone, never another (acpitz)
            assert_eq!(
                s.pkg_temp_c().unwrap(),
                (71.0, "thermal_zone1 (x86_pkg_temp)".into())
            );
            let j = s.state(&[0, 1, 2, 3]).json();
            assert!(j.contains("\"freq_mhz\":4150.0,\"freq_cpus\":4"), "{j}");
            assert!(
                j.contains("\"turbo\":true") && j.contains("\"pkg_temp_c\":71.0"),
                "{j}"
            );
            assert!(!j.contains("_why"), "{j}");
            // the raw readings beside the mean: each CPU's own, each policy's own
            assert!(
                j.contains("\"cpu_khz\":{\"0\":4000000,\"1\":4100000,\"2\":4200000,\"3\":4300000}"),
                "{j}"
            );
            assert!(
                j.contains("{\"policy\":\"policy3\",\"cpus\":\"3\",\"driver\":\"intel_pstate\",\"governor\":\"performance\",\"epp\":\"balance_performance\"}"),
                "{j}"
            );
            assert!(j.contains("\"platform_profile\":\"balanced\""), "{j}");
            assert!(
                j.contains("\"t_unix_ns\":1") && j.contains("\"read_s\":"),
                "{j}"
            );
            // only the policies holding the CPUs asked for
            let j1 = s.state(&[1]).json();
            assert!(j1.contains("\"policies\":[{\"policy\":\"policy1\""), "{j1}");
            assert!(!j1.contains("policy2"), "{j1}");
            let e = s.env_json("\"perf\":{}");
            assert!(e.contains("\"cpufreq_driver\":\"intel_pstate\""), "{e}");
            assert!(e.contains("\"perf_event_paranoid\":2"), "{e}");
        }

        #[test]
        fn reads_hwmon_and_boost() {
            let t = Tree::new("amd");
            t.put("sys/devices/system/cpu/cpufreq/boost", "0")
                .put("sys/class/hwmon/hwmon0/name", "nvme")
                .put("sys/class/hwmon/hwmon0/temp1_label", "Composite")
                .put("sys/class/hwmon/hwmon0/temp1_input", "40000")
                .put("sys/class/hwmon/hwmon2/name", "coretemp")
                .put("sys/class/hwmon/hwmon2/temp1_label", "Package id 0")
                .put("sys/class/hwmon/hwmon2/temp1_input", "64000")
                .put("sys/class/hwmon/hwmon2/temp2_label", "Core 0")
                .put("sys/class/hwmon/hwmon2/temp2_input", "90000")
                .put("sys/class/hwmon/hwmon10/name", "coretemp")
                .put("sys/class/hwmon/hwmon10/temp1_label", "Package id 1")
                .put("sys/class/hwmon/hwmon10/temp1_input", "66500");
            let s = Sysfs::at(&t.0);
            assert_eq!(s.turbo().unwrap(), (false, "cpufreq/boost=0".into()));
            // the hotter package, never a core's reading
            assert_eq!(
                s.pkg_temp_c().unwrap(),
                (66.5, "hwmon10 (coretemp Package id 1)".into())
            );
            let k = Tree::new("k10");
            k.put("sys/class/hwmon/hwmon0/name", "k10temp")
                .put("sys/class/hwmon/hwmon0/temp1_label", "Tctl")
                .put("sys/class/hwmon/hwmon0/temp1_input", "55250");
            assert_eq!(Sysfs::at(&k.0).pkg_temp_c().unwrap().0, 55.25);
        }

        #[test]
        fn absent_is_null_with_a_reason() {
            let t = Tree::new("empty");
            let s = Sysfs::at(&t.0);
            let j = s.state(&[0, 1]).json();
            for k in [
                "freq_mhz",
                "governor",
                "epp",
                "turbo",
                "pkg_temp_c",
                "platform_profile",
            ] {
                assert!(
                    j.contains(&format!("\"{k}\":null,\"{k}_why\":\"")),
                    "{k}: {j}"
                );
            }
            // each CPU absent by its id, with its reason; never a zero
            assert!(j.contains("\"cpu_khz\":{\"0\":null,\"1\":null}"), "{j}");
            assert!(j.contains("\"cpu_khz_why\":{\"0\":\"no sys/"), "{j}");
            assert!(j.contains("\"policies\":[]"), "{j}");
            assert!(!j.contains("freq_cpus") && !j.contains("temp_src"), "{j}");
            // a driver with no EPP (acpi-cpufreq): the governor read, the EPP null
            t.put(
                "sys/devices/system/cpu/cpufreq/policy0/affected_cpus",
                "0 1",
            )
            .put(
                "sys/devices/system/cpu/cpufreq/policy0/scaling_governor",
                "schedutil",
            );
            assert_eq!(
                s.policy_attr(Some(&[1]), "scaling_governor").unwrap(),
                "schedutil"
            );
            assert!(s
                .policy_attr(Some(&[1]), "energy_performance_preference")
                .is_err());
            // CPUs outside every policy: none of the policies
            assert!(s.policy_attr(Some(&[7]), "scaling_governor").is_err());
            let e = s.env_json("\"perf\":{}");
            assert!(
                e.contains("\"perf_event_paranoid\":null,\"perf_event_paranoid_why\""),
                "{e}"
            );
        }

        #[test]
        fn the_record_fields_exist_when_unavailable() {
            let f = Perf::skipped("not measured for a program's arm").finish();
            assert!(f.starts_with(','));
            let rec: String = format!("{{\"wall\":1.0{f}}}");
            for k in [
                "cycles",
                "instructions",
                "ref_cycles",
                "task_clock_s",
                "eff_ghz",
            ] {
                assert!(
                    rec.contains(&format!("\"{k}\":null,\"{k}_why\":\"")),
                    "{k}: {rec}"
                );
            }
            assert!(rec.contains("\"perf_running\":null"), "{rec}");
            assert!(!rec.contains("perf_scope"), "{rec}");
            assert!(!rec.contains("perf_times_ns"), "{rec}");
            // whatever this machine allows, opening and reading gives the same fields: each
            // a value or null with its reason
            let p = Perf::open();
            p.enable();
            std::hint::black_box((0..100_000u64).sum::<u64>());
            p.disable();
            let f = p.finish();
            for k in [
                "cycles",
                "instructions",
                "ref_cycles",
                "task_clock_s",
                "eff_ghz",
            ] {
                let present =
                    f.contains(&format!("\"{k}\":")) && !f.contains(&format!("\"{k}\":null"));
                let why = f.contains(&format!("\"{k}\":null,\"{k}_why\":\""));
                assert!(present ^ why, "{k}: {f}");
            }
        }

        /// The counters' mechanics where there's no hardware PMU: software events (the task
        /// clock, the CPU clock) in place of cycles and instructions, so opening disabled,
        /// inheriting into a thread started in the region, and counting nothing outside
        /// it are checked on any Linux machine
        #[test]
        fn counts_threads_started_in_the_region_and_nothing_outside_it() {
            // (spinning for `ms` of this thread's own CPU time, RUSAGE_THREAD, not wall
            // time, so a preempted thread on a busy machine spins as long)
            let spin = |ms: u64| {
                let t = crate::rusage(1).0;
                let mut x = 0u64;
                while crate::rusage(1).0 - t < ms as f64 * 1e-3 {
                    for _ in 0..10_000 {
                        x = std::hint::black_box(x.wrapping_add(1));
                    }
                }
            };
            let p = Perf::open_events(
                (TYPE_SOFTWARE, SW_TASK_CLOCK),
                (TYPE_SOFTWARE, 0),
                (TYPE_SOFTWARE, 0),
            );
            if p.cycles.is_err() {
                eprintln!("no software events here: {:?}", p.cycles);
                return;
            }
            spin(60); // before the region: not counted
            p.enable();
            std::thread::spawn(move || spin(80)).join().unwrap();
            spin(20);
            p.disable();
            spin(60); // after it: not counted
            let f = p.finish();
            let num = |k: &str| -> f64 {
                let i = f.find(&format!("\"{k}\":")).unwrap() + k.len() + 3;
                f[i..].split([',', '}']).next().unwrap().parse().unwrap()
            };
            // the "cycles" stand-in is the task clock in ns: the thread's 80 ms and the
            // main thread's 20 ms, and none of the 120 ms outside
            let ns = num("cycles");
            assert!((95e6..115e6).contains(&ns), "{ns} ns: {f}");
            assert!((0.095..0.115).contains(&num("task_clock_s")), "{f}");
            assert_eq!(num("perf_running"), 1.0, "{f}");
            // task clock over task clock: 1 cycle a ns, where the scopes match; in user
            // mode only, no matched ratio is claimed
            if f.contains("\"perf_scope\":\"user\"") {
                assert!(
                    f.contains(
                        "\"eff_ghz\":null,\"eff_ghz_why\":\"cycles counted in user mode only"
                    ),
                    "{f}"
                );
            } else {
                assert!((num("eff_ghz") - 1.0).abs() < 0.01, "{f}");
            }
            // the raw times enabled and running, for every counter
            assert!(f.contains("\"perf_times_ns\":{\"cycles\":["), "{f}");
            assert!(f.contains("\"perf_coverage\":"), "{f}");
        }

        #[test]
        fn env_line_gains_a_machine_field() {
            let l = extend_env("{\"cpus\":4,\"runq\":{\"counts\":true}}");
            assert!(
                l.starts_with("{\"cpus\":4,\"runq\":{\"counts\":true},\"machine\":{"),
                "{l}"
            );
            assert!(
                l.ends_with("}}") && l.contains("\"perf\":{\"cycles\":"),
                "{l}"
            );
        }

        #[test]
        fn settles_within_the_tolerance() {
            let f = |v: &[f64]| v.iter().map(|&x| Some(x)).collect::<Vec<_>>();
            let none = vec![None; 6];
            // too few samples, then a steady window
            assert_eq!(settled(&f(&[4000.0; 3]), &none), Some(false));
            assert_eq!(settled(&f(&[4000.0; 5]), &none), Some(true));
            // the clock moving more than 3%: not settled
            assert_eq!(
                settled(&f(&[4000.0, 4000.0, 4000.0, 4000.0, 4400.0]), &none),
                Some(false)
            );
            // a settled clock with a rising temperature: not settled
            assert_eq!(
                settled(&f(&[4000.0; 5]), &f(&[60.0, 61.0, 62.0, 63.0, 64.0])),
                Some(false)
            );
            assert_eq!(
                settled(&f(&[4000.0; 5]), &f(&[63.0, 64.0, 63.5, 64.0, 63.0])),
                Some(true)
            );
            // nothing readable: no verdict
            assert_eq!(settled(&none, &none), None);
            // a reading lost partway: not settled
            let mut gap = f(&[4000.0; 5]);
            gap[3] = None;
            assert_eq!(settled(&gap, &none), Some(false));
        }

        /// `ab telemetry-check` on whatever this machine has: no case FAILs (a case without
        /// the events it needs is UNAVAILABLE)
        #[test]
        fn the_recorder_check_passes_where_it_can() {
            // (no case FAILs; on a loaded runner a case may be INCOMPLETE, exit 3)
            assert_ne!(check(), 1);
        }

        #[test]
        fn exit_codes_keep_fail_and_incomplete_apart() {
            assert_eq!(exit_code(&["PASS", "UNAVAILABLE", "OBSERVED"]), 0);
            assert_eq!(exit_code(&["PASS", "INCOMPLETE"]), 3);
            assert_eq!(exit_code(&["INCOMPLETE", "FAIL"]), 1);
        }

        /// The inheritance witness fails when a counter's inheritance is removed (the inside
        /// region counts only the idle opener), and never passes on a null, a failed control
        /// or a multiplexed reading
        #[test]
        fn inheritance_witness_negative_controls() {
            let r = |value, running| -> Got {
                Ok(Reading {
                    value,
                    enabled: 100,
                    running,
                })
            };
            let f = |stage, why: &str| -> Got { Err(fault(stage, why)) };
            assert_eq!(inherit_status(&r(80_000, 100), &r(500, 100)).0, "PASS");
            // inheritance removed: inside is the opener's idle count, as before
            assert_eq!(inherit_status(&r(500, 100), &r(480, 100)).0, "FAIL");
            assert_eq!(inherit_status(&r(0, 100), &r(0, 100)).0, "FAIL");
            // never a pass on a missing, failed or multiplexed reading
            let unopened = f(Stage::Open, "no such event here");
            assert_eq!(inherit_status(&unopened, &r(1, 100)).0, "UNAVAILABLE");
            let ctl = f(Stage::Control, "its enable failed (errno 25)");
            assert_eq!(inherit_status(&r(80_000, 100), &ctl).0, "INCOMPLETE");
            assert_eq!(inherit_status(&r(80_000, 50), &r(1, 100)).0, "INCOMPLETE");
            // D066's witnesses: a failed read is INCOMPLETE, not UNAVAILABLE; and an
            // unavailable first reading can't hide a control failure in the second
            let eio = f(
                Stage::Read,
                "reading the counter: Input/output error (os error 5)",
            );
            assert_eq!(inherit_status(&eio, &r(1, 100)).0, "INCOMPLETE");
            assert_eq!(inherit_status(&r(80_000, 100), &eio).0, "INCOMPLETE");
            let (st, why) = inherit_status(&unopened, &ctl);
            assert_eq!(st, "INCOMPLETE");
            assert!(
                why.contains("inside: Open") && why.contains("before: Control"),
                "{why}"
            );
            // with no independent FAIL, those make the check's exit 3
            let statuses = [
                "PASS",
                "UNAVAILABLE",
                inherit_status(&eio, &r(1, 100)).0,
                inherit_status(&unopened, &ctl).0,
            ];
            assert_eq!(exit_code(&statuses), 3);
        }

        /// D066's multiplexing witnesses: failed controls or reads on opened counters are
        /// INCOMPLETE before multiplexing is judged; only valid, exercised multiplexing
        /// listed in the record passes; none exercised is OBSERVED
        #[test]
        fn multiplex_status_negative_controls() {
            let whole = |v| -> Got {
                Ok(Reading {
                    value: v,
                    enabled: 100,
                    running: 100,
                })
            };
            let half = |v| -> Got {
                Ok(Reading {
                    value: v,
                    enabled: 100,
                    running: 50,
                })
            };
            let f = |stage, why: &str| -> Got { Err(fault(stage, why)) };
            let names = ["cycles", "instructions", "ref_cycles", "task_clock"];
            let rec =
                |v: [Got; 4]| -> Vec<(&'static str, Got)> { names.into_iter().zip(v).collect() };
            // every opened counter's control failed: INCOMPLETE, never "whole enabled time"
            let all_failed = rec([
                f(Stage::Control, "its enable failed (errno 9)"),
                f(Stage::Control, "its enable failed (errno 9)"),
                f(Stage::Read, "reading the counter: os error 5"),
                f(Stage::Control, "its enable failed (errno 9)"),
            ]);
            let none = "\"perf_multiplexed\":[],\"eff_ghz\":null";
            assert_eq!(multiplex_status(&all_failed, none).0, "INCOMPLETE");
            // cycles' control failed while instructions multiplexed: INCOMPLETE, not PASS
            let mixed = rec([
                f(Stage::Control, "its disable failed (errno 9)"),
                half(50),
                whole(10),
                whole(10),
            ]);
            let listed = "\"perf_multiplexed\":[\"instructions\"],\"eff_ghz\":null";
            assert_eq!(multiplex_status(&mixed, listed).0, "INCOMPLETE");
            // a counter that couldn't be opened is left out
            let unopened = rec([
                whole(10),
                half(50),
                f(Stage::Open, "no such event here"),
                whole(10),
            ]);
            assert_eq!(multiplex_status(&unopened, listed).0, "PASS");
            // nothing multiplexed: OBSERVED, not exercised
            let clean = rec([whole(1), whole(1), whole(1), whole(1)]);
            let (st, d) = multiplex_status(&clean, none);
            assert_eq!(st, "OBSERVED");
            assert!(d.contains("not exercised"), "{d}");
            // multiplexed but not listed, or cycles multiplexed with eff_ghz standing: FAIL
            assert_eq!(multiplex_status(&unopened, none).0, "FAIL");
            let cyc = rec([half(5), whole(1), whole(1), whole(1)]);
            let standing = "\"perf_multiplexed\":[\"cycles\"],\"eff_ghz\":1.000";
            assert_eq!(multiplex_status(&cyc, standing).0, "FAIL");
            // with no independent FAIL, the two D066 witnesses make the exit 3
            let statuses = [
                "PASS",
                multiplex_status(&all_failed, none).0,
                multiplex_status(&mixed, listed).0,
            ];
            assert_eq!(exit_code(&statuses), 3);
        }

        #[test]
        fn strings_are_escaped() {
            assert_eq!(js("a\"b\\c\n"), "\"a\\\"b\\\\c\\u000a\"");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throttling_requires_complete_numeric_counters() {
        for stat in [
            "nr_throttled 0\n",
            "nr_throttled 2\n",
            "nr_throttled 0\nthrottled_usec invalid\n",
            "nr_throttled 0\nthrottled_usec 18446744073709551616\n",
            "nr_throttled 0\nthrottled_time invalid\n",
            "nr_throttled 0\nthrottled_time 18446744073709551616\n",
            "throttled_usec 0\n",
            "nr_throttled invalid\nthrottled_usec 0\n",
            "nr_throttled 18446744073709551616\nthrottled_usec 0\n",
            "usage_usec 15\n",
        ] {
            assert_eq!(parse_throttled_stat(stat, 1), None, "{stat:?}");
            assert_eq!(parse_throttled_stat(stat, 1000), None, "{stat:?}");
        }
    }

    #[test]
    fn throttling_keeps_real_zero_and_v1_v2_units() {
        assert_eq!(
            parse_throttled_stat("nr_throttled 0\nthrottled_usec 0\n", 1),
            Some((0, 0))
        );
        assert_eq!(
            parse_throttled_stat("nr_throttled 2\nthrottled_usec 1500\n", 1),
            Some((2, 1500))
        );
        assert_eq!(
            parse_throttled_stat("nr_throttled 2\nthrottled_time 1500999\n", 1000),
            Some((2, 1500))
        );
        assert_eq!(
            parse_throttled_stat("nr_throttled 0\nthrottled_time 0\n", 1000),
            Some((0, 0))
        );
    }

    #[test]
    fn unpinned_names_every_online_cpu_and_refuses_other_placements() {
        let online = vec![vec![0, 10], vec![1, 11], vec![2, 12]];
        assert_eq!(unpinned_list(&online).as_deref(), Some("0,1,2,10,11,12"));
        assert_eq!(unpinned_list(&[]), None);
        assert_eq!(unpinned_refusal(false, true, true, true), None);
        assert_eq!(unpinned_refusal(true, false, false, false), None);
        assert!(unpinned_refusal(true, true, false, false)
            .unwrap()
            .contains("--spread"));
        assert!(unpinned_refusal(true, false, true, false)
            .unwrap()
            .contains("--pin"));
        assert!(unpinned_refusal(true, false, false, true)
            .unwrap()
            .contains("--hold-cpu"));
    }

    #[test]
    fn resumed_rounds_continue_one_long_run() {
        // batches of k rounds from global starts 0, k, 2k.. are one run of 3k rounds:
        // the same ids, and the same arm order in each (rotation and reversal by global id)
        for n in 1..=5 {
            for k in 1..=7 {
                let long: Vec<(usize, Vec<usize>)> =
                    rounds_of(0, 3 * k).map(|r| (r, arm_order(r, n))).collect();
                let resumed: Vec<(usize, Vec<usize>)> = (0..3)
                    .flat_map(|b| rounds_of(b * k, k))
                    .map(|r| (r, arm_order(r, n)))
                    .collect();
                assert_eq!(long, resumed, "n {n} k {k}");
            }
        }
        // the default start is today's 0..rounds
        assert_eq!(rounds_of(0, 5), 0..5);
        assert_eq!(rounds_of(7, 3).collect::<Vec<_>>(), vec![7, 8, 9]);
    }

    #[test]
    fn every_arm_runs_in_every_position_equally() {
        for n in 1..=8 {
            // counts[arm][position] over 2n rounds
            let mut counts = vec![vec![0; n]; n];
            for round in 0..2 * n {
                let order = arm_order(round, n);
                let mut seen = order.clone();
                seen.sort();
                assert_eq!(seen, (0..n).collect::<Vec<_>>(), "a permutation");
                for (pos, &arm) in order.iter().enumerate() {
                    counts[arm][pos] += 1;
                }
            }
            for row in &counts {
                assert!(row.iter().all(|&c| c == 2), "n {n}: {counts:?}");
            }
        }
        // two arms: head (0) and base (1) alternate first, in a balanced pattern
        let first: Vec<usize> = (0..4).map(|r| arm_order(r, 2)[0]).collect();
        assert_eq!(first, vec![0, 1, 1, 0]);
    }

    /// A fake procfs, sysfs and cgroupfs under the test's own directory, removed when dropped
    struct Fake(std::path::PathBuf);
    impl Fake {
        fn new(name: &str) -> Fake {
            let p = std::env::temp_dir().join(format!("ab-facts-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Fake(p)
        }
        fn put(&self, rel: &str, v: &str) -> &Self {
            let p = self.0.join(rel.trim_start_matches('/'));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, v).unwrap();
            self
        }
        fn dir(&self, rel: &str) -> &Self {
            std::fs::create_dir_all(self.0.join(rel.trim_start_matches('/'))).unwrap();
            self
        }
        fn root(&self) -> facts::Root {
            facts::Root::at(&self.0)
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const MOUNT_V2: &str = "30 23 0:26 / /sys/fs/cgroup rw,nosuid - cgroup2 cgroup2 rw\n";

    /// cgroup v2, the process in /user.slice/run.scope, its root unlimited
    fn v2(name: &str) -> Fake {
        let t = Fake::new(name);
        t.put("/proc/self/cgroup", "0::/user.slice/run.scope\n")
            .put("/proc/self/mountinfo", MOUNT_V2)
            .dir("/sys/fs/cgroup/user.slice/run.scope")
            .put("/sys/fs/cgroup/user.slice/cpu.max", "max 100000\n")
            .put(
                "/sys/fs/cgroup/user.slice/run.scope/cpu.max",
                "max 100000\n",
            )
            .put("/sys/fs/cgroup/user.slice/cgroup.type", "domain\n")
            .put(
                "/sys/fs/cgroup/user.slice/run.scope/cgroup.type",
                "domain\n",
            );
        t
    }

    const MOUNT_V1: &str = "36 23 0:28 / /sys/fs/cgroup rw - tmpfs tmpfs rw,mode=755\n\
        37 36 0:29 / /sys/fs/cgroup/cpu,cpuacct rw - cgroup cgroup rw,cpu,cpuacct\n\
        40 36 0:32 / /sys/fs/cgroup/memory rw - cgroup cgroup rw,memory\n\
        46 36 0:38 / /sys/fs/cgroup/unified rw - cgroup2 cgroup2 rw\n";

    /// cgroup v1 (hybrid), the process in /job, every level unlimited
    fn v1(name: &str) -> Fake {
        let t = Fake::new(name);
        let h = "/sys/fs/cgroup/cpu,cpuacct";
        t.put(
            "/proc/self/cgroup",
            "4:memory:/\n3:cpu,cpuacct:/job\n0::/\n",
        )
        .put("/proc/self/mountinfo", MOUNT_V1)
        .put(&format!("{h}/release_agent"), "")
        .put(&format!("{h}/cpu.cfs_quota_us"), "-1\n")
        .put(&format!("{h}/cpu.cfs_period_us"), "100000\n")
        .put(&format!("{h}/job/cpu.cfs_quota_us"), "-1\n")
        .put(&format!("{h}/job/cpu.cfs_period_us"), "100000\n");
        t
    }

    #[test]
    fn the_quota_is_established_unlimited_only_through_every_level() {
        use facts::Quota::*;
        let q = |t: &Fake| facts::cpu_quota(&t.root());
        // positive controls: v2 and v1, every level read and none limited
        let t = v2("v2-ok");
        let got = q(&t);
        assert_eq!(got.quota, Unlimited, "{:?}", got.why);
        assert_eq!(got.hierarchy, Some("v2"));
        assert_eq!(
            got.levels,
            [
                "/sys/fs/cgroup",
                "/sys/fs/cgroup/user.slice",
                "/sys/fs/cgroup/user.slice/run.scope"
            ]
        );
        assert!(got
            .json()
            .starts_with("{\"state\":\"unlimited\",\"cpus\":null,\"hierarchy\":\"v2\""));
        let t = v1("v1-ok");
        let got = q(&t);
        assert_eq!(got.quota, Unlimited, "{:?}", got.why);
        assert_eq!(got.hierarchy, Some("v1"));
        assert_eq!(got.levels.len(), 2);
        // (the Researcher's case: a limited child under an unlimited root, which a fixed
        // read of /sys/fs/cgroup/cpu.max calls unlimited) negative controls: limited
        let t = v2("v2-child-limited");
        t.put(
            "/sys/fs/cgroup/user.slice/run.scope/cpu.max",
            "400000 100000\n",
        );
        assert_eq!(q(&t).quota, Cpus(4.0));
        assert!(q(&t)
            .json()
            .starts_with("{\"state\":\"limited\",\"cpus\":4,"));
        let t = v2("v2-tightest");
        t.put("/sys/fs/cgroup/user.slice/cpu.max", "200000 100000\n")
            .put(
                "/sys/fs/cgroup/user.slice/run.scope/cpu.max",
                "800000 100000\n",
            );
        assert_eq!(q(&t).quota, Cpus(2.0));
        let t = v1("v1-child-limited");
        t.put("/sys/fs/cgroup/cpu,cpuacct/job/cpu.cfs_quota_us", "50000\n");
        assert_eq!(q(&t).quota, Cpus(0.5));
        // (v2: a level without cpu.max has the controller off there, no limit)
        let t = v2("v2-no-controller");
        std::fs::remove_file(t.0.join("sys/fs/cgroup/user.slice/cpu.max")).unwrap();
        assert_eq!(q(&t).quota, Unlimited);
        // unknown controls: each refuses to establish anything
        let unknown: Vec<(&str, Box<dyn Fn(&Fake)>)> = vec![
            (
                "no /proc/self/cgroup",
                Box::new(|t| {
                    std::fs::remove_file(t.0.join("proc/self/cgroup")).unwrap();
                }),
            ),
            (
                "no mountinfo",
                Box::new(|t| {
                    std::fs::remove_file(t.0.join("proc/self/mountinfo")).unwrap();
                }),
            ),
            (
                "an unparsable cpu.max",
                Box::new(|t| {
                    t.put("/sys/fs/cgroup/user.slice/cpu.max", "max\n");
                }),
            ),
            (
                "a fractional cpu.max",
                Box::new(|t| {
                    t.put("/sys/fs/cgroup/user.slice/cpu.max", "1.5 100000\n");
                }),
            ),
            (
                "an unreadable cpu.max",
                Box::new(|t| {
                    let p = t.0.join("sys/fs/cgroup/user.slice/run.scope/cpu.max");
                    std::fs::remove_file(&p).unwrap();
                    std::fs::create_dir(&p).unwrap();
                }),
            ),
            (
                "a missing level",
                Box::new(|t| {
                    t.put("/proc/self/cgroup", "0::/user.slice/gone.scope\n");
                }),
            ),
            (
                "a namespaced mount (cgroup.type at the top)",
                Box::new(|t| {
                    t.put("/sys/fs/cgroup/cgroup.type", "domain\n");
                }),
            ),
            (
                "two cgroup2 mounts",
                Box::new(|t| {
                    t.put(
                        "/proc/self/mountinfo",
                        &format!("{MOUNT_V2}{}", MOUNT_V2.replace("30 23", "31 23")),
                    );
                }),
            ),
            (
                "two v2 entries",
                Box::new(|t| {
                    t.put(
                        "/proc/self/cgroup",
                        "0::/user.slice\n0::/user.slice/run.scope\n",
                    );
                }),
            ),
            (
                "an escaped path",
                Box::new(|t| {
                    t.put("/proc/self/cgroup", "0::/user.slice/../run.scope\n");
                }),
            ),
            (
                "no v2 entry, no v1 cpu",
                Box::new(|t| {
                    t.put("/proc/self/cgroup", "4:memory:/\n");
                }),
            ),
        ];
        for (what, mutate) in unknown {
            let t = v2(&format!("v2-{}", what.len()));
            mutate(&t);
            let got = q(&t);
            assert_eq!(got.quota, Unknown, "{what}: {:?}", got.levels);
            assert!(got.why.is_some(), "{what}");
            assert!(
                got.json()
                    .starts_with("{\"state\":\"unknown\",\"cpus\":null"),
                "{what}"
            );
        }
        let h = "sys/fs/cgroup/cpu,cpuacct";
        let unknown_v1: Vec<(&str, Box<dyn Fn(&Fake)>)> = vec![
            (
                "no release_agent (not the hierarchy's root)",
                Box::new(move |t| {
                    std::fs::remove_file(t.0.join(format!("{h}/release_agent"))).unwrap();
                }),
            ),
            (
                "no cfs_quota_us at a level",
                Box::new(move |t| {
                    std::fs::remove_file(t.0.join(format!("{h}/job/cpu.cfs_quota_us"))).unwrap();
                }),
            ),
            (
                "a zero period",
                Box::new(move |t| {
                    t.put(&format!("/{h}/cpu.cfs_period_us"), "0\n");
                }),
            ),
            (
                "a quota of -2",
                Box::new(move |t| {
                    t.put(&format!("/{h}/job/cpu.cfs_quota_us"), "-2\n");
                }),
            ),
            (
                "two v1 cpu entries",
                Box::new(|t| {
                    t.put("/proc/self/cgroup", "3:cpu,cpuacct:/job\n2:cpu:/job\n");
                }),
            ),
            (
                "no v1 cpu mount",
                Box::new(|t| {
                    t.put("/proc/self/mountinfo", MOUNT_V2);
                }),
            ),
            (
                "a mount below the hierarchy's root",
                Box::new(|t| {
                    t.put(
                        "/proc/self/mountinfo",
                        &MOUNT_V1.replace("0:29 / ", "0:29 /other "),
                    );
                }),
            ),
        ];
        for (what, mutate) in unknown_v1 {
            let t = v1(&format!("v1-{}", what.len()));
            mutate(&t);
            let got = q(&t);
            assert_eq!(got.quota, Unknown, "{what}: {:?}", got.levels);
            assert_eq!(got.hierarchy, Some("v1"), "{what}");
        }
    }

    #[test]
    fn the_allowed_cpus_are_the_affinity_and_the_status_agreeing() {
        let t = Fake::new("allowed");
        t.put("/proc/self/status", "Name:\tab\nCpus_allowed_list:\t0-3\n");
        let r = t.root();
        assert_eq!(
            facts::allowed(&r, Ok(vec![0, 1, 2, 3])),
            Ok(vec![0, 1, 2, 3])
        );
        assert!(facts::allowed(&r, Ok(vec![0, 1]))
            .unwrap_err()
            .contains("disagree"));
        assert!(facts::allowed(&r, Err("no mask".into())).is_err());
        t.put("/proc/self/status", "Cpus_allowed_list:\t0-3,x\n");
        assert!(facts::allowed(&r, Ok(vec![0, 1, 2, 3])).is_err());
        assert_eq!(facts::cpu_list("0-3,6\n"), Some(vec![0, 1, 2, 3, 6]));
        for bad in ["", "3-1", "0,0", "a", "1-", " - "] {
            assert_eq!(facts::cpu_list(bad), None, "{bad:?}");
        }
        // the live process: whatever this machine is, the two sources agree
        let live = facts::allowed(&facts::Root::at("/"), facts::affinity());
        assert!(live.as_ref().is_ok_and(|v| !v.is_empty()), "{live:?}");
    }

    #[test]
    fn the_facts_line_is_null_with_why_where_a_fact_is_not_read() {
        let t = v2("line");
        t.put("/proc/self/status", "Cpus_allowed_list:\t0-3\n");
        for c in 0..4 {
            t.put(
                &format!("/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list"),
                if c % 2 == 0 { &"0,2"[..] } else { "1,3" },
            );
        }
        let l = facts::line(&t.root(), Ok(vec![0, 1, 2, 3]), false, true, "{}");
        assert!(l.starts_with("{\"facts\":\"ab env --facts/1\",\"cpus\":4,\"cpus_allowed\":[0,1,2,3],\"cores\":2,\"core_cpus\":[\"0,2\",\"1,3\"],\"cpu_quota\":{\"state\":\"unlimited\""), "{l}");
        assert!(
            l.ends_with("\"spin_threads\":0,\"perf_probed\":false,\"machine\":{}}"),
            "{l}"
        );
        std::fs::remove_file(t.0.join("sys/devices/system/cpu/cpu3/topology/thread_siblings_list"))
            .unwrap();
        let l = facts::line(&t.root(), Ok(vec![0, 1, 2, 3]), false, true, "{}");
        assert!(
            l.contains("\"cores\":null,\"core_cpus\":null,\"cores_why\":"),
            "{l}"
        );
        let l = facts::line(&t.root(), Ok(vec![0, 1]), false, true, "{}");
        assert!(
            l.contains("\"cpus\":null,\"cpus_allowed\":null,\"cpus_allowed_why\":"),
            "{l}"
        );
    }

    /// The passive path's witness, at run time and by its text. At run time: `facts::live`
    /// on this thread attempts no `perf_event_open` through ab's one wrapper
    /// (`machine::PERF_OPENS`) and starts no spin thread (`SPIN_SPAWNS`), while the active
    /// `env_line`, through the same counters, does both (the positive control). By its text:
    /// the module calls no counter, spawns no thread and spins nothing. Neither shows what a
    /// library call might do underneath (sysfs reads, `sched_getaffinity`): only ab's own
    /// counter and spin paths are witnessed
    #[test]
    fn the_facts_path_opens_no_counter_and_spawns_no_spin_thread() {
        let opens = || machine::PERF_OPENS.with(std::cell::Cell::get);
        let spins = || SPIN_SPAWNS.with(std::cell::Cell::get);
        let (o0, s0) = (opens(), spins());
        let l = facts::live();
        assert_eq!(
            (opens(), spins()),
            (o0, s0),
            "the passive path opened or spun: {l}"
        );
        assert!(l.contains("\"perf\":null,\"perf_why\":\"not probed"), "{l}");
        let active = env_line();
        assert!(
            opens() > o0,
            "the positive control opened nothing: {active}"
        );
        assert!(spins() > s0, "the positive control spun nothing: {active}");
        let src = include_str!("ab.rs");
        let start = src.find("\nmod facts {").expect("mod facts");
        let end = src.find("// (the end of mod facts").expect("its end");
        let body = &src[start..end];
        for banned in [
            "Perf::",
            "Perf {",
            "perf_event_open",
            "probe()",
            "fn open(",
            "thread::spawn",
            "spin(",
            "extend_env",
            "env_line",
        ] {
            assert!(!body.contains(banned), "mod facts names {banned}");
        }
    }

    /// The producer keeps every child's termination: `ab run` itself, its children stand-in
    /// scripts (ARM@EXE) that write a valid-looking record and then succeed, exit 17, or are
    /// killed by a signal, and one that writes nothing (the controls). Output before a
    /// failure is recorded with that failure, never as a success
    #[test]
    fn settle_at_parses_and_refuses() {
        let m = parse_settle_at("20=2,10=0.5").unwrap();
        assert_eq!(m.get(&20), Some(&2.0));
        assert_eq!(m.get(&10), Some(&0.5));
        assert!(parse_settle_at("").unwrap().is_empty());
        for bad in ["20", "x=2", "20=y", "0=2", "4=-1", "4=nan", "4=1,4=2"] {
            assert!(parse_settle_at(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_busy_observation_attributes_only_what_it_can() {
        let before = [(0, 100), (1, 100), (2, 100), (3, 100)];
        let after = [(0, 120), (1, 101), (2, 150), (3, 130)];
        // a 2-CPU run on 0 and 1: CPUs 2 and 3 are free, 3 holds the spinner (0.3 s)
        let o = BusyObs::of(0.5, 0.1, &before, &after, &[0, 1], 0.2, Some((3, 0.3)));
        assert_eq!(o.per_cpu, vec![(2, 0.5), (3, 0.0)]);
        // a 1-CPU run on CPU 0 that took 0.15 s of its 0.2 s: 0.05 s someone else's
        let o = BusyObs::of(0.2, 0.0, &before, &after, &[0], 0.15, None);
        assert!(
            (o.per_cpu[0].1 - 0.05).abs() < 1e-9 && o.per_cpu[0].0 == 0,
            "{o:?}"
        );
        assert_eq!(o.per_cpu.len(), 4);
    }

    #[test]
    fn the_busy_window_judges_and_keeps_two_seconds() {
        let obs = |span: f64, others: f64, cpu: Vec<(usize, f64)>| BusyObs {
            span,
            others_s: others,
            unseen_s: (others - cpu.iter().map(|c| c.1).sum::<f64>()).max(0.0),
            per_cpu: cpu,
        };
        let mut w = BusyWindow::default();
        assert_eq!(w.judge(1.5, Some(1)), Err("first run".into()));
        w.push(obs(0.5, 0.05, vec![(5, 0.0)]));
        // the 0.05 s no CPU accounts for counts as one CPU's: 0.1 of it
        assert_eq!(w.judge(1.5, Some(1)), Ok((0.1, 0.1)));
        // a busy other process: 1 core over a 0.5 s run, window 1 s
        w.push(obs(0.5, 0.5, vec![(5, 0.5)]));
        let r = w.judge(1.5, Some(2));
        assert_eq!(r.map(|x| (x.0 * 100.0).round()), Ok(55.0));
        // that CPU busy half the window or more: sample
        w.push(obs(0.25, 0.25, vec![(5, 0.25)]));
        assert!(w.judge(1.5, Some(1)).is_err());
        // many runnable now: sample, however quiet the window
        let mut q = BusyWindow::default();
        q.push(obs(1.0, 0.0, vec![]));
        assert!(q.judge(1.5, Some(4)).is_ok(), "three others is twice 1.5");
        assert!(q.judge(1.5, Some(5)).unwrap_err().contains("runnable"));
        assert!(q.judge(1.5, None).is_ok());
        // the window drops its oldest runs while the rest still cover 2 s
        let mut k = BusyWindow::default();
        for _ in 0..10 {
            k.push(obs(0.5, 0.0, vec![]));
        }
        assert_eq!(k.len(), 4);
        assert!((k.span() - 2.0).abs() < 1e-9);
        k.push(obs(0.0, 0.0, vec![]));
        assert_eq!(k.len(), 4, "a run without a span is not an observation");
        k.clear();
        assert!(k.judge(1.5, None).is_err());
        // an unpinned or full-width run attributes no CPU: one core of others over the
        // window (a competitor sharing the run's CPUs) must sample, as the 2 s sample would
        // (review of #3631, B1: it passed as 1.0 <= 1.5 cores)
        let mut u = BusyWindow::default();
        u.push(obs(1.0, 1.0, vec![]));
        u.push(obs(1.0, 1.0, vec![]));
        assert!(u.judge(1.5, Some(1)).unwrap_err().contains("one CPU 1.00"));
        // a quiet unpinned window still passes
        let mut v = BusyWindow::default();
        v.push(obs(2.0, 0.1, vec![]));
        assert!(v.judge(1.5, Some(1)).is_ok());
    }

    #[test]
    fn a_competitor_on_the_runs_own_cpus_is_seen() {
        // a 4-CPU pinned run on 0-3 of 8; a busy loop on CPU 2 takes 0.5 s of its 0.5 s span.
        // The free CPUs are quiet, so only the remainder no CPU accounts for shows it
        let before: Vec<(usize, u64)> = (0..8).map(|c| (c, 100)).collect();
        let after: Vec<(usize, u64)> = (0..8).map(|c| (c, if c < 4 { 150 } else { 100 })).collect();
        let o = BusyObs::of(0.5, 0.5, &before, &after, &[0, 1, 2, 3], 1.5, None);
        assert_eq!(o.per_cpu.len(), 4);
        assert!((o.unseen_s - 0.5).abs() < 1e-9, "{o:?}");
        let mut w = BusyWindow::default();
        for _ in 0..4 {
            w.push(o.clone());
        }
        assert!(w.judge(1.5, Some(1)).is_err());
        // unpinned (mask = every CPU): nothing attributable, all of it unseen
        let o = BusyObs::of(
            0.5,
            0.5,
            &before,
            &after,
            &(0..8).collect::<Vec<_>>(),
            1.5,
            None,
        );
        assert!(o.per_cpu.is_empty() && (o.unseen_s - 0.5).abs() < 1e-9);
    }

    #[test]
    fn settle_zero_samples_only_before_the_first_run() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ab-settle0-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("quick");
        std::fs::write(
            &p,
            format!("#!/bin/sh\nif [ \"$1\" = validate ]; then echo '{VALIDATE_PARALLEL}'; exit 0; fi\nsleep 0.3\necho '{{\"wall\":0.3,\"cpu\":0.0,\"rss_kb\":1,\"out\":3,\"hash\":\"0123456789abcdef\"}}'\n"),
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let corpus = dir.join("c.bz2");
        std::fs::write(&corpus, b"BZh9").unwrap();
        let out = dir.join("runs.jsonl");
        let arm = format!("quick@{}", p.display());
        let args: Vec<String> = [
            out.to_str().unwrap(),
            "--arms",
            &arm,
            "--threads",
            "2,3",
            "--rounds",
            "4",
            "--max-busy",
            "64",
            "--settle",
            "0",
            "--settle-at",
            "3=0.1",
            corpus.to_str().unwrap(),
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let t = Instant::now();
        run(&args, false);
        let took = t.elapsed().as_secs_f64();
        let text = std::fs::read_to_string(&out).unwrap();
        let kinds: Vec<(String, String)> = text
            .lines()
            .map(|l| {
                (
                    l.split("\"threads\":")
                        .nth(1)
                        .unwrap()
                        .split(',')
                        .next()
                        .unwrap()
                        .to_string(),
                    l.split("\"gate\":{\"kind\":\"")
                        .nth(1)
                        .unwrap()
                        .split('"')
                        .next()
                        .unwrap()
                        .to_string(),
                )
            })
            .collect();
        // two seconds' sample before the first run, then none at 2 threads; 3 threads'
        // settle of 0.1 s samples (as any settle above 0 does) before each of its runs
        assert_eq!(kinds[0], ("2".into(), "sample".into()), "{text}");
        for (t, k) in &kinds[1..] {
            assert_eq!(k, if t == "3" { "sample" } else { "window" }, "{text}");
        }
        assert!(text.contains("\"settle_s\":0.1"), "{text}");
        // The bound excludes the time each gate spent waiting for other processes to go
        // quiet (each row's waited_s, which leaves out the sampling itself, rounded to the
        // second, so half a second of slack per row): on a busy test runner that wait can
        // be tens of seconds, and it is not what this test is about. A settle of 0 that
        // still sampled 2 s before every run would add 14 s, far beyond the slack.
        let waited: f64 = text
            .lines()
            .map(|l| {
                l.split("\"waited_s\":")
                    .nth(1)
                    .unwrap()
                    .split(',')
                    .next()
                    .unwrap()
                    .parse::<f64>()
                    .unwrap()
            })
            .sum();
        let rows = text.lines().count() as f64;
        assert_eq!(rows, 8.0, "{text}");
        let slack = 0.5 * rows;
        assert!(
            took - waited < 2.0 + 8.0 * 0.3 + 4.0 * 0.1 + 1.5 + slack,
            "{took} s, {waited} s of it waiting for other processes"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_run_records_each_childs_termination() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ab-term-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let rec = r#"echo '{"wall":0.5,"cpu":0.5,"rss_kb":1,"out":3,"hash":"0123456789abcdef"}'"#;
        let mut arms = Vec::new();
        for (name, tail) in [
            ("ok", format!("{rec}\nexit 0")),
            ("seventeen", format!("{rec}\nexit 17")),
            ("killed", format!("{rec}\nkill -KILL $$")),
            ("empty", "exit 0".to_string()),
        ] {
            let p = dir.join(name);
            std::fs::write(
                &p,
                format!("#!/bin/sh\nif [ \"$1\" = validate ]; then echo '{VALIDATE_PARALLEL}'; exit 0; fi\n{tail}\n"),
            )
            .unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            arms.push(format!("{name}@{}", p.display()));
        }
        let corpus = dir.join("c.bz2");
        std::fs::write(&corpus, b"BZh9").unwrap();
        let out = dir.join("runs.jsonl");
        let args: Vec<String> = [
            out.to_str().unwrap(),
            "--arms",
            &arms.join(","),
            "--threads",
            "2",
            "--rounds",
            "1",
            "--max-busy",
            "64",
            "--settle",
            "0.2",
            corpus.to_str().unwrap(),
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        run(&args, false);
        let text = std::fs::read_to_string(&out).unwrap();
        let by = |arm: &str| {
            text.lines()
                .find(|l| l.contains(&format!("\"arm\":\"{arm}@")))
                .unwrap_or_else(|| panic!("no {arm} record in {text}"))
                .to_string()
        };
        let ok = by("ok");
        assert!(ok.contains("\"termination\":\"success\""), "{ok}");
        assert!(ok.contains("\"hash\":\"0123456789abcdef\""), "{ok}");
        let r = by("seventeen");
        assert!(r.contains("\"termination\":\"exit 17\""), "{r}");
        assert!(
            r.contains("\"hash\":\"0123456789abcdef\""),
            "its output kept beside: {r}"
        );
        let r = by("killed");
        assert!(r.contains("\"termination\":\"signal 9\""), "{r}");
        assert!(r.contains("\"hash\":\"0123456789abcdef\""), "{r}");
        let r = by("empty");
        assert!(r.contains("\"termination\":\"success\""), "{r}");
        assert!(r.contains("\"broken\":1"), "{r}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cpu_lists() {
        assert_eq!(cpu_list("0-3,6\n"), vec![0, 1, 2, 3, 6]);
        assert_eq!(cpu_list("5"), vec![5]);
        assert_eq!(cpu_list(""), Vec::<usize>::new());
    }

    #[test]
    fn spread_takes_one_cpu_a_core() {
        // CI's runners: 4 CPUs on 2 cores, siblings 0-1 | 2-3
        let sib = |c: usize| Some(if c < 2 { vec![0, 1] } else { vec![2, 3] });
        let cores = group(&[0, 1, 2, 3], sib);
        assert_eq!(cores, vec![vec![0, 1], vec![2, 3]]);
        assert_eq!(spread_list(&cores, 2).as_deref(), Some("0,2"));
        // more threads than cores, or one thread: unpinned (1 thread has its own pin)
        assert_eq!(spread_list(&cores, 4), None);
        assert_eq!(spread_list(&cores, 1), None);
        // siblings interleaved (0,4 | 1,5 | ...), as many Intel parts number them
        let sib = |c: usize| Some(vec![c % 4, c % 4 + 4]);
        let cores = group(&(0..8).collect::<Vec<_>>(), sib);
        assert_eq!(spread_list(&cores, 4).as_deref(), Some("0,1,2,3"));
        // a CPU set that allows one sibling of each core
        let cores = group(&[0, 2], |c| {
            Some(if c < 2 { vec![0, 1] } else { vec![2, 3] })
        });
        assert_eq!(cores, vec![vec![0], vec![2]]);
        // siblings unreadable: each CPU a core of its own
        assert_eq!(group(&[0, 1], |_| None), vec![vec![0], vec![1]]);
    }

    #[test]
    fn cores_takes_every_cpu_of_the_first_cores() {
        // the i9: 10 cores, siblings c and c + 10
        let cores = group(&(0..20).collect::<Vec<_>>(), |c| {
            Some(vec![c % 10, c % 10 + 10])
        });
        assert_eq!(
            cores_list(&cores, 4).as_deref(),
            Some("0,10,1,11,2,12,3,13")
        );
        assert_eq!(cpu_list(&cores_list(&cores, 10).unwrap()).len(), 20);
        assert_eq!(cores_list(&cores, 11), None);
        assert_eq!(cores_list(&cores, 0), None);
        let map = parse_cores("4=4,8=4,10=10").unwrap();
        assert_eq!(
            map.into_iter().collect::<Vec<_>>(),
            [(4, 4), (8, 4), (10, 10)]
        );
        for bad in ["", "4", "4=", "x=4", "0=4", "4=0"] {
            assert!(parse_cores(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_concat_input_is_its_members_in_order() {
        let dir = std::env::temp_dir().join(format!("ab-concat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.bin"), dir.join("b.bin"));
        std::fs::write(&a, b"one").unwrap();
        std::fs::write(&b, b"two").unwrap();
        let d = dir.join("x.concat");
        let lines = format!("{}\n\n{}\n{}\n", a.display(), b.display(), a.display());
        std::fs::write(&d, lines).unwrap();
        let d = d.to_str().unwrap();
        let streamed = |p: &str| -> std::io::Result<Vec<u8>> {
            let mut out = Vec::new();
            open_input(p)?.read_to_end(&mut out)?;
            Ok(out)
        };
        assert_eq!(streamed(d).unwrap(), b"onetwoone");
        // a plain file is itself, a .concat of nothing or of a .concat refused
        assert_eq!(streamed(a.to_str().unwrap()).unwrap(), b"one");
        let empty = dir.join("e.concat");
        std::fs::write(&empty, "\n").unwrap();
        assert!(streamed(empty.to_str().unwrap()).is_err());
        let nested = dir.join("n.concat");
        std::fs::write(&nested, format!("{d}\n")).unwrap();
        assert!(streamed(nested.to_str().unwrap()).is_err());
        // an arm that reads its input whole never joins one (inside its timed region): it
        // fails, naming the .concat
        let mut h = Hash::new();
        let e = decode(Decoder::Whole, 2, d, &mut h, &|| ()).unwrap_err();
        assert!(e.contains("one prepared file"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_route_suffix_names_the_dispatch() {
        assert_eq!(route_of("mibz2+general"), ("mibz2", Some(1)));
        assert_eq!(
            route_of("mibz2-whole+older"),
            ("mibz2-whole", Some(usize::MAX))
        );
        assert_eq!(route_of("mibz2-whole"), ("mibz2-whole", None));
        for name in ["mibz2+general", "mibz2-whole+older", "mibz2-inmem+general"] {
            let arm: Arm = name.parse().unwrap();
            let base: Arm = route_of(name).0.parse().unwrap();
            assert_eq!(arm, base, "{name}");
        }
        assert!("lbzip2+general".parse::<Arm>().is_err());
        assert!("mibz2+fast".parse::<Arm>().is_err());
    }

    #[test]
    fn hold_auto_avoids_the_decoders_cores() {
        // the i9: 10 cores, siblings c and c + 10
        let cores = group(&(0..20).collect::<Vec<_>>(), |c| {
            Some(vec![c % 10, c % 10 + 10])
        });
        let spread = |t: usize| cpu_list(&spread_list(&cores, t).unwrap());
        // 4 threads spread on cores 0-3: the last free core's last CPU
        assert_eq!(pick_hold(&cores, &spread(4)), Some((19, false)));
        // 10 threads on every core: no free core, so a sibling, the overlap reported
        assert_eq!(pick_hold(&cores, &spread(10)), Some((19, true)));
        // a 1-thread run pinned to CPU 1
        assert_eq!(pick_hold(&cores, &[1]), Some((19, false)));
        // a decoder on core 9's CPU 19 alone: its sibling 9 is on the same core
        assert_eq!(pick_hold(&cores, &[19]), Some((18, false)));
        // unpinned (every CPU): the last, overlapping
        assert_eq!(
            pick_hold(&cores, &(0..20).collect::<Vec<_>>()),
            Some((19, true))
        );
        // CI's 4 CPUs on 2 cores, 2 threads spread on 0,2: no free core; 3, 2's sibling
        let ci = group(&[0, 1, 2, 3], |c| {
            Some(if c < 2 { vec![0, 1] } else { vec![2, 3] })
        });
        assert_eq!(pick_hold(&ci, &[0, 2]), Some((3, true)));
        assert_eq!(pick_hold(&ci, &[1]), Some((3, false)));
        assert_eq!(pick_hold(&[], &[]), None);
        // an explicit CPU: its core against the decoder's CPUs
        assert!(hold_overlaps(19, &[9, 19], &[9]));
        assert!(hold_overlaps(3, &[], &[3]));
        assert!(!hold_overlaps(19, &[9, 19], &[0, 1, 2]));
    }

    #[test]
    fn prespin_spins_every_cpu_until_its_deadline_and_leaves_nothing() {
        let mine: Vec<usize> = cores().iter().flatten().copied().collect();
        let (spun, failed, wall) = prespin(&mine, 40);
        assert_eq!(spun, mine.len());
        assert_eq!(
            failed, 0,
            "every CPU of this process's own set can be pinned to"
        );
        assert!(wall >= 0.040, "the spin lasts its deadline: {wall}");
        // (its threads are joined before it returns; a joined thread's /proc entry can outlast
        // the join briefly, so `soon`, as the held spinner's test)
        let left = || {
            std::fs::read_dir("/proc/self/task")
                .unwrap()
                .flatten()
                .filter(|e| {
                    std::fs::read_to_string(e.path().join("comm"))
                        .is_ok_and(|c| c.trim() == "prespin")
                })
                .count()
        };
        assert!(soon(|| left() == 0), "{} prespin threads left", left());
        // (none at all: an empty set returns at once)
        let (spun, failed, _) = prespin(&[], 40);
        assert_eq!((spun, failed), (0, 0));
    }

    /// The held spinners among this process's threads now
    fn spinners() -> usize {
        std::fs::read_dir("/proc/self/task")
            .unwrap()
            .flatten()
            .filter(|e| {
                std::fs::read_to_string(e.path().join("comm"))
                    .is_ok_and(|c| c.trim() == "held-spinner")
            })
            .count()
    }

    /// Whether thread `tid` of this process is still there
    fn alive(tid: u32) -> bool {
        std::path::Path::new(&format!("/proc/self/task/{tid}")).exists()
    }

    /// Whether `cond` holds within 2 s. A joined thread's /proc entry can outlast the join
    /// briefly (the join returns when the kernel clears its tid, before its task is released)
    fn soon(cond: impl Fn() -> bool) -> bool {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_secs(2) {
            if cond() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        cond()
    }

    #[test]
    fn held_spinner_starts_holds_and_stops() {
        // (one test, so the tests' own threads don't come and go between its readings)
        let cores = cores();
        let mine: Vec<usize> = cores.iter().flatten().copied().collect();
        let (cpu, _) = pick_hold(&cores, &mine[..1]).unwrap();
        assert_eq!(spinners(), 0);
        let h = Held::start(cpu, true, false).expect("the spinner holds a CPU it may use");
        let tid = h.tid;
        assert!(alive(tid));
        let comm = std::fs::read_to_string(format!("/proc/self/task/{tid}/comm")).unwrap();
        assert_eq!(comm.trim(), "held-spinner");
        let status = std::fs::read_to_string(format!("/proc/self/task/{tid}/status")).unwrap();
        let allowed = status
            .lines()
            .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))
            .map(cpu_list)
            .unwrap();
        assert_eq!(allowed, vec![cpu]);
        // it spins: its CPU grows while it is held, and the gate takes it off its CPU
        let t0 = h.ticks();
        let (busy, _, raw) = others_busy(0.3, Some(&h));
        let (raw_busy, _) = raw.expect("the raw readings beside the accounted ones");
        assert!(h.ticks() > t0, "the spinner ran");
        assert!(busy <= raw_busy);
        assert!(h.facts().contains(&format!("\"cpu\":{cpu},\"auto\":true")));
        let spun = h.stop();
        // (only that its CPU was read: how much it gets depends on the runner's load)
        assert!(spun > 0.0, "its own CPU, {spun} s");
        assert!(soon(|| !alive(tid)), "stopped and joined");
        assert!(soon(|| spinners() == 0), "no thread left behind");

        // a failing child (it exits 1) under the spinner: stopped after the reap, as `run`
        let h = Held::start(cpu, false, false).unwrap();
        let tid = h.tid;
        let st = std::process::Command::new("sh")
            .args(["-c", "exit 1"])
            .status()
            .unwrap();
        assert!(!st.success());
        assert!(alive(tid), "held until the child is reaped");
        h.stop();
        assert!(soon(|| !alive(tid)));

        // an error or a panic while it is held: dropped, so stopped and joined
        let tid = std::panic::catch_unwind(|| {
            let h = Held::start(cpu, false, false).unwrap();
            let tid = h.tid;
            assert!(alive(tid));
            std::panic::panic_any(tid);
        })
        .unwrap_err()
        .downcast::<u32>()
        .map(|b| *b)
        .unwrap();
        assert!(soon(|| !alive(tid)), "the unwind stopped it");
        assert!(soon(|| spinners() == 0), "no thread left behind");

        // a CPU it may not run on: refused, and nothing left running
        assert!(Held::start(4096, false, false).is_err());
        let not_allowed = (0..1024).find(|c| !mine.contains(c)).unwrap();
        assert!(Held::start(not_allowed, false, false).is_err());
        assert!(soon(|| spinners() == 0), "no thread left behind");
    }
}

#[cfg(test)]
mod bench_text_tests {
    use super::*;

    fn sha(data: &[u8]) -> String {
        let mut s = Sha256::new();
        s.update(data);
        s.hex()
    }

    /// `ab gen`'s text is the pinned tree's, the same bytes at every commit: one copy and
    /// scales 4, 8 and 16 by size and SHA-256, the rest of the set as the tests'. Needs the
    /// pinned commit's objects (a full clone, as the bench's): elsewhere it says so and
    /// passes, unless `MIBZ2_BENCH_TEXT_REQUIRED=1`.
    #[test]
    fn bench_text_is_the_pinned_tree() {
        let root = env!("CARGO_MANIFEST_DIR");
        let one = match common::pinned_text_one(root) {
            Ok(one) => one,
            Err(why) => {
                let required = std::env::var("MIBZ2_BENCH_TEXT_REQUIRED").is_ok_and(|v| v == "1");
                assert!(!required, "the pinned text is unreadable: {why}");
                eprintln!("skipped: the pinned text is unreadable here ({why})");
                return;
            }
        };
        let want = "39317a557a73c7e0975f8bafa2d8d44e06f0449320beba3ac2571519ed40e7a3";
        assert_eq!((one.len(), sha(&one).as_str()), (7_937_675, want));
        for (scale, len, want) in [
            (
                4,
                15_875_364,
                "d28ec6335b295c0d30ce119b3a12d5979c6f14f61e2ee1cdb8fedf399b20d21a",
            ),
            (
                8,
                31_750_742,
                "9a0864f77bc3111278e464de52c63b469c4892bf5826a8bf4ed2d675fb0a17c4",
            ),
            (
                16,
                55_563_809,
                "e2cefd25c70c715423c4f286c83a0a156fd11193c4cf2818688bb12220457d03",
            ),
        ] {
            let text = common::repeated_text(&one, scale);
            assert_eq!(
                (text.len(), sha(&text).as_str()),
                (len, want),
                "scale {scale}"
            );
        }
        let (bench, source) = common::bench_corpora(1);
        assert!(source.is_ok(), "{source:?}");
        let tests = common::corpora(1);
        assert_eq!(bench[0], ("text", common::repeated_text(&one, 1)));
        assert_eq!(bench[1..], tests[1..]);
    }
}
