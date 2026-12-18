use super::*;
use crate::parallel::{with_machine, with_plan, Machine, Plan, POOL_WORKERS_FROM_TEN};
use crate::{decode_parallel, ErrorKind};
use std::io::Write;

fn encode(data: &[u8], level: u32) -> Vec<u8> {
    let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn random(n: usize, mask: u8) -> Vec<u8> {
    let mut seed = 0xf79d_0109_9e37_79b9_u64;
    (0..n)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u8 & mask
        })
        .collect()
}

fn test_shape() -> whole::Shape {
    whole::Shape {
        first: 48_531,
        piece: 14_583,
        copiers: 3,
        inflight: 171_309,
    }
}

fn force(data: &[u8], workers: usize, poison: bool) -> Option<Vec<u8>> {
    let mut locs = candidates(data, workers)?;
    if poison {
        // Fake candidates before the first real block, inside its
        // payload, and at the tail. Do not trust the first guess.
        locs.extend((0..data.len() as u64 * 8).step_by(4093));
        locs.sort_unstable();
        locs.dedup();
    }
    assemble(data, workers, locs, test_shape())
}

#[test]
fn ordered_output_across_epochs_and_false_candidates() {
    let small = random(205_733, 255);
    let txt = b"building the chain, servicing the copiers and reusing blocks\n".repeat(8_000);
    let long = vec![b'p'; 3_000_000];
    let expect = [&small[..], &txt, &long, &small].concat();
    let data = [
        encode(&[], 1),
        encode(&small, 1),
        encode(&txt, 2),
        encode(&long, 9),
        encode(&[], 7),
        encode(&small, 3),
    ]
    .concat();
    for workers in [1, 3, 9] {
        for poison in [false, true] {
            let got = force(&data, workers, poison).expect("must finish in the pool");
            assert_eq!(got.len(), expect.len());
            assert!(got == expect);
        }
    }
}

#[test]
fn exact_errors_and_no_partial_output() {
    let data = encode(&random(211_733, 255), 1);
    let first = encode(b"valid prefix", 5);
    let empty = encode(&[], 9);
    assert_eq!(force(&empty, 2, false), Some(Vec::new()));
    let mut cases = vec![
        Vec::new(),
        b"BZh9".to_vec(),
        b"BZh0".to_vec(),
        [first.clone(), b"junk".to_vec()].concat(),
        [first.clone(), b"BZh1".to_vec()].concat(),
        data[..data.len() / 2].to_vec(),
        data[..data.len() - 7].to_vec(),
    ];
    for at in [4, 10, data.len() / 3, data.len() - 3] {
        let mut bad = data.clone();
        bad[at] ^= 0x80;
        cases.push([first.clone(), bad].concat());
    }
    let mut kinds = vec![];
    for (i, input) in cases.into_iter().enumerate() {
        let want = decode_parallel(&input, 3).unwrap_err();
        kinds.push(want.kind.clone());
        for poison in [false, true] {
            assert!(force(&input, 3, poison).is_none(), "case {i}");
        }
        assert_eq!(decode(&input, 3).unwrap_err(), want);
    }
    assert!(kinds
        .iter()
        .any(|k| matches!(k, ErrorKind::StreamCrc { .. })));
    assert!(kinds
        .iter()
        .any(|k| matches!(k, ErrorKind::BlockCrc { .. })));
    assert!(kinds.iter().any(|k| matches!(k, ErrorKind::TrailingData)));
    assert!(kinds.iter().any(|k| matches!(k, ErrorKind::Truncated)));
}

#[test]
fn unwinding_consumer_releases_a_worker_at_the_window() {
    use std::sync::atomic::Ordering;
    let input = [0; 512];
    let pool = Pool::from_candidates(&input[..], 1, false, (0..64).map(|i| i * 8).collect());
    assert!(pool.window < pool.cands.len());
    pool.next.store(pool.window, Ordering::Relaxed);
    let result = std::panic::catch_unwind(|| {
        thread::scope(|s| {
            let _halt = Halt(&pool);
            s.spawn(|| pool.worker(Kernels::detect(), 0));
            // The worker has claimed an index it cannot enter until the
            // consumer advances the frontier or halts the pool.
            while pool.next.load(Ordering::Relaxed) == pool.window {
                thread::yield_now();
            }
            panic!("test consumer stopped");
        });
    });
    assert!(result.is_err());
    assert!(pool.stop.load(Ordering::Acquire));
}

#[test]
fn speculative_reader_stops_at_the_scanner_limit() {
    let limit = crate::stream::MAX_ITEM;
    let data = vec![0; limit + 41];
    for offset in [0, 1, 40, 41, 42, data.len() - 1] {
        for shift in 0..8 {
            let bit = (offset * 8 + shift) as u64;
            let reader = item_bits(&data, bit);
            assert_eq!(reader.bit_pos(), bit);
            let prefix = reader.parts().0;
            assert_eq!(prefix.len(), (offset + limit).min(data.len()));
            let mut last = Bits::at(prefix, prefix.len() as u64 * 8 - 8);
            last.bits(8);
            assert!(!last.overran());
            last.bits(1);
            assert!(last.overran());
        }
    }
}

