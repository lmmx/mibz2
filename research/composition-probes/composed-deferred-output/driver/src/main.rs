//! Minimal standalone driver built identically against all five arms (`0.5.43`, `pr4252`,
//! `pr4250`, `both-naive`, `both-compact`) without modifying any arm worktree.
//!
//! Usage:
//!   driver <mode> <threads> <file> [sim_cores]
//!
//! Modes:
//!   read        64 KiB Read::read loop
//!   fill_buf    BufRead::fill_buf / consume loop
//!   read_to_end Read::read_to_end into empty Vec
//!   slow        64 KiB Read::read loop with 1 ms sleep between reads
//!   dump        write raw decoded bytes to stdout (for untimed SHA-256 parity checks)
//!   route       print which BzReader inner route is selected (no full timing)
//!
//! Output (all timed modes, one JSON line):
//!   {"bytes":N,"hash":"...","wall_ns":N}
//! Process wall/CPU/RSS (`ru_maxrss`) are measured uniformly by the parent runner via `os.wait4`.

use mibz2::parallel::{with_machine, Machine, Quota, Topology};
use mibz2::BzReader;
use std::fs::File;
use std::io::{self, BufRead, Read, Write};
use std::thread;
use std::time::{Duration, Instant};

struct FastHash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
}

impl FastHash {
    fn new() -> Self {
        Self {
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

    #[inline]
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

fn sim_machine(cores: usize) -> Machine {
    let t = Topology {
        phys: cores,
        logical: cores * 2,
        l3: 20 << 20,
    };
    Machine {
        phys: Some(cores),
        l3: Some(20 << 20),
        target: Some(t.clone()),
        machine: Some(t),
        quota: Quota::Unlimited,
    }
}

fn make_reader(data: Vec<u8>, threads: usize, sim_cores: Option<usize>) -> BzReader<io::Cursor<Vec<u8>>> {
    let cur = io::Cursor::new(data);
    if threads <= 1 {
        BzReader::new(cur)
    } else if let Some(cores) = sim_cores {
        with_machine(sim_machine(cores), || BzReader::parallel(cur, threads))
    } else {
        BzReader::parallel(cur, threads)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || args.len() > 5 {
        eprintln!("usage: driver <mode> <threads> <file> [sim_cores]");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let threads: usize = args[2].parse().expect("threads");
    let path = &args[3];
    let sim_cores: Option<usize> = args.get(4).map(|s| s.parse().expect("sim_cores"));

    let mut data = Vec::new();
    File::open(path)
        .expect("open input")
        .read_to_end(&mut data)
        .expect("read input");

    if mode == "route" {
        let mut r = make_reader(data, threads, sim_cores);
        let route = if threads <= 1 {
            "seq"
        } else if r.parallel_decoder().is_some() {
            "par"
        } else {
            "composed_or_other"
        };
        let mut sink = [0u8; 4096];
        let _ = r.read(&mut sink);
        println!(
            "{{\"threads\":{threads},\"sim_cores\":{},\"route\":\"{route}\"}}",
            sim_cores.map_or("null".to_string(), |c| c.to_string())
        );
        return;
    }

    if mode == "dump" {
        let mut r = make_reader(data, threads, sim_cores);
        let stdout = io::stdout();
        let mut out = stdout.lock();
        let mut buf = vec![0u8; 64 << 10];
        loop {
            let n = r.read(&mut buf).expect("decode");
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).expect("write stdout");
        }
        out.flush().expect("flush");
        return;
    }

    let t0 = Instant::now();
    let mut r = make_reader(data, threads, sim_cores);
    let mut hasher = FastHash::new();

    match mode {
        "read" => {
            let mut buf = vec![0u8; 64 << 10];
            loop {
                let n = r.read(&mut buf).expect("read");
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
        }
        "slow" => {
            let mut buf = vec![0u8; 64 << 10];
            let pause = Duration::from_millis(1);
            loop {
                let n = r.read(&mut buf).expect("slow read");
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                thread::sleep(pause);
            }
        }
        "fill_buf" => loop {
            let b = r.fill_buf().expect("fill_buf");
            if b.is_empty() {
                break;
            }
            let n = b.len();
            hasher.update(b);
            r.consume(n);
        },
        "read_to_end" => {
            let mut out = Vec::new();
            r.read_to_end(&mut out).expect("read_to_end");
            hasher.update(&out);
        }
        other => {
            eprintln!("unknown mode: {other}");
            std::process::exit(2);
        }
    }
    let wall_ns = t0.elapsed().as_nanos() as u64;
    println!(
        "{{\"bytes\":{},\"hash\":\"{}\",\"wall_ns\":{wall_ns}}}",
        hasher.n,
        hasher.finish()
    );
}
