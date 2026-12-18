// Local probe for explore--fill-free-construction (copied to examples/ to build; not shipped).
// Modes over one input file, each repeated REPS times in one process:
//   decode            mibz2::decode (calling thread, decode_block_compact)
//   parallel T        mibz2::decode_parallel (whole-output API)
//   reader T          consumer route (c1): StreamDecoder::read_block, each block consumed
//                     (newline count + FNV-style hash) on the reading thread, buffer recycled
// Prints wall ms, minor faults, user/sys ticks, output length and a digest per repetition.
use mibz2::{Kernels, StreamDecoder};

fn stat() -> (u64, u64, u64) {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let f: Vec<&str> = s.rsplit(')').next().unwrap().split_whitespace().collect();
    (f[7].parse().unwrap(), f[11].parse().unwrap(), f[12].parse().unwrap())
}

fn consume(b: &[u8], h: &mut u64, nl: &mut u64) {
    for c in b.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        *h = (*h ^ u64::from_le_bytes(w)).wrapping_mul(0x100_0000_01b3);
    }
    *nl += b.iter().filter(|&&c| c == b'\n').count() as u64;
}

fn reader(data: &[u8], t: usize) -> (u64, u64, u64) {
    let dec = StreamDecoder::new(t, 4 * t.max(1), Kernels::detect());
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let (mut h, mut nl, mut len) = (0xcbf2_9ce4_8422_2325u64, 0u64, 0u64);
        let mut spent = Vec::new();
        while let Some(b) = dec.read_block(spent).unwrap() {
            consume(&b, &mut h, &mut nl);
            len += b.len() as u64;
            spent = b;
        }
        (len, h, nl)
    })
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let mode = a[2].as_str();
    let t: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let reps: usize = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
    for r in 0..reps {
        let (m0, u0, s0) = stat();
        let t0 = std::time::Instant::now();
        let (len, h, nl) = match mode {
            "decode" | "parallel" => {
                let out = if mode == "decode" {
                    mibz2::decode(&data).unwrap()
                } else {
                    mibz2::decode_parallel(&data, t).unwrap()
                };
                let (mut h, mut nl) = (0xcbf2_9ce4_8422_2325u64, 0u64);
                let ms = t0.elapsed().as_secs_f64() * 1e3;
                consume(&out, &mut h, &mut nl);
                let (m1, u1, s1) = stat();
                println!("rep={r} mode={mode} t={t} ms={ms:.2} minflt={} utick={} stick={} len={} h={h:016x} nl={nl}", m1 - m0, u1 - u0, s1 - s0, out.len());
                continue;
            }
            "reader" => reader(&data, t),
            _ => panic!("mode"),
        };
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        let (m1, u1, s1) = stat();
        println!("rep={r} mode={mode} t={t} ms={ms:.2} minflt={} utick={} stick={} len={len} h={h:016x} nl={nl}", m1 - m0, u1 - u0, s1 - s0);
    }
}