#[test]
fn bounded_finder_partitions_and_limits() {
    for n in [0, 1, 6, 7, 65_535, 65_536, 65_537, 193_391, 900_000] {
        let mut data = random(n, 255);
        // Include the finder's stripe and chunk boundaries, and unaligned magics.
        for q in [0, 65_532, 65_536, 131_072, 262_144, 524_288] {
            let start = q * 8 + (q % 7);
            if start + 48 <= n * 8 {
                for i in 0..48 {
                    let at = start + i;
                    let bit = ((crate::block::BLOCK_MAGIC >> (47 - i)) & 1) as u8;
                    let shift = 7 - at % 8;
                    data[at / 8] = (data[at / 8] & !(1 << shift)) | (bit << shift);
                }
            }
        }
        let want = super::super::block_magics(&data, 1);
        for workers in [1, 2, 5, 9] {
            assert_eq!(candidates(&data, workers).unwrap(), want);
        }
    }
    let flood = b"1AY&SY".repeat(100_000);
    assert!(candidates(&flood, 9).is_none());
}

#[test]
fn routing_is_only_a_hint() {
    let mut data = vec![0; MIN_INPUT];
    data[..4].copy_from_slice(b"BZh9");
    assert!(!dense(&data));
    for i in 0..POOL_WORKERS_FROM_TEN {
        let q = i * (MIN_INPUT / SAMPLES) + 4;
        data[q..q + 6].copy_from_slice(b"1AY&SY");
        assert_eq!(dense(&data), i + 1 == POOL_WORKERS_FROM_TEN);
    }
    assert!(!dense(&data[..MIN_INPUT - 1]));
    let target = Machine::service_target();
    let expected = parallel::pool_workers(10, Kernels::detect(), &target);
    with_machine(target, || {
        for threads in [0, 1, 2, 4, 8, 9] {
            assert_eq!(workers_for(&data, threads), None);
        }
        assert_eq!(workers_for(&data, 10), expected);
        with_plan(Plan::Workers(9), || {
            assert_eq!(workers_for(&data, 10), None)
        });
        // False density: the malformed input must still emit the exact stream error.
        assert_eq!(
            decode(&data, 10).unwrap_err(),
            decode_parallel(&data, 10).unwrap_err()
        );
    });
    with_machine(Machine::pinned_i9(10), || {
        assert_eq!(workers_for(&data, 10), None)
    });
}

/// A genuinely separate population from the Wikidata and text corpora.
/// Repeat just the seeded member to reach the dispatch size at low build cost.
#[test]
fn frozen_density_prediction_and_fallback_after_real_output() {
    let bright = random(512_937, 7);
    let wide = random(512_937, 255);
    for (src, expect) in [(&bright, true), (&wide, false)] {
        let member = encode(src, 1);
        let repeat = MIN_INPUT.div_ceil(member.len());
        let mut data = member.repeat(repeat);
        assert_eq!(dense(&data), expect);
        let target = Machine::service_target();
        let route = expect && parallel::pool_workers(10, Kernels::detect(), &target).is_some();
        with_machine(target, || {
            let (got, pooled) = decode(&data, 10).unwrap();
            assert_eq!(pooled, route);
            assert_eq!(got.len(), src.len() * repeat);
            assert!(got.chunks(src.len()).all(|chunk| chunk == src));
            if route {
                // Late invalidity: not one byte of the prefix can escape.
                let last = data.len() - 3;
                data[last] ^= 0x80;
                let want = decode_parallel(&data, 10).unwrap_err();
                assert!(matches!(want.kind, ErrorKind::StreamCrc { .. }));
                assert_eq!(decode(&data, 10).unwrap_err(), want);
            }
        });
    }
}

#[test]
#[ignore = "set WP_INPUT_ROOT to the checkout with the registered corpora"]
fn registered_corpus_parity() {
    let root = std::path::PathBuf::from(std::env::var_os("WP_INPUT_ROOT").unwrap());
    for (path, expected) in [
        ("corpora/wikidata.bz2", true),
        (
            "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2",
            false,
        ),
        (
            "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
            false,
        ),
        ("research/pooled-division/corpora/random.bz2", false),
    ] {
        let input = std::fs::read(root.join(path)).unwrap();
        assert_eq!(dense(&input), expected, "{path}");
        for threads in [4, 10, 20] {
            let target = Machine::service_target();
            let route =
                expected && parallel::pool_workers(threads, Kernels::detect(), &target).is_some();
            with_machine(target, || {
                let (got, pooled) = decode(&input, threads).unwrap();
                assert_eq!(pooled, route, "{path} {threads}T");
                assert!(
                    decode_parallel(&input, threads).unwrap() == got,
                    "{path} {threads}T"
                );
                eprintln!("PASS {path} {threads}T pool={pooled} bytes={}", got.len());
            });
        }
    }
}
