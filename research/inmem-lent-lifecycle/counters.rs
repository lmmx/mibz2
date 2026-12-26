#![forbid(unsafe_code)]
//! Deterministic lifecycle counter harness for `par_fused` (`decode_into_with_stats`).
use mibz2::pooled::par_fused::decode_into_with_stats;
use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(args.len() >= 4, "usage: counters <threads> <file> <repeat> [abhash|endpoint]");
    let threads: usize = args[1].parse().unwrap();
    let path = &args[2];
    let repeat: usize = args[3].parse().unwrap();
    let mode = args.get(4).map(|s| s.as_str()).unwrap_or("endpoint");

    let raw = fs::read(path).unwrap();
    let data = if repeat == 1 { raw } else { raw.repeat(repeat) };

    let mut n = 0usize;
    let mut ends = 0u64;
    let mut ab_h = [1u64, 2, 3, 4];
    let t0 = Instant::now();
    let st = decode_into_with_stats(&data, threads, |s| {
        n += s.len();
        if mode == "abhash" {
            for x in s.chunks_exact(32) {
                for (i, w) in x.chunks_exact(8).enumerate() {
                    let w = u64::from_le_bytes(w.try_into().unwrap());
                    ab_h[i] = (ab_h[i] ^ w)
                        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                        .rotate_left(31);
                }
            }
        } else {
            if let Some(&f) = s.first() {
                ends = ends.wrapping_add(u64::from(f));
            }
            if let Some(&l) = s.last() {
                ends = ends.wrapping_add(u64::from(l));
            }
        }
    })
    .unwrap();
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    std::hint::black_box(ab_h);

    let mut dh = DefaultHasher::new();
    let mut wn = 0usize;
    let _ = decode_into_with_stats(&data, threads, |s| {
        wn += s.len();
        dh.write(s);
    })
    .unwrap();
    assert_eq!(n, wn);
    let hash = dh.finish();

    println!(
        r#"{{"file":"{path}","repeat":{repeat},"threads":{threads},"mode":"{mode}","bytes":{n},"blocks":{},"wall_ms":{wall_ms:.3},"main_dec":{},"worker_dec":{},"pool_hits":{},"pool_misses":{},"small_blocks":{},"threads_spawned":{},"lock_acquires":{},"front_waits":{},"worker_waits":{},"notify_one":{},"notify_all":{},"main_local_reuse":{},"max_free":{},"max_ready_mb":{:.2},"fallback":{},"hash":"{hash:016x}","ends":"{ends:016x}"}}"#,
        st.blocks_delivered,
        st.main_decoded,
        st.worker_decoded,
        st.pool_hits,
        st.pool_misses,
        st.small_blocks,
        st.threads_spawned,
        st.lock_acquires,
        st.front_waits,
        st.worker_waits,
        st.work_notify_one,
        st.work_notify_all,
        st.main_local_reuse,
        st.max_free,
        st.max_ready_bytes as f64 / (1024.0 * 1024.0),
        st.fallback,
    );
}
