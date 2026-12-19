//! V9: V8 with the boundary test per batch, not per step: while at least 12 symbols (the
//! most a batch takes) remain in the run, A's unchecked 4-step batch (`left` updated once a
//! batch); only the batches near a run's end use V8's checked steps. V8, below, is
//! V7 with the run boundary inline (no call): at a run's end the next table and a fresh
//! lookup (the discarded lookup consumed nothing, so the step still takes at most 10 bits);
//! an entry straddling the end takes its first `left` symbols by `sym_len`. Only slow
//! entries call the cold step. Otherwise as V7:
//!
//! one batch pipeline across a block's coalesced runs (no per-run `decode_run` entry, tail
//! loops or batch-loop exits). The batch is A's 4-step multi-symbol batch with the refill under
//! the last lookup; each step also checks that its entry fits the symbols left in the run
//! (`c <= left`, off the bit-buffer chain). A step that does not fit (a run's end, a run
//! boundary inside an entry, or any slow entry) takes one cold by-value path, which:
//!   - at a run's end switches to the next run's table (`SelectorOverrun` past the last run)
//!     and looks again,
//!   - takes only the `left` symbols of an entry straddling the run's end (bits by `sym_len`),
//!   - or decodes one slow symbol (`SYM256`, `SubLut`, `EOB`, bad code) exactly as A does,
//! then refills, so the batch's live-bit invariant holds whatever the cold step consumed.
//!
//! Used only where no input overrun is reachable for the whole block (`pos + 125 * groups + 16
//! <= len`, A's per-take test summed over the block); otherwise the block runs A's driver, so
//! error and `Truncated` parity are A's. The reader's refill schedule differs from A's, so V7's
//! exactness test compares the bit position (`pos * 8 - live`) and the live bits, not the
//! (`pos`, `live`) split.
#![allow(clippy::all)]
use crate::a::bits::Reg;
use crate::a::huff::*;
use crate::a::ErrorKind;
use crate::MAX_GROUPS;

/// The state a cold step hands back by value (so the hot loop's reader, run index and count
/// never have their addresses taken, and stay in registers)
struct Back {
    r: Reg,
    ri: usize,
    left: usize,
    what: Cold,
}

/// What a cold step did
enum Cold {
    /// staged `n` symbols at the batch offset; carry on
    Took(usize),
    /// decoded the block's end symbol (nothing staged for it)
    End(u16),
    Err(ErrorKind),
}

/// The cold step at batch offset `bk` (chunk position `at`): `e` is the entry the hot step
/// looked up in run `*ri`'s table, `*left` the symbols left in the run (0 at its end).
#[cold]
#[inline(never)]
fn cold_step(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    ri: usize,
    left: usize,
    e: u32,
    r: Reg,
    data: &[u8],
    batch: &mut [u8; 20],
    bk: usize,
    at: usize,
    patches: &mut Patches,
) -> Back {
    let (mut ri, mut left, mut r) = (ri, left, r);
    let what = cold_inner(tables, runs, &mut ri, &mut left, e, &mut r, data, batch, bk, at, patches);
    Back { r, ri, left, what }
}

#[inline(always)]
fn cold_inner(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    ri: &mut usize,
    left: &mut usize,
    mut e: u32,
    r: &mut Reg,
    data: &[u8],
    batch: &mut [u8; 20],
    bk: usize,
    at: usize,
    patches: &mut Patches,
) -> Cold {
    let mut h = &tables[runs[*ri].0 as usize];
    if *left == 0 {
        *ri += 1;
        let Some(&(g, n)) = runs.get(*ri) else {
            return Cold::Err(ErrorKind::SelectorOverrun);
        };
        h = &tables[g as usize];
        *left = n as usize * GROUP;
        e = h.lut[r.peek_live(LUT_BITS) as usize];
    }
    let c = (e >> CNT_SH) as usize;
    let idx = bk & 15;
    let took;
    if c != 0 && c <= *left {
        r.skip_short_shl_low4(e);
        batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
        took = c;
    } else if c != 0 {
        // an entry straddling the run's end: its first `left` (1 or 2) symbols
        let mut bits = h.sym_len[((e >> SYM1) & 0xff) as usize] as u32;
        if *left == 2 {
            bits += h.sym_len[((e >> SYM2) & 0xff) as usize] as u32;
        }
        r.skip_short(bits);
        batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
        took = *left;
    } else {
        let (s, after) = h.decode_entry_slow(e, *r, data);
        *r = after;
        match s {
            Err(err) => return Cold::Err(err),
            Ok(s) if s == h.eob => return Cold::End(s),
            Ok(s) if s > 255 => {
                patches.push(at);
                batch[idx] = 0;
            }
            Ok(s) => batch[idx] = s as u8,
        }
        took = 1;
    }
    *left -= took;
    r.refill(data);
    Cold::Took(took)
}

