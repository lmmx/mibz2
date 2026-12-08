#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` paid decoder composition probe:
//! `decoder-composition--absorbing-multi-anchor-walk`.

pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod stream_open;

use fused_scan_mtf::corpora::{build_corpora, bzip2_compress, Corpus};
use open_core::{EndpointMode, OpenConfig, WalkMode};

/// Registered end-to-end composed arms (`V2b_L16_S8_E2a` + walk variant).
pub fn e2e_config(walk: WalkMode) -> OpenConfig {
    OpenConfig {
        limit: 16,
        slot8: true,
        endpoint: EndpointMode::OverlaidAos6,
        walk,
    }
}

/// Deterministic `open_dense_rn` fixture (dense Open band `r/n` in `[0.15, 0.21)`, ~10.8 MB).
pub fn build_open_dense_rn_corpus() -> Corpus {
    let mut raw = Vec::with_capacity(12 * 900_000);
    let mut st = 0x9e37_79b9_7f4a_7c15u64;
    let tokens: &[&[u8]] = &[
        b"{\"id\":\"Q",
        b"\",\"type\":\"item\",\"labels\":{\"en\":\"",
        b"\"},\"claims\":{\"P31\":[{\"mainsnak\":{\"datatype\":\"wikibase-item\",\"datavalue\":{\"value\":{\"id\":\"Q",
        b"\"}}}}]}}\n",
        b"\",\"aliases\":{\"fr\":[\"",
        b"\",\"de\":\"",
        b"\",\"es\":\"",
        b"\",\"ru\":\"",
        b"\",\"zh\":\"",
        b"\",\"ja\":\"",
        b"\",\"pt\":\"",
        b"\",\"it\":\"",
    ];
    let vocab: &[&[u8]] = &[
        b"alpha", b"beta", b"gamma", b"delta", b"epsilon", b"zeta", b"theta", b"lambda",
        b"sigma", b"omega", b"north", b"south", b"east", b"west", b"river", b"mountain",
        b"valley", b"island", b"harbor", b"bridge", b"station", b"district", b"province",
        b"county", b"parish", b"village", b"museum", b"library", b"archive", b"journal",
        b"record", b"entity", b"schema", b"vector", b"matrix", b"kernel", b"stream",
        b"buffer", b"window", b"anchor", b"prefix", b"suffix", b"symbol", b"offset",
        b"length", b"stride", b"bucket", b"cursor", b"segment", b"cluster", b"network",
        b"channel", b"gateway", b"service", b"process", b"context", b"version", b"edition",
        b"catalog", b"summary", b"profile", b"history", b"archive", b"section",
    ];
    while raw.len() < 10_800_000 {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let qid = ((st >> 20) % 999_983) + 1;
        raw.extend_from_slice(tokens[0]);
        let mut num = [0u8; 10];
        let mut nlen = 0;
        let mut v = qid;
        while v > 0 {
            num[nlen] = b'0' + (v % 10) as u8;
            v /= 10;
            nlen += 1;
        }
        for b in num[..nlen].iter().rev() {
            raw.push(*b);
        }
        raw.extend_from_slice(tokens[1]);
        let w1 = vocab[((st >> 36) as usize) % vocab.len()];
        let w2 = vocab[((st >> 44) as usize) % vocab.len()];
        raw.extend_from_slice(w1);
        raw.push(b' ');
        raw.extend_from_slice(w2);
        let extra = ((st >> 52) as usize) % 6;
        raw.extend_from_slice(tokens[4 + extra]);
        let w3 = vocab[((st >> 28) as usize) % vocab.len()];
        raw.extend_from_slice(w3);
        raw.extend_from_slice(tokens[2]);
        let pid = ((st >> 12) % 97_777) + 1;
        let mut plen = 0;
        let mut pv = pid;
        while pv > 0 {
            num[plen] = b'0' + (pv % 10) as u8;
            pv /= 10;
            plen += 1;
        }
        for b in num[..plen].iter().rev() {
            raw.push(*b);
        }
        raw.extend_from_slice(tokens[3]);
    }
    raw.truncate(10_800_000);
    let bz2 = bzip2_compress(&raw, 9);
    let raw_sha256 = fused_scan_mtf::corpora::sha256_hex(&raw);
    let bz2_sha256 = fused_scan_mtf::corpora::sha256_hex(&bz2);
    Corpus {
        name: "open_dense_rn",
        raw,
        bz2,
        raw_sha256,
        bz2_sha256,
    }
}

