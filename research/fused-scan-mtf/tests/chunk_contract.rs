//! Regression for the safe `ChunkSink::flush_chunk` entry of `V1RunsSink` and `V2MaximalSink`
//! (incident 2026-12-06T224500Z-b5f53a; research-chunk-contract).
//!
//! The AVX2 prescan behind both safe entries used aligned 32-byte loads on the caller's
//! `&[u8; CHUNK_LEN]`, which the type does not guarantee to be 32-byte aligned (SIGSEGV), and
//! trusted `len` and `patches` without checking them: a patch at or past `len` adds literal
//! positions beyond the per-chunk record reservation. Each test below reaches that code through
//! safe calls only.

use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::{RouteMode, V1RunsSink, V2MaximalSink};

const MAX_LEN: usize = 900_000;

/// A chunk at a 1-byte offset inside a 64-byte-aligned buffer: never 32-byte aligned.
#[repr(C, align(64))]
struct Misaligned {
    _pad: u8,
    chunk: [u8; CHUNK_LEN],
}

fn identity() -> [u8; 256] {
    std::array::from_fn(|i| i as u8)
}

fn misaligned(fill: impl Fn(usize) -> u8) -> Box<Misaligned> {
    let mut m = Box::new(Misaligned {
        _pad: 0,
        chunk: [0; CHUNK_LEN],
    });
    for (i, b) in m.chunk.iter_mut().enumerate() {
        *b = fill(i);
    }
    assert_ne!(m.chunk.as_ptr() as usize % 32, 0);
    m
}

/// Bytes 2..=255 (MTF positions >= 1, literals) with occasional RUNA/RUNB.
fn mixed(i: usize) -> u8 {
    if i % 7 == 3 {
        (i & 1) as u8
    } else {
        2 + (i * 31 % 200) as u8
    }
}

