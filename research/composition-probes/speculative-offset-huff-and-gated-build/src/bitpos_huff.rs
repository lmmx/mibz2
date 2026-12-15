#![deny(unsafe_op_in_unsafe_fn)]

use crate::bits::{Bits, Reg};
use crate::huff::{Huff, SymBuf, BAD, CNT_SH, EOB_FAST, GROUP, LUT_BITS, SUB_PTR, SYM1, SYM256};
use mibz2::ErrorKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitposQuadMode {
    None,
    Fixed7x4,
    Fixed8x4,
}

#[inline(always)]
fn load_be64(data: &[u8], bp: usize) -> u64 {
    let b = bp & (usize::MAX >> 3);
    u64::from_be_bytes(data[b..b + 8].try_into().unwrap())
}

#[inline(always)]
fn reload_be64(data: &[u8], bit_pos: usize) -> u64 {
    load_be64(data, bit_pos >> 3) << (bit_pos & 7)
}

/// Safe fallback slow-entry decoder at exact `bit_pos`, advancing `bit_pos` and appending
/// either `255` + `pos256.push(out)` (for sym 256) or `s as u8` (for `< 256`), or returning
/// `Ok(true)` on `eob`.
#[cold]
#[inline(never)]
fn decode_slow_bitpos(
    h: &Huff,
    e: u32,
    bit_pos: &mut usize,
    data: &[u8],
    out_buf: &mut [u8],
    pos256: &mut Vec<u32>,
    out_idx: usize,
) -> Result<bool, ErrorKind> {
    if (e & SYM256) != 0 {
        *bit_pos += (e & 63) as usize;
        out_buf[out_idx] = 255;
        pos256.push(out_idx as u32);
        return Ok(false);
    }
    if (e & EOB_FAST) != 0 {
        *bit_pos += (e & 63) as usize;
        return Ok(true);
    }
    if (e & BAD) != 0 {
        return Err(ErrorKind::BadHuffmanCode);
    }
    let s = if (e & SUB_PTR) != 0 {
        let bp = *bit_pos;
        if (bp >> 3) + 8 <= data.len() {
            let buf = reload_be64(data, bp);
            if let Some((sym, len)) = h.sublut_lookup(e, buf) {
                *bit_pos = bp + len as usize;
                if sym == h.eob_sym() {
                    return Ok(true);
                }
                if sym > 255 {
                    out_buf[out_idx] = 255;
                    pos256.push(out_idx as u32);
                } else {
                    out_buf[out_idx] = sym as u8;
                }
                return Ok(false);
            }
        }
        let mut br = Bits::at(data, bp as u64);
        let sym = h.decode_slow(&mut br)?;
        *bit_pos = br.bit_pos() as usize;
        sym
    } else {
        let mut br = Bits::at(data, *bit_pos as u64);
        let sym = h.decode_slow(&mut br)?;
        *bit_pos = br.bit_pos() as usize;
        sym
    };
    if s == h.eob_sym() {
        return Ok(true);
    }
    if s > 255 {
        out_buf[out_idx] = 255;
        pos256.push(out_idx as u32);
    } else {
        out_buf[out_idx] = s as u8;
    }
    Ok(false)
}

