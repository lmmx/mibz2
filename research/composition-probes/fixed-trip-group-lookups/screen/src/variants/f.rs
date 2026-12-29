//! F: every group in 25 lookups of exactly two symbols on a table built without triples.
//! Constant store offsets, five lookups a refill, no symbol count and no tail: the one loop is
//! over the run's groups. An entry of one symbol (a pair past the root's 10 bits) or a slow
//! entry leaves the straight line for a second lookup. Tables not chosen take production's loop.
#![allow(clippy::all)]
use crate::a::bits::Reg;
use crate::a::huff::*;
use crate::a::ErrorKind;

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn kernel_of<const INLINE: bool, S: SymSink>(
    h: &Huff,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck_out: &mut usize,
    syms: &mut S,
    target: usize,
) -> Result<bool, ErrorKind> {
    if !h.fixed {
        return h.decode_run(r_out, data, chunk, patches, ck_out, syms, target);
    }
    let mut r = *r_out;
    let mut ck = *ck_out;
    r.refill(data);
    for _ in 0..target / GROUP {
        if ck > CHUNK_STOP - GROUP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        let out: &mut [u8; GROUP + 2] = (&mut chunk[ck..ck + GROUP + 2]).try_into().unwrap();
        macro_rules! pair {
            ($at:expr) => {'p: {
                let before = r;
                let e = h.lut[r.peek_live(LUT_BITS) as usize];
                if (e >> CNT_SH) == 2 {
                    r.skip_short_shl_low4(e);
                    out[$at] = (e >> SYM1) as u8;
                    out[$at + 1] = (e >> SYM2) as u8;
                } else {
                    // G: the common overflow (two fast codes past 10 bits) inline
                    if INLINE && (e >> CNT_SH) == 1 {
                        r.skip_short_shl_low4(e);
                        r.refill(data);
                        let e2 = h.lut[r.peek_live(LUT_BITS) as usize];
                        if (e2 >> CNT_SH) != 0 {
                            let s2 = (e2 >> SYM1) as u8;
                            out[$at] = (e >> SYM1) as u8;
                            out[$at + 1] = s2;
                            r.skip_short(h.sym_len[s2 as usize] as u32);
                            r.refill(data);
                            break 'p;
                        }
                        // (undone: the general path below reads both codes again)
                        r = before;
                    }
                    // by value and out of line: the state stays in registers around it
                    let (res, after, s) = two(h, r, data);
                    r = after;
                    out[$at] = s[0] as u8;
                    out[$at + 1] = s[1] as u8;
                    if res != 0 {
                        // `256`, the end or a bad code
                        for (j, &x) in s.iter().enumerate() {
                            if (res >> 4) as usize == j && res & 3 != 0 {
                                *r_out = r;
                                if res & 3 == 2 {
                                    return Err(ErrorKind::BadHuffmanCode);
                                }
                                patches.flush(&chunk[..ck + $at + j], syms);
                                syms.push_end(x);
                                *ck_out = 0;
                                return Ok(true);
                            }
                            if x == 256 {
                                patches.push(ck + $at + j);
                                out[$at + j] = 0;
                            }
                        }
                    }
                }
            }};
        }
        macro_rules! five {
            ($at:expr) => {{
                pair!($at);
                pair!($at + 2);
                pair!($at + 4);
                pair!($at + 6);
                pair!($at + 8);
                r.refill(data);
            }};
        }
        five!(0);
        five!(10);
        five!(20);
        five!(30);
        five!(40);
        ck += GROUP;
    }
    if ck > CHUNK_STOP {
        patches.flush(&chunk[..ck], syms);
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    Ok(false)
}

macro_rules! arm {
    ($name:ident, $inline:literal) => {
        #[inline(always)]
        pub fn $name<S: SymSink>(h: &Huff, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S, target: usize) -> Result<bool, ErrorKind> {
            kernel_of::<$inline, S>(h, r, data, chunk, patches, ck, syms, target)
        }
    };
}
arm!(kernel, false);
arm!(kernel_g, true);

/// Two symbols one at a time. The first value: 0 plain; bit 2 a `256` among them; bits 0-1 the
/// end (1) or a bad code (2) at symbol `bits 4..`. Leaves at least 56 bits live.
#[inline(never)]
fn two(h: &Huff, mut r: Reg, data: &[u8]) -> (u32, Reg, [u16; 2]) {
    let mut s = [0u16; 2];
    let mut res = 0;
    for j in 0..2 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        if (e >> CNT_SH) != 0 {
            s[j] = ((e >> SYM1) & 0xff) as u16;
            r.skip_short(h.sym_len[s[j] as usize] as u32);
        } else {
            let (x, after) = h.decode_entry_slow(e, r, data);
            r = after;
            match x {
                Ok(x) => {
                    s[j] = x;
                    if x == h.eob {
                        return (res | 1 | ((j as u32) << 4), r, s);
                    }
                    if x == 256 {
                        res = 4;
                    }
                }
                Err(_) => return (res | 2 | ((j as u32) << 4), r, s),
            }
        }
    }
    r.refill(data);
    (res, r, s)
}
