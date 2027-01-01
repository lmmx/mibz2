//! One process, one fresh public or forced-direct decode. Check after return.
#![forbid(unsafe_code)]
use mibz2::parallel::{with_general_from, with_machine, Machine};
use mibz2::placed::contiguous::decode_direct_within;
use std::{env, fs, io::Read, time::Instant};

fn stats() -> [u64; 4] {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    let v: Vec<_> = s
        .rsplit_once(") ")
        .unwrap()
        .1
        .split_ascii_whitespace()
        .collect();
    [10, 12, 14, 15].map(|i| v[i - 3].parse().unwrap())
}
fn rss() -> u64 {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|s| s.starts_with("VmHWM:"))
        .unwrap()
        .split_ascii_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}
fn check(bytes: &[u8], file: &str) {
    let mut f = fs::File::open(file).unwrap();
    let mut buf = vec![0u8; 1 << 20];
    for chunk in bytes.chunks(buf.len()) {
        f.read_exact(&mut buf[..chunk.len()]).unwrap();
        assert!(chunk == &buf[..chunk.len()]);
    }
    assert_eq!(f.read(&mut buf).unwrap(), 0);
}
fn digest(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut chunks = bytes.chunks_exact(8);
    for b in &mut chunks {
        h = (h ^ u64::from_le_bytes(b.try_into().unwrap())).wrapping_mul(0x100_0000_01b3);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut b = [0u8; 8];
        b[..rem.len()].copy_from_slice(rem);
        h = (h ^ u64::from_le_bytes(b)).wrapping_mul(0x100_0000_01b3);
    }
    h ^ bytes.len() as u64
}
fn main() {
    let a: Vec<_> = env::args().collect();
    let data = fs::read(&a[1]).unwrap();
    let w = a[2].parse::<usize>().unwrap();
    let mode = a[3].as_str();
    #[cfg(feature = "trace")]
    mibz2::exposure::init();
    let x = stats();
    let t = Instant::now();
    let result = match mode {
        "public" => with_machine(Machine::of(w, 2, 20 << 20), || {
            with_general_from(2, || mibz2::decode_parallel(&data, w).map(|v| (v, false)))
        }),
        "direct" => decode_direct_within(&data, w, usize::MAX, usize::MAX),
        "refuse" => decode_direct_within(&data, w, 0, 0),
        "grow" => decode_direct_within(&data, w, 32768, usize::MAX),
        "limited" => decode_direct_within(&data, w, 1 << 20, 1 << 20),
        _ => panic!("unknown mode"),
    };
    let ns = t.elapsed().as_nanos();
    let y = stats();
    let peak = rss();
    #[cfg(feature = "trace")]
    mibz2::exposure::dump();
    match result {
        Ok((out, fallback)) => {
            if let Some(file) = a.get(4) {
                check(&out, file);
            }
            println!(
                "{} {} {} {} {} {} {} {} {:016x}",
                ns,
                y[0] - x[0],
                y[1] - x[1],
                y[2] - x[2],
                y[3] - x[3],
                peak,
                out.len(),
                u8::from(fallback),
                digest(&out)
            );
        }
        Err(e) => println!("ERROR {e:?}"),
    }
}