/// Build the full 12-corpus deterministic suite (5 Open primary + 7 guards).
pub fn build_all_corpora() -> Vec<Corpus> {
    let mut list = build_corpora();
    list.push(build_open_dense_rn_corpus());
    list
}

pub fn build_chimeric_open_to_random() -> (Vec<u8>, Vec<u8>) {
    let mut raw = Vec::with_capacity(280_000);
    for i in 0..20_000u32 {
        raw.push(1);
        raw.push(2);
        raw.push(3);
        raw.push(if (i & 31) == 0 { 4 } else { 2 });
    }
    let mut st = 0x1234_5678_9abc_def0u64;
    for _ in 0..180_000 {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let b = 0x40 + (((st >> 33) as u8) % 180);
        raw.push(b);
    }
    let bz2 = bzip2_compress(&raw, 9);
    (raw, bz2)
}

pub fn build_chimeric_open_to_text() -> (Vec<u8>, Vec<u8>) {
    let mut raw = Vec::with_capacity(600_000);
    for i in 0..25_000u32 {
        raw.push(1);
        raw.push(2);
        raw.push(if (i & 15) == 0 { 3 } else { 1 });
        raw.push(2);
    }
    let words: &[&[u8]] = &[
        b"alpha ", b"beta ", b"gamma ", b"delta ", b"epsilon ", b"zeta ", b"theta ", b"lambda ",
        b"sigma ", b"omega ", b"permute ", b"interval ", b"return ", b"stream ", b"vector ",
        b"decode ", b"window ", b"anchor ", b"symbol ", b"prefix ", b"suffix ", b"kernel ",
        b"bridge ", b"matrix ", b"memory ", b"scalar ", b"buffer ", b"header ", b"footer ",
    ];
    let mut st = 0xfeed_face_cafe_beefu64;
    while raw.len() < 580_000 {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let w = words[((st >> 32) as usize) % words.len()];
        raw.extend_from_slice(w);
        if ((st >> 24) & 7) == 0 {
            let num = format!("{} ", (st >> 16) % 997);
            raw.extend_from_slice(num.as_bytes());
        }
    }
    let bz2 = bzip2_compress(&raw, 9);
    (raw, bz2)
}

#[cfg(test)]
mod tests {
    use super::{
        build_all_corpora, build_chimeric_open_to_random, build_chimeric_open_to_text, e2e_config,
    };
    use crate::open_core::lanes::{walk, Arena, WalkMode};
    use crate::open_core::INLINE;
    use crate::pipeline::{
        capture_open_snapshots, decode_parallel_vec, decode_seq, BlockEngine, MagicFinder,
    };
    use fused_scan_mtf::corpora::{
        build_alpha258_fixture, build_cross_chunk_run_fixture, build_false_magic_stream,
        build_malformed_cases, build_multistream_fixture, bzip2_compress, sha256_hex,
    };

    type SyntheticGraph = (Vec<u32>, Vec<u8>, Vec<[u8; INLINE]>, Vec<u8>, u32);

