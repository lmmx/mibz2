#![forbid(unsafe_code)]
//! `decoder-composition--aos4-packed32-direct-tape-open`
//!
//! 100% `#![forbid(unsafe_code)]` composition probe evaluating three mechanisms atop `#2391`
//! (`denser-anchor-quadspell-cycle-pool`) + `V6c`/`V6` (`zero-outq-forward-dense-anchor`) +
//! `V3B` (`rle-certified-packed-direct-out`) + L3-bounded zero-handover pooling:
//! - M1a (`aos4-u16link-overlay-endpoint`): 16B cache-line-aligned `Aos4` (`[u32; 4]`) endpoint
//!   elimination overlaid inside `edges` (automatic `Aos6` fallback when `most > 65_535`).
//! - M1b (`direct-packed32-dict-emit`): direct `PackedWord32` (`[u8; 32]`) dictionary emission
//!   inside `induced_aos4_packed32` (zero `inline16`, zero `lens`, zero post-pass conversion,
//!   `17..=31 B` words kept out of `spelling`, `+32 B` trailing zero pad on `spelling`).
//! - M2 (`direct-tape-zero-copy-chase`): zero-copy `DirectTapeChase` chasing `K = 12` lanes
//!   directly into pre-sized `arena.tape` (eliminating `8 KiB` `chase_buf` and `~53M` copies).

#[allow(dead_code)]
pub mod fast_seg;
pub mod open_core;
pub mod pipeline;
pub mod pool;
pub mod stream_open;

use mibz2::ErrorKind;
use open_core::OpenConfig;
use pipeline::{
    check_end_magic, decode_overlapping_2391_sink, decode_seq_cold16_sink, decode_seq_sink,
    parse_stream_header, FusedWorker, PipelineStats,
};
use pool::{decode_l3_pool_sink, PoolConfig};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmKind {
    /// Production baseline (`mibz2::BzReader`).
    Ship,
    /// Exact `#2391` (`Aos6` + `Dual2Inl16` + `Eager2391` + original `#2391` overlapping pool).
    Local2391(OpenConfig),
    /// Composition arms using L3-bounded zero-handover pool in parallel mode.
    LocalL3(OpenConfig),
}

pub const ARMS: &[(&str, ArmKind)] = &[
    ("C0_ship", ArmKind::Ship),
    ("C1_2391", ArmKind::Local2391(OpenConfig::C1_2391)),
    ("C2_prior_best", ArmKind::LocalL3(OpenConfig::C2_PRIOR_BEST)),
    ("V1_aos4_only", ArmKind::LocalL3(OpenConfig::V1_AOS4_ONLY)),
    (
        "V2_aos4_directp32",
        ArmKind::LocalL3(OpenConfig::V2_AOS4_DIRECT_P32),
    ),
    (
        "V2b_aos4_directp32_nopairs",
        ArmKind::LocalL3(OpenConfig::V2B_AOS4_DIRECT_P32_NOPAIRS),
    ),
    (
        "V3_direct_tape_only",
        ArmKind::LocalL3(OpenConfig::V3_DIRECT_TAPE_ONLY),
    ),
    (
        "V4_composed_nomemset",
        ArmKind::LocalL3(OpenConfig::V4_COMPOSED_NOMEMSET),
    ),
    (
        "V4b_composed_withpairs",
        ArmKind::LocalL3(OpenConfig::V4B_COMPOSED_WITHPAIRS),
    ),
    (
        "V4c_composed_dual2",
        ArmKind::LocalL3(OpenConfig::V4C_COMPOSED_DUAL2),
    ),
    (
        "V5_composed_privoutq",
        ArmKind::LocalL3(OpenConfig::V5_COMPOSED_PRIVOUTQ),
    ),
    (
        "V6_aos6_p32_dt",
        ArmKind::LocalL3(OpenConfig::V6_AOS6_P32_DT),
    ),
    (
        "V7_aos6_p32_dt_smartoutq",
        ArmKind::LocalL3(OpenConfig::V7_AOS6_P32_DT_SMARTOUTQ),
    ),
    (
        "V8_aos4_p32_dt_smartoutq",
        ArmKind::LocalL3(OpenConfig::V8_AOS4_P32_DT_SMARTOUTQ),
    ),
];

pub const PROTOCOL_ARMS: &[&str] = &[
    "C0_ship",
    "C1_2391",
    "C2_prior_best",
    "V1_aos4_only",
    "V2_aos4_directp32",
    "V3_direct_tape_only",
    "V4_composed_nomemset",
    "V5_composed_privoutq",
];

