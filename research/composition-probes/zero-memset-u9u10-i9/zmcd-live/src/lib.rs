#![forbid(unsafe_code)]
//! `zero-memset-clamped-direct-open`: `#![forbid(unsafe_code)]` unified composition probe
//! uniting M1 (`MonotonicOutBuf` + SWAR `u64` `unrle_swar_into_buf`), M2 (compile-time-`BITS`,
//! stride-256 direct-clamped `K`-lane chase), M3 (`Aos6`/`Aos4` + `1 KiB u128 PerChFull` +
//! `#2486` `open_cap_sandwich`), and M4 (`#2483` pre-Huffman header-routed L3-bounded pool).

pub mod fast_seg;
pub mod header_route;
pub mod open_core;
pub mod pipeline;
pub mod pool;
pub mod rle_swar;
pub mod stream_open;

use std::io::Read;

use mibz2::{BzReader, ErrorKind};

use crate::open_core::{ChaseMode, CycleConfig, EndpointMode, OpenConfig, OutqMode, SpellLeaf};
use crate::pipeline::{decode_seq_sink, FusedWorker, PipelineStats};
use crate::pool::decode_parallel_sink;

#[derive(Clone, Copy, Debug)]
pub struct ArmSpec {
    pub name: &'static str,
    pub is_shipped: bool,
    pub legacy_uncapped_pool: bool,
    pub cfg: OpenConfig,
}

const fn cycle(chase: ChaseMode, slab_kb: usize) -> CycleConfig {
    CycleConfig {
        anchors: 32,
        slab_bytes: slab_kb * 1024,
        leaf: SpellLeaf::P32Single,
        chase,
    }
}

