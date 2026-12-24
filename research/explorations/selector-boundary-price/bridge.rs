//! VARIANT — copy of `Huff::decode_run` (a3dff72abe) as a free function, with the run's tail replaced by branch-free saturating steps.
#![allow(unused_imports, unused_macros, clippy::all)]
use crate::a::bits::Reg;
use crate::a::huff::*;
use crate::a::ErrorKind;

#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub fn kernel<S: SymSink>(
    h: &Huff,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck_out: &mut usize,
    syms: &mut S,
    target: usize,
) -> Result<bool, ErrorKind> {
    debug_assert!(target >= GROUP && *ck_out <= CHUNK_STOP);
    let mut r = *r_out;
    let mut ck = *ck_out;
    let eob = h.eob;
    let mut rem_syms = target;

    // One slow-path symbol `s` at chunk position `at`: the end returns, `256` is patched.
    // A `<= 10`-bit `256` (frequent on `alpha == 258` blocks) is taken here, no call: its
    // bits skipped as `decode_entry_slow` would (at most 10, all live), `0` staged.
    macro_rules! slow {
        ($e:expr, $at:expr, $place:expr) => {{
            if ($e & SYM256) != 0 {
                r.skip_short($e & 63);
                patches.push($at);
                $place = 0;
            } else {
                slow_call!($e, $at, $place);
            }
        }};
    }
    macro_rules! slow_call {
        ($e:expr, $at:expr, $place:expr) => {{
            let (s, after) = h.decode_entry_slow($e, r, data);
            r = after;
            let s = match s {
                Ok(s) => s,
                Err(err) => {
                    *r_out = r;
                    return Err(err);
                }
            };
            let at = $at;
            if s == eob {
                patches.flush(&chunk[..at], syms);
                syms.push_end(s);
                *ck_out = 0;
                *r_out = r;
                return Ok(true);
            }
            if s > 255 {
                patches.push(at);
            }
            $place = s as u8;
        }};
    }

    // One lookup of a batch at `bk`, the refill under its load if `$refill`; `$wide`: the
    // entry may hold up to 3 symbols (one 32-bit store), else exactly one (a byte store,
    // which never splits a cache line).
    macro_rules! step {
        ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
            let e = h.lut[r.peek_live(LUT_BITS) as usize];
            if $refill {
                r.refill(data);
            }
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                r.skip_short_shl_low4(e);
                let idx = $bk & 15;
                if $wide {
                    $batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                } else {
                    $batch[idx] = (e >> SYM1) as u8;
                }
                $bk += c;
            } else {
                cold();
                slow!(e, ck + $bk, $batch[$bk & 15]);
                $bk += 1;
            }
        }};
    }
    // Whole batches while `$most` symbols remain (the most a batch takes), each batch's
    // steps written out (`$body`), so the loop is unrolled whatever the slow paths' size.
    macro_rules! batches {
        ($most:expr, |$batch:ident, $bk:ident| $body:block) => {
            while rem_syms >= $most {
                let stop_ck = (ck + (rem_syms - $most)).min(CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let $batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut $bk = 0usize;
                    $body
                    ck += $bk;
                }
                rem_syms -= ck - before_ck;
                if ck > CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
            }
        };
    }

    r.refill(data);
    if h.multi {
        // `PRE_STEPS` lookups, then the last with the refill under it
        batches!(BATCH_SYMS, |batch, bk| {
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, true, true);
        });
    } else {
        // `SINGLE_STEPS` lookups, then the refill
        batches!(SINGLE_STEPS, |batch, bk| {
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            r.refill(data);
        });
    }

    // BRIDGE: saturating steps. Each lookup takes min(its symbols, those left in the run), its
    // bits chosen by mask, not branch, so a run's end is data; steps past the end consume
    // nothing. One test every four steps (at most 11 symbols remain).
    while rem_syms > 0 {
        r.refill(data);
        macro_rules! sat {
            () => {{
                let e = h.lut[r.peek_live(LUT_BITS) as usize];
                let c = e >> CNT_SH;
                if c != 0 {
                    let rem = rem_syms as u32;
                    let l1 = h.sym_len[((e >> SYM1) & 255) as usize] as u32;
                    let l2 = h.sym_len[((e >> SYM2) & 255) as usize] as u32;
                    // the bits of the first 0, 1 or 2 symbols, a byte each
                    let part = ((l1 << 8 | (l1 + l2) << 16) >> ((rem * 8) & 31)) & 255;
                    let over = ((rem as i32 - c as i32) >> 31) as u32;
                    let bits = (e & 15 & !over) | (part & over);
                    let idx = ck & CHUNK_MASK;
                    chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    r.skip_short(bits);
                    let take = (c & !over) | (rem & over);
                    ck += take as usize;
                    rem_syms -= take as usize;
                } else {
                    cold();
                    if rem_syms > 0 {
                        slow!(e, ck, chunk[ck & CHUNK_MASK]);
                        ck += 1;
                        rem_syms -= 1;
                        r.refill(data);
                    }
                }
            }};
        }
        sat!();
        sat!();
        sat!();
        sat!();
    }
    if ck > CHUNK_STOP {
        patches.flush(&chunk[..ck], syms);
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    Ok(false)
}