pub fn find_arm(name: &str) -> Option<ArmKind> {
    ARMS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
}

pub fn decode_arm_seq_sink<F: FnMut(&[u8])>(
    kind: ArmKind,
    data: &[u8],
    cold16: bool,
    mut sink: F,
) -> Result<Option<PipelineStats>, ErrorKind> {
    match kind {
        ArmKind::Ship => {
            use std::io::Read;
            let mut out = Vec::new();
            let mut r = mibz2::BzReader::new(data);
            r.read_to_end(&mut out).map_err(io_to_errorkind)?;
            sink(&out);
            Ok(None)
        }
        ArmKind::Local2391(cfg) | ArmKind::LocalL3(cfg) => {
            let st = if cold16 {
                decode_seq_cold16_sink(data, cfg, sink)?
            } else {
                decode_seq_sink(data, cfg, sink)?
            };
            Ok(Some(st))
        }
    }
}

pub fn decode_arm_par_sink<F: FnMut(&[u8])>(
    kind: ArmKind,
    data: &std::sync::Arc<[u8]>,
    threads: usize,
    mut sink: F,
) -> Result<Option<PipelineStats>, ErrorKind> {
    match kind {
        ArmKind::Ship => {
            use std::io::{Cursor, Read};
            let mut out = Vec::new();
            let mut r =
                mibz2::BzReader::parallel(Cursor::new(std::sync::Arc::clone(data)), threads);
            r.read_to_end(&mut out).map_err(io_to_errorkind)?;
            sink(&out);
            Ok(None)
        }
        ArmKind::Local2391(cfg) => {
            let st = decode_overlapping_2391_sink(data, threads, cfg, sink)?;
            Ok(Some(st))
        }
        ArmKind::LocalL3(cfg) => {
            let st = decode_l3_pool_sink(data, threads, cfg, PoolConfig::default(), sink)?;
            Ok(Some(st))
        }
    }
}

fn io_to_errorkind(e: std::io::Error) -> ErrorKind {
    if let Some(me) = e.get_ref().and_then(|r| r.downcast_ref::<mibz2::Error>()) {
        me.kind.clone()
    } else {
        ErrorKind::Truncated
    }
}

