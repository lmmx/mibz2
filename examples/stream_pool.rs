//! Research only (`stream-pool`): one decode of a .bz2 file, an arm a process, for
//! research/composition-probes/stream-source-pool/. `stream_pool ARM FILE THREADS [check]` prints
//! wall seconds (open to the last block lent, threads joined), process CPU seconds, peak RSS KiB,
//! bytes, and with `check` the output's CRC-32 (its blocks', in order; outside any timing).
//!
//! Arms: `serial` (production's `BzReader::parallel` over the file), `pool` (`StreamPool` over
//! the file), `mem` (the file read whole, then the in-memory pool on the same threads).

use mibz2::pooled::stream_pool::StreamPool;
use std::io::{BufRead, Read};
use std::time::Instant;

fn cpu() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").expect("stat");
    let f: Vec<&str> = s[s.rfind(')').unwrap() + 2..].split(' ').collect();
    (f[11].parse::<f64>().unwrap() + f[12].parse::<f64>().unwrap()) / 100.0
}

fn hwm() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").expect("status");
    let l = s.lines().find(|l| l.starts_with("VmHWM")).unwrap();
    l.split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn crc(mut c: u32, b: &[u8]) -> u32 {
    for &x in b {
        c ^= u32::from(x);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    c
}

fn drain(mut r: impl BufRead, mut sink: impl FnMut(&[u8])) {
    loop {
        let b = r.fill_buf().expect("decode");
        if b.is_empty() {
            return;
        }
        let n = b.len();
        sink(b);
        r.consume(n);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (arm, file, threads) = (a[1].as_str(), a[2].as_str(), a[3].parse().expect("threads"));
    let check = a.get(4).is_some_and(|s| s == "check");
    let (mut n, mut c) = (0u64, !0u32);
    let sink = |b: &[u8]| {
        n += b.len() as u64;
        if check {
            c = crc(c, b);
        }
    };
    let mut note = String::new();
    let (t, c0) = (Instant::now(), cpu());
    let open = || std::fs::File::open(file).expect("open");
    match arm {
        "serial" => drain(mibz2::BzReader::parallel(open(), threads), sink),
        "mem" => {
            let mut v = Vec::new();
            open().read_to_end(&mut v).expect("read");
            let r = mibz2::BzReader::parallel_in_memory_as(v, threads, Some(threads - 1));
            drain(r, sink);
        }
        "pool" => {
            let mut sink = sink;
            let mut p = StreamPool::new(open(), threads, mibz2::Kernels::detect());
            while let Some(b) = p.next_block().expect("decode") {
                sink(b);
            }
            note = format!("{:?}", p.stats());
        }
        _ => panic!("arm {arm}"),
    }
    let wall = t.elapsed().as_secs_f64();
    println!(
        "{arm}\t{threads}\t{wall:.6}\t{:.2}\t{}\t{n}\t{:08x}\t{note}",
        cpu() - c0,
        hwm(),
        !c
    );
}
