//! Research (decoder-composition--pool-direct-placement, lead 0 P2): the whole-block pool
//! (`pooled.rs`, each finished block held in a buffer of its own until delivered) against the
//! placed pool (`placed.rs`, each block written straight to its final offset in an output
//! ring), both lending every block to a consumer that folds every byte in place.
//!
//! `pooled_placed check FILE...`: every file decoded by the placed pool at several thread
//! counts and ring sizes, bytes (or errors) compared with `decode_parallel`.
//! `pooled_placed time WORKERS ROUNDS FILE RING_MIB:DEFER...`: rounds of `pool` and one
//! `placed` arm per ring size (MiB; 0 means the whole output) and deferral mode (`placed.rs`'s
//! `defer`), in rotated order, each a fresh call,
//! printing per-round wall, process CPU, the fold (checked against `decode`'s) and the placed
//! pool's waits, then each arm's median. A VM run is a smoke, never evidence of time.
use std::time::Instant;

fn cpu() -> f64 {
    // the whole process's user + system CPU seconds
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let f: Vec<&str> = s
        .rsplit_once(')')
        .map(|(_, r)| r.split_whitespace().collect())
        .unwrap_or_default();
    let ut: f64 = f.get(11).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let st: f64 = f.get(12).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    (ut + st) / 100.0
}

/// The fold every arm's consumer applies to each lent piece (order-dependent, so a piece out
/// of place changes it); pieces of any size give the same fold only through `Fold`'s carry
struct Fold {
    h: u64,
    carry: [u8; 8],
    n: usize,
    len: u64,
}

impl Fold {
    fn new() -> Self {
        Fold {
            h: 0xcbf2_9ce4_8422_2325,
            carry: [0; 8],
            n: 0,
            len: 0,
        }
    }

    fn word(&mut self, w: [u8; 8]) {
        self.h = (self.h ^ u64::from_le_bytes(w)).wrapping_mul(0x100_0000_01b3);
    }

    fn add(&mut self, mut b: &[u8]) {
        self.len += b.len() as u64;
        if self.n > 0 {
            let m = (8 - self.n).min(b.len());
            self.carry[self.n..self.n + m].copy_from_slice(&b[..m]);
            self.n += m;
            b = &b[m..];
            if self.n < 8 {
                return;
            }
            let w = self.carry;
            self.word(w);
            self.n = 0;
        }
        let mut c = b.chunks_exact(8);
        for w in &mut c {
            self.word(w.try_into().unwrap());
        }
        let r = c.remainder();
        self.carry[..r.len()].copy_from_slice(r);
        self.n = r.len();
    }

    fn end(mut self) -> u64 {
        if self.n > 0 {
            let mut w = [0u8; 8];
            w[..self.n].copy_from_slice(&self.carry[..self.n]);
            self.word(w);
        }
        self.h ^ self.len
    }
}