    /// Construct a synthetic Open edge graph from an arbitrary permutation + variable-length words
    /// (including `LONG` words > 16 bytes) and verify every `WalkMode` matches `ShipS4KA16`.
    fn make_synthetic_graph(perm: &[u32], word_lens: &[u8], seed: u64) -> SyntheticGraph {
        let m = perm.len();
        let bits = (u32::BITS - (m as u32 - 1).leading_zeros()).max(1);
        let mut spelling = Vec::new();
        let mut inline16: Vec<[u8; INLINE]> = Vec::new();
        let mut lens: Vec<u8> = Vec::new();
        let mut st = seed;
        // Populate 256 literal slots + custom variable words.
        for b in 0..=255u8 {
            let mut slot = [0u8; INLINE];
            slot[0] = b;
            inline16.push(slot);
            lens.push(1);
        }
        let mut edges = Vec::with_capacity(m);
        for (i, &nxt) in perm.iter().enumerate() {
            let wl = word_lens[i % word_lens.len()];
            let code = if wl == 1 {
                st = st.wrapping_mul(6364136223846793005).wrapping_add(1);
                ((st >> 40) & 0xFF) as u32
            } else if wl <= INLINE as u8 {
                let mut slot = [0u8; INLINE];
                for x in slot.iter_mut().take(usize::from(wl)) {
                    st = st.wrapping_mul(6364136223846793005).wrapping_add(1);
                    *x = (st >> 40) as u8;
                }
                let c = inline16.len() as u32;
                inline16.push(slot);
                lens.push(wl);
                c
            } else {
                // LONG word (> 16 B) stored in spelling with (start, end) packed in inline16[code][0..8].
                let off = spelling.len() as u32;
                for _ in 0..usize::from(wl) {
                    st = st.wrapping_mul(6364136223846793005).wrapping_add(1);
                    spelling.push((st >> 40) as u8);
                }
                let end = spelling.len() as u32;
                let mut slot = [0u8; INLINE];
                slot[0..4].copy_from_slice(&off.to_le_bytes());
                slot[4..8].copy_from_slice(&end.to_le_bytes());
                let c = inline16.len() as u32;
                inline16.push(slot);
                lens.push(u8::MAX);
                c
            };
            edges.push((code << bits) | nxt);
        }
        (edges, spelling, inline16, lens, bits)
    }

    fn compute_total_bytes(
        edges: &[u32],
        inline16: &[[u8; INLINE]],
        lens: &[u8],
        bits: u32,
        mark: u32,
        copies: usize,
    ) -> usize {
        let mask = (1u32 << bits) - 1;
        let mut j = mark;
        let mut cycle_bytes = 0usize;
        for _ in 0..edges.len() {
            let e = edges[j as usize];
            let code = (e >> bits) as usize;
            let l = lens[code];
            let wl = if l == u8::MAX {
                let start = u32::from_le_bytes(inline16[code][0..4].try_into().unwrap()) as usize;
                let end = u32::from_le_bytes(inline16[code][4..8].try_into().unwrap()) as usize;
                end - start
            } else {
                usize::from(l)
            };
            cycle_bytes += wl;
            j = e & mask;
            if j == mark {
                break;
            }
        }
        cycle_bytes * copies
    }

