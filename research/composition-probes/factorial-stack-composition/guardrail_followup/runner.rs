//! High-precision guardrail follow-up harness for `arm15_RBSM` vs `arm00_BASE`.
//!
//! Separates `file_mult` (exact stream multiplicity, e.g. 8 for `runs x8` and `pattern x8`) from
//! `inner_reps` (back-to-back decodes inside one timed window or `perf stat` pass) so short
//! corpora get longer timed samples and unmultiplexed counters on the exact same stream.
//!
//! Modes:
//!   --check <threads> <file> [file_mult]
//!   --malformed <threads> <file>
//!   --bench <threads> <file> <file_mult> <inner_reps>
//!   --stat <threads> <file> <file_mult> <stat_reps>

use mibz2::pooled::par_fused::decode_into_with_stats;
use std::fs;
use std::sync::Arc;
use std::time::Instant;

struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    len: usize,
    total_bits: u64,
}

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Sha256 {
    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0u8; 64],
            len: 0,
            total_bits: 0,
        }
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K256[i])
                .wrapping_add(w[i]);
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
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bits = self.total_bits.wrapping_add((data.len() as u64) * 8);
        if self.len > 0 {
            let take = (64 - self.len).min(data.len());
            self.buf[self.len..self.len + take].copy_from_slice(&data[..take]);
            self.len += take;
            data = &data[take..];
            if self.len == 64 {
                Self::compress(&mut self.state, &self.buf);
                self.len = 0;
            }
        }
        while data.len() >= 64 {
            let mut blk = [0u8; 64];
            blk.copy_from_slice(&data[..64]);
            Self::compress(&mut self.state, &blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.len = data.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        let bits = self.total_bits;
        self.buf[self.len] = 0x80;
        self.len += 1;
        if self.len > 56 {
            self.buf[self.len..64].fill(0);
            Self::compress(&mut self.state, &self.buf);
            self.len = 0;
        }
        self.buf[self.len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bits.to_be_bytes());
        Self::compress(&mut self.state, &self.buf);
        let mut out = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write;
            let _ = write!(&mut out, "{word:08x}");
        }
        out
    }
}

#[repr(C)]
#[derive(Default)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14],
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

fn cpu_seconds() -> f64 {
    let mut r = Rusage::default();
    // SAFETY: plain LP64 struct rusage out-parameter populated by the Linux kernel.
    let rc = unsafe { getrusage(0, &mut r) };
    assert_eq!(rc, 0, "getrusage(RUSAGE_SELF) failed");
    let tv = |t: [i64; 2]| t[0] as f64 + t[1] as f64 * 1e-6;
    tv(r.utime) + tv(r.stime)
}

fn peak_kib() -> u64 {
    let text = fs::read_to_string("/proc/self/status").unwrap();
    let line = text.lines().find(|s| s.starts_with("VmHWM:")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn decode_once<const HASH: bool>(
    data: &[u8],
    threads: usize,
) -> Result<(usize, u64, bool, String), String> {
    let mut bytes = 0usize;
    let mut hasher = Sha256::new();
    let stats = decode_into_with_stats(data, threads, |s| {
        bytes += s.len();
        if HASH {
            hasher.update(s);
        }
    })
    .map_err(|e| format!("{:?}", e.kind))?;
    let hex = if HASH {
        hasher.finalize_hex()
    } else {
        String::new()
    };
    Ok((bytes, stats.blocks_delivered, stats.fallback, hex))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!(
            "usage: guardrail_followup_e2e <mode> <threads> <file> [file_mult] [inner_or_stat_reps]"
        );
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let threads: usize = args[2].parse().expect("threads");
    let path = &args[3];
    let file_mult: usize = args
        .get(4)
        .map(|s| s.parse().expect("file_mult"))
        .unwrap_or(1);
    let inner_reps: usize = args
        .get(5)
        .map(|s| s.parse().expect("inner_reps"))
        .unwrap_or(1);
    assert!(file_mult >= 1, "file_mult must be >= 1");
    assert!(inner_reps >= 1, "inner_reps must be >= 1");

    let raw = fs::read(path).expect("read input");
    let data: Arc<[u8]> = if file_mult == 1 {
        raw.into()
    } else {
        raw.repeat(file_mult).into()
    };

    match mode {
        "--check" => match decode_once::<true>(&data, threads) {
            Ok((bytes, blocks, fallback, hex)) => {
                println!("{hex} {bytes} {blocks} {}", usize::from(fallback));
            }
            Err(e) => {
                eprintln!("ERR {e}");
                std::process::exit(1);
            }
        },
        "--malformed" => match decode_once::<true>(&data, threads) {
            Ok((bytes, _blocks, _fallback, hex)) => {
                println!("OK {hex} {bytes}");
            }
            Err(e) => {
                println!("ERR {e}");
            }
        },
        "--bench" => {
            let warm = decode_once::<false>(&data, threads).expect("warm decode failed");
            let c0 = cpu_seconds();
            let t0 = Instant::now();
            for _ in 0..inner_reps {
                let r = decode_once::<false>(&data, threads).expect("timed decode failed");
                assert_eq!(warm.0, r.0);
                assert_eq!(warm.1, r.1);
                assert_eq!(warm.2, r.2);
            }
            let total_wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let wall_ms = total_wall_ms / (inner_reps as f64);
            let cpu_s = (cpu_seconds() - c0).max(1e-6);
            let rss_kb = peak_kib();
            let verified = decode_once::<true>(&data, threads).expect("verify decode failed");
            assert_eq!(warm.0, verified.0);
            assert_eq!(warm.1, verified.1);
            assert_eq!(warm.2, verified.2);
            println!(
                r#"{{"wall_ms":{wall_ms:.6},"total_wall_ms":{total_wall_ms:.6},"inner_reps":{inner_reps},"file_mult":{file_mult},"cpu_s":{cpu_s:.6},"rss_kb":{rss_kb},"bytes":{},"blocks":{},"fallback":{},"sha256":"{}"}}"#,
                verified.0,
                verified.1,
                if verified.2 { "true" } else { "false" },
                verified.3
            );
        }
        "--stat" => {
            let warm = decode_once::<false>(&data, threads).expect("warm decode failed");
            for _ in 0..inner_reps {
                let r = decode_once::<false>(&data, threads).expect("stat decode failed");
                assert_eq!(warm.0, r.0);
                assert_eq!(warm.1, r.1);
                assert_eq!(warm.2, r.2);
            }
            println!(
                r#"{{"bytes":{},"blocks":{},"fallback":{},"file_mult":{file_mult},"stat_reps":{inner_reps}}}"#,
                warm.0,
                warm.1,
                if warm.2 { "true" } else { "false" }
            );
        }
        other => {
            eprintln!("unknown mode: {other}");
            std::process::exit(2);
        }
    }
}
