#![forbid(unsafe_code)]
//! Standalone `#![forbid(unsafe_code)]` decoder composition probe for
//! `decoder-composition--packed32-limit-l2-overlay-open`:
//! - **M1 (`direct-packed32-adaptive-limit-open`)**: Direct `PackedWord32` emission inside
//!   `endpoint::induced_aos6_p32` (`INLINE_P32 = 31`, zero `inline16`/`lens`/`build_words32`)
//!   co-designed with re-optimized Open `LIMIT ∈ {4..32}`.
//! - **M2 (`lifetime-overlaid-zero-memset-open-arena`)**: Native `&mut [u16]` `OutQ16`
//!   (`outq_u16`, `512`-rank / `1024`-rank chunks) sharing ONE persistent zero-memset
//!   `shared_u16: Vec<u16>` across Phase 1–2 (`OutQ16`) and Phase 3–4 (`cycle_tape`), plus
//!   `Slot4OutqNoClear` (`0 B` extra OutQ heap) ablation.
//! - **M3 (`bounds-free-padded-chase-composed-open`)**: Power-of-2-safe bounds-check-free
//!   `chase_batch_masked::<K>` (`edges[(jj[i] & mask) as usize]`), tuned across `K ∈ {8, 12}`,
//!   `A ∈ {32, 64}`, `SLAB ∈ {8, 16} KiB`, `Single` vs `Dual2`, composed inside the `#2436`
//!   L3-bounded zero-handover pool (`cap8`, LIFO hot reuse, `<= 64 KiB` inline bypass, `SegGate`).

pub mod open_core;
pub mod pool;
pub mod stream_open;
pub mod worker;

pub use open_core::{CycleConfig, OpenAnatomy, OpenConfig, OpenHeapBreakdown, OutqMode, SpellLeaf};
pub use pool::{
    decode_l3_pool_sink, decode_seq_cold16_sink, decode_seq_sink, PoolConfig, PoolStats,
    DEFAULT_READY_BYTES_CAP,
};
pub use stream_open::RouteStats;
pub use worker::{FullAnatomy, OpenWorker, SegGate, WorkerHeapStats};