fn fold(b: &[u8]) -> u64 {
    let mut f = Fold::new();
    f.add(b);
    f.end()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("check") => {
            let mut bad = 0;
            for f in &args[2..] {
                let data = std::fs::read(f).unwrap();
                for t in [2, 3, 4, 10] {
                    let want = mibz2::decode_parallel(&data, t);
                    for ring in [usize::MAX >> 8, 32 << 20, 4 << 20] {
                        // (the whole output's size, or for an input production refuses,
                        // a ring as large as the input's bound on one block's output)
                        let ring = match &want {
                            Ok(v) if ring == usize::MAX >> 8 => v.len().max(1),
                            Err(_) if ring == usize::MAX >> 8 => 64 << 20,
                            _ => ring,
                        };
                        let got = mibz2::placed::decode_placed(&data, t, ring);
                        let same = match (&want, &got) {
                            (Ok(a), Ok(b)) => a == b,
                            (Err(a), Err(b)) => a == b,
                            _ => false,
                        };
                        if !same {
                            bad += 1;
                        }
                        println!(
                            "{} t={t} ring={ring} {} {}",
                            if same { "ok  " } else { "DIFF" },
                            f,
                            match &want {
                                Ok(v) => format!("{} bytes", v.len()),
                                Err(e) => format!("error {e}"),
                            }
                        );
                    }
                }
            }
            if bad > 0 {
                eprintln!("{bad} mismatches");
                std::process::exit(1);
            }
        }
        Some("time") => {
            let workers: usize = args[2].parse().unwrap();
            let rounds: usize = args[3].parse().unwrap();
            let data = std::fs::read(&args[4]).unwrap();
            let whole = mibz2::decode(&data).unwrap();
            let want = fold(&whole);
            let out_len = whole.len();
            drop(whole);
            let threads = workers + 1;
            // arm 0: the pool; arm 1 + j: placed with ring j
            let rings: Vec<(usize, usize)> = args[5..]
                .iter()
                .map(|a| {
                    let (m, d) = a.split_once(':').expect("RING_MIB:DEFER");
                    let ring = match m.parse::<usize>().unwrap() {
                        0 => out_len.max(1),
                        m => m << 20,
                    };
                    (ring, d.parse::<usize>().unwrap())
                })
                .collect();
            let names: Vec<String> = std::iter::once("pool".to_string())
                .chain(
                    args[5..]
                        .iter()
                        .map(|a| format!("placed_{}", a.replace(':', "_d"))),
                )
                .collect();
            let mut walls = vec![Vec::new(); names.len()];
            println!("round\tarm\twall_ms\tcpu_ms\toffset_wait_ms\tring_wait_ms\twindow_wait_ms\tdeferred\tmax_unconsumed_mib\tfallback");
            for r in 0..rounds {
                let n = names.len();
                for s in 0..n {
                    let a = (s + r) % n;
                    let (c0, t0) = (cpu(), Instant::now());
                    let mut f = Fold::new();
                    let stats = if a == 0 {
                        mibz2::pooled::decode_pooled_with(&data, threads, workers, |b| f.add(b))
                            .unwrap();
                        None
                    } else {
                        Some(
                            mibz2::placed::decode_placed_with(
                                &data,
                                threads,
                                workers,
                                rings[a - 1].0,
                                rings[a - 1].1,
                                |b| f.add(b),
                            )
                            .unwrap(),
                        )
                    };
                    let wall = t0.elapsed().as_secs_f64() * 1e3;
                    let c = (cpu() - c0) * 1e3;
                    assert_eq!(f.end(), want, "arm {} round {r}", names[a]);
                    let (ow, rw, ww, df, mu, fb) = stats.map_or(
                        (
                            "-".into(),
                            "-".into(),
                            "-".into(),
                            "-".into(),
                            "-".into(),
                            "-".into(),
                        ),
                        |s| {
                            (
                                format!("{:.2}", s.offset_wait_ns as f64 / 1e6),
                                format!("{:.2}", s.ring_wait_ns as f64 / 1e6),
                                format!("{:.2}", s.window_wait_ns as f64 / 1e6),
                                s.deferred.to_string(),
                                format!("{:.1}", s.max_unconsumed as f64 / (1 << 20) as f64),
                                s.fallback.to_string(),
                            )
                        },
                    );
                    println!(
                        "{r}\t{}\t{wall:.2}\t{c:.0}\t{ow}\t{rw}\t{ww}\t{df}\t{mu}\t{fb}",
                        names[a]
                    );
                    walls[a].push(wall);
                }
            }
            for (a, w) in walls.iter_mut().enumerate() {
                w.sort_by(f64::total_cmp);
                println!("median {} {:.2} ms", names[a], w[w.len() / 2]);
            }
        }
        _ => {
            eprintln!(
                "usage: pooled_placed check FILE... | time WORKERS ROUNDS FILE RING_MIB:DEFER..."
            );
            std::process::exit(2);
        }
    }
}
