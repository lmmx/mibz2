//! VM/i9 diagnostic: same pool with global LIFO versus writer-affine recycling.
//! Run with --features pooled-division --example pooled_buffer_affinity -- FILE.
#[cfg(feature = "pooled-division")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use mibz2::pooled::decode_pooled_with_reuse;
    use std::{hint::black_box, time::Instant};

    let path = std::env::args().nth(1).expect("input .bz2");
    let data = std::fs::read(path)?;
    let reference = mibz2::decode_parallel(&data, 10).expect("reference decode");
    assert_eq!(reference.len(), 209_700_196, "not the canonical workload");
    let x4 = data.repeat(4);
    drop(data);
    for workers in [8, 9] {
        // Exercise both routes, check every byte and avoid warming only one.
        for affinity in [false, true] {
            let mut offset = 0;
            let stats = decode_pooled_with_reuse(&x4, 10, workers, affinity, |bytes| {
                assert_eq!(bytes, &reference[offset..offset + bytes.len()]);
                offset = (offset + bytes.len()) % reference.len();
            })
            .expect("exactness run");
            assert_eq!(offset, 0);
            assert!(!stats.fallback);
        }
        for round in 0..7 {
            for affinity in [round % 2 != 0, round % 2 == 0] {
                let t0 = Instant::now();
                let mut n = 0;
                let stats = decode_pooled_with_reuse(&x4, 10, workers, affinity, |bytes| {
                    n += black_box(bytes).len();
                })
                .expect("timed decode");
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(n, reference.len() * 4);
                assert!(!stats.fallback);
                println!(
                    "{workers}\t{round}\t{affinity}\t{ms:.3}\t{}\t{}\t{}",
                    stats.same_worker, stats.other_worker, stats.no_buffer
                );
            }
        }
    }
    Ok(())
}

#[cfg(not(feature = "pooled-division"))]
fn main() {
    eprintln!("build with --features pooled-division");
}
