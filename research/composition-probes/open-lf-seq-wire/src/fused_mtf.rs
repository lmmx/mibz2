#![forbid(unsafe_code)]

//! Cross-stage composition `A4`: 100% safe-Rust MTF/RLE2 front fused directly into
//! `OpenLF` Pass 1 (eliminating `runs: Vec<u16>`, `CAP = 127` splitting, `maximal()`
//! re-merging, and `OutQ16` simultaneously), composed with `OpenLF` + `RLE1` + `CRC32`.

use crate::open_lf::{Cap, Config, FirstPass, OpenLfKernel};
use mibz2::block::Symbols;
use mibz2::{ErrorKind, Kernels};

const MAX_RUN_WEIGHT: u32 = 2 * 1024 * 1024;

pub enum FusedOutcome {
    /// Decoded via fused MTF -> OpenLF -> RLE1+CRC; returns final decoded byte count.
    Done(usize),
    /// Block exceeded OpenLF cap or fell outside OpenLF entry condition; caller must run
    /// standard `decode_block` fallback (nothing mutated in caller's final output).
    Fallback,
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn emit_run_to_pass1(
    f: &mut FirstPass,
    edges: &mut Vec<u32>,
    out: &mut Vec<u8>,
    c: u8,
    pos: u32,
    width: u32,
    p: u32,
    limit: u32,
    cap_strips: usize,
) {
    f.runs += 1;
    if width <= limit {
        OpenLfKernel::push_thin_piece(f, c, pos, width, p, true, out);
    } else if p.wrapping_sub(pos) >= width {
        OpenLfKernel::push_thick_piece(f, edges, cap_strips, c, pos, width);
    } else {
        let end = pos + width;
        if pos < p {
            OpenLfKernel::push_thick_piece(f, edges, cap_strips, c, pos, p - pos);
        }
        OpenLfKernel::push_thin_piece(f, c, p, 1, p, true, out);
        if p + 1 < end {
            OpenLfKernel::push_thick_piece(f, edges, cap_strips, c, p + 1, end - p - 1);
        }
    }
}

/// Fused MTF/RLE2 -> `OpenLF` Pass 1 directly from `Symbols`, writing `(byte, width)` thin
/// pieces sequentially into `out` and thick strips into `kernel.edges`.
///
/// Uses a register-held `u128` front-16 MTF cache (`front16`) plus `[u8; 240]` tail so
/// ~85-95% of literals (`nn < 16`) execute with zero memory traffic.
#[inline(never)]
pub fn fused_mtf_pass1(
    b: &Symbols,
    kernel: &mut OpenLfKernel,
    limit: u32,
    cap: Cap,
    out: &mut Vec<u8>,
) -> Result<Option<(FirstPass, usize)>, ErrorKind> {
    out.clear();
    let est = b
        .syms
        .len()
        .saturating_mul(2)
        .min(b.max_len.saturating_mul(2));
    if out.capacity() < est {
        out.reserve(est - out.capacity());
    }

    // Initialize MTF directly in unseq byte space (`front16` = bytes 0..16, `back` = 16..256).
    let mut front16 = u128::from_le_bytes(b.seq_to_unseq[0..16].try_into().unwrap());
    let mut back: [u8; 240] = b.seq_to_unseq[16..256].try_into().unwrap();

    let mut f = FirstPass::default();
    let edges = &mut kernel.edges;
    let p = b.orig_ptr;
    let cap_strips = cap.strips;
    let max_len = b.max_len;
    let eob = b.eob;

    let mut run = 0u32;
    let mut weight = 1u32;
    let mut n = 0usize;
    let mut pos = 0u32;
    let mut open_c = 0u8;
    let mut open_w = 0u32;

    for &s in &b.syms {
        if s <= 1 {
            if weight >= MAX_RUN_WEIGHT {
                return Err(ErrorKind::RunTooLong);
            }
            run += (u32::from(s) + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            if n + run as usize > max_len {
                return Err(ErrorKind::BlockTooLong);
            }
            let c = (front16 & 0xFF) as u8;
            if open_w == 0 {
                open_c = c;
                open_w = run;
            } else {
                // `front16 & 0xFF` is always equal to `open_c` after a literal or previous run.
                debug_assert_eq!(open_c, c);
                open_w += run;
            }
            n += run as usize;
            run = 0;
            weight = 1;
        }
        if s == eob {
            break;
        }
        if n >= max_len {
            return Err(ErrorKind::BlockTooLong);
        }
        let nn = ((s - 1) as usize).min(255);
        let c = if nn < 16 {
            let shift = nn * 8;
            let val = ((front16 >> shift) & 0xFF) as u8;
            let lo_mask = (1u128 << shift) - 1;
            let hi = if nn == 15 {
                0u128
            } else {
                front16 & !((1u128 << (shift + 8)) - 1)
            };
            front16 = hi | ((front16 & lo_mask) << 8) | u128::from(val);
            val
        } else {
            let bi = nn - 16;
            let val = back[bi];
            if bi > 0 {
                back.copy_within(0..bi, 1);
            }
            back[0] = (front16 >> 120) as u8;
            front16 = (front16 << 8) | u128::from(val);
            val
        };
        if open_w != 0 {
            if c == open_c {
                // Non-injective `seq_to_unseq` safeguard: keep maximal runs merged.
                open_w += 1;
                n += 1;
                continue;
            }
            emit_run_to_pass1(
                &mut f, edges, out, open_c, pos, open_w, p, limit, cap_strips,
            );
            pos += open_w;
            if f.m > cap.m || f.ns > cap_strips {
                return Ok(None);
            }
        }
        open_c = c;
        open_w = 1;
        n += 1;
    }

    if open_w != 0 {
        emit_run_to_pass1(
            &mut f, edges, out, open_c, pos, open_w, p, limit, cap_strips,
        );
        pos += open_w;
    }
    debug_assert_eq!(pos as usize, n);

    if n == 0 || (p as usize) >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    if n > 900_000 {
        return Ok(None);
    }
    if f.m > cap.m || f.ns > cap_strips {
        return Ok(None);
    }
    Ok(Some((f, n)))
}

/// Complete worker block decode (`Symbols -> decoded RLE1 bytes + CRC check`) using fused
/// `MTF -> OpenLF -> RLE1 + CRC` with exact fallback to shipped `mibz2::decode_block::<Segmented>`.
#[inline(never)]
pub fn decode_block_fused_open_lf(
    b: &Symbols,
    kernel: &mut OpenLfKernel,
    cfg: Config,
    fallback_scratch: &mut mibz2::Scratch<mibz2::bwt::Segmented>,
    work_buf: &mut Vec<u8>,
    final_out: &mut Vec<u8>,
    k: Kernels,
) -> Result<(FusedOutcome, u32), ErrorKind> {
    let try_open = b.max_len <= 900_000 && mibz2::runs::takes_runs(b);
    if try_open {
        let cap = if b.syms.len() * 10 < b.max_len {
            Cap::NONE
        } else {
            Cap::dense(b.max_len, cfg.limit)
        };
        if let Some((f, n)) = fused_mtf_pass1(b, kernel, cfg.limit, cap, work_buf)? {
            kernel.finish_and_walk(&f, None, n as u32, b.orig_ptr, cfg, work_buf);
            let start = final_out.len();
            if let Err(kind) = mibz2::rle::unrle(work_buf, final_out, k) {
                final_out.truncate(start);
                return Err(kind);
            }
            let computed = mibz2::crc::crc32(&final_out[start..], k);
            if computed != b.crc {
                final_out.truncate(start);
                return Err(ErrorKind::BlockCrc {
                    stored: b.crc,
                    computed,
                });
            }
            return Ok((FusedOutcome::Done(final_out.len() - start), computed));
        }
    }
    let crc = mibz2::decode_block(b, k, fallback_scratch, final_out)?;
    Ok((FusedOutcome::Fallback, crc))
}
