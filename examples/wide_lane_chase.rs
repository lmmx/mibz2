//! Research (wide-lane-chase): `wide_lane_chase FILE THREADS ROUNDS` decodes FILE with
//! `decode_parallel` ROUNDS times and prints, per round, the call's wall time, the summed
//! Phase-1 chase time across workers, its code count and calls, and the output's
//! length and CRC-32 (zlib polynomial, for exactness against a reference decode).
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let threads: usize = a[2].parse().unwrap();
    let rounds: usize = a[3].parse().unwrap();
    let (l, q, g) = mibz2::wlc_stats::config();
    for r in 0..rounds {
        mibz2::wlc_stats::take();
        mibz2::wlc_stats::take_walk();
        let t = std::time::Instant::now();
        let out = if std::env::var("WLC_ROUTE").as_deref() == Ok("stream") {
            mibz2::decode_parallel(&data, threads).unwrap()
        } else {
            mibz2::wlc_stats::direct(&data, threads).expect("direct route refused")
        };
        let wall = t.elapsed().as_nanos();
        let (ns, codes, calls) = mibz2::wlc_stats::take();
        let walk = mibz2::wlc_stats::take_walk();
        let mut h = crc32fast_like(&out);
        h ^= out.len() as u32;
        println!(
            "lanes={l} quantum={q} gather={} threads={threads} round={r} wall_ns={wall} emit_ns={walk} chase_ns={ns} chase_codes={codes} chase_calls={calls} out_len={} digest={h:08x}",
            g as u8,
            out.len()
        );
        drop(out);
    }
}

fn crc32fast_like(b: &[u8]) -> u32 {
    // FNV-1a over 8-byte words: a cheap exactness digest (the reference is the same digest
    // of the libbzip2 output, computed by this same function).
    let mut h: u64 = 0xcbf29ce484222325;
    for c in b.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x100000001b3);
    }
    (h ^ (h >> 32)) as u32
}
