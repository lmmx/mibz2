//! W4: W3 with the rewind's loads addressed from the write position (addendum 3).
//! A run's batch count is fixed before it starts (a counted loop, whose exit resolves
//! ahead of the bit-buffer chain); up to 15 surplus symbols are rewound without a branch
#![allow(unused_imports, unused_macros, clippy::all)]
use crate::a::bits::Reg;
use crate::a::huff::*;
use crate::a::ErrorKind;

/// Exact batches of every `decode_run` call of the block being decoded, and the next call
use super::w3::{ORACLE, ORACLE_AT};

/// `(T + a * 0.75 * sqrt(T / 2)) * 1024 / 4` for a run of `T = 50 m` symbols: divided by the
/// table's symbols a lookup (x 1024) it is the batches that cover the run, `a = (A + 1) / 2`
const NEED: [[u32; 9]; 6] = [

    [0, 13280, 26279, 39231, 52160, 65073, 77976, 90870, 103757],
    [0, 13760, 26958, 40063, 53120, 66147, 79151, 92139, 105114],
    [0, 14240, 27637, 40894, 54080, 67220, 80327, 93409, 106471],
    [0; 9],
    [0; 9],
    [0; 9],
];

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn kernel_m<S: SymSink, const A: usize>(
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
    let mut extra = 0usize;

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
        let mut end_ck;
        'run: loop {
            end_ck = ck + rem_syms;
            macro_rules! past { ($bk:expr) => { if ck + $bk >= end_ck { ck += $bk; break 'run; } } }
            macro_rules! batch4 { () => {{
                let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                let mut bk = 0usize;
                step!(batch, bk, false, true, { past!(bk) });
                step!(batch, bk, false, true, { past!(bk) });
                step!(batch, bk, false, true, { past!(bk) });
                step!(batch, bk, true, true, { past!(bk) });
                ck += bk;
            }}}
            let nb = if A == 3 && rem_syms == target {
                // (oracle ceiling: the run's exact batch count, free)
                unsafe {
                    let o = &*std::ptr::addr_of!(ORACLE);
                    let n = *o.get_unchecked(ORACLE_AT) as usize;
                    ORACLE_AT += 1;
                    n
                }
            } else if A == 4 {
                0
            } else if rem_syms == target && A != 5 && target <= 8 * GROUP {
                (NEED[A][target / GROUP] / h.rate) as usize + 1
            } else {
                0
            };
            // (12 symbols a batch at most: 80 batches fit the chunk)
            if nb != 0 && nb <= 80 {
                if ck + 12 * nb > CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                    end_ck = rem_syms;
                }
                for _ in 0..nb {
                    batch4!();
                }
            }
            let stop_ck = end_ck.min(CHUNK_STOP + 1);
            while ck < stop_ck {
                if A == 4 {
                    extra += 1;
                }
                batch4!();
            }
            if ck >= end_ck {
                break;
            }
            rem_syms = end_ck - ck;
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        if A == 4 {
            // (records the oracle; a batch cut short by a slow entry past the end counts)
            unsafe { (*std::ptr::addr_of_mut!(ORACLE)).push(extra.min(200) as u8) }
        }
        // rewind the `over` surplus symbols: fast entries only, codes of at most 10 bits
        let over = ck - end_ck;
        let top_ck = ck;
        ck = end_ck;
        // the 16 bytes that end at the write position: an address on the chain, so these loads
        // never pass the batch's own stores
        let mut bits = 0u32;
        if over > 15 || top_ck < 16 {
            cold();
            for &s in &chunk[ck..top_ck] {
                bits += h.sym_len[s as usize] as u32;
            }
        } else {
            let tail: &[u8; 16] = chunk[top_ck - 16..][..16].try_into().unwrap();
            let g = |j: usize| (h.sym_len[tail[j] as usize] as u64) << (8 * (j & 7));
            // byte lanes (a length is at most 20): the last `over` lanes are the surplus
            let lo = ((g(0) + g(1)) + (g(2) + g(3))) + ((g(4) + g(5)) + (g(6) + g(7)));
            let hi = ((g(8) + g(9)) + (g(10) + g(11))) + ((g(12) + g(13)) + (g(14) + g(15)));
            let nh = over.min(8);
            let hi = (hi >> (64 - 8 * nh.max(1))) * (nh != 0) as u64;
            let nl = over - nh;
            let lo = (lo >> 8) >> (56 - 8 * nl);
            // (lanes sum below 256: at most 15 surplus codes of at most 10 bits)
            bits = ((hi + lo).wrapping_mul(0x0101_0101_0101_0101) >> 56) as u32;
        }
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



#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub fn kernel_a05<S: SymSink>(h: &Huff, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], p: &mut Patches, ck: &mut usize, syms: &mut S, target: usize) -> Result<bool, ErrorKind> {
    kernel_m::<S, 0>(h, r, data, chunk, p, ck, syms, target)
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub fn kernel_a10<S: SymSink>(h: &Huff, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], p: &mut Patches, ck: &mut usize, syms: &mut S, target: usize) -> Result<bool, ErrorKind> {
    kernel_m::<S, 1>(h, r, data, chunk, p, ck, syms, target)
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub fn kernel_a15<S: SymSink>(h: &Huff, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], p: &mut Patches, ck: &mut usize, syms: &mut S, target: usize) -> Result<bool, ErrorKind> {
    kernel_m::<S, 2>(h, r, data, chunk, p, ck, syms, target)
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub fn kernel_o<S: SymSink>(h: &Huff, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], p: &mut Patches, ck: &mut usize, syms: &mut S, target: usize) -> Result<bool, ErrorKind> {
    kernel_m::<S, 3>(h, r, data, chunk, p, ck, syms, target)
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub fn kernel_w1<S: SymSink>(h: &Huff, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], p: &mut Patches, ck: &mut usize, syms: &mut S, target: usize) -> Result<bool, ErrorKind> {
    kernel_m::<S, 5>(h, r, data, chunk, p, ck, syms, target)
}
