#![deny(unsafe_op_in_unsafe_fn)]
//! Clean self-contained `#3475 D11g` direct-window 1-lane Huffman engine:
//! - Fixed-size `&mut [u8; WIN_LEN]` (`4096 + 16`) direct window into `SymBuf.bytes`
//!   (eliminates `chunk` staging and `Patches::flush` double-write; zero unsafe ops in body).
//! - Kraft-gated speculative 4-step quad leaves (`Fixed7x4` / `Fixed8x4`) when `mass >= 900/1024`.
//! - 5-step single-symbol direct-window leaf for non-quad `!multi` groups.
//! - Runtime BMI2 detection on x86_64 with safe fallback on non-BMI2 / other architectures.

use crate::bits::{Bits, Reg};
use crate::block::{SymBuf, MAX_GROUPS};
use crate::huff::{Huff, CNT_SH, GROUP, LUT_BITS, SYM1};
use crate::ErrorKind;

const WIN_CAP: usize = 4096;
const WIN_MASK: usize = WIN_CAP - 1;
const WIN_LEN: usize = WIN_CAP + 16;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuadMode {
    None,
    Fixed7x4,
    Fixed8x4,
}

#[inline(always)]
fn reload_be64_raw(data: &[u8], bit_pos: usize) -> u64 {
    let b = bit_pos >> 3;
    u64::from_be_bytes(data[b..b + 8].try_into().unwrap()) << (bit_pos & 7)
}

