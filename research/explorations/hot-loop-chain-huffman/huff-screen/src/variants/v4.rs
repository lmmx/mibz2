//! V4: V1 + V2 + V3
//! Copy of `Huff::decode_run` (a3dff72abe) as a free function, then changed as noted.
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
    // V3: the batch refill's bound as one compare (`pos + 8 <= len` iff `pos < len - 7`)
    let lim = data.len().saturating_sub(7);
    // V2: the batch LUT index by `shrx` with a register count (no `mov` copy for `shr imm`)
    let sh: u32 = std::hint::black_box(64 - LUT_BITS);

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
            let e = h.lut[(r.buf >> sh) as usize];
            if $refill {
                refill1(&mut r, data, lim);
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
                let (s, after) = slow_one(h, e, r, data);
                r = after;
                match s {
                    Ok(s) if s <= 255 && s != eob => $batch[$bk & 15] = s as u8,
                    Ok(s) => {
                        let at = ck + $bk;
                        if s == eob {
                            patches.flush(&chunk[..at], syms);
                            syms.push_end(s);
                            *ck_out = 0;
                            *r_out = r;
                            return Ok(true);
                        }
                        patches.push(at);
                        $batch[$bk & 15] = 0;
                    }
                    Err(err) => {
                        *r_out = r;
                        return Err(err);
                    }
                }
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
            refill1(&mut r, data, lim);
        });
    }

    // the run's last few symbols: whole entries while 3 or more remain, then
    // one symbol a lookup
    while rem_syms >= 3 {
        if r.live < LUT_BITS {
            r.refill(data);
        }
        let e = h.lut[r.peek_live(LUT_BITS) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            let idx = ck & CHUNK_MASK;
            chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            ck += c;
            rem_syms -= c;
        } else {
            slow!(e, ck, chunk[ck & CHUNK_MASK]);
            ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = h.lut[r.peek(data, LUT_BITS) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            chunk[ck & CHUNK_MASK] = s;
        } else {
            slow!(e, ck, chunk[ck & CHUNK_MASK]);
        }
        ck += 1;
        rem_syms -= 1;
    }
    if ck > CHUNK_STOP {
        patches.flush(&chunk[..ck], syms);
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    Ok(false)
}


/// V1: the batch's whole slow step by value (SYM256 included), one cold call shape
#[cold]
#[inline(never)]
fn slow_one(h: &Huff, e: u32, r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
    h.decode_entry_slow(e, r, data)
}

/// V3: `Reg::refill` with its fast-path test as one compare against a hoisted limit
#[inline(always)]
fn refill1(r: &mut Reg, data: &[u8], lim: usize) {
    if r.pos < lim {
        let w: [u8; 8] = data[r.pos..r.pos + 8].try_into().unwrap();
        let v = u64::from_be_bytes(w);
        r.buf |= v >> r.live;
        let take = (63 - r.live) >> 3;
        r.pos += take as usize;
        r.live += take * 8;
    } else {
        r.refill(data);
    }
}
