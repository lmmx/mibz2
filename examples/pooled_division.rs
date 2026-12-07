//! Research (pooled-division-equal-cores-i9): the equal-core whole-block pool against
//! production, on the same input and the same thread budget.
//!
//! `pooled_division check FILE...`: every file decoded by both, bytes (or errors) compared.
//! `pooled_division time THREADS ROUNDS FILE`: alternating rounds of `ship`
//! (`decode_parallel(data, THREADS)`) and `pool` (`pooled::decode_pooled(data, THREADS)`),
//! each a fresh call, printing per-round wall and the process's CPU time, then each arm's
//! median. Both return the whole output as one `Vec<u8>`, as `decode_parallel` does.
use std::time::Instant;

fn cpu() -> f64 {
    // the whole process's user + system CPU seconds
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let f: Vec<&str> = s
        .rsplit_once(')')
        .map(|(_, r)| r.split_whitespace().collect())
        .unwrap_or_default();
    let tick = 100.0;
    let ut: f64 = f.get(11).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let st: f64 = f.get(12).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    (ut + st) / tick
}

fn digest(b: &[u8]) -> u64 {
    // FNV-1a over 8-byte words, enough to tell outputs apart
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for c in b.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x100_0000_01b3);
    }
    h ^ b.len() as u64
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("check") => {
            let mut bad = 0;
            for f in &args[2..] {
                let data = std::fs::read(f).unwrap();
                for t in [1, 2, 3, 4, 10] {
                    let want = mibz2::decode_parallel(&data, t);
                    let got = mibz2::pooled::decode_pooled(&data, t);
                    let same = match (&want, &got) {
                        (Ok(a), Ok(b)) => a == b,
                        (Err(a), Err(b)) => a == b,
                        _ => false,
                    };
                    if !same {
                        bad += 1;
                    }
                    println!(
                        "{} t={t} {} {}",
                        if same { "ok  " } else { "DIFF" },
                        f,
                        match &want {
                            Ok(v) => format!("{} bytes", v.len()),
                            Err(e) => format!("error {e}"),
                        }
                    );
                }
            }
            if bad > 0 {
                eprintln!("{bad} mismatches");
                std::process::exit(1);
            }
        }
        Some("time") => {
            let threads: usize = args[2].parse().unwrap();
            let rounds: usize = args[3].parse().unwrap();
            let data = std::fs::read(&args[4]).unwrap();
            let want = digest(&mibz2::decode(&data).unwrap());
            let names = ["ship", "pool", "pool_w"];
            let mut walls = [Vec::new(), Vec::new(), Vec::new()];
            println!("round\tarm\twall_ms\tcpu_ms");
            for r in 0..rounds {
                let order = [[0, 1, 2], [2, 0, 1], [1, 2, 0]][r % 3];
                for a in order {
                    let (c0, t0) = (cpu(), Instant::now());
                    let out = match a {
                        0 => mibz2::decode_parallel(&data, threads),
                        1 => mibz2::pooled::decode_pooled(&data, threads),
                        _ => {
                            let mut v = Vec::with_capacity(data.len() * 4);
                            mibz2::pooled::decode_pooled_with(&data, threads, threads, |b| {
                                v.extend_from_slice(b)
                            })
                            .map(|()| v)
                        }
                    }
                    .unwrap();
                    let wall = t0.elapsed().as_secs_f64() * 1e3;
                    let c = (cpu() - c0) * 1e3;
                    assert_eq!(digest(&out), want, "arm {a} round {r}");
                    drop(out);
                    let name = names[a];
                    println!("{r}\t{name}\t{wall:.2}\t{c:.0}");
                    walls[a].push(wall);
                }
            }
            for (a, w) in walls.iter_mut().enumerate() {
                w.sort_by(f64::total_cmp);
                println!("median {} {:.2} ms", names[a], w[w.len() / 2]);
            }
        }
        _ => {
            eprintln!("usage: pooled_division check FILE... | time THREADS ROUNDS FILE");
            std::process::exit(2);
        }
    }
}