#[cold]
#[inline(never)]
fn decode_slow_1lane(
    h: &Huff,
    e: u32,
    r: &mut Reg,
    data: &[u8],
    out_buf: &mut [u8],
    pos256: &mut Vec<u32>,
    out_idx: usize,
) -> Result<bool, ErrorKind> {
    let (res, nr) = h.decode_entry_slow(e, *r, data);
    *r = nr;
    let s = res?;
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

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn leaf_1lane_multi_bmi2(
    lut: &[u32; 1024],
    data: &[u8],
    out: &mut [u8; WIN_LEN],
    r_io: &mut Reg,
    stop: usize,
    wrote_io: &mut usize,
) -> Option<u32> {
    let mut r = *r_io;
    let mut o = 0usize;
    let mut slow = None;
    'lp: while o <= stop {
        let e0 = lut[(r.buf >> 54) as usize];
        let c0 = (e0 >> CNT_SH) as usize;
        if c0 == 0 {
            slow = Some(e0);
            break 'lp;
        }
        r.buf = r.buf.wrapping_shl(e0);
        let i0 = o & WIN_MASK;
        out[i0..i0 + 4].copy_from_slice(&(e0 >> SYM1).to_le_bytes());

        let e1 = lut[(r.buf >> 54) as usize];
        let c1 = (e1 >> CNT_SH) as usize;
        if c1 == 0 {
            r.live -= e0 & 15;
            o += c0;
            slow = Some(e1);
            break 'lp;
        }
        r.buf = r.buf.wrapping_shl(e1);
        let i1 = (o + c0) & WIN_MASK;
        out[i1..i1 + 4].copy_from_slice(&(e1 >> SYM1).to_le_bytes());

        let e2 = lut[(r.buf >> 54) as usize];
        let c2 = (e2 >> CNT_SH) as usize;
        let b2 = c0 + c1;
        if c2 == 0 {
            r.live -= e0.wrapping_add(e1) & 63;
            o += b2;
            slow = Some(e2);
            break 'lp;
        }
        r.buf = r.buf.wrapping_shl(e2);
        let i2 = (o + b2) & WIN_MASK;
        out[i2..i2 + 4].copy_from_slice(&(e2 >> SYM1).to_le_bytes());

        let e3 = lut[(r.buf >> 54) as usize];
        r.live -= e0.wrapping_add(e1).wrapping_add(e2) & 63;
        let b3 = b2 + c2;
        if !r.refill_inbounds(data) {
            o += b3;
            break 'lp;
        }
        let c3 = (e3 >> CNT_SH) as usize;
        if c3 == 0 {
            o += b3;
            slow = Some(e3);
            break 'lp;
        }
        r.skip_short_shl_low4(e3);
        let i3 = (o + b3) & WIN_MASK;
        out[i3..i3 + 4].copy_from_slice(&(e3 >> SYM1).to_le_bytes());
        o += b3 + c3;
    }
    *r_io = r;
    *wrote_io = o;
    slow
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn leaf_1lane_single5_bmi2(
    lut: &[u32; 1024],
    data: &[u8],
    out: &mut [u8; WIN_LEN],
    r_io: &mut Reg,
    stop: usize,
    wrote_io: &mut usize,
) -> Option<u32> {
    let mut r = *r_io;
    let mut o = 0usize;
    let mut slow = None;
    'lp: while o <= stop {
        macro_rules! step {
            () => {{
                let e = lut[(r.buf >> 54) as usize];
                if (e >> CNT_SH) != 0 {
                    r.skip_short_shl_low4(e);
                    out[o & WIN_MASK] = (e >> SYM1) as u8;
                    o += 1;
                } else {
                    slow = Some(e);
                    break 'lp;
                }
            }};
        }
        step!();
        step!();
        step!();
        step!();
        step!();
        if !r.refill_inbounds(data) {
            break 'lp;
        }
    }
    *r_io = r;
    *wrote_io = o;
    slow
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn leaf_1lane_quad_bmi2<const D: u32>(
    lut: &[u32; 1024],
    data: &[u8],
    out: &mut [u8; WIN_LEN],
    bp_io: &mut usize,
    stop: usize,
    wrote_io: &mut usize,
) -> Option<u32> {
    let sh1 = 54 - D;
    let sh2 = 54 - 2 * D;
    let sh3 = 54 - 3 * D;
    let d3 = (3 * D) as usize;
    let mut bp = *bp_io;
    let mut o = 0usize;
    let mut buf = reload_be64_raw(data, bp);
    let mut slow = None;
    while o <= stop {
        let e0 = lut[(buf >> 54) as usize];
        let e1 = lut[((buf >> sh1) & 1023) as usize];
        let e2 = lut[((buf >> sh2) & 1023) as usize];
        let e3 = lut[((buf >> sh3) & 1023) as usize];
        let v = reload_be64_raw(data, bp + d3);
        let fast_all = (e0 & e1 & e2 & e3) >> CNT_SH;
        let all_d = (((e0 ^ D) | (e1 ^ D) | (e2 ^ D)) & 15) == 0;
        if fast_all != 0 && all_d {
            buf = v.wrapping_shl(e3);
            bp += d3 + (e3 & 15) as usize;
            let w = ((e0 >> SYM1) & 0xff)
                | (((e1 >> SYM1) & 0xff) << 8)
                | (((e2 >> SYM1) & 0xff) << 16)
                | (((e3 >> SYM1) & 0xff) << 24);
            let io = o & WIN_MASK;
            out[io..io + 4].copy_from_slice(&w.to_le_bytes());
            o += 4;
        } else if (e0 >> CNT_SH) != 0 {
            bp += (e0 & 15) as usize;
            out[o & WIN_MASK] = (e0 >> SYM1) as u8;
            o += 1;
            buf = reload_be64_raw(data, bp);
        } else {
            slow = Some(e0);
            break;
        }
    }
    *bp_io = bp;
    *wrote_io = o;
    slow
}

#[cfg(target_arch = "x86_64")]
pub(crate) fn decode_runs_direct_1lane(
    tables: &[Huff; MAX_GROUPS],
    quad_modes: &[QuadMode; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    syms: &mut SymBuf,
    n_sel_total: usize,
) -> (Result<(), ErrorKind>, Reg) {
    let need_out = (n_sel_total.min(18002)) * GROUP + WIN_LEN + 32;
    if syms.bytes.len() < need_out {
        syms.bytes.resize(need_out, 0);
    }
    syms.pos256.clear();
    let out_buf = &mut syms.bytes[..];
    let pos256 = &mut syms.pos256;
    let data_len = data.len();
    let mut out = 0usize;
    r.refill(data);

    for &(g, n) in runs {
        let mut rem_g = n as usize;
        let t = &tables[g as usize];
        let lut = t.lut_ref();
        let qm = quad_modes[g as usize];

        while rem_g > 0 {
            let cur_byte = (r.bit_pos() as usize) >> 3;
            let need_bytes = rem_g * 125 + 16;
            let (take_g, check_overran) = if cur_byte.saturating_add(need_bytes) <= data_len {
                (rem_g, false)
            } else {
                let safe_m = data_len.saturating_sub(cur_byte.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            let mut rem = take_g * GROUP;

            if !check_overran {
                if t.multi {
                    while rem >= 12 {
                        r.refill(data);
                        let stop = (rem - 12).min(WIN_CAP - 12);
                        let win: &mut [u8; WIN_LEN] =
                            (&mut out_buf[out..out + WIN_LEN]).try_into().unwrap();
                        let mut wrote = 0usize;
                        // SAFETY: caller verified `is_x86_feature_detected!("bmi2")`.
                        let slow = unsafe {
                            leaf_1lane_multi_bmi2(lut, data, win, &mut r, stop, &mut wrote)
                        };
                        out += wrote;
                        rem -= wrote;
                        if let Some(e) = slow {
                            match decode_slow_1lane(t, e, &mut r, data, out_buf, pos256, out) {
                                Ok(true) => {
                                    syms.bytes.truncate(out);
                                    return (Ok(()), r);
                                }
                                Ok(false) => {
                                    out += 1;
                                    rem -= 1;
                                }
                                Err(err) => return (Err(err), r),
                            }
                        } else if wrote == 0 {
                            break;
                        }
                    }
                } else if qm != QuadMode::None {
                    let mut bp = r.bit_pos() as usize;
                    while rem >= 4 {
                        let stop = (rem - 4).min(WIN_CAP - 4);
                        let win: &mut [u8; WIN_LEN] =
                            (&mut out_buf[out..out + WIN_LEN]).try_into().unwrap();
                        let mut wrote = 0usize;
                        // SAFETY: caller verified `is_x86_feature_detected!("bmi2")`.
                        let slow = unsafe {
                            if qm == QuadMode::Fixed7x4 {
                                leaf_1lane_quad_bmi2::<7>(lut, data, win, &mut bp, stop, &mut wrote)
                            } else {
                                leaf_1lane_quad_bmi2::<8>(lut, data, win, &mut bp, stop, &mut wrote)
                            }
                        };
                        out += wrote;
                        rem -= wrote;
                        if let Some(e) = slow {
                            r = Bits::at(data, bp as u64).parts().1;
                            r.refill(data);
                            match decode_slow_1lane(t, e, &mut r, data, out_buf, pos256, out) {
                                Ok(true) => {
                                    syms.bytes.truncate(out);
                                    return (Ok(()), r);
                                }
                                Ok(false) => {
                                    bp = r.bit_pos() as usize;
                                    out += 1;
                                    rem -= 1;
                                }
                                Err(err) => return (Err(err), r),
                            }
                        }
                    }
                    r = Bits::at(data, bp as u64).parts().1;
                } else {
                    while rem >= 5 {
                        r.refill(data);
                        let stop = (rem - 5).min(WIN_CAP - 5);
                        let win: &mut [u8; WIN_LEN] =
                            (&mut out_buf[out..out + WIN_LEN]).try_into().unwrap();
                        let mut wrote = 0usize;
                        // SAFETY: caller verified `is_x86_feature_detected!("bmi2")`.
                        let slow = unsafe {
                            leaf_1lane_single5_bmi2(lut, data, win, &mut r, stop, &mut wrote)
                        };
                        out += wrote;
                        rem -= wrote;
                        if let Some(e) = slow {
                            match decode_slow_1lane(t, e, &mut r, data, out_buf, pos256, out) {
                                Ok(true) => {
                                    syms.bytes.truncate(out);
                                    return (Ok(()), r);
                                }
                                Ok(false) => {
                                    out += 1;
                                    rem -= 1;
                                }
                                Err(err) => return (Err(err), r),
                            }
                        } else if wrote == 0 {
                            break;
                        }
                    }
                }
            }

            while rem > 0 {
                let e = lut[r.peek(data, LUT_BITS) as usize];
                if (e >> CNT_SH) != 0 {
                    let s = (e >> SYM1) as u8;
                    let len = if t.multi {
                        t.sym_len[s as usize] as u32
                    } else {
                        e & 15
                    };
                    r.skip_short(len);
                    out_buf[out] = s;
                } else {
                    match decode_slow_1lane(t, e, &mut r, data, out_buf, pos256, out) {
                        Ok(true) => {
                            syms.bytes.truncate(out);
                            return (Ok(()), r);
                        }
                        Ok(false) => {}
                        Err(err) => return (Err(err), r),
                    }
                }
                out += 1;
                rem -= 1;
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem_g -= take_g;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}