    #[test]
    fn test_synthetic_single_and_multicycle_permutations() {
        let sizes = [256usize, 257, 383, 512, 1024, 4099];
        let lens_pat = [1u8, 2, 5, 16, 17, 31, 63, 1, 3, 15, 24];
        let mut st = 0xCAFE_BABE_1234_5678u64;
        for &m in &sizes {
            // 1. Random single cycle (Fisher-Yates cyclic permutation).
            let mut order: Vec<u32> = (0..m as u32).collect();
            for i in (1..m).rev() {
                st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let j = ((st >> 32) as usize) % (i + 1);
                order.swap(i, j);
            }
            let mut perm = vec![0u32; m];
            for i in 0..m {
                perm[order[i] as usize] = order[(i + 1) % m];
            }
            let (base_edges, spelling, inline16, lens, bits) =
                make_synthetic_graph(&perm, &lens_pat, st);
            for &mark in &[0u32, (m / 3) as u32, (m - 1) as u32] {
                let n = compute_total_bytes(&base_edges, &inline16, &lens, bits, mark, 1);
                let mut ref_edges = base_edges.clone();
                let mut ref_out = Vec::new();
                let mut ref_arena = Arena::default();
                walk(
                    WalkMode::ShipS4KA16,
                    &mut ref_edges,
                    &spelling,
                    &inline16,
                    &lens,
                    n,
                    mark,
                    bits,
                    &mut ref_arena,
                    &mut ref_out,
                );
                assert_eq!(ref_edges, base_edges, "ShipS4KA16 left TAG bits set");
                for &(name, mode) in WalkMode::ALL {
                    let mut e = base_edges.clone();
                    let mut out = Vec::new();
                    let mut arena = Arena::default();
                    walk(mode, &mut e, &spelling, &inline16, &lens, n, mark, bits, &mut arena, &mut out);
                    assert_eq!(e, base_edges, "{name} left TAG bits set on m={m}");
                    assert_eq!(out, ref_out, "{name} mismatch on single-cycle m={m} mark={mark}");
                }
            }

            // 2. Multi-cycle periodic block (3 disjoint cycles, repeat mark's cycle 3x).
            let c1 = m / 3;
            let c2 = m / 3;
            let mut mc = vec![0u32; m];
            for (i, slot) in mc.iter_mut().enumerate().take(c1) {
                *slot = ((i + 1) % c1) as u32;
            }
            for i in 0..c2 {
                mc[c1 + i] = (c1 + (i + 1) % c2) as u32;
            }
            let c3 = m - c1 - c2;
            for i in 0..c3 {
                mc[c1 + c2 + i] = (c1 + c2 + (i + 1) % c3) as u32;
            }
            let (base_edges, spelling, inline16, lens, bits) =
                make_synthetic_graph(&mc, &[1, 4, 19, 2], st ^ 0x55AA);
            let mark = (c1 / 2) as u32;
            let n = compute_total_bytes(&base_edges, &inline16, &lens, bits, mark, 3);
            let mut ref_edges = base_edges.clone();
            let mut ref_out = Vec::new();
            let mut ref_arena = Arena::default();
            walk(
                WalkMode::ShipS4KA16,
                &mut ref_edges,
                &spelling,
                &inline16,
                &lens,
                n,
                mark,
                bits,
                &mut ref_arena,
                &mut ref_out,
            );
            for &(name, mode) in WalkMode::ALL {
                let mut e = base_edges.clone();
                let mut out = Vec::new();
                let mut arena = Arena::default();
                walk(mode, &mut e, &spelling, &inline16, &lens, n, mark, bits, &mut arena, &mut out);
                assert_eq!(e, base_edges, "{name} left TAG bits set on multi-cycle m={m}");
                assert_eq!(out, ref_out, "{name} mismatch on multi-cycle m={m}");
            }
        }
    }

    #[test]
    fn test_corrupt_nonbijective_graphs_fallback_cleanly() {
        let m = 512usize;
        let bits = 9u32;
        let mut inline16 = vec![[0u8; INLINE]; 256];
        let lens = vec![1u8; 256];
        for (b, slot) in inline16.iter_mut().enumerate() {
            slot[0] = b as u8;
        }
        // Corrupt rho-shaped graph: every row jumps into a 7-node trap cycle (non-bijection).
        let mut rho_edges = Vec::with_capacity(m);
        for i in 0..m as u32 {
            let next = if i < 7 { (i + 1) % 7 } else { i % 7 };
            rho_edges.push(((i & 0xFF) << bits) | next);
        }
        // Corrupt self-loop graph: all rows point to row 0.
        let self_edges: Vec<u32> = (0..m as u32).map(|i| (i & 0xFF) << bits).collect();

        for (label, base_edges) in [("rho", rho_edges), ("all_to_zero", self_edges)] {
            let mut ref_edges = base_edges.clone();
            let mut ref_out = Vec::new();
            let mut ref_arena = Arena::default();
            walk(
                WalkMode::ShipS4KA16,
                &mut ref_edges,
                &[],
                &inline16,
                &lens,
                m,
                13,
                bits,
                &mut ref_arena,
                &mut ref_out,
            );
            for &(name, mode) in WalkMode::ALL {
                let mut e = base_edges.clone();
                let mut out = Vec::new();
                let mut arena = Arena::default();
                walk(mode, &mut e, &[], &inline16, &lens, m, 13, bits, &mut arena, &mut out);
                assert_eq!(e, base_edges, "{name} corrupted edges on {label}");
                assert_eq!(out, ref_out, "{name} fallback mismatch on {label}");
            }
        }
    }