/// Verify bit-exact parity of `Aos4` (`V1_AOS4_ONLY`) vs `Aos6` (`C2_PRIOR_BEST`) on every Open
/// block in `data`: identical `edges`, `spelling`, `inline16`, `lens`, `mark`, `bits`, plus exact
/// word-by-word parity of direct `PackedWord32` (`V2` and `V2b`) against `Aos6`.
pub fn verify_aos4_vs_aos6_edges_exact(data: &[u8]) -> Result<usize, String> {
    let mut base_fw = FusedWorker::default();
    let mut aos4_fw = FusedWorker::default();
    let mut p32_fw = FusedWorker::default();
    let mut p32_np_fw = FusedWorker::default();
    let mut out0 = Vec::new();
    let mut out1 = Vec::new();
    let mut out2 = Vec::new();
    let mut out3 = Vec::new();

    let mut stream_level = parse_stream_header(data, 0).map_err(|e| format!("{e:?}"))?;
    let mut cur_bit = 32u64;
    let mut combined_crc = 0u32;
    let mut checked_open = 0usize;
    let mut blk_idx = 0usize;

    loop {
        if let Some(byte_pos) =
            check_end_magic(data, cur_bit, combined_crc).map_err(|e| format!("{e:?}"))?
        {
            if byte_pos >= data.len() {
                break;
            }
            stream_level = parse_stream_header(data, byte_pos).map_err(|e| format!("{e:?}"))?;
            cur_bit = ((byte_pos as u64) + 4) * 8;
            combined_crc = 0;
            continue;
        }
        out0.clear();
        out1.clear();
        out2.clear();
        out3.clear();
        let (dm, b0) = base_fw
            .prepare_block_edges(
                data,
                cur_bit,
                stream_level,
                OpenConfig::C2_PRIOR_BEST,
                &mut out0,
            )
            .map_err(|e| format!("blk {blk_idx} base: {e:?}"))?;
        let (_, b1) = aos4_fw
            .prepare_block_edges(
                data,
                cur_bit,
                stream_level,
                OpenConfig::V1_AOS4_ONLY,
                &mut out1,
            )
            .map_err(|e| format!("blk {blk_idx} aos4: {e:?}"))?;
        let (_, b2) = p32_fw
            .prepare_block_edges(
                data,
                cur_bit,
                stream_level,
                OpenConfig::V2_AOS4_DIRECT_P32,
                &mut out2,
            )
            .map_err(|e| format!("blk {blk_idx} p32: {e:?}"))?;
        let (_, b3) = p32_np_fw
            .prepare_block_edges(
                data,
                cur_bit,
                stream_level,
                OpenConfig::V2B_AOS4_DIRECT_P32_NOPAIRS,
                &mut out3,
            )
            .map_err(|e| format!("blk {blk_idx} p32_np: {e:?}"))?;

        if let Some(ref p0) = b0 {
            let p1 = b1
                .as_ref()
                .ok_or_else(|| format!("blk {blk_idx}: aos4 returned None"))?;
            let p2 = b2
                .as_ref()
                .ok_or_else(|| format!("blk {blk_idx}: p32 returned None"))?;
            let p3 = b3
                .as_ref()
                .ok_or_else(|| format!("blk {blk_idx}: p32_np returned None"))?;
            if p0.edges.len() != p1.edges.len()
                || p0.mark != p1.mark
                || p0.bits != p1.bits
                || p0.edges.len() != p2.edges.len()
                || p0.mark != p2.mark
                || p0.bits != p2.bits
                || p0.edges.len() != p3.edges.len()
                || p0.mark != p3.mark
                || p0.bits != p3.bits
            {
                return Err(format!("blk {blk_idx}: shape/mark/bits mismatch"));
            }
            let mask = (1u32 << p0.bits) - 1;
            fn word16(p: &open_core::PreparedOpenBlock, c: usize) -> &[u8] {
                if p.lens[c] == u8::MAX {
                    let s = u32::from_le_bytes(p.inline16[c][..4].try_into().unwrap()) as usize;
                    let e = u32::from_le_bytes(p.inline16[c][4..8].try_into().unwrap()) as usize;
                    &p.spelling[s..e]
                } else {
                    &p.inline16[c][..usize::from(p.lens[c])]
                }
            }
            fn word32(p: &open_core::PreparedOpenBlock, c: usize) -> &[u8] {
                let slot = &p.words32[c];
                if slot[31] == u8::MAX {
                    let s = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
                    let e = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
                    &p.spelling[s..e]
                } else {
                    &slot[..usize::from(slot[31])]
                }
            }
            for idx in 0..p0.edges.len() {
                let e0 = p0.edges[idx];
                let e1 = p1.edges[idx];
                let e2 = p2.edges[idx];
                let e3 = p3.edges[idx];
                if (e0 & mask) != (e1 & mask)
                    || (e0 & mask) != (e2 & mask)
                    || (e0 & mask) != (e3 & mask)
                {
                    return Err(format!("blk {blk_idx} edge {idx}: target mismatch"));
                }
                let w0 = word16(p0, (e0 >> p0.bits) as usize);
                let w1 = word16(p1, (e1 >> p1.bits) as usize);
                let w2 = word32(p2, (e2 >> p2.bits) as usize);
                let w3 = word32(p3, (e3 >> p3.bits) as usize);
                if w0 != w1 || w0 != w2 || w0 != w3 {
                    return Err(format!(
                        "blk {blk_idx} edge {idx}: word mismatch lens=({},{},{},{})",
                        w0.len(),
                        w1.len(),
                        w2.len(),
                        w3.len()
                    ));
                }
            }
            checked_open += 1;
        }
        combined_crc = combined_crc.rotate_left(1) ^ dm.crc;
        cur_bit = dm.end_bit;
        blk_idx += 1;
    }

    Ok(checked_open)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fused_scan_mtf::corpora::build_corpora;
    use mibz2::BzReader;
    use std::io::Read;

    fn ref_decode(bz2: &[u8]) -> Result<Vec<u8>, ErrorKind> {
        let mut out = Vec::new();
        match BzReader::new(bz2).read_to_end(&mut out) {
            Ok(_) => Ok(out),
            Err(e) => {
                if let Some(me) = e.get_ref().and_then(|r| r.downcast_ref::<mibz2::Error>()) {
                    Err(me.kind.clone())
                } else {
                    panic!("unexpected io err: {e:?}");
                }
            }
        }
    }

    #[test]
    fn aos4_vs_aos6_bit_exact_and_full_arm_parity() {
        let corpora = build_corpora();
        let mut total_open = 0usize;
        for c in &corpora {
            let n_open = verify_aos4_vs_aos6_edges_exact(&c.bz2)
                .unwrap_or_else(|e| panic!("edges mismatch on {}: {e}", c.name));
            total_open += n_open;

            let expected = ref_decode(&c.bz2).expect("ref decode");
            let bz2_arc: std::sync::Arc<[u8]> = std::sync::Arc::from(c.bz2.as_slice());
            for &(name, kind) in ARMS {
                if kind == ArmKind::Ship {
                    continue;
                }
                let mut got = Vec::new();
                decode_arm_seq_sink(kind, &c.bz2, false, |ch| got.extend_from_slice(ch))
                    .unwrap_or_else(|e| panic!("seq {name} on {} failed: {e:?}", c.name));
                assert_eq!(got, expected, "seq mismatch {name} on {}", c.name);

                let mut got16 = Vec::new();
                decode_arm_seq_sink(kind, &c.bz2, true, |ch| got16.extend_from_slice(ch))
                    .unwrap_or_else(|e| panic!("cold16 {name} on {} failed: {e:?}", c.name));
                assert_eq!(got16, expected, "cold16 mismatch {name} on {}", c.name);

                let mut got2 = Vec::new();
                decode_arm_par_sink(kind, &bz2_arc, 2, |ch| got2.extend_from_slice(ch))
                    .unwrap_or_else(|e| panic!("par2 {name} on {} failed: {e:?}", c.name));
                assert_eq!(got2, expected, "par2 mismatch {name} on {}", c.name);
            }
        }
        assert!(total_open > 0, "expected Open blocks in builtin corpora");
    }

    #[test]
    fn multistream_concatenated_parity() {
        let corpora = build_corpora();
        let mut concat = Vec::new();
        for c in corpora.iter().take(3) {
            concat.extend_from_slice(&c.bz2);
        }
        let expected = ref_decode(&concat).expect("ref concat");
        let concat_arc: std::sync::Arc<[u8]> = std::sync::Arc::from(concat.as_slice());
        for &name in PROTOCOL_ARMS {
            let kind = find_arm(name).unwrap();
            let mut got_seq = Vec::new();
            decode_arm_seq_sink(kind, &concat, false, |ch| got_seq.extend_from_slice(ch))
                .unwrap_or_else(|e| panic!("concat seq {name}: {e:?}"));
            assert_eq!(got_seq, expected, "concat seq mismatch {name}");

            let mut got_par = Vec::new();
            decode_arm_par_sink(kind, &concat_arc, 2, |ch| got_par.extend_from_slice(ch))
                .unwrap_or_else(|e| panic!("concat par2 {name}: {e:?}"));
            assert_eq!(got_par, expected, "concat par2 mismatch {name}");
        }
    }

    #[test]
    fn malformed_errorkind_parity_13_of_13() {
        let valid = build_corpora().remove(0).bz2;
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("short_header", b"BZ".to_vec()),
            ("bad_magic", b"BZg9".to_vec()),
            ("bad_level_0", b"BZh0".to_vec()),
            ("bad_level_x", b"BZhx".to_vec()),
            ("trunc_after_hdr", b"BZh9".to_vec()),
            ("trunc_mid_block", valid[..valid.len() / 2].to_vec()),
            ("trunc_tail", valid[..valid.len() - 2].to_vec()),
        ];
        let mut bad_crc = valid.clone();
        bad_crc[12] ^= 0xFF;
        cases.push(("corrupt_block", bad_crc));
        let mut bad_scrc = valid.clone();
        let len = bad_scrc.len();
        bad_scrc[len - 2] ^= 0xFF;
        cases.push(("corrupt_stream_crc", bad_scrc));
        let mut trailing = valid.clone();
        trailing.extend_from_slice(b"XXXX");
        cases.push(("trailing_bad_hdr", trailing));
        let mut trunc_ms = valid.clone();
        trunc_ms.extend_from_slice(b"BZh");
        cases.push(("trunc_second_stream", trunc_ms));
        let mut bad_blk_magic = b"BZh9".to_vec();
        bad_blk_magic.extend_from_slice(&[0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0]);
        cases.push(("bad_block_magic", bad_blk_magic));
        assert_eq!(cases.len(), 13);

        for (label, data) in &cases {
            let want = ref_decode(data).expect_err(label);
            let data_arc: std::sync::Arc<[u8]> = std::sync::Arc::from(data.as_slice());
            for &name in PROTOCOL_ARMS {
                if name == "C0_ship" {
                    continue;
                }
                let kind = find_arm(name).unwrap();
                let got_seq = decode_arm_seq_sink(kind, data, false, |_| {}).expect_err(label);
                assert_eq!(got_seq, want, "seq ErrorKind mismatch {name} on {label}");

                let got_par = decode_arm_par_sink(kind, &data_arc, 2, |_| {}).expect_err(label);
                assert_eq!(got_par, want, "par2 ErrorKind mismatch {name} on {label}");
            }
        }
    }
}
