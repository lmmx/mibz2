//! W2: W1 with eight nibbles summed as a tree (more than 8 surplus is a rare branch)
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

    // As `slow!`, but an entry at or past `end_ck` (outside the run) stops the run instead
    // One lookup of a batch at `bk`, the refill under its load if `$refill`; `$wide`: the
    // entry may hold up to 3 symbols (one 32-bit store), else exactly one (a byte store,
    // which never splits a cache line).
    macro_rules! step {
        ($batch:ident, $bk:ident, $refill:expr, $wide:expr, $past:block) => {{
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
                $past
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
        // whole batches until the run's symbols are staged, up to 11 past its end
        let mut end_ck;
        'run: loop {
            end_ck = ck + rem_syms;
            let stop_ck = end_ck.min(CHUNK_STOP + 1);
            while ck < stop_ck {
                let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                let mut bk = 0usize;
                macro_rules! past { () => { if ck + bk >= end_ck { ck += bk; break 'run; } } }
                step!(batch, bk, false, true, { past!() });
                step!(batch, bk, false, true, { past!() });
                step!(batch, bk, false, true, { past!() });
                step!(batch, bk, true, true, { past!() });
                ck += bk;
            }
            if ck >= end_ck {
                break;
            }
            rem_syms = end_ck - ck;
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        // rewind the `over` surplus symbols: fast entries only, codes of at most 10 bits
        let over = ck - end_ck;
        ck = end_ck;
        let mut bits = 0u32;
        let mut n = over;
        if n > 8 {
            cold();
            while n > 8 {
                n -= 1;
                bits += h.sym_len[chunk[ck + n] as usize] as u32;
            }
        }
        let t: &[u8; 8] = chunk[ck & CHUNK_MASK..][..8].try_into().unwrap();
        let g = |j: usize| (h.sym_len[t[j] as usize] as u64) << (4 * j);
        // (summed as a tree; a byte past the surplus only carries upwards, into masked bits)
        let l = ((g(0) + g(1)) + (g(2) + g(3))) + ((g(4) + g(5)) + (g(6) + g(7)));
        let l = l & ((1u64 << (4 * n)) - 1);
        let l = (l & 0x0f0f_0f0f) + ((l >> 4) & 0x0f0f_0f0f);
        bits += (l as u32).wrapping_mul(0x0101_0101) >> 24;
        let bit = r.pos * 8 - r.live as usize - bits as usize;
        r = reader_at(data, bit);
    } else {
        batches!(SINGLE_STEPS, |batch, bk| {
            step!(batch, bk, false, false, {});
            step!(batch, bk, false, false, {});
            step!(batch, bk, false, false, {});
            step!(batch, bk, false, false, {});
            step!(batch, bk, false, false, {});
            r.refill(data);
        });
    }
    if ck > CHUNK_STOP {
        patches.flush(&chunk[..ck], syms);
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    Ok(false)
}

/// A reader at bit `bit`: at least 49 bits live away from the slice's end
#[inline(always)]
fn reader_at(data: &[u8], bit: usize) -> Reg {
    let (p, s) = (bit >> 3, (bit & 7) as u32);
    if let Some(w) = data.get(p..p + 8) {
        Reg { pos: p + 7, buf: u64::from_be_bytes(w.try_into().unwrap()) << s, live: 56 - s }
    } else {
        reader_at_end(data, p, s)
    }
}

#[cold]
#[inline(never)]
fn reader_at_end(data: &[u8], p: usize, s: u32) -> Reg {
    let mut r = Reg { pos: p, buf: 0, live: 0 };
    r.refill(data);
    r.skip(s);
    r
}


