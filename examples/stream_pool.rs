//! Research only (`stream-pool`): one decode of a .bz2 file, an arm a process, for
//! research/composition-probes/stream-source-pool/. `stream_pool ARM FILE THREADS [check]` prints
//! wall seconds (open to the last block lent, threads joined), process CPU seconds, peak RSS KiB,
//! bytes, and with `check` the output's CRC-32 (its blocks', in order; outside any timing).
//!
//! Arms: `serial` (production's `BzReader::parallel` over the file), `pool` (`StreamPool` over
//! the file), `mem` (the file read whole, then the in-memory pool on the same threads), `route` (`pool`
//! or `serial`, as the first block's header says, src/pooled/predict.rs). A pool's
//! arm may end in `-wN` (N decoding threads in place of THREADS, the caller among them) and
//! `-cN` (at most N of them past a block's symbols while blocks walk, src/pooled/gate.rs), the
//! latter as `-cNt` (they share N sets of buffers), `-cNs` (held from the first block), `-cNf`
//! (one thread at a time reads symbols) or any of the three together, as `-cNtsf`.

use mibz2::pooled::stream_pool::{Hold, StreamPool};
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
    let mut note = String::new();
    let (t, c0) = (Instant::now(), cpu());
    let open = || std::fs::File::open(file).expect("open");
    let mut parts = arm.split('-');
    let arm = parts.next().expect("an arm");
    let (mut workers, mut hold) = (threads, None);
    let mut over = None;
    for p in parts {
        match p.split_at(1) {
            ("w", n) => workers = n.parse().expect("the threads"),
            ("c", n) => {
                let n: String = n.into();
                let digits = n.trim_end_matches(['t', 's', 'f']);
                let mut h = Hold::at(digits.parse().expect("the cap"));
                h.share = n.contains('t');
                h.from_start = n.contains('s');
                h.fronts = n.contains('f').then_some(1);
                hold = Some(h);
            }
            // the stream decoder takes over where a run of blocks walks
            ("h", _) => over = Some(threads),
            _ => panic!("arm option {p}"),
        }
    }
    match arm {
        "serial" => drain(mibz2::BzReader::parallel(open(), threads), sink),
        "mem" => {
            let mut v = Vec::new();
            open().read_to_end(&mut v).expect("read");
            let r = mibz2::BzReader::parallel_in_memory_held(v, threads, workers - 1, hold);
            drain(r, sink);
        }
        "pool" => {
            let mut sink = sink;
            let mut p = StreamPool::held(open(), workers, mibz2::Kernels::detect(), hold, over);
            while let Some(b) = p.next_block().expect("decode") {
                sink(b);
            }
            note = format!("{:?}", p.stats());
        }
        "route" => {
            let mut sink = sink;
            let (suits, r) = mibz2::pooled::predict::look(open());
            note = format!("suits the pool: {suits}");
            if suits {
                let mut p = StreamPool::held(r, workers, mibz2::Kernels::detect(), hold, over);
                while let Some(b) = p.next_block().expect("decode") {
                    sink(b);
                }
                note = format!("{note} {:?}", p.stats());
            } else {
                drain(mibz2::BzReader::parallel(r, threads), sink);
            }
        }
        _ => panic!("arm {arm}"),
    }
    let wall = t.elapsed().as_secs_f64();
    println!(
        "{}\t{threads}\t{wall:.6}\t{:.2}\t{}\t{n}\t{:08x}\t{note}",
        a[1],
        cpu() - c0,
        hwm(),
        !c
    );
}