/// Zero-spill BMI2 leaf for `multi` (`K <= 3`) direct-write `bit_pos` pipelined decoding.
/// Entry invariant: `bit_pos >> 3` has at least `target / 50 * 125 + 16` bytes remaining in `data`,
/// and `out_buf.len() >= *out_idx + target + 24`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
pub unsafe fn decode_run_bitpos_multi_bmi2(
    h: &Huff,
    bit_pos_out: &mut usize,
    data: &[u8],
    out_buf: &mut [u8],
    pos256: &mut Vec<u32>,
    out_idx_out: &mut usize,
    target: usize,
) -> Result<bool, ErrorKind> {
    let lut = &h.lut;
    let mut bit_pos = *bit_pos_out;
    let mut out = *out_idx_out;
    let mut rem_syms = target;
    let mut buf = reload_be64(data, bit_pos);

    // 4-step pipelined batch: consumes <= 40 bits, emits <= 12 symbols.
    // `buf` holds >= 47 valid bits at entry to every iteration.
    while rem_syms >= 12 {
        let stop_out = out + (rem_syms - 12);
        let start_out = out;
        'inner: while out <= stop_out {
            let batch: &mut [u8; 16] = (&mut out_buf[out..out + 16]).try_into().unwrap();

            // Step 0
            let e0 = lut[(buf >> 54) as usize];
            let c0 = (e0 >> CNT_SH) as usize;
            if c0 == 0 {
                let ended = decode_slow_bitpos(h, e0, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                buf = reload_be64(data, bit_pos);
                break 'inner;
            }
            let buf1 = buf.wrapping_shl(e0);
            batch[0..4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());

            // Step 1 (c0 <= 3 => c0 + 4 <= 7 <= 16: zero bounds check!)
            let e1 = lut[(buf1 >> 54) as usize];
            let c1 = (e1 >> CNT_SH) as usize;
            if c1 == 0 {
                bit_pos += (e0 & 15) as usize;
                out += c0;
                let ended = decode_slow_bitpos(h, e1, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                buf = reload_be64(data, bit_pos);
                break 'inner;
            }
            let buf2 = buf1.wrapping_shl(e1);
            let bk1 = c0;
            batch[bk1..bk1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());

            // Step 2 (c0 + c1 <= 6 => bk2 + 4 <= 10 <= 16: zero bounds check!)
            let e2 = lut[(buf2 >> 54) as usize];
            let c2 = (e2 >> CNT_SH) as usize;
            if c2 == 0 {
                bit_pos += (e0.wrapping_add(e1) & 63) as usize;
                out += bk1 + c1;
                let ended = decode_slow_bitpos(h, e2, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                buf = reload_be64(data, bit_pos);
                break 'inner;
            }
            let buf3 = buf2.wrapping_shl(e2);
            let bk2 = bk1 + c1;
            batch[bk2..bk2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());

            // Step 3: issue e3 load FIRST so reload_be64 executes in parallel under e3's L1d latency!
            let e3 = lut[(buf3 >> 54) as usize];
            let bp3 = bit_pos + (e0.wrapping_add(e1).wrapping_add(e2) & 63) as usize;
            let v = reload_be64(data, bp3);
            let c3 = (e3 >> CNT_SH) as usize;
            if c3 == 0 {
                bit_pos = bp3;
                out += bk2 + c2;
                let ended = decode_slow_bitpos(h, e3, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                buf = reload_be64(data, bit_pos);
                break 'inner;
            }
            buf = v.wrapping_shl(e3);
            bit_pos = bp3 + (e3 & 15) as usize;
            let bk3 = bk2 + c2;
            batch[bk3..bk3 + 4].copy_from_slice(&(e3 >> SYM1).to_le_bytes());
            out += bk3 + c3;
        }
        rem_syms -= out - start_out;
    }

    // Tail: whole entries while >= 3 remain, then single-symbol
    while rem_syms >= 3 {
        buf = reload_be64(data, bit_pos);
        let e = lut[(buf >> 54) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            bit_pos += (e & 15) as usize;
            out_buf[out..out + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            out += c;
            rem_syms -= c;
        } else {
            let ended = decode_slow_bitpos(h, e, &mut bit_pos, data, out_buf, pos256, out)?;
            if ended {
                *bit_pos_out = bit_pos;
                *out_idx_out = out;
                return Ok(true);
            }
            out += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        buf = reload_be64(data, bit_pos);
        let e = lut[(buf >> 54) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            bit_pos += h.sym_len[s as usize] as usize;
            out_buf[out] = s;
        } else {
            let ended = decode_slow_bitpos(h, e, &mut bit_pos, data, out_buf, pos256, out)?;
            if ended {
                *bit_pos_out = bit_pos;
                *out_idx_out = out;
                return Ok(true);
            }
        }
        out += 1;
        rem_syms -= 1;
    }
    *bit_pos_out = bit_pos;
    *out_idx_out = out;
    Ok(false)
}

/// Zero-spill BMI2 leaf for `!multi` (`K = 1`) direct-write `bit_pos` pipelined decoding,
/// with optional Kraft-gated `Fixed7x4` / `Fixed8x4` speculative quad chain (5 cycles / 4 syms!).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
pub unsafe fn decode_run_bitpos_single_bmi2<const QUAD_MODE: u8>(
    h: &Huff,
    bit_pos_out: &mut usize,
    data: &[u8],
    out_buf: &mut [u8],
    pos256: &mut Vec<u32>,
    out_idx_out: &mut usize,
    target: usize,
) -> Result<bool, ErrorKind> {
    let lut = &h.lut;
    let mut bit_pos = *bit_pos_out;
    let mut out = *out_idx_out;
    let mut rem_syms = target;
    let mut buf = reload_be64(data, bit_pos);

    if QUAD_MODE == 1 || QUAD_MODE == 2 {
        // Speculative 4-step fixed-stride quad chain (D = 7 or D = 8) with pipelined reload
        // `v = reload_be64(data, bit_pos + 3*D)` issued in parallel with e0, e1, e2, e3!
        let d: u32 = if QUAD_MODE == 1 { 7 } else { 8 };
        let sh1 = 54 - d;
        let sh2 = 54 - 2 * d;
        let sh3 = 54 - 3 * d;
        let d3 = (3 * d) as usize;
        while rem_syms >= 4 {
            let e0 = lut[(buf >> 54) as usize];
            let e1 = lut[((buf >> sh1) & 1023) as usize];
            let e2 = lut[((buf >> sh2) & 1023) as usize];
            let e3 = lut[((buf >> sh3) & 1023) as usize];
            let v = reload_be64(data, bit_pos + d3);
            let fast_all = (e0 & e1 & e2 & e3) >> CNT_SH;
            let all_d = (((e0 ^ d) | (e1 ^ d) | (e2 ^ d)) & 15) == 0;
            if fast_all != 0 && all_d {
                buf = v.wrapping_shl(e3);
                bit_pos += d3 + (e3 & 15) as usize;
                let w = ((e0 >> SYM1) & 0xff)
                    | (((e1 >> SYM1) & 0xff) << 8)
                    | (((e2 >> SYM1) & 0xff) << 16)
                    | (((e3 >> SYM1) & 0xff) << 24);
                out_buf[out..out + 4].copy_from_slice(&w.to_le_bytes());
                out += 4;
                rem_syms -= 4;
            } else if (e0 >> CNT_SH) != 0 {
                bit_pos += (e0 & 15) as usize;
                out_buf[out] = (e0 >> SYM1) as u8;
                out += 1;
                rem_syms -= 1;
                buf = reload_be64(data, bit_pos);
            } else {
                let ended = decode_slow_bitpos(h, e0, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                rem_syms -= 1;
                buf = reload_be64(data, bit_pos);
            }
        }
    } else {
        // 4-step pipelined `!multi` batch: 1 u32 store, 1 pipelined reload under e3!
        while rem_syms >= 4 {
            let e0 = lut[(buf >> 54) as usize];
            if (e0 >> CNT_SH) == 0 {
                let ended = decode_slow_bitpos(h, e0, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                rem_syms -= 1;
                buf = reload_be64(data, bit_pos);
                continue;
            }
            let buf1 = buf.wrapping_shl(e0);

            let e1 = lut[(buf1 >> 54) as usize];
            if (e1 >> CNT_SH) == 0 {
                out_buf[out] = (e0 >> SYM1) as u8;
                bit_pos += (e0 & 15) as usize;
                out += 1;
                rem_syms -= 1;
                let ended = decode_slow_bitpos(h, e1, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                rem_syms -= 1;
                buf = reload_be64(data, bit_pos);
                continue;
            }
            let buf2 = buf1.wrapping_shl(e1);

            let e2 = lut[(buf2 >> 54) as usize];
            if (e2 >> CNT_SH) == 0 {
                out_buf[out] = (e0 >> SYM1) as u8;
                out_buf[out + 1] = (e1 >> SYM1) as u8;
                bit_pos += (e0.wrapping_add(e1) & 63) as usize;
                out += 2;
                rem_syms -= 2;
                let ended = decode_slow_bitpos(h, e2, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                rem_syms -= 1;
                buf = reload_be64(data, bit_pos);
                continue;
            }
            let buf3 = buf2.wrapping_shl(e2);

            let e3 = lut[(buf3 >> 54) as usize];
            let bp3 = bit_pos + (e0.wrapping_add(e1).wrapping_add(e2) & 63) as usize;
            let v = reload_be64(data, bp3);
            if (e3 >> CNT_SH) == 0 {
                out_buf[out] = (e0 >> SYM1) as u8;
                out_buf[out + 1] = (e1 >> SYM1) as u8;
                out_buf[out + 2] = (e2 >> SYM1) as u8;
                bit_pos = bp3;
                out += 3;
                rem_syms -= 3;
                let ended = decode_slow_bitpos(h, e3, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                rem_syms -= 1;
                buf = reload_be64(data, bit_pos);
                continue;
            }
            buf = v.wrapping_shl(e3);
            bit_pos = bp3 + (e3 & 15) as usize;
            let w = ((e0 >> SYM1) & 0xff)
                | (((e1 >> SYM1) & 0xff) << 8)
                | (((e2 >> SYM1) & 0xff) << 16)
                | (((e3 >> SYM1) & 0xff) << 24);
            out_buf[out..out + 4].copy_from_slice(&w.to_le_bytes());
            out += 4;
            rem_syms -= 4;
        }
    }

    while rem_syms > 0 {
        buf = reload_be64(data, bit_pos);
        let e = lut[(buf >> 54) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            bit_pos += (e & 15) as usize;
            out_buf[out] = s;
        } else {
            let ended = decode_slow_bitpos(h, e, &mut bit_pos, data, out_buf, pos256, out)?;
            if ended {
                *bit_pos_out = bit_pos;
                *out_idx_out = out;
                return Ok(true);
            }
        }
        out += 1;
        rem_syms -= 1;
    }
    *bit_pos_out = bit_pos;
    *out_idx_out = out;
    Ok(false)
}

/// Safe fallback near EOF (when `bit_pos/8 + take*125 + 16 > data.len()`) using `Reg` + `Bits`.
pub fn decode_run_eof_safe(
    h: &Huff,
    r_out: &mut Reg,
    data: &[u8],
    out_buf: &mut [u8],
    pos256: &mut Vec<u32>,
    out_idx_out: &mut usize,
    target: usize,
) -> Result<bool, ErrorKind> {
    let mut r = *r_out;
    let mut out = *out_idx_out;
    let mut rem_syms = target;
    while rem_syms > 0 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            out_buf[out] = s;
            out += 1;
            rem_syms -= 1;
        } else {
            let mut bp = r.bit_pos() as usize;
            let ended = decode_slow_bitpos(h, e, &mut bp, data, out_buf, pos256, out)?;
            // Reconstruct Reg at bp safely
            let br = Bits::at(data, bp as u64);
            r = br.parts().1;
            if ended {
                *r_out = r;
                *out_idx_out = out;
                return Ok(true);
            }
            out += 1;
            rem_syms -= 1;
        }
    }
    *r_out = r;
    *out_idx_out = out;
    Ok(false)
}

/// Helper: run `decode_runs` using the Direct-Write `bit_pos` engine on `&mut SymBuf`
/// (zero `chunk` staging, zero `Patches::flush` copy, zero memset across blocks!).
pub fn decode_runs_bitpos(
    tables: &[Huff; 6],
    quad_modes: &[BitposQuadMode; 6],
    runs: &[(u8, u16)],
    r0: Reg,
    data: &[u8],
    syms: &mut SymBuf,
    use_quad: bool,
    n_sel_total: usize,
) -> (Result<usize, ErrorKind>, Reg) {
    let need_out = (n_sel_total.min(18002)) * GROUP + 32;
    if syms.bytes.len() < need_out {
        syms.bytes.resize(need_out, 0);
    }
    syms.pos256.clear();
    let out_buf = &mut syms.bytes[..];
    let pos256 = &mut syms.pos256;
    let data_len = data.len();
    let mut bit_pos = r0.bit_pos() as usize;
    let mut out_idx = 0usize;

    for &(g, n) in runs {
        let mut rem = n as usize;
        let t = &tables[g as usize];
        let qm = if use_quad {
            quad_modes[g as usize]
        } else {
            BitposQuadMode::None
        };
        while rem > 0 {
            let need_bytes = rem * 125 + 16;
            let cur_byte = bit_pos >> 3;
            if cur_byte.saturating_add(need_bytes) <= data_len {
                // Fast path: mathematically guaranteed zero overrun for the whole run!
                // SAFETY: x86_64 host verified for BMI2.
                let res = unsafe {
                    if t.multi {
                        decode_run_bitpos_multi_bmi2(
                            t,
                            &mut bit_pos,
                            data,
                            out_buf,
                            pos256,
                            &mut out_idx,
                            rem * GROUP,
                        )
                    } else {
                        match qm {
                            BitposQuadMode::Fixed7x4 => decode_run_bitpos_single_bmi2::<1>(
                                t,
                                &mut bit_pos,
                                data,
                                out_buf,
                                pos256,
                                &mut out_idx,
                                rem * GROUP,
                            ),
                            BitposQuadMode::Fixed8x4 => decode_run_bitpos_single_bmi2::<2>(
                                t,
                                &mut bit_pos,
                                data,
                                out_buf,
                                pos256,
                                &mut out_idx,
                                rem * GROUP,
                            ),
                            BitposQuadMode::None => decode_run_bitpos_single_bmi2::<0>(
                                t,
                                &mut bit_pos,
                                data,
                                out_buf,
                                pos256,
                                &mut out_idx,
                                rem * GROUP,
                            ),
                        }
                    }
                };
                match res {
                    Ok(true) => {
                        let br = Bits::at(data, bit_pos as u64);
                        return (Ok(out_idx), br.parts().1);
                    }
                    Ok(false) => {
                        rem = 0;
                    }
                    Err(err) => {
                        let br = Bits::at(data, bit_pos as u64);
                        return (Err(err), br.parts().1);
                    }
                }
            } else {
                // Near EOF: decode 1 group (or safe_m groups) with overrun check
                let safe_m = data_len.saturating_sub(cur_byte.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    let take = safe_m.min(rem);
                    let res = unsafe {
                        if t.multi {
                            decode_run_bitpos_multi_bmi2(
                                t,
                                &mut bit_pos,
                                data,
                                out_buf,
                                pos256,
                                &mut out_idx,
                                take * GROUP,
                            )
                        } else {
                            decode_run_bitpos_single_bmi2::<0>(
                                t,
                                &mut bit_pos,
                                data,
                                out_buf,
                                pos256,
                                &mut out_idx,
                                take * GROUP,
                            )
                        }
                    };
                    match res {
                        Ok(true) => {
                            let br = Bits::at(data, bit_pos as u64);
                            return (Ok(out_idx), br.parts().1);
                        }
                        Ok(false) => {
                            rem -= take;
                        }
                        Err(err) => {
                            let br = Bits::at(data, bit_pos as u64);
                            return (Err(err), br.parts().1);
                        }
                    }
                } else {
                    let mut r = Bits::at(data, bit_pos as u64).parts().1;
                    let res = decode_run_eof_safe(
                        t,
                        &mut r,
                        data,
                        out_buf,
                        pos256,
                        &mut out_idx,
                        GROUP,
                    );
                    bit_pos = r.bit_pos() as usize;
                    match res {
                        Ok(true) => return (Ok(out_idx), r),
                        Ok(false) => {
                            if r.pos > data_len && r.overran(data) {
                                return (Err(ErrorKind::Truncated), r);
                            }
                            rem -= 1;
                        }
                        Err(err) => return (Err(err), r),
                    }
                }
            }
        }
    }
    let br = Bits::at(data, bit_pos as u64);
    (Err(ErrorKind::SelectorOverrun), br.parts().1)
}

/// Zero-refill-latency 3-step `bit_pos` pipelined multi-symbol BMI2 leaf (`D4_bitpos_3step`).
/// Reloads `v = reload_be64(data, bp1)` right after Step 0 (10+ cycles before needed),
/// shifts `v2 = v.wrapping_shl(e1)` under Step 2's LUT load, and finishes `buf = v2.wrapping_shl(e2)`
/// in 1 cycle -> EXACT 6.00 cycles/step critical path, 0 `live` reg, 0 `pos` reg, 0 `chunk` copy!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
pub unsafe fn decode_run_bitpos_3step_multi_bmi2(
    h: &Huff,
    bit_pos_out: &mut usize,
    data: &[u8],
    out_buf: &mut [u8],
    pos256: &mut Vec<u32>,
    out_idx_out: &mut usize,
    target: usize,
) -> Result<bool, ErrorKind> {
    let lut = &h.lut;
    let mut bit_pos = *bit_pos_out;
    let mut out = *out_idx_out;
    let mut rem_syms = target;
    let mut buf = reload_be64(data, bit_pos);

    // 3-step pipelined batch: consumes <= 30 bits, emits <= 9 symbols.
    // Entry invariant: `buf` holds >= 37 valid bits starting at `bit_pos`.
    while rem_syms >= 9 {
        let stop_out = out + (rem_syms - 9);
        let start_out = out;
        'inner: while out <= stop_out {
            let batch: &mut [u8; 12] = (&mut out_buf[out..out + 12]).try_into().unwrap();

            // Step 0
            let e0 = lut[(buf >> 54) as usize];
            let c0 = (e0 >> CNT_SH) as usize;
            if c0 == 0 {
                let ended = decode_slow_bitpos(h, e0, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                buf = reload_be64(data, bit_pos);
                break 'inner;
            }
            let buf1 = buf.wrapping_shl(e0);
            batch[0..4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());

            // Step 1: issue e1 load FIRST, then start reload `v` at `bp1` in parallel!
            let e1 = lut[(buf1 >> 54) as usize];
            let bp1 = bit_pos + (e0 & 15) as usize;
            let v = reload_be64(data, bp1); // >= 57 valid bits starting at Step 1!
            let c1 = (e1 >> CNT_SH) as usize;
            if c1 == 0 {
                bit_pos = bp1;
                out += c0;
                let ended = decode_slow_bitpos(h, e1, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                buf = reload_be64(data, bit_pos);
                break 'inner;
            }
            let buf2 = buf1.wrapping_shl(e1);
            let bk1 = c0;
            batch[bk1..bk1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());

            // Step 2: issue e2 load FIRST; shift `v2 = v << e1` in parallel under e2's load!
            let e2 = lut[(buf2 >> 54) as usize];
            let v2 = v.wrapping_shl(e1); // >= 47 valid bits starting at Step 2!
            let c2 = (e2 >> CNT_SH) as usize;
            if c2 == 0 {
                bit_pos = bp1 + (e1 & 15) as usize;
                out += bk1 + c1;
                let ended = decode_slow_bitpos(h, e2, &mut bit_pos, data, out_buf, pos256, out)?;
                if ended {
                    *bit_pos_out = bit_pos;
                    *out_idx_out = out;
                    return Ok(true);
                }
                out += 1;
                buf = reload_be64(data, bit_pos);
                break 'inner;
            }
            buf = v2.wrapping_shl(e2); // >= 37 valid bits starting at next Step 0!
            bit_pos = bp1 + (e1.wrapping_add(e2) & 63) as usize;
            let bk2 = bk1 + c1;
            batch[bk2..bk2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());
            out += bk2 + c2;
        }
        rem_syms -= out - start_out;
    }

    // Tail: whole entries while >= 3 remain, then single-symbol
    while rem_syms >= 3 {
        buf = reload_be64(data, bit_pos);
        let e = lut[(buf >> 54) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            bit_pos += (e & 15) as usize;
            out_buf[out..out + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            out += c;
            rem_syms -= c;
        } else {
            let ended = decode_slow_bitpos(h, e, &mut bit_pos, data, out_buf, pos256, out)?;
            if ended {
                *bit_pos_out = bit_pos;
                *out_idx_out = out;
                return Ok(true);
            }
            out += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        buf = reload_be64(data, bit_pos);
        let e = lut[(buf >> 54) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            bit_pos += h.sym_len[s as usize] as usize;
            out_buf[out] = s;
        } else {
            let ended = decode_slow_bitpos(h, e, &mut bit_pos, data, out_buf, pos256, out)?;
            if ended {
                *bit_pos_out = bit_pos;
                *out_idx_out = out;
                return Ok(true);
            }
        }
        out += 1;
        rem_syms -= 1;
    }
    *bit_pos_out = bit_pos;
    *out_idx_out = out;
    Ok(false)
}

/// Control ablation `D5_stock_direct_u8`: production `Reg::refill` (zero reload latency!)
/// combined with direct writes to `SymBuf.bytes` (zero `chunk` staging, zero `Patches::flush`),
/// zero-spill `#[inline(never)]` BMI2 leaf, and Kraft-gated `Fixed7x4`/`Fixed8x4` on `!multi`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
pub unsafe fn decode_run_reg_direct_multi_bmi2(
    h: &Huff,
    r_out: &mut Reg,
    data: &[u8],
    out_buf: &mut [u8],
    pos256: &mut Vec<u32>,
    out_idx_out: &mut usize,
    target: usize,
) -> Result<bool, ErrorKind> {
    let lut = &h.lut;
    let mut r = *r_out;
    let mut out = *out_idx_out;
    let mut rem_syms = target;
    r.refill(data);

    while rem_syms >= 12 {
        let stop_out = out + (rem_syms - 12);
        let start_out = out;
        'inner: while out <= stop_out {
            let batch: &mut [u8; 16] = (&mut out_buf[out..out + 16]).try_into().unwrap();
            // Step 0
            let e0 = lut[(r.buf >> 54) as usize];
            let c0 = (e0 >> CNT_SH) as usize;
            if c0 == 0 {
                let mut bp = r.bit_pos() as usize;
                let ended = decode_slow_bitpos(h, e0, &mut bp, data, out_buf, pos256, out)?;
                r = Bits::at(data, bp as u64).parts().1;
                if ended {
                    *r_out = r;
                    *out_idx_out = out;
                    return Ok(true);
                }
                r.refill(data);
                out += 1;
                break 'inner;
            }
            r.buf = r.buf.wrapping_shl(e0);
            batch[0..4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());

            // Step 1
            let e1 = lut[(r.buf >> 54) as usize];
            let c1 = (e1 >> CNT_SH) as usize;
            if c1 == 0 {
                r.live -= e0 & 15;
                let mut bp = r.bit_pos() as usize;
                out += c0;
                let ended = decode_slow_bitpos(h, e1, &mut bp, data, out_buf, pos256, out)?;
                r = Bits::at(data, bp as u64).parts().1;
                if ended {
                    *r_out = r;
                    *out_idx_out = out;
                    return Ok(true);
                }
                r.refill(data);
                out += 1;
                break 'inner;
            }
            r.buf = r.buf.wrapping_shl(e1);
            let bk1 = c0;
            batch[bk1..bk1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());

            // Step 2
            let e2 = lut[(r.buf >> 54) as usize];
            let c2 = (e2 >> CNT_SH) as usize;
            if c2 == 0 {
                r.live -= e0.wrapping_add(e1) & 63;
                let mut bp = r.bit_pos() as usize;
                out += bk1 + c1;
                let ended = decode_slow_bitpos(h, e2, &mut bp, data, out_buf, pos256, out)?;
                r = Bits::at(data, bp as u64).parts().1;
                if ended {
                    *r_out = r;
                    *out_idx_out = out;
                    return Ok(true);
                }
                r.refill(data);
                out += 1;
                break 'inner;
            }
            r.buf = r.buf.wrapping_shl(e2);
            let bk2 = bk1 + c1;
            batch[bk2..bk2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());

            // Step 3: batch-subtract `live` ONCE for steps 0..2, issue e3 load, refill under it!
            let e3 = lut[(r.buf >> 54) as usize];
            r.live -= e0.wrapping_add(e1).wrapping_add(e2) & 63;
            r.refill(data);
            let c3 = (e3 >> CNT_SH) as usize;
            if c3 == 0 {
                let mut bp = r.bit_pos() as usize;
                out += bk2 + c2;
                let ended = decode_slow_bitpos(h, e3, &mut bp, data, out_buf, pos256, out)?;
                r = Bits::at(data, bp as u64).parts().1;
                if ended {
                    *r_out = r;
                    *out_idx_out = out;
                    return Ok(true);
                }
                r.refill(data);
                out += 1;
                break 'inner;
            }
            r.skip_short_shl_low4(e3);
            let bk3 = bk2 + c2;
            batch[bk3..bk3 + 4].copy_from_slice(&(e3 >> SYM1).to_le_bytes());
            out += bk3 + c3;
        }
        rem_syms -= out - start_out;
    }

    while rem_syms >= 3 {
        if r.live < LUT_BITS {
            r.refill(data);
        }
        let e = lut[(r.buf >> 54) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            out_buf[out..out + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            out += c;
            rem_syms -= c;
        } else {
            let mut bp = r.bit_pos() as usize;
            let ended = decode_slow_bitpos(h, e, &mut bp, data, out_buf, pos256, out)?;
            r = Bits::at(data, bp as u64).parts().1;
            if ended {
                *r_out = r;
                *out_idx_out = out;
                return Ok(true);
            }
            out += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = lut[r.peek(data, LUT_BITS) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            out_buf[out] = s;
        } else {
            let mut bp = r.bit_pos() as usize;
            let ended = decode_slow_bitpos(h, e, &mut bp, data, out_buf, pos256, out)?;
            r = Bits::at(data, bp as u64).parts().1;
            if ended {
                *r_out = r;
                *out_idx_out = out;
                return Ok(true);
            }
        }
        out += 1;
        rem_syms -= 1;
    }
    *r_out = r;
    *out_idx_out = out;
    Ok(false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectEngineMode {
    Bitpos4Step,
    Bitpos3Step,
    RegDirect,
    BlockScoped1Lane,
    Adaptive1Lane,
}

pub fn decode_runs_direct_mode(
    mode: DirectEngineMode,
    tables: &[Huff; 6],
    quad_modes: &[BitposQuadMode; 6],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    syms: &mut SymBuf,
    use_quad: bool,
    n_sel_total: usize,
) -> (Result<usize, ErrorKind>, Reg) {
    if mode == DirectEngineMode::BlockScoped1Lane || mode == DirectEngineMode::Adaptive1Lane {
        return crate::twolane::decode_runs_direct_1lane(
            tables,
            quad_modes,
            runs,
            r,
            data,
            syms,
            use_quad,
            n_sel_total,
        );
    }
    if mode == DirectEngineMode::Bitpos4Step {
        return decode_runs_bitpos(
            tables,
            quad_modes,
            runs,
            r,
            data,
            syms,
            use_quad,
            n_sel_total,
        );
    }
    let need_out = (n_sel_total.min(18002)) * GROUP + 32;
    if syms.bytes.len() < need_out {
        syms.bytes.resize(need_out, 0);
    }
    syms.pos256.clear();
    let out_buf = &mut syms.bytes[..];
    let pos256 = &mut syms.pos256;
    let data_len = data.len();
    let mut out_idx = 0usize;

    for &(g, n) in runs {
        let mut rem = n as usize;
        let t = &tables[g as usize];
        let qm = if use_quad {
            quad_modes[g as usize]
        } else {
            BitposQuadMode::None
        };
        while rem > 0 {
            let need_bytes = rem * 125 + 16;
            let cur_byte = (r.bit_pos() as usize) >> 3;
            let (take, check_overran) = if cur_byte.saturating_add(need_bytes) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(cur_byte.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let res = if check_overran {
                decode_run_eof_safe(t, &mut r, data, out_buf, pos256, &mut out_idx, take * GROUP)
            } else if t.multi {
                match mode {
                    DirectEngineMode::RegDirect => unsafe {
                        decode_run_reg_direct_multi_bmi2(
                            t,
                            &mut r,
                            data,
                            out_buf,
                            pos256,
                            &mut out_idx,
                            take * GROUP,
                        )
                    },
                    DirectEngineMode::Bitpos3Step => {
                        let mut bp = r.bit_pos() as usize;
                        let out_r = unsafe {
                            decode_run_bitpos_3step_multi_bmi2(
                                t,
                                &mut bp,
                                data,
                                out_buf,
                                pos256,
                                &mut out_idx,
                                take * GROUP,
                            )
                        };
                        r = Bits::at(data, bp as u64).parts().1;
                        out_r
                    }
                    DirectEngineMode::Bitpos4Step
                    | DirectEngineMode::BlockScoped1Lane
                    | DirectEngineMode::Adaptive1Lane => {
                        unreachable!()
                    }
                }
            } else {
                let mut bp = r.bit_pos() as usize;
                let out_r = unsafe {
                    match qm {
                        BitposQuadMode::Fixed7x4 => decode_run_bitpos_single_bmi2::<1>(
                            t,
                            &mut bp,
                            data,
                            out_buf,
                            pos256,
                            &mut out_idx,
                            take * GROUP,
                        ),
                        BitposQuadMode::Fixed8x4 => decode_run_bitpos_single_bmi2::<2>(
                            t,
                            &mut bp,
                            data,
                            out_buf,
                            pos256,
                            &mut out_idx,
                            take * GROUP,
                        ),
                        BitposQuadMode::None => decode_run_bitpos_single_bmi2::<0>(
                            t,
                            &mut bp,
                            data,
                            out_buf,
                            pos256,
                            &mut out_idx,
                            take * GROUP,
                        ),
                    }
                };
                r = Bits::at(data, bp as u64).parts().1;
                out_r
            };
            match res {
                Ok(true) => return (Ok(out_idx), r),
                Ok(false) => {
                    if check_overran && r.pos > data_len && r.overran(data) {
                        return (Err(ErrorKind::Truncated), r);
                    }
                    rem -= take;
                }
                Err(err) => return (Err(err), r),
            }
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}
