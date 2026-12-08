#![forbid(unsafe_code)]
//! `u9u10-child`: an `ab child`-compatible process for #2499's composed Open arms, so the
//! cooperative lifecycle's prepared `ab run` driver can measure them as `ARM@coop-arm.sh`
//! beside its own in-process `mibz2` arm (bench/cooperative/LIFECYCLE.md section 7).
//!
//! `u9u10-child child ARM THREADS FILE` decodes FILE (read whole, as every probe arm does)
//! and prints one JSON record with ab's fields: `wall` (decode + hash, seconds; the read
//! is `read_s`),
//! `cpu` (this process's user + system time), `rss_kb` (VmHWM of this process image),
//! `out`, and `hash` (examples/ab.rs `Hash`, identical bytes give ab's hash), `err`/`err_kind`.
//! `verify` and `malformed` are untimed local checks. The decoders are the frozen probe
//! crate's (vendored in zmcd-live/ with one liveness fix in pool.rs; see REGISTRATION.md);
//! this file adds no unsafe code.

use std::sync::Arc;
use std::time::Instant;

use zero_memset_clamped_direct_open::{decode_arm_sink_arc, find_arm, ArmSpec, Sha256};

/// The registered arm names and the probe arm each runs. `C0_ship_AA` is the A/A control:
/// the same shipped decoder under a second name, so its paired ratio to `C0_ship` measures
/// the harness's own noise and any position bias.
const WATCHDOG_S: u64 = 120;

const ARMS: &[(&str, &str)] = &[
    ("C0_ship", "C0_ship"),
    ("C0_ship_AA", "C0_ship"),
    ("C3_2485_m3_ovl", "C3_2485_m3_ovl"),
    ("C4_2487_v7_smart", "C4_2487_v7_smart"),
    ("U9_ovl_clamped_aos6_L16", "U9_ovl_clamped_aos6_L16"),
    ("U10_ovl_clamped_aos4_L16", "U10_ovl_clamped_aos4_L16"),
];

fn arm(name: &str) -> Option<ArmSpec> {
    ARMS.iter()
        .find(|(n, _)| *n == name)
        .and_then(|(_, p)| find_arm(p))
}

/// examples/ab.rs `Hash`, verbatim in effect: 4 lanes of a multiply-rotate over 8-byte
/// words, the same however the bytes are cut.
struct Hash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
}

// (kept as examples/ab.rs writes it, so the hash is ab's by construction)
#[allow(clippy::chunks_exact_to_as_chunks)]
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

/// user + system CPU seconds of this process (all its threads, live and exited), from
/// /proc/self/stat; Linux's USER_HZ is 100 on every architecture this runs on
fn cpu_seconds() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // fields after the command's closing parenthesis: state is field 3; utime 14, stime 15
    let rest = s.rsplit_once(')').map_or("", |x| x.1);
    let f: Vec<&str> = rest.split_whitespace().collect();
    let tick = |i: usize| f.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    (tick(11) + tick(12)) as f64 / 100.0
}

/// peak resident set of this process image (VmHWM, KiB): reset at exec, so the shim's own
/// shell never counts
fn vm_hwm_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

struct Outcome {
    out: u64,
    hash: String,
    sha: Option<String>,
    err: Option<String>,
}

fn decode(spec: ArmSpec, data: &Arc<[u8]>, threads: usize, sha: bool) -> Outcome {
    let mut h = Hash::new();
    let mut s = sha.then(Sha256::new);
    let res = decode_arm_sink_arc(spec, data, threads, false, |b| {
        h.update(b);
        if let Some(s) = &mut s {
            s.update(b);
        }
    });
    Outcome {
        out: h.n,
        hash: h.finish(),
        sha: s.map(Sha256::finalize_hex),
        err: res.err().map(|k| format!("{k:?}")),
    }
}