/// A block's runs, decoded as one pipeline (see the module doc); `None`: use A's driver
#[inline(always)]
pub fn run_block<S: SymSink>(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut S,
) -> Option<(Result<(), ErrorKind>, Reg)> {
    let groups: usize = runs.iter().map(|&(_, n)| n as usize).sum();
    if runs.is_empty() || r.pos.saturating_add(groups * 125 + 16) > data.len() {
        return None;
    }
    patches.clear();
    let mut ri = 0usize;
    let mut h: &Huff = &tables[runs[0].0 as usize];
    let mut left = runs[0].1 as usize * GROUP;
    let mut ck = 0usize;
    r.refill(data);

    // Ok((end position, end symbol)) or the error
    let res: Result<(usize, u16), ErrorKind> = 'block: loop {
        while ck <= CHUNK_STOP {
            let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
            let mut bk = 0usize;
            macro_rules! step {
                ($refill:expr) => {{
                    let e = h.lut[r.peek_live(LUT_BITS) as usize];
                    if $refill {
                        r.refill(data);
                    }
                    let c = (e >> CNT_SH) as usize;
                    if c != 0 && c <= left {
                        r.skip_short_shl_low4(e);
                        let idx = bk & 15;
                        batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                        bk += c;
                        left -= c;
                    } else if left == 0 || c != 0 {
                        // a run boundary, inline
                        let mut slow_e = None;
                        if left == 0 {
                            ri += 1;
                            match runs.get(ri) {
                                Some(&(g, n)) => {
                                    h = &tables[g as usize];
                                    left = n as usize * GROUP;
                                }
                                None => break 'block Err(ErrorKind::SelectorOverrun),
                            }
                            let e = h.lut[r.peek_live(LUT_BITS) as usize];
                            let c = (e >> CNT_SH) as usize;
                            if c != 0 {
                                r.skip_short_shl_low4(e);
                                let idx = bk & 15;
                                batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                                bk += c;
                                left -= c;
                            } else {
                                slow_e = Some(e);
                            }
                        } else {
                            let mut bits = h.sym_len[((e >> SYM1) & 0xff) as usize] as u32;
                            if left == 2 {
                                bits += h.sym_len[((e >> SYM2) & 0xff) as usize] as u32;
                            }
                            r.skip_short(bits);
                            let idx = bk & 15;
                            batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                            bk += left;
                            left = 0;
                        }
                        if let Some(e) = slow_e {
                            cold();
                            let back = cold_step(
                                tables, runs, ri, left, e, r, data, batch, bk, ck + bk, patches,
                            );
                            r = back.r;
                            ri = back.ri;
                            left = back.left;
                            match back.what {
                                Cold::Took(n) => bk += n,
                                Cold::End(s) => break 'block Ok((ck + bk, s)),
                                Cold::Err(err) => break 'block Err(err),
                            }
                        }
                    } else {
                        cold();
                        let back = cold_step(
                            tables, runs, ri, left, e, r, data, batch, bk, ck + bk, patches,
                        );
                        r = back.r;
                        ri = back.ri;
                        left = back.left;
                        match back.what {
                            Cold::Took(n) => {
                                h = &tables[runs[ri].0 as usize];
                                bk += n;
                            }
                            Cold::End(s) => break 'block Ok((ck + bk, s)),
                            Cold::Err(err) => break 'block Err(err),
                        }
                    }
                }};
            }
            if left >= 12 {
                // far from the run's end: A's batch; a slow entry takes one symbol, never
                // the run's last (at most 9 taken before the 4th step)
                macro_rules! fast {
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
                            let back = cold_step(
                                tables, runs, ri, left - bk, e, r, data, batch, bk, ck + bk,
                                patches,
                            );
                            r = back.r;
                            match back.what {
                                Cold::Took(n) => bk += n,
                                Cold::End(s) => break 'block Ok((ck + bk, s)),
                                Cold::Err(err) => break 'block Err(err),
                            }
                        }
                    }};
                }
                fast!(false);
                fast!(false);
                fast!(false);
                fast!(true);
                left -= bk;
            } else {
                step!(false);
                step!(false);
                step!(false);
                step!(true);
            }
            ck += bk;
        }
        patches.flush(&chunk[..ck], syms);
        ck = 0;
    };
    Some(match res {
        Ok((at, s)) => {
            patches.flush(&chunk[..at], syms);
            syms.push_end(s);
            (Ok(()), r)
        }
        Err(err) => (Err(err), r),
    })
}
