//! One-thread attribution of U10's sequential decode against the shipped decoder.
//!
//! `run <arm> <corpus> [--sha]`: read the corpus whole, decode it on the calling thread into a
//! streaming sink, print `arm bytes wall_ns hash vmhwm_kib` (hash: FNV-style 64-bit fold, or
//! SHA-256 with `--sha`). `arms`: list arms.
#![forbid(unsafe_code)]

use mibz2::bwt::{Cells, InverseBwt, OpenCells};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, BzReader, Kernels, Scratch};
use std::io::Read;
use std::time::Instant;
use zero_memset_clamped_direct_open as z;

const PROBE: &[&str] = &[
    "C1_2391",
    "C2_2483_hdr",
    "C3_2485_m3_ovl",
    "C4_2487_v7_smart",
    "A2_stride_clamp_k8",
    "A3b_u128_aos4",
    "U6_unified_aos4_smart_L16",
    "U9_ovl_clamped_aos6_L16",
    "U10_ovl_clamped_aos4_L16",
];

enum H {
    Fold(u64, u64),
    Sha(z::Sha256),
}

#[allow(clippy::chunks_exact_to_as_chunks)]
impl H {
    fn update(&mut self, s: &[u8]) {
        match self {
            H::Fold(h, n) => {
                let mut x = *h;
                let mut it = s.chunks_exact(8);
                for c in &mut it {
                    x = (x ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x100000001b3);
                }
                for &b in it.remainder() {
                    x = (x ^ b as u64).wrapping_mul(0x100000001b3);
                }
                *h = x;
                *n += s.len() as u64;
            }
            H::Sha(h) => h.update(s),
        }
    }
}

/// The shipped scanner and `decode_block` with inverse kernel `I`, each block's output
/// handed to the sink and the buffer reused (no whole-output vector).
fn ship_blocks<I: InverseBwt>(data: &[u8], mut sink: impl FnMut(&[u8])) -> u64 {
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(data));
    let mut s = Scratch::<I>::default();
    let mut out = Vec::new();
    let mut syms = Vec::new();
    let mut total = 0u64;
    loop {
        match sc.next(syms).expect("scan") {
            Event::Block { symbols, .. } => {
                out.clear();
                decode_block(&symbols, k, &mut s, &mut out).expect("block");
                total += out.len() as u64;
                sink(&out);
                syms = symbols.syms;
            }
            Event::Done => return total,
        }
    }
}

fn vmhwm_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok()))
        })
        .unwrap_or(0)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(String::as_str) == Some("arms") {
        for n in ["ship_reader", "ship_cells", "ship_open"]
            .iter()
            .chain(PROBE)
        {
            println!("{n}");
        }
        return;
    }
    assert!(
        a.len() >= 4 && a[1] == "run",
        "usage: run <arm> <corpus> [--sha] | arms"
    );
    let arm = a[2].as_str();
    let sha = a.iter().any(|x| x == "--sha");
    let t0 = Instant::now();
    let data = std::fs::read(&a[3]).expect("corpus");
    let mut h = if sha {
        H::Sha(z::Sha256::new())
    } else {
        H::Fold(0xcbf29ce484222325, 0)
    };
    let bytes = match arm {
        "ship_reader" => {
            let mut r = BzReader::new(&data[..]);
            let mut buf = vec![0u8; 256 * 1024];
            let mut t = 0u64;
            loop {
                let n = r.read(&mut buf).expect("read");
                if n == 0 {
                    break t;
                }
                t += n as u64;
                h.update(&buf[..n]);
            }
        }
        "ship_cells" => ship_blocks::<Cells>(&data, |s| h.update(s)),
        "ship_open" => ship_blocks::<OpenCells>(&data, |s| h.update(s)),
        p => {
            let spec = z::find_arm(p).unwrap_or_else(|| panic!("unknown arm {p}"));
            z::decode_arm_sink(spec, &data, 1, false, |s| h.update(s))
                .expect("probe decode")
                .total_bytes
        }
    };
    let wall = t0.elapsed().as_nanos();
    let digest = match h {
        H::Fold(x, _) => format!("{x:016x}"),
        H::Sha(s) => s.finalize_hex(),
    };
    println!("{arm} {bytes} {wall} {digest} {}", vmhwm_kib());
}