/// Named arm lookup for CLI benchmarks, Callgrind targets, and tests.
pub fn resolve_arm(name: &str) -> Option<OpenConfig> {
    match name {
        "C2_defoutq_p32" => Some(OpenConfig::C2_DEFOUTQ_P32),
        "C3_v6_priv_p32" => Some(OpenConfig::C3_V6_PRIV_P32),
        // Stage 0 M1 direct PackedWord32 LIMIT sweep (on DeferredOut and PrivateHotOutq)
        "M1_def_L4" => Some(m1_cfg(4, OutqMode::DeferredOut, false)),
        "M1_def_L6" => Some(m1_cfg(6, OutqMode::DeferredOut, false)),
        "M1_def_L8" => Some(m1_cfg(8, OutqMode::DeferredOut, false)),
        "M1_def_L10" => Some(m1_cfg(10, OutqMode::DeferredOut, false)),
        "M1_def_L12" => Some(m1_cfg(12, OutqMode::DeferredOut, false)),
        "M1_def_L16" => Some(m1_cfg(16, OutqMode::DeferredOut, false)),
        "M1_def_L20" => Some(m1_cfg(20, OutqMode::DeferredOut, false)),
        "M1_def_L24" => Some(m1_cfg(24, OutqMode::DeferredOut, false)),
        "M1_def_L32" => Some(m1_cfg(32, OutqMode::DeferredOut, false)),
        // Stage 1 M1 + M2 overlays (OverlayU16Chunk512, OverlayU16Chunk1024, Slot4OutqNoClear)
        "M2_ovl512_L8" => Some(m1_cfg(8, OutqMode::OverlayU16Chunk512, false)),
        "M2_ovl512_L10" => Some(m1_cfg(10, OutqMode::OverlayU16Chunk512, false)),
        "M2_ovl512_L12" => Some(m1_cfg(12, OutqMode::OverlayU16Chunk512, false)),
        "M2_ovl512_L16" => Some(m1_cfg(16, OutqMode::OverlayU16Chunk512, false)),
        "M2_ovl512_L20" => Some(m1_cfg(20, OutqMode::OverlayU16Chunk512, false)),
        "M2_ovl512_L24" => Some(m1_cfg(24, OutqMode::OverlayU16Chunk512, false)),
        "M2_ovl1024_L16" => Some(m1_cfg(16, OutqMode::OverlayU16Chunk1024, false)),
        "M2_ovl1024_L20" => Some(m1_cfg(20, OutqMode::OverlayU16Chunk1024, false)),
        "M2_noclear_L16" => Some(m1_cfg(16, OutqMode::Slot4OutqNoClear, false)),
        "M2_noclear_L12" => Some(m1_cfg(12, OutqMode::Slot4OutqNoClear, false)),
        "M2_noclear_L8" => Some(m1_cfg(8, OutqMode::Slot4OutqNoClear, false)),
        // Stage 1 M1 + M2 + M3 bounds-free masked chase + leaf/slab/K/A variants
        "M3_ovl512_L16_msk" => Some(m1_cfg(16, OutqMode::OverlayU16Chunk512, true)),
        "M3_ovl512_L12_msk" => Some(m1_cfg(12, OutqMode::OverlayU16Chunk512, true)),
        "M3_ovl512_L10_msk" => Some(m1_cfg(10, OutqMode::OverlayU16Chunk512, true)),
        "M3_ovl512_L8_msk" => Some(m1_cfg(8, OutqMode::OverlayU16Chunk512, true)),
        "M3_ovl512_L20_msk" => Some(m1_cfg(20, OutqMode::OverlayU16Chunk512, true)),
        "M3_ovl512_L24_msk" => Some(m1_cfg(24, OutqMode::OverlayU16Chunk512, true)),
        "M3_ovl512_L32_msk" => Some(m1_cfg(32, OutqMode::OverlayU16Chunk512, true)),
        "M3_ovl512_L24_k8" => Some(OpenConfig {
            cycle: CycleConfig {
                lanes: 8,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(24, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L24_a64" => Some(OpenConfig {
            cycle: CycleConfig {
                anchors: 64,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(24, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L24_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                slab_bytes: 8 * 1024,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(24, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L24_d2" => Some(OpenConfig {
            cycle: CycleConfig {
                leaf: SpellLeaf::P32Dual2,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(24, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L16_k8_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                anchors: 32,
                lanes: 8,
                slab_bytes: 8 * 1024,
                leaf: SpellLeaf::P32Single,
                masked_chase: true,
            },
            ..m1_cfg(16, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L24_k8_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                anchors: 32,
                lanes: 8,
                slab_bytes: 8 * 1024,
                leaf: SpellLeaf::P32Single,
                masked_chase: true,
            },
            ..m1_cfg(24, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L32_k8_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                anchors: 32,
                lanes: 8,
                slab_bytes: 8 * 1024,
                leaf: SpellLeaf::P32Single,
                masked_chase: true,
            },
            ..m1_cfg(32, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L32_k8_a64_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                anchors: 64,
                lanes: 8,
                slab_bytes: 8 * 1024,
                leaf: SpellLeaf::P32Single,
                masked_chase: true,
            },
            ..m1_cfg(32, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L24_k8_a64_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                anchors: 64,
                lanes: 8,
                slab_bytes: 8 * 1024,
                leaf: SpellLeaf::P32Single,
                masked_chase: true,
            },
            ..m1_cfg(24, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L32_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                anchors: 32,
                lanes: 12,
                slab_bytes: 8 * 1024,
                leaf: SpellLeaf::P32Single,
                masked_chase: true,
            },
            ..m1_cfg(32, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl1024_L16_msk" => Some(m1_cfg(16, OutqMode::OverlayU16Chunk1024, true)),
        "M3_ovl1024_L24_msk" => Some(m1_cfg(24, OutqMode::OverlayU16Chunk1024, true)),
        "M3_noclear_L16_msk" => Some(m1_cfg(16, OutqMode::Slot4OutqNoClear, true)),
        "M3_noclear_L24_msk" => Some(m1_cfg(24, OutqMode::Slot4OutqNoClear, true)),
        "M3_noclear_L12_msk" => Some(m1_cfg(12, OutqMode::Slot4OutqNoClear, true)),
        "M3_ovl512_L16_k8" => Some(OpenConfig {
            cycle: CycleConfig {
                lanes: 8,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(16, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L16_a64" => Some(OpenConfig {
            cycle: CycleConfig {
                anchors: 64,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(16, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L16_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                slab_bytes: 8 * 1024,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(16, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L16_d2" => Some(OpenConfig {
            cycle: CycleConfig {
                leaf: SpellLeaf::P32Dual2,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(16, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L16_d2_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                slab_bytes: 8 * 1024,
                leaf: SpellLeaf::P32Dual2,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(16, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L12_d2" => Some(OpenConfig {
            cycle: CycleConfig {
                leaf: SpellLeaf::P32Dual2,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(12, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_ovl512_L12_s8" => Some(OpenConfig {
            cycle: CycleConfig {
                slab_bytes: 8 * 1024,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(12, OutqMode::OverlayU16Chunk512, true)
        }),
        "M3_noclear_L16_d2" => Some(OpenConfig {
            cycle: CycleConfig {
                leaf: SpellLeaf::P32Dual2,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(16, OutqMode::Slot4OutqNoClear, true)
        }),
        "M3_priv_L16_msk" => Some(m1_cfg(16, OutqMode::PrivateHotOutq, true)),
        "M3_priv_L16_d2" => Some(OpenConfig {
            cycle: CycleConfig {
                leaf: SpellLeaf::P32Dual2,
                masked_chase: true,
                ..CycleConfig::DEFAULT_A32_K12_S16
            },
            ..m1_cfg(16, OutqMode::PrivateHotOutq, true)
        }),
        _ => None,
    }
}

pub const fn m1_cfg(limit: u32, outq_mode: OutqMode, masked_chase: bool) -> OpenConfig {
    OpenConfig {
        limit,
        direct_p32: true,
        outq_mode,
        cycle: CycleConfig {
            anchors: 32,
            lanes: 12,
            slab_bytes: 16 * 1024,
            leaf: SpellLeaf::P32Single,
            masked_chase,
        },
        collect_anatomy: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use denser_anchor_quadspell_cycle_pool::{
        build_chimeric_open_to_random, build_chimeric_open_to_text,
    };
    use fused_scan_mtf::corpora::{
        build_alpha258_fixture, build_corpora, build_cross_chunk_run_fixture,
        build_false_magic_stream, build_malformed_cases, build_multistream_fixture, sha256_hex,
    };
    use mibz2::ErrorKind;
    use std::io::{Cursor, Read};

    fn ship_decode(data: &[u8]) -> Result<Vec<u8>, ErrorKind> {
        let mut out = Vec::new();
        match mibz2::BzReader::new(Cursor::new(data)).read_to_end(&mut out) {
            Ok(_) => Ok(out),
            Err(e) => {
                if let Some(me) = e.get_ref().and_then(|r| r.downcast_ref::<mibz2::Error>()) {
                    Err(me.kind.clone())
                } else {
                    Err(ErrorKind::Truncated)
                }
            }
        }
    }

    fn decode_vec_seq(data: &[u8], cfg: OpenConfig) -> Result<Vec<u8>, ErrorKind> {
        let mut out = Vec::new();
        decode_seq_sink(data, cfg, |s| out.extend_from_slice(s))?;
        Ok(out)
    }

    fn decode_vec_cold16(data: &[u8], cfg: OpenConfig) -> Result<Vec<u8>, ErrorKind> {
        let mut out = Vec::new();
        decode_seq_cold16_sink(data, cfg, |s| out.extend_from_slice(s))?;
        Ok(out)
    }

    fn decode_vec_pool(data: &[u8], threads: usize, cfg: OpenConfig) -> Result<Vec<u8>, ErrorKind> {
        let mut out = Vec::new();
        decode_l3_pool_sink(data, threads, cfg, PoolConfig::default(), |s| {
            out.extend_from_slice(s)
        })?;
        Ok(out)
    }

    #[test]
    fn exact_bytes_across_limits_overlays_and_masked_chase() {
        let corpora = build_corpora();
        let arms = [
            OpenConfig::C2_DEFOUTQ_P32,
            OpenConfig::C3_V6_PRIV_P32,
            m1_cfg(4, OutqMode::OverlayU16Chunk512, true),
            m1_cfg(8, OutqMode::OverlayU16Chunk512, true),
            m1_cfg(12, OutqMode::OverlayU16Chunk512, true),
            m1_cfg(16, OutqMode::OverlayU16Chunk512, true),
            m1_cfg(20, OutqMode::OverlayU16Chunk512, true),
            m1_cfg(32, OutqMode::OverlayU16Chunk512, true),
            m1_cfg(16, OutqMode::OverlayU16Chunk1024, true),
            m1_cfg(16, OutqMode::Slot4OutqNoClear, true),
            OpenConfig {
                cycle: CycleConfig {
                    anchors: 64,
                    lanes: 8,
                    slab_bytes: 8 * 1024,
                    leaf: SpellLeaf::P32Dual2,
                    masked_chase: true,
                },
                ..m1_cfg(12, OutqMode::OverlayU16Chunk512, true)
            },
        ];

        for c in &corpora {
            let expected = ship_decode(&c.bz2).expect("shipped decode");
            let exp_sha = sha256_hex(&expected);
            for &cfg in &arms {
                let got1 = decode_vec_seq(&c.bz2, cfg).unwrap_or_else(|e| {
                    panic!("seq decode corpus={} arm={}: {e:?}", c.name, cfg.label())
                });
                assert_eq!(
                    sha256_hex(&got1),
                    exp_sha,
                    "seq mismatch corpus={} arm={}",
                    c.name,
                    cfg.label()
                );
                let got16 = decode_vec_cold16(&c.bz2, cfg).unwrap_or_else(|e| {
                    panic!("cold16 decode corpus={} arm={}: {e:?}", c.name, cfg.label())
                });
                assert_eq!(
                    sha256_hex(&got16),
                    exp_sha,
                    "cold16 mismatch corpus={} arm={}",
                    c.name,
                    cfg.label()
                );
                let got2 = decode_vec_pool(&c.bz2, 2, cfg).unwrap_or_else(|e| {
                    panic!(
                        "pool 2T decode corpus={} arm={}: {e:?}",
                        c.name,
                        cfg.label()
                    )
                });
                assert_eq!(
                    sha256_hex(&got2),
                    exp_sha,
                    "pool 2T mismatch corpus={} arm={}",
                    c.name,
                    cfg.label()
                );
            }
        }
    }

    #[test]
    fn adversarial_and_chimeric_fixtures_exact_parity() {
        let fixtures: Vec<(&str, Vec<u8>, Vec<u8>)> = vec![
            {
                let (r, c) = build_alpha258_fixture();
                ("alpha258", c, r)
            },
            {
                let (r, c) = build_cross_chunk_run_fixture();
                ("cross_chunk_run", c, r)
            },
            {
                let (r, c) = build_multistream_fixture();
                ("multistream", c, r)
            },
            {
                let (r, c) = build_false_magic_stream();
                ("false_magic", c, r)
            },
            {
                let (r, c) = build_chimeric_open_to_random();
                ("chimeric_random", c, r)
            },
            {
                let (r, c) = build_chimeric_open_to_text();
                ("chimeric_text", c, r)
            },
        ];
        let arms = [
            OpenConfig::C2_DEFOUTQ_P32,
            m1_cfg(8, OutqMode::OverlayU16Chunk512, true),
            m1_cfg(16, OutqMode::OverlayU16Chunk512, true),
            m1_cfg(24, OutqMode::OverlayU16Chunk1024, true),
            m1_cfg(16, OutqMode::Slot4OutqNoClear, true),
        ];
        for (name, comp, raw) in &fixtures {
            let exp = sha256_hex(raw);
            for &cfg in &arms {
                let s = decode_vec_seq(comp, cfg)
                    .unwrap_or_else(|e| panic!("seq fixture {name} {}: {e:?}", cfg.label()));
                assert_eq!(sha256_hex(&s), exp, "seq fixture {name} {}", cfg.label());
                let p = decode_vec_pool(comp, 2, cfg)
                    .unwrap_or_else(|e| panic!("pool fixture {name} {}: {e:?}", cfg.label()));
                assert_eq!(sha256_hex(&p), exp, "pool fixture {name} {}", cfg.label());
            }
        }
    }

    #[test]
    fn malformed_errorkind_parity_1t_and_pool() {
        let cases = build_malformed_cases();
        let arms = [
            OpenConfig::C2_DEFOUTQ_P32,
            m1_cfg(16, OutqMode::OverlayU16Chunk512, true),
            m1_cfg(16, OutqMode::Slot4OutqNoClear, true),
        ];
        for (name, bad) in &cases {
            let exp = ship_decode(bad);
            assert!(exp.is_err(), "expected malformed error for {name}");
            let exp_kind = exp.unwrap_err();
            for &cfg in &arms {
                let got1 = decode_vec_seq(bad, cfg);
                assert_eq!(
                    got1.err(),
                    Some(exp_kind.clone()),
                    "seq malformed mismatch {name} {}",
                    cfg.label()
                );
                let gotp = decode_vec_pool(bad, 2, cfg);
                assert_eq!(
                    gotp.err(),
                    Some(exp_kind.clone()),
                    "pool malformed mismatch {name} {}",
                    cfg.label()
                );
            }
        }
    }
}