fn sinks() -> Vec<(&'static str, Box<dyn ChunkSink>)> {
    let mut v: Vec<(&'static str, Box<dyn ChunkSink>)> = Vec::new();
    for mode in [
        RouteMode::ForceColumn,
        RouteMode::ForceRuns,
        RouteMode::Adaptive,
    ] {
        v.push(("v1", Box::new(V1RunsSink::new(mode))));
        v.push(("v2", Box::new(V2MaximalSink::new(mode))));
    }
    v
}

#[test]
fn misaligned_chunk_is_accepted_by_safe_entry() {
    let m = misaligned(mixed);
    for (name, mut s) in sinks() {
        s.begin_block(&identity(), 256, MAX_LEN, 2);
        s.flush_chunk(&m.chunk, 2, &[], true)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
}

#[test]
fn misaligned_matches_aligned_output() {
    #[repr(C, align(64))]
    struct Aligned([u8; CHUNK_LEN]);
    let m = misaligned(mixed);
    let a = Box::new(Aligned(m.chunk));
    for mode in [RouteMode::ForceColumn, RouteMode::ForceRuns] {
        let len = 4000;
        let mut x = V2MaximalSink::new(mode);
        let mut y = V2MaximalSink::new(mode);
        x.begin_block(&identity(), 256, MAX_LEN, 80);
        y.begin_block(&identity(), 256, MAX_LEN, 80);
        let rx = x.flush_chunk(&m.chunk, len, &[], true);
        let ry = y.flush_chunk(&a.0, len, &[], true);
        assert_eq!(rx, ry);
        assert_eq!((x.maximal, x.ll, x.counts), (y.maximal, y.ll, y.counts));
    }
}

fn panics(f: impl FnOnce() + std::panic::UnwindSafe) -> bool {
    std::panic::catch_unwind(f).is_err()
}

#[test]
fn len_past_the_readable_padding_is_refused() {
    for (name, _) in sinks() {
        for bad in [CHUNK_LEN - 63, CHUNK_LEN, CHUNK_LEN + 1, usize::MAX] {
            let refused = panics(move || {
                let m = misaligned(mixed);
                let mut s = sinks().into_iter().find(|(n, _)| *n == name).unwrap().1;
                s.begin_block(&identity(), 256, MAX_LEN, 90);
                let _ = s.flush_chunk(&m.chunk, bad, &[], false);
            });
            assert!(refused, "{name}: len {bad} accepted");
        }
    }
}

#[test]
fn patch_at_or_past_len_is_refused() {
    // Before the gate, a patch in [len, 64 * ceil(len / 64)) set a literal bit past the masked
    // range and the runs path wrote records beyond its reservation.
    let len = 65;
    let cases: [&[u16]; 4] = [&[65], &[64, 127], &[3, 3], &[9, 4]];
    for (name, _) in sinks() {
        for patches in cases {
            let refused = panics(move || {
                let m = misaligned(|_| 0);
                let mut s = sinks().into_iter().find(|(n, _)| *n == name).unwrap().1;
                s.begin_block(&identity(), 256, MAX_LEN, 2);
                let _ = s.flush_chunk(&m.chunk, len, patches, false);
            });
            assert!(
                refused,
                "{name}: patches {patches:?} accepted with len {len}"
            );
        }
    }
}

#[test]
fn in_contract_patches_and_max_len_are_accepted() {
    let m = misaligned(mixed);
    for (name, mut s) in sinks() {
        s.begin_block(&identity(), 256, MAX_LEN, 90);
        s.flush_chunk(
            &m.chunk,
            CHUNK_LEN - 64,
            &[0, 7, CHUNK_LEN as u16 - 65],
            true,
        )
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
}

/// A bounded, reproducible sweep: random in-contract chunks at every alignment offset class
/// decode identically to the same bytes in an aligned buffer, for both sinks and all modes.
#[test]
fn random_in_contract_chunks_match_aligned_across_offsets() {
    #[repr(C, align(64))]
    struct Buf([u8; CHUNK_LEN + 64]);
    let mut seed = 0x6368_756e_6b5f_6374u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for round in 0..96 {
        let len = (next() as usize) % (CHUNK_LEN - 64 + 1);
        let run_heavy = round % 3 == 0;
        let mut bytes = [0u8; CHUNK_LEN];
        for b in bytes.iter_mut() {
            let r = next();
            *b = if run_heavy && r % 4 != 0 {
                (r >> 8) as u8 & 1
            } else {
                (r >> 16) as u8
            };
        }
        let mut patches: Vec<u16> = (0..len as u16).filter(|_| next() % 97 == 0).collect();
        patches.truncate(32);
        let off = 1 + (next() as usize) % 63;
        let mut buf = Box::new(Buf([0; CHUNK_LEN + 64]));
        buf.0[off..off + CHUNK_LEN].copy_from_slice(&bytes);
        // `[u8; N]` has alignment 1, so a safe reference may start at any offset.
        let shifted: &[u8; CHUNK_LEN] = buf.0[off..off + CHUNK_LEN].try_into().unwrap();
        let aligned = Box::new(Buf({
            let mut a = [0u8; CHUNK_LEN + 64];
            a[..CHUNK_LEN].copy_from_slice(&bytes);
            a
        }));
        let straight: &[u8; CHUNK_LEN] = aligned.0[..CHUNK_LEN].try_into().unwrap();
        for mode in [
            RouteMode::ForceColumn,
            RouteMode::ForceRuns,
            RouteMode::Adaptive,
        ] {
            let mut x = V2MaximalSink::new(mode);
            let mut y = V2MaximalSink::new(mode);
            x.begin_block(&identity(), 256, MAX_LEN, len / 50 + 1);
            y.begin_block(&identity(), 256, MAX_LEN, len / 50 + 1);
            let rx = x.flush_chunk(shifted, len, &patches, true);
            let ry = y.flush_chunk(straight, len, &patches, true);
            assert_eq!(rx, ry, "round {round} v2");
            assert_eq!((x.maximal, x.ll, x.counts), (y.maximal, y.ll, y.counts));
            let mut x = V1RunsSink::new(mode);
            let mut y = V1RunsSink::new(mode);
            x.begin_block(&identity(), 256, MAX_LEN, len / 50 + 1);
            y.begin_block(&identity(), 256, MAX_LEN, len / 50 + 1);
            let rx = x.flush_chunk(shifted, len, &patches, true);
            let ry = y.flush_chunk(straight, len, &patches, true);
            assert_eq!(rx, ry, "round {round} v1");
            assert_eq!((x.runs, x.ll, x.counts), (y.runs, y.ll, y.counts));
        }
    }
}
