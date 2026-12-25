//! One decode of a .bz2 file by a reader, an arm a process, for
//! research/composition-probes/stream-source-pool/. `stream_pool ARM FILE THREADS [check]` prints
//! wall seconds (open to the last block lent, threads joined), process CPU seconds, peak RSS KiB,
//! bytes, and with `check` the output's CRC-32 (its blocks', in order; outside any timing).
//!
//! Arms: `api` (`BzReader::parallel`, as this machine is planned), `serial` (the stream decoder,
//! `BzReader::parallel_with`), `pool` (the whole-block pool, `BzReader::parallel_pooled`, whatever the
//! machine; `pool-wN` decodes on N threads in place of THREADS, the caller among them).

use mibz2::{BzReader, Kernels};
use std::io::BufRead;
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
    static T: std::sync::OnceLock<[[u32; 256]; 8]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| {
        let mut t = [[0u32; 256]; 8];
        for (i, x) in t[0].iter_mut().enumerate() {
            *x = (0..8).fold(i as u32, |c, _| {
                (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())
            });
        }
        for k in 1..8 {
            for i in 0..256 {
                t[k][i] = (t[k - 1][i] >> 8) ^ t[0][(t[k - 1][i] & 255) as usize];
            }
        }
        t
    });
    let words = b.chunks_exact(8);
    for w in words.clone() {
        let x = u64::from_le_bytes(w.try_into().unwrap()) ^ u64::from(c);
        c = (0..8).fold(0, |a, i| a ^ t[7 - i][(x >> (8 * i)) as usize & 255]);
    }
    for &x in words.remainder() {
        c = (c >> 8) ^ t[0][((c ^ u32::from(x)) & 255) as usize];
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
    let (t, c0) = (Instant::now(), cpu());
    let r = std::fs::File::open(file).expect("open");
    match arm.split_once("-w") {
        Some(("pool", n)) => {
            let n = n.parse().expect("the threads");
            drain(BzReader::parallel_pooled(r, n, threads), sink)
        }
        None if arm == "pool" => drain(BzReader::parallel_pooled(r, threads, threads), sink),
        None if arm == "api" => drain(BzReader::parallel(r, threads), sink),
        None if arm == "serial" => {
            let slots = mibz2::parallel::SLOTS_PER_THREAD * threads;
            drain(
                BzReader::parallel_with(r, threads, slots, Kernels::detect()),
                sink,
            )
        }
        _ => panic!("arm {arm}"),
    }
    let wall = t.elapsed().as_secs_f64();
    println!(
        "{}\t{threads}\t{wall:.6}\t{:.2}\t{}\t{n}\t{:08x}",
        a[1],
        cpu() - c0,
        hwm(),
        !c
    );
}