fn child(name: &str, threads: usize, path: &str) {
    let Some(spec) = arm(name) else {
        eprintln!("u9u10-child: unknown arm {name}");
        std::process::exit(2);
    };
    // (a backstop: a decode that has not finished in WATCHDOG_S exits nonzero, so a liveness
    // fault fails one run in the record instead of stalling the unattended runner)
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(WATCHDOG_S));
        eprintln!("u9u10-child: watchdog: no result after {WATCHDOG_S} s");
        std::process::exit(3);
    });
    let t0 = Instant::now();
    let data: Arc<[u8]> = match std::fs::read(path) {
        Ok(v) => v.into(),
        Err(e) => {
            eprintln!("u9u10-child: {path}: {e}");
            std::process::exit(2);
        }
    };
    let read_s = t0.elapsed().as_secs_f64();
    // (wall is the decode and hash alone: the whole-file read, identical for every probe
    // arm, would only dilute their ratios; it is reported apart as read_s)
    let t1 = Instant::now();
    let o = decode(spec, &data, threads, false);
    let wall = t1.elapsed().as_secs_f64();
    let cpu = cpu_seconds();
    let rss = vm_hwm_kb();
    let (err_kind, err) = match &o.err {
        Some(k) => {
            let k = k.replace(['"', '\\'], "'");
            (format!("\"{k}\""), k)
        }
        None => ("null".to_string(), String::new()),
    };
    let head = std::env::var("U9U10_BUILD_HEAD").unwrap_or_default();
    println!(
        "{{\"wall\":{wall:.4},\"cpu\":{cpu:.4},\"rss_kb\":{rss},\"out\":{},\"hash\":\"{}\",\"threads_busy\":{threads},\"thread_cpu\":\"\",\"runq_s\":0.0000,\"sampler_s\":0.0000,\"sampler_cpus\":\"none\",\"read_s\":{read_s:.4},\"probe_arm\":\"{}\",\"build_head\":\"{head}\",\"schema\":\"ab-child/2\",\"err_kind\":{err_kind},\"err_block\":null,\"sha256\":null,\"err\":\"{err}\"}}",
        o.out, o.hash, spec.name
    );
}

/// Untimed: every arm at every thread count, full output SHA-256 and ab hash equal
fn verify(threads: &[usize], files: &[String]) -> bool {
    let mut ok = true;
    for path in files {
        let data: Arc<[u8]> = std::fs::read(path).expect("corpus").into();
        let mut want: Option<(String, String, u64)> = None;
        for &t in threads {
            for (name, _) in ARMS {
                let o = decode(arm(name).unwrap(), &data, t, true);
                let got = (o.sha.clone().unwrap(), o.hash.clone(), o.out);
                let same = o.err.is_none() && want.as_ref().is_none_or(|w| *w == got);
                ok &= same;
                println!(
                    "{path}\t{name}\tt={t}\tout={}\tsha256={}\thash={}\terr={}\t{}",
                    o.out,
                    got.0,
                    o.hash,
                    o.err.as_deref().unwrap_or("-"),
                    if same { "OK" } else { "MISMATCH" }
                );
                want.get_or_insert(got);
            }
        }
    }
    ok
}

/// Untimed: malformed variants of a corpus (truncations and single-bit flips at spread
/// offsets); every arm must end exactly as `C0_ship` does (same error kind, or the same
/// complete output)
fn malformed(threads: &[usize], path: &str) -> bool {
    let base = std::fs::read(path).expect("corpus");
    let n = base.len();
    let mut cases: Vec<(String, Vec<u8>)> = Vec::new();
    for frac in [0.0, 0.001, 0.25, 0.5, 0.75, 0.9999] {
        let k = ((n as f64) * frac) as usize;
        cases.push((format!("trunc@{k}"), base[..k.max(1)].to_vec()));
    }
    for (i, off) in [4usize, 10, 13, 40, n / 3, n / 2, n - 12, n - 3]
        .into_iter()
        .enumerate()
    {
        let mut v = base.clone();
        v[off.min(n - 1)] ^= 1 << (i % 8);
        cases.push((format!("flip@{off}"), v));
    }
    let mut ok = true;
    for (label, bytes) in cases {
        let data: Arc<[u8]> = bytes.into();
        for &t in threads {
            let reference = decode(arm("C0_ship").unwrap(), &data, t, false);
            for (name, _) in ARMS {
                let o = decode(arm(name).unwrap(), &data, t, false);
                let same = match (&reference.err, &o.err) {
                    (Some(a), Some(b)) => a == b,
                    (None, None) => o.hash == reference.hash && o.out == reference.out,
                    _ => false,
                };
                ok &= same;
                println!(
                    "{label}\t{name}\tt={t}\t{}\t{}",
                    o.err.as_deref().unwrap_or("ok"),
                    if same { "OK" } else { "DIFFERS" }
                );
            }
        }
    }
    ok
}

fn list(s: &str) -> Vec<usize> {
    s.split(',')
        .map(|x| x.parse().expect("thread count"))
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("child") if args.len() == 4 => {
            child(&args[1], args[2].parse().expect("threads"), &args[3])
        }
        Some("verify") if args.len() >= 3 => {
            let ok = verify(&list(&args[1]), &args[2..]);
            println!("VERIFY {}", if ok { "PASS" } else { "FAIL" });
            std::process::exit(!ok as i32);
        }
        Some("malformed") if args.len() == 3 => {
            let ok = malformed(&list(&args[1]), &args[2]);
            println!("MALFORMED {}", if ok { "PASS" } else { "FAIL" });
            std::process::exit(!ok as i32);
        }
        Some("arms") => {
            for (name, probe) in ARMS {
                println!("{name}\t{probe}");
            }
        }
        _ => {
            eprintln!(
                "usage: u9u10-child child ARM THREADS FILE | verify T1,T2 FILE.. | malformed T1,T2 FILE | arms"
            );
            std::process::exit(2);
        }
    }
}
