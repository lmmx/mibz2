//! Staged only: `bounded ARM WORKERS LAPS FILE...`. Decodes every FILE once a lap, in order, good or
//! damaged, and prints a line for each: its length and hash, or its error. ARM is `api`
//! (`decode_parallel`, each output freed) or `into` (`decode_parallel_into`, one buffer kept).
//! `make DIR GOOD` writes the damaged files. `WOP_ROUTE` as in r4's probe.
use mibz2::parallel::{with_machine, Machine};
use std::io::Write;

fn hash(b: &[u8]) -> u64 {
    b.chunks(8).fold(b.len() as u64, |h, c| {
        let mut w = [0; 8];
        w[..c.len()].copy_from_slice(c);
        (h ^ u64::from_le_bytes(w)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
    })
}
fn say(f: &str, r: Result<&[u8], mibz2::Error>) {
    let name = f.rsplit('/').next().unwrap();
    match r {
        Ok(b) => println!("{name} ok {} {:016x}", b.len(), hash(b)),
        Err(e) => println!("{name} err {e:?}"),
    }
}
fn make(dir: &str, good: &str) {
    let z = std::fs::read(good).unwrap();
    let put = |n: &str, b: &[u8]| std::fs::write(format!("{dir}/{n}"), b).unwrap();
    put("cut.bz2", &z[..z.len() / 20 * 19]);
    let mut flip = z.clone();
    flip[z.len() / 20 * 19] ^= 0x10;
    put("flip.bz2", &flip);
    put("tail.bz2", &[&z[..], b"not a stream"].concat());
    // a wrong combined CRC, then 120 streams of 45 MB of zeros: 6 KB in all
    let bz = |v: &[u8]| {
        let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(9));
        e.write_all(v).unwrap();
        e.finish().unwrap()
    };
    let mut bad = bz(b"a stream whose combined CRC is wrong");
    let n = bad.len();
    bad[n - 4] ^= 0x40;
    let bomb = bz(&vec![0; 45_000_000]);
    for _ in 0..120 {
        bad.extend_from_slice(&bomb);
    }
    put("bombs.bz2", &bad);
}
fn run(a: &[String]) {
    let (arm, workers, laps) = (a[0].as_str(), a[1].parse().unwrap(), a[2].parse::<usize>().unwrap());
    #[cfg(proto)]
    let mut kept = mibz2::OutputBuffer::new();
    for _ in 0..laps {
        for f in &a[3..] {
            let d = std::fs::read(f).unwrap();
            match arm {
                "api" => say(f, mibz2::decode_parallel(&d, workers).as_deref().map_err(Clone::clone)),
                #[cfg(proto)]
                "into" => say(f, mibz2::decode_parallel_into(&d, workers, &mut kept)),
                _ => panic!("arm {arm}"),
            }
        }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "make" {
        return make(&a[1], &a[2]);
    }
    let m = match std::env::var("WOP_ROUTE").as_deref() {
        Ok("direct") => Machine::of(10, 2, 20 << 20),
        _ => Machine::of(4, 1, 20 << 20),
    };
    with_machine(m, || run(&a))
}
