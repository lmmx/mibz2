//! Modes: 0 (OR) the end state given outright; 1 (OD) the same, but dependent on the computed
//! bit count, as any real recovery is; 2 (OC) as 1 with the run's batch count given too, so the
//! exit resolves at once; 3 records the batch counts (untimed);
//! 4 (OL) as 1, but the exit test reads the count from BEFORE the current batch (a batch takes at
//! least 4 symbols), so it resolves one batch early, at the price of more surplus lookups.
//! VARIANT — copy of `Huff::decode_run` (a3dff72abe) as a free function, as an ORACLE: whole batches run past the run's end and the true
//! reader state there is given for free. Not a decoder: a lower bound on the time of any scheme that
//! overshoots and recovers the boundary.
#![allow(unused_imports, unused_macros, clippy::all)]
use crate::a::bits::Reg;
use crate::a::huff::*;
use crate::a::ErrorKind;

#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub fn kernel<S: SymSink, const MODE: u8>(
    h: &Huff,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck_out: &mut usize,
    syms: &mut S,
    target: usize,
    end: &Reg,
    nb: &mut u32,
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

    if !h.multi || end.live == 0 {
        // (single-symbol tables and the block's last run: the shipped path)
        return h.decode_run(r_out, data, chunk, patches, ck_out, syms, target);
    }
    let _ = (GROUP, rem_syms);
    r.refill(data);
    let mut goal = ck + target;
    let mut left = *nb;
    // mode 4: a lower bound on `ck` once the batch in flight is done, without waiting for it
    let mut seen = 0usize;
    if MODE == 3 {
        *nb = 0;
    }
    'run: loop {
        let stop = goal.min(CHUNK_STOP + 1);
        while (MODE == 2 && left > 0 && ck <= CHUNK_STOP) || (MODE != 2 && MODE != 4 && ck < stop) || (MODE == 4 && seen < goal && ck <= CHUNK_STOP) {
            if MODE == 4 {
                seen = ck + 4;
            }
            left = left.wrapping_sub(1);
            if MODE == 3 {
                *nb += 1;
            }
            let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
            let mut bk = 0usize;
            macro_rules! ostep {
                ($refill:expr) => {{
                    let e = h.lut[r.peek_live(LUT_BITS) as usize];
                    if $refill {
                        r.refill(data);
                    }
                    let c = (e >> CNT_SH) as usize;
                    if c != 0 {
                        r.skip_short_shl_low4(e);
                        let idx = bk & 15;
                        batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                        bk += c;
                    } else {
                        cold();
                        if ck + bk >= goal {
                            ck += bk;
                            break 'run;
                        }
                        slow!(e, ck + bk, batch[bk & 15]);
                        bk += 1;
                    }
                }};
            }
            ostep!(false);
            ostep!(false);
            ostep!(false);
            ostep!(true);
            ck += bk;
        }
        if if MODE == 2 { left == 0 } else { ck >= goal } {
            break;
        }
        patches.flush(&chunk[..ck], syms);
        goal -= ck;
        seen = seen.saturating_sub(ck);
        ck = 0;
    }
    ck = goal;
    // (`live` is at most 64: the or changes nothing but makes the state wait for the chain)
    let wait = if MODE == 0 { 0 } else { (r.live >> 8) as u64 };
    r = *end;
    r.buf |= wait;
    if ck > CHUNK_STOP {
        patches.flush(&chunk[..ck], syms);
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    Ok(false)
}