pub const ARMS: &[ArmSpec] = &[
    // --- Controls ---
    ArmSpec {
        name: "C0_ship",
        is_shipped: true,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::DeferredOut,
            endpoint: EndpointMode::Aos6Inline16,
            cycle: cycle(ChaseMode::Plain12, 16),
            header_route: false,
            cap_sandwich: false,
        },
    },
    ArmSpec {
        name: "C1_2391",
        is_shipped: false,
        legacy_uncapped_pool: true,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::DeferredOut,
            endpoint: EndpointMode::Aos6Inline16,
            cycle: cycle(ChaseMode::Plain12, 16),
            header_route: false,
            cap_sandwich: false,
        },
    },
    ArmSpec {
        name: "C2_2483_hdr",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::Slot4OutqNoClear,
            endpoint: EndpointMode::Aos6Inline16,
            cycle: cycle(ChaseMode::Plain12, 16),
            header_route: true,
            cap_sandwich: false,
        },
    },
    ArmSpec {
        name: "C3_2485_m3_ovl",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::OverlayU16Chunk512,
            endpoint: EndpointMode::Aos6DirectP32NoPairs,
            cycle: cycle(ChaseMode::Pow2Buf8, 8),
            header_route: false,
            cap_sandwich: false,
        },
    },
    ArmSpec {
        name: "C4_2487_v7_smart",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos6DirectP32NoPairs,
            cycle: cycle(ChaseMode::Direct12, 16),
            header_route: false,
            cap_sandwich: false,
        },
    },
    // --- Stage 1 Mechanism Ablations (each adds ONE isolated mechanism atop C4_2487_v7_smart) ---
    ArmSpec {
        name: "A1_mono_swar",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::MonoOutSwar,
            endpoint: EndpointMode::Aos6DirectP32NoPairs,
            cycle: cycle(ChaseMode::Direct12, 16),
            header_route: false,
            cap_sandwich: false,
        },
    },
    ArmSpec {
        name: "A2_stride_clamp_k8",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos6DirectP32NoPairs,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: false,
            cap_sandwich: false,
        },
    },
    ArmSpec {
        name: "A2b_stride_clamp_k10",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos6DirectP32NoPairs,
            cycle: cycle(ChaseMode::Stride256Clamped10, 8),
            header_route: false,
            cap_sandwich: false,
        },
    },
    ArmSpec {
        name: "A2c_stride_pow2_k8",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos6DirectP32NoPairs,
            cycle: cycle(ChaseMode::Stride256Pow2_8, 8),
            header_route: false,
            cap_sandwich: false,
        },
    },
    ArmSpec {
        name: "A3_u128_aos6",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos6DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: false,
            cap_sandwich: true,
        },
    },
    ArmSpec {
        name: "A3b_u128_aos4",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos4DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: false,
            cap_sandwich: true,
        },
    },
    // --- Full Unified Compositions (M1/Smart + M2 + M3 + M4 Header-Routed Pool) ---
    ArmSpec {
        name: "U1_unified_smart_L16",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos6DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
    ArmSpec {
        name: "U2_unified_mono_L16",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::MonoOutSwar,
            endpoint: EndpointMode::Aos6DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
    ArmSpec {
        name: "U3_unified_mono_L24",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 24,
            outq_mode: OutqMode::MonoOutSwar,
            endpoint: EndpointMode::Aos6DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
    ArmSpec {
        name: "U4_unified_mono_L32",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 32,
            outq_mode: OutqMode::MonoOutSwar,
            endpoint: EndpointMode::Aos6DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
    ArmSpec {
        name: "U5_unified_aos4_mono_L16",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::MonoOutSwar,
            endpoint: EndpointMode::Aos4DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
    ArmSpec {
        name: "U6_unified_aos4_smart_L16",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos4DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
    ArmSpec {
        name: "U7_unified_smart_L24",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 24,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos6DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
    ArmSpec {
        name: "U8_unified_smart_L32",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 32,
            outq_mode: OutqMode::NoClearSmart460K,
            endpoint: EndpointMode::Aos6DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
    // Stage 1.5 synthesis: OverlayU16Chunk512 (zero recycled-slot memset + shipped AVX2 unrle +
    // 0 B own_tape + cold16-hot OutQ16) + M2 Stride256Clamped8 (0 B pow2 padding, 0 B chase_buf)
    // + M3 1 KiB stack u128 PerChFull (Aos6 / Aos4) + M4 V3_rescue header routing + #2486 sandwich.
    ArmSpec {
        name: "U9_ovl_clamped_aos6_L16",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::OverlayU16Chunk512,
            endpoint: EndpointMode::Aos6DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
    ArmSpec {
        name: "U10_ovl_clamped_aos4_L16",
        is_shipped: false,
        legacy_uncapped_pool: false,
        cfg: OpenConfig {
            limit: 16,
            outq_mode: OutqMode::OverlayU16Chunk512,
            endpoint: EndpointMode::Aos4DirectP32U128,
            cycle: cycle(ChaseMode::Stride256Clamped8, 8),
            header_route: true,
            cap_sandwich: true,
        },
    },
];

pub fn find_arm(name: &str) -> Option<ArmSpec> {
    ARMS.iter().copied().find(|a| a.name == name)
}

pub fn decode_arm_sink_arc<F: FnMut(&[u8])>(
    arm: ArmSpec,
    data: &std::sync::Arc<[u8]>,
    threads: usize,
    cold16: bool,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    if arm.is_shipped && threads > 1 {
        let mut buf = vec![0u8; 256 * 1024];
        let mut total = 0u64;
        let mut rdr =
            BzReader::parallel(std::io::Cursor::new(std::sync::Arc::clone(data)), threads);
        loop {
            let n = rdr.read(&mut buf).map_err(|e| {
                if let Some(inner) = e.get_ref() {
                    if let Some(me) = inner.downcast_ref::<mibz2::Error>() {
                        return me.kind.clone();
                    }
                }
                ErrorKind::Truncated
            })?;
            if n == 0 {
                break;
            }
            total += n as u64;
            sink(&buf[..n]);
        }
        return Ok(PipelineStats {
            total_bytes: total,
            ..PipelineStats::default()
        });
    }
    decode_arm_sink(arm, data, threads, cold16, sink)
}

pub fn decode_arm_sink<F: FnMut(&[u8])>(
    arm: ArmSpec,
    data: &[u8],
    threads: usize,
    cold16: bool,
    mut sink: F,
) -> Result<PipelineStats, ErrorKind> {
    if arm.is_shipped {
        let mut buf = vec![0u8; 256 * 1024];
        let mut total = 0u64;
        if threads <= 1 {
            let mut rdr = BzReader::new(data);
            loop {
                let n = rdr.read(&mut buf).map_err(|e| {
                    if let Some(inner) = e.get_ref() {
                        if let Some(me) = inner.downcast_ref::<mibz2::Error>() {
                            return me.kind.clone();
                        }
                    }
                    ErrorKind::Truncated
                })?;
                if n == 0 {
                    break;
                }
                total += n as u64;
                sink(&buf[..n]);
            }
        } else {
            let mut rdr = BzReader::parallel(std::io::Cursor::new(data.to_vec()), threads);
            loop {
                let n = rdr.read(&mut buf).map_err(|e| {
                    if let Some(inner) = e.get_ref() {
                        if let Some(me) = inner.downcast_ref::<mibz2::Error>() {
                            return me.kind.clone();
                        }
                    }
                    ErrorKind::Truncated
                })?;
                if n == 0 {
                    break;
                }
                total += n as u64;
                sink(&buf[..n]);
            }
        }
        return Ok(PipelineStats {
            total_bytes: total,
            ..PipelineStats::default()
        });
    }
    if threads <= 1 {
        decode_seq_sink(data, arm.cfg, cold16, sink)
    } else {
        let cap = if arm.legacy_uncapped_pool {
            Some(threads * 2)
        } else {
            Some((threads * 2).min(8))
        };
        decode_parallel_sink(data, threads, cap, arm.cfg, sink)
    }
}

/// Pure-Rust SHA-256 (FIPS 180-4) under `#![forbid(unsafe_code)]`.
pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bytes: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            h: [
                0x6a09_e667,
                0xbb67_ae85,
                0x3c6e_f372,
                0xa54f_f53a,
                0x510e_527f,
                0x9b05_688c,
                0x1f83_d9ab,
                0x5be0_cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_bytes: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_bytes += data.len() as u64;
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = data.len().min(need);
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let blk = self.buf;
                self.compress(&blk);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let blk: [u8; 64] = data[..64].try_into().unwrap();
            self.compress(&blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    pub fn finalize_hex(mut self) -> String {
        let bit_len = self.total_bytes * 8;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let blk = self.buf;
            self.compress(&blk);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let blk = self.buf;
        self.compress(&blk);
        let mut s = String::with_capacity(64);
        for word in self.h {
            s.push_str(&format!("{word:08x}"));
        }
        s
    }

    fn compress(&mut self, blk: &[u8; 64]) {
        const K: [u32; 64] = [
            0x428a_2f98,
            0x7137_4491,
            0xb5c0_fbcf,
            0xe9b5_dba5,
            0x3956_c25b,
            0x59f1_11f1,
            0x923f_82a4,
            0xab1c_5ed5,
            0xd807_aa98,
            0x1283_5b01,
            0x2431_85be,
            0x550c_7dc3,
            0x72be_5d74,
            0x80de_b1fe,
            0x9bdc_06a7,
            0xc19b_f174,
            0xe49b_69c1,
            0xefbe_4786,
            0x0fc1_9dc6,
            0x240c_a1cc,
            0x2de9_2c6f,
            0x4a74_84aa,
            0x5cb0_a9dc,
            0x76f9_88da,
            0x983e_5152,
            0xa831_c66d,
            0xb003_27c8,
            0xbf59_7fc7,
            0xc6e0_0bf3,
            0xd5a7_9147,
            0x06ca_6351,
            0x1429_2967,
            0x27b7_0a85,
            0x2e1b_2138,
            0x4d2c_6dfc,
            0x5338_0d13,
            0x650a_7354,
            0x766a_0abb,
            0x81c2_c92e,
            0x9272_2c85,
            0xa2bf_e8a1,
            0xa81a_664b,
            0xc24b_8b70,
            0xc76c_51a3,
            0xd192_e819,
            0xd699_0624,
            0xf40e_3585,
            0x106a_a070,
            0x19a4_c116,
            0x1e37_6c08,
            0x2748_774c,
            0x34b0_bcb5,
            0x391c_0cb3,
            0x4ed8_aa4a,
            0x5b9c_ca4f,
            0x682e_6ff3,
            0x748f_82ee,
            0x78a5_636f,
            0x84c8_7814,
            0x8cc7_0208,
            0x90be_fffa,
            0xa450_6ceb,
            0xbef9_a3f7,
            0xc671_78f2,
        ];
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(blk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in self.h.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(delta);
        }
    }
}

/// Differential edge verification: checks every streamed Open block in `data` has bit-exact
/// per-edge target indices AND exact expanded word byte strings across `Aos6Inline16`,
/// `Aos6DirectP32NoPairs`, `Aos6DirectP32U128`, and `Aos4DirectP32U128`.
pub fn verify_edges_differential(data: &[u8]) -> Result<usize, String> {
    let cfgs = [
        ("Aos6Inline16", EndpointMode::Aos6Inline16),
        ("Aos6DirectP32NoPairs", EndpointMode::Aos6DirectP32NoPairs),
        ("Aos6DirectP32U128", EndpointMode::Aos6DirectP32U128),
        ("Aos4DirectP32U128", EndpointMode::Aos4DirectP32U128),
    ];
    let mut workers: Vec<FusedWorker> = (0..cfgs.len()).map(|_| FusedWorker::new()).collect();
    let mut scratch: Vec<Vec<u8>> = (0..cfgs.len()).map(|_| Vec::new()).collect();
    let mut stream_level =
        crate::pipeline::parse_stream_header(data, 0).map_err(|e| format!("{e:?}"))?;
    let mut cur_bit = 32u64;
    let mut checked = 0usize;

    loop {
        if crate::pipeline::is_end_magic_at(data, cur_bit).map_err(|e| format!("{e:?}"))? {
            let mut br = mibz2::bits::Bits::at(data, cur_bit);
            let _ = br.bits(24);
            let _ = br.bits(24);
            let _ = br.bits(32);
            let next_byte = (br.bit_pos() as usize).div_ceil(8);
            if next_byte < data.len() {
                stream_level = crate::pipeline::parse_stream_header(data, next_byte)
                    .map_err(|e| format!("{e:?}"))?;
                cur_bit = (next_byte as u64) * 8 + 32;
                continue;
            }
            break;
        }
        let mut snaps = Vec::with_capacity(cfgs.len());
        let mut next_bit = cur_bit;
        for (idx, &(_, ep)) in cfgs.iter().enumerate() {
            let cfg = OpenConfig {
                limit: 16,
                outq_mode: OutqMode::DeferredOut,
                endpoint: ep,
                cycle: cycle(ChaseMode::Stride256Clamped8, 8),
                header_route: false,
                cap_sandwich: false,
            };
            let (end_bit, snap) = workers[idx]
                .snapshot_open_block_edges(data, cur_bit, stream_level, cfg, &mut scratch[idx])
                .map_err(|e| format!("block @{cur_bit} ep={ep:?}: {e:?}"))?;
            next_bit = end_bit;
            snaps.push(snap);
        }
        if let Some(ref base) = snaps[0] {
            let mask = (1u32 << base.bits) - 1;
            for (idx, other_opt) in snaps.iter().enumerate().skip(1) {
                let other = other_opt
                    .as_ref()
                    .ok_or_else(|| format!("block @{cur_bit}: {} returned None", cfgs[idx].0))?;
                if other.m != base.m || other.bits != base.bits {
                    return Err(format!(
                        "block @{cur_bit} {}: m/bits mismatch ({}/{} vs {}/{})",
                        cfgs[idx].0, other.m, other.bits, base.m, base.bits
                    ));
                }
                for j in 0..base.m {
                    let e0 = base.edges[j];
                    let e1 = other.edges[j];
                    if (e0 & mask) != (e1 & mask) {
                        return Err(format!(
                            "block @{cur_bit} {} edge[{j}] target mismatch: {} vs {}",
                            cfgs[idx].0,
                            e1 & mask,
                            e0 & mask
                        ));
                    }
                    let c0 = if base.extra.is_empty() {
                        (e0 >> base.bits) as usize
                    } else {
                        base.extra[j] as usize
                    };
                    let c1 = if other.extra.is_empty() {
                        (e1 >> other.bits) as usize
                    } else {
                        other.extra[j] as usize
                    };
                    if base.expand_word(c0) != other.expand_word(c1) {
                        return Err(format!(
                            "block @{cur_bit} {} edge[{j}] word mismatch",
                            cfgs[idx].0
                        ));
                    }
                }
            }
            checked += 1;
        }
        cur_bit = next_bit;
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    fn bzip2_compress(raw: &[u8]) -> Vec<u8> {
        let mut child = Command::new("bzip2")
            .args(["-9", "-c"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn bzip2");
        let mut stdin = child.stdin.take().unwrap();
        let raw_owned = raw.to_vec();
        let writer = std::thread::spawn(move || {
            stdin.write_all(&raw_owned).unwrap();
        });
        let out = child.wait_with_output().unwrap();
        writer.join().unwrap();
        assert!(out.status.success());
        out.stdout
    }

    fn mibz2_err(data: &[u8]) -> Result<Vec<u8>, ErrorKind> {
        let mut r = BzReader::new(data);
        let mut out = Vec::new();
        match r.read_to_end(&mut out) {
            Ok(_) => Ok(out),
            Err(e) => {
                let me = e
                    .get_ref()
                    .and_then(|r| r.downcast_ref::<mibz2::Error>())
                    .expect("mibz2::Error");
                Err(me.kind.clone())
            }
        }
    }

    #[test]
    fn malformed_errorkind_parity_13_of_13() {
        let valid_small = bzip2_compress(b"hello world! ".repeat(5000).as_slice());
        let mut bad_stream_crc = valid_small.clone();
        let last = bad_stream_crc.len() - 1;
        bad_stream_crc[last] ^= 0xFF;

        let mut bad_block_crc = valid_small.clone();
        bad_block_crc[12] ^= 0x01;

        let mut bad_block_magic = valid_small.clone();
        bad_block_magic[5] ^= 0xFF;

        let mut bad_orig_ptr = valid_small.clone();
        bad_orig_ptr[14] = 0x7F;
        bad_orig_ptr[15] = 0xFF;
        bad_orig_ptr[16] = 0xFF;

        let mut bad_tables = valid_small.clone();
        // Corrupt n_groups/n_selectors region inside header.
        if bad_tables.len() > 26 {
            bad_tables[22] ^= 0xFF;
            bad_tables[23] ^= 0xFF;
        }

        let mut bad_code_len = valid_small.clone();
        if bad_code_len.len() > 60 {
            bad_code_len[40] ^= 0xFF;
            bad_code_len[41] ^= 0xFF;
        }

        let mut concat = valid_small.clone();
        concat.extend_from_slice(&valid_small);

        let mut concat_bad_tail = valid_small.clone();
        concat_bad_tail.extend_from_slice(b"BZh9\x00\x00");

        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("not_bzip2", b"NOTBZIP2DATA".to_vec()),
            ("bad_level", b"BZh0123456".to_vec()),
            ("truncated_hdr", b"BZh".to_vec()),
            (
                "truncated_body",
                valid_small[..valid_small.len() / 2].to_vec(),
            ),
            ("bad_block_magic", bad_block_magic),
            ("bad_stream_crc", bad_stream_crc),
            ("bad_block_crc", bad_block_crc),
            ("bad_orig_ptr", bad_orig_ptr),
            ("bad_tables", bad_tables),
            ("bad_code_len", bad_code_len),
            ("concat_valid", concat),
            ("concat_bad_tail", concat_bad_tail),
        ];
        assert_eq!(cases.len(), 13);

        let test_arms = [
            "C2_2483_hdr",
            "C3_2485_m3_ovl",
            "C4_2487_v7_smart",
            "U1_unified_smart_L16",
            "U2_unified_mono_L16",
            "U5_unified_aos4_mono_L16",
        ];

        for (label, bytes) in &cases {
            let expected = mibz2_err(bytes);
            for &arm_name in &test_arms {
                let arm = find_arm(arm_name).unwrap();
                for &threads in &[1usize, 4] {
                    let mut got = Vec::new();
                    let res =
                        decode_arm_sink(arm, bytes, threads, false, |s| got.extend_from_slice(s));
                    match (&expected, res) {
                        (Ok(exp), Ok(_)) => {
                            assert_eq!(
                                &got, exp,
                                "payload mismatch case={label} arm={arm_name} t={threads}"
                            );
                        }
                        (Err(e1), Err(e2)) => {
                            assert_eq!(
                                std::mem::discriminant(e1),
                                std::mem::discriminant(&e2),
                                "ErrorKind mismatch case={label} arm={arm_name} t={threads}: exp={e1:?} got={e2:?}"
                            );
                        }
                        (exp, got_r) => {
                            panic!(
                                "outcome mismatch case={label} arm={arm_name} t={threads}: exp={exp:?} got={got_r:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn synthetic_all_arms_exact_and_monotonic_len_held() {
        // Multi-block compressible Open-like corpus (2.1 MB raw -> 3 blocks).
        let mut raw = Vec::with_capacity(2_100_000);
        for i in 0..35_000u32 {
            let line = format!(
                "{{\"id\":\"Q{}\",\"type\":\"item\",\"labels\":{{\"en\":\"item_{}\"}}}}\n",
                1000 + (i % 4096),
                i % 257
            );
            raw.extend_from_slice(line.as_bytes());
        }
        let bz = bzip2_compress(&raw);
        let mut exp_sha = Sha256::new();
        exp_sha.update(&raw);
        let exp_hex = exp_sha.finalize_hex();

        for &arm in ARMS {
            for &threads in &[1usize, 2] {
                let mut h = Sha256::new();
                let st = decode_arm_sink(arm, &bz, threads, false, |s| h.update(s))
                    .unwrap_or_else(|e| panic!("arm={} t={} failed: {e:?}", arm.name, threads));
                assert_eq!(st.total_bytes as usize, raw.len());
                assert_eq!(h.finalize_hex(), exp_hex, "arm={} t={}", arm.name, threads);
            }
        }
        let checked = verify_edges_differential(&bz).unwrap();
        assert!(checked >= 2, "expected Open blocks checked, got {checked}");
    }
}