    fn assert_all_arms_exact(name: &str, raw: &[u8], bz2: &[u8]) {
        let ship = mibz2::decode(bz2).expect(name);
        assert_eq!(ship, raw, "{name}: mibz2::decode mismatch");
        let want_hash = sha256_hex(raw);
        for &(arm_name, mode) in WalkMode::ALL {
            let cfg = e2e_config(mode);
            let (out, _) = decode_seq(bz2, BlockEngine::FusedStream(cfg)).expect(arm_name);
            assert_eq!(sha256_hex(&out), want_hash, "{name}/{arm_name} seq mismatch");
        }
        // Parallel check on key representative modes.
        for mode in [WalkMode::ShipS4KA16, WalkMode::S1KA64, WalkMode::AbsS2KA128M32] {
            let (out, _) = decode_parallel_vec(
                bz2,
                2,
                BlockEngine::FusedStream(e2e_config(mode)),
                MagicFinder::SafeF4,
            )
            .expect(name);
            assert_eq!(sha256_hex(&out), want_hash, "{name}/{mode:?} par2 mismatch");
        }
    }

    #[test]
    fn test_all_malformed_parity() {
        for (name, bad) in build_malformed_cases() {
            let want = mibz2::decode(&bad).unwrap_err();
            for &(arm_name, mode) in WalkMode::ALL {
                let got = decode_seq(&bad, BlockEngine::FusedStream(e2e_config(mode))).unwrap_err();
                assert_eq!(&got, &want.kind, "malformed {name} on {arm_name}");
            }
        }
    }

    #[test]
    fn test_chimeric_alpha258_multistream_false_magic_and_boundaries() {
        let (r1, b1) = build_chimeric_open_to_random();
        assert_all_arms_exact("chimeric_open_to_random", &r1, &b1);
        let (r2, b2) = build_chimeric_open_to_text();
        assert_all_arms_exact("chimeric_open_to_text", &r2, &b2);

        let (a_raw, a_bz2) = build_alpha258_fixture();
        assert_all_arms_exact("alpha258", &a_raw, &a_bz2);
        let (cc_raw, cc_bz2) = build_cross_chunk_run_fixture();
        assert_all_arms_exact("cross_chunk", &cc_raw, &cc_bz2);
        let (ms_raw, ms_bz2) = build_multistream_fixture();
        assert_all_arms_exact("multistream_4x", &ms_raw, &ms_bz2);
        let (fm_raw, fm_bz2) = build_false_magic_stream();
        assert_all_arms_exact("false_magic_8x", &fm_raw, &fm_bz2);

        for &sz in &[1usize, 2, 16, 255, 256, 257, 4096, 32769] {
            let raw: Vec<u8> = (0..sz).map(|i| ((i * 31 + 7) % 13) as u8).collect();
            let bz2 = bzip2_compress(&raw, 1);
            assert_all_arms_exact(&format!("boundary_{sz}"), &raw, &bz2);
        }
    }

    #[test]
    fn test_snapshots_exact_on_open_corpora() {
        for c in build_all_corpora() {
            if !matches!(c.name, "keyed_r08" | "open_low_rn" | "open_dense_rn") {
                continue;
            }
            let snaps = capture_open_snapshots(&c.bz2).expect(c.name);
            assert!(!snaps.is_empty(), "{}: expected Open snapshots", c.name);
            for &(arm_name, mode) in WalkMode::ALL {
                let mut arena = Arena::default();
                let mut out = Vec::new();
                for (bi, s) in snaps.iter().enumerate() {
                    let mut e = s.edges.clone();
                    walk(
                        mode,
                        &mut e,
                        &s.spelling,
                        &s.inline16,
                        &s.lens,
                        s.n,
                        s.mark,
                        s.bits,
                        &mut arena,
                        &mut out,
                    );
                    assert_eq!(out, s.expected, "{}/{arm_name} block {bi} mismatch", c.name);
                }
            }
        }
    }
}
