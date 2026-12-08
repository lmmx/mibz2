#![forbid(unsafe_code)]
//! Phase 3 Final Rescue variants (`V7a`, `V7b`, `V7c`, `V7d`):
//! - `V7a` (`u32_b10_2L_zbc`): Zero-bounds-check (`&mut [u8; CHUNK_LEN]` + `ka & CHUNK_MASK`)
//!   register-minimal 2-lane `HuffU32` (`48 KiB`), shift-only `iters` (0 divs), inline `SubLut`.
//! - `V7b` (`u16_b10_2L_zbc`): Same zero-bounds-check + shift-only `iters` + inline `SubLut`
//!   for `HuffU16Unpack<10, 1024>` (`24 + 3 = 27 KiB <= 32 KiB L1d`).
//! - `V7c` / `V7d` (`u16_b10_dyn_1L` / `u16_b10_dyn_2L`): Dynamic per-block 16-symbol palette
//!   `block_unpack: [u32; 1024]` (`12 + 3 = 15 KiB/lane`, `30 KiB <= 32 KiB L1d` for 2 lanes)
//!   recovering short-code symbols `>= 6`/`>= 16` in specialized Huffman tables.

use crate::bits::Reg;
use crate::huff_rescue::{build_block_tables_u16_unpack, HuffU16Unpack, UNPACK_U16};
use crate::huff_u32::{build_block_tables, HuffU32, Patches, CHUNK_LEN, CNT_SH, SYM1, SYM256};
use crate::parse::{
    OutSink, ParsedBlock, SymBuf, GROUP, MAX_ALPHA, MAX_GROUPS, PAIR_GATE_SEL, TRIPLE_GATE_SEL,
};
use mibz2::ErrorKind;

const MAX_CODE_LEN: usize = 23;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;
const CNT_SH16: u32 = 14;
const SUB_PTR16: u16 = 1 << 13;
const EOB_FAST16: u16 = 1 << 12;
const BAD16: u16 = 1 << 11;
const SYM256_16: u16 = 1 << 10;
const BATCH_SYMS_K3: usize = 12;
const SINGLE_STEPS: usize = 5;

#[cold]
#[inline(always)]
fn cold() {}

struct LaneState {
    r: Reg,
    ck: usize,
    run_idx: usize,
    rem_syms: usize,
    blk_idx: usize,
    active: bool,
}

impl LaneState {
    fn empty() -> Self {
        Self {
            r: Reg {
                pos: 0,
                buf: 0,
                live: 0,
            },
            ck: 0,
            run_idx: 0,
            rem_syms: 0,
            blk_idx: 0,
            active: false,
        }
    }

    fn init(&mut self, data: &[u8], blk: &ParsedBlock, idx: usize) {
        self.r = Reg::at(data, blk.payload_bit);
        self.r.refill(data);
        self.ck = 0;
        self.run_idx = 0;
        self.rem_syms = blk.runs.first().map_or(0, |&(_, n)| n as usize * GROUP);
        self.blk_idx = idx;
        self.active = true;
    }
}

// ============================================================================
// V7a: Zero-bounds-check, zero-div, register-minimal 2-lane `HuffU32`
// ============================================================================

/// Zero-bounds-check leaf batch loop (`&mut [u8; CHUNK_LEN]` + `ka & CHUNK_MASK`).
/// Precondition: `ka0 + iters * 12 <= 1023` (so `ka & CHUNK_MASK == ka` and `ia + 4 <= 1042`).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn lockstep_u32_zbc_multi(
    data: &[u8],
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    ra_out: &mut Reg,
    rb_out: &mut Reg,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    ka0: usize,
    kb0: usize,
    mut iters: usize,
) -> (usize, usize, Option<(u32, u32)>) {
    let mut ra = *ra_out;
    let mut rb = *rb_out;
    let mut ka = ka0;
    let mut kb = kb0;

    macro_rules! step {
        ($refill:expr) => {{
            let ea = lut_a[ra.peek_live(10) as usize];
            let eb = lut_b[rb.peek_live(10) as usize];
            if $refill {
                ra.refill(data);
                rb.refill(data);
            }
            let ca = (ea >> CNT_SH) as usize;
            let cb = (eb >> CNT_SH) as usize;
            if ca != 0 && cb != 0 {
                ra.skip_short_shl_low4(ea);
                rb.skip_short_shl_low4(eb);
                let ia = ka & CHUNK_MASK;
                let ib = kb & CHUNK_MASK;
                chunk_a[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                chunk_b[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                ka += ca;
                kb += cb;
            } else {
                cold();
                *ra_out = ra;
                *rb_out = rb;
                return (ka - ka0, kb - kb0, Some((ea, eb)));
            }
        }};
    }

    while iters > 0 {
        step!(false);
        step!(false);
        step!(false);
        step!(true);
        iters -= 1;
    }
    *ra_out = ra;
    *rb_out = rb;
    (ka - ka0, kb - kb0, None)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn lockstep_u32_zbc_single(
    data: &[u8],
    lut_a: &[u32; 1024],
    lut_b: &[u32; 1024],
    ra_out: &mut Reg,
    rb_out: &mut Reg,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    ka0: usize,
    kb0: usize,
    mut iters: usize,
) -> (usize, usize, Option<(u32, u32)>) {
    let mut ra = *ra_out;
    let mut rb = *rb_out;
    let mut ka = ka0;
    let mut kb = kb0;

    macro_rules! step1 {
        () => {{
            let ea = lut_a[ra.peek_live(10) as usize];
            let eb = lut_b[rb.peek_live(10) as usize];
            let ca = (ea >> CNT_SH) as usize;
            let cb = (eb >> CNT_SH) as usize;
            if ca != 0 && cb != 0 {
                ra.skip_short_shl_low4(ea);
                rb.skip_short_shl_low4(eb);
                chunk_a[ka & CHUNK_MASK] = (ea >> SYM1) as u8;
                chunk_b[kb & CHUNK_MASK] = (eb >> SYM1) as u8;
                ka += 1;
                kb += 1;
            } else {
                cold();
                *ra_out = ra;
                *rb_out = rb;
                return (ka - ka0, kb - kb0, Some((ea, eb)));
            }
        }};
    }

    while iters > 0 {
        step1!();
        step1!();
        step1!();
        step1!();
        step1!();
        ra.refill(data);
        rb.refill(data);
        iters -= 1;
    }
    *ra_out = ra;
    *rb_out = rb;
    (ka - ka0, kb - kb0, None)
}

pub struct ScratchV7a {
    tables_a: Box<[HuffU32; MAX_GROUPS]>,
    tables_b: Box<[HuffU32; MAX_GROUPS]>,
    chunk_a: Box<[u8; CHUNK_LEN]>,
    chunk_b: Box<[u8; CHUNK_LEN]>,
    patches_a: Box<Patches>,
    patches_b: Box<Patches>,
    sb_a: SymBuf,
    sb_b: SymBuf,
    v_a: Vec<u16>,
    v_b: Vec<u16>,
}

impl Default for ScratchV7a {
    fn default() -> Self {
        let mut sb_a = SymBuf::default();
        let mut sb_b = SymBuf::default();
        sb_a.reserve_block(900_100);
        sb_b.reserve_block(900_100);
        Self {
            tables_a: Box::new(std::array::from_fn(|_| HuffU32::default())),
            tables_b: Box::new(std::array::from_fn(|_| HuffU32::default())),
            chunk_a: Box::new([0u8; CHUNK_LEN]),
            chunk_b: Box::new([0u8; CHUNK_LEN]),
            patches_a: Box::new(Patches::default()),
            patches_b: Box::new(Patches::default()),
            sb_a,
            sb_b,
            v_a: Vec::with_capacity(900_100),
            v_b: Vec::with_capacity(900_100),
        }
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn handle_slow_u32_inline(
    data: &[u8],
    t: &HuffU32,
    eob: u16,
    e: u32,
    r: &mut Reg,
    ck: &mut usize,
    rem: &mut usize,
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out: &mut OutSink<'_>,
) -> Result<bool, ErrorKind> {
    let c = (e >> CNT_SH) as usize;
    if c != 0 {
        r.skip_short_shl_low4(e);
        let idx = *ck & CHUNK_MASK;
        chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
        *ck += c;
        *rem -= c;
        Ok(false)
    } else if (e & SYM256) != 0 {
        r.skip_short(e & 63);
        patches.push(*ck);
        chunk[*ck & CHUNK_MASK] = 0;
        *ck += 1;
        *rem -= 1;
        Ok(false)
    } else {
        let (s, after) = t.decode_entry_slow(e, *r, data);
        *r = after;
        let s = s?;
        if s == eob {
            patches.flush(&chunk[..*ck], out);
            out.push_eob(s);
            *ck = 0;
            *rem = 0;
            return Ok(true);
        }
        if s > 255 {
            patches.push(*ck);
        }
        chunk[*ck & CHUNK_MASK] = s as u8;
        *ck += 1;
        *rem -= 1;
        Ok(false)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn finish_tail_v7a(
    data: &[u8],
    blk: &ParsedBlock,
    tables: &[HuffU32; MAX_GROUPS],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    st: &mut LaneState,
    out: &mut OutSink<'_>,
) -> Result<bool, ErrorKind> {
    let t = &tables[blk.runs[st.run_idx].0 as usize];
    let eob = blk.eob;
    let mut r = st.r;
    let mut ck = st.ck;
    let mut rem = st.rem_syms;
    while rem >= 3 {
        if r.live < 10 {
            r.refill(data);
        }
        let e = t.lut[r.peek_live(10) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            let idx = ck & CHUNK_MASK;
            chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            ck += c;
            rem -= c;
        } else if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            patches.push(ck);
            chunk[ck & CHUNK_MASK] = 0;
            ck += 1;
            rem -= 1;
        } else {
            let (s, after) = t.decode_entry_slow(e, r, data);
            r = after;
            let s = s?;
            if s == eob {
                patches.flush(&chunk[..ck], out);
                out.push_eob(s);
                st.ck = 0;
                st.r = r;
                st.rem_syms = 0;
                return Ok(true);
            }
            if s > 255 {
                patches.push(ck);
            }
            chunk[ck & CHUNK_MASK] = s as u8;
            ck += 1;
            rem -= 1;
        }
    }
    while rem > 0 {
        let e = t.lut[r.peek(data, 10) as usize];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(t.sym_len[s as usize] as u32);
            chunk[ck & CHUNK_MASK] = s;
        } else if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            patches.push(ck);
            chunk[ck & CHUNK_MASK] = 0;
        } else {
            let (s, after) = t.decode_entry_slow(e, r, data);
            r = after;
            let s = s?;
            if s == eob {
                patches.flush(&chunk[..ck], out);
                out.push_eob(s);
                st.ck = 0;
                st.r = r;
                st.rem_syms = 0;
                return Ok(true);
            }
            if s > 255 {
                patches.push(ck);
            }
            chunk[ck & CHUNK_MASK] = s as u8;
        }
        ck += 1;
        rem -= 1;
    }
    if ck > CHUNK_STOP {
        patches.flush(&chunk[..ck], out);
        ck = 0;
    }
    st.ck = ck;
    st.r = r;
    st.run_idx += 1;
    if st.run_idx >= blk.runs.len() {
        return Err(ErrorKind::SelectorOverrun);
    }
    st.rem_syms = blk.runs[st.run_idx].1 as usize * GROUP;
    Ok(false)
}

pub fn decode_corpus_v7a<F>(
    data: &[u8],
    blocks: &[ParsedBlock],
    sc: &mut ScratchV7a,
    use_u16_out: bool,
    mut on_done: F,
) -> Result<Vec<u64>, ErrorKind>
where
    F: FnMut(usize, &SymBuf, &Vec<u16>),
{
    let n = blocks.len();
    let mut end_bits = vec![0u64; n];
    if n == 0 {
        return Ok(end_bits);
    }
    if n == 1 {
        build_block_tables(&blocks[0], &mut sc.tables_a);
        sc.sb_a.clear_keep();
        sc.v_a.clear();
        sc.patches_a.clear();
        let mut r = Reg::at(data, blocks[0].payload_bit);
        let mut ck = 0usize;
        let mut sink = if use_u16_out {
            OutSink::U16(&mut sc.v_a)
        } else {
            OutSink::U8(&mut sc.sb_a)
        };
        for &(g, cnt) in &blocks[0].runs {
            if sc.tables_a[g as usize].decode_run(
                &mut r,
                data,
                &mut sc.chunk_a,
                &mut sc.patches_a,
                &mut ck,
                &mut sink,
                cnt as usize * GROUP,
            )? {
                end_bits[0] = r.bit_pos();
                on_done(0, &sc.sb_a, &sc.v_a);
                return Ok(end_bits);
            }
        }
        return Err(ErrorKind::SelectorOverrun);
    }

    let mut sa = LaneState::empty();
    let mut sb = LaneState::empty();
    build_block_tables(&blocks[0], &mut sc.tables_a);
    sc.patches_a.clear();
    sc.sb_a.clear_keep();
    sc.v_a.clear();
    sa.init(data, &blocks[0], 0);
    build_block_tables(&blocks[1], &mut sc.tables_b);
    sc.patches_b.clear();
    sc.sb_b.clear_keep();
    sc.v_b.clear();
    sb.init(data, &blocks[1], 1);
    let mut next_idx = 2usize;
    let data_len = data.len();

    loop {
        if sa.active && sb.active {
            if sa.ck > CHUNK_STOP {
                let mut sink_a = if use_u16_out {
                    OutSink::U16(&mut sc.v_a)
                } else {
                    OutSink::U8(&mut sc.sb_a)
                };
                sc.patches_a.flush(&sc.chunk_a[..sa.ck], &mut sink_a);
                sa.ck = 0;
            }
            if sb.ck > CHUNK_STOP {
                let mut sink_b = if use_u16_out {
                    OutSink::U16(&mut sc.v_b)
                } else {
                    OutSink::U8(&mut sc.sb_b)
                };
                sc.patches_b.flush(&sc.chunk_b[..sb.ck], &mut sink_b);
                sb.ck = 0;
            }

            let ga = blocks[sa.blk_idx].runs[sa.run_idx].0 as usize;
            let gb = blocks[sb.blk_idx].runs[sb.run_idx].0 as usize;
            let both_single = !sc.tables_a[ga].multi && !sc.tables_b[gb].multi;
            let step_syms = if both_single {
                SINGLE_STEPS
            } else {
                BATCH_SYMS_K3
            };
            let shift_syms = if both_single { 3u32 } else { 4u32 }; // /8 (>=5) or /16 (>=12): ZERO divisions!

            if sa.rem_syms < step_syms || sa.r.pos + 32 > data_len {
                let mut sink_a = if use_u16_out {
                    OutSink::U16(&mut sc.v_a)
                } else {
                    OutSink::U8(&mut sc.sb_a)
                };
                if finish_tail_v7a(
                    data,
                    &blocks[sa.blk_idx],
                    &sc.tables_a,
                    &mut sc.chunk_a,
                    &mut sc.patches_a,
                    &mut sa,
                    &mut sink_a,
                )? {
                    end_bits[sa.blk_idx] = sa.r.bit_pos();
                    on_done(sa.blk_idx, &sc.sb_a, &sc.v_a);
                    sc.sb_a.clear_keep();
                    sc.v_a.clear();
                    if next_idx < n {
                        build_block_tables(&blocks[next_idx], &mut sc.tables_a);
                        sc.patches_a.clear();
                        sa.init(data, &blocks[next_idx], next_idx);
                        next_idx += 1;
                    } else {
                        sa.active = false;
                    }
                }
                continue;
            }
            if sb.rem_syms < step_syms || sb.r.pos + 32 > data_len {
                let mut sink_b = if use_u16_out {
                    OutSink::U16(&mut sc.v_b)
                } else {
                    OutSink::U8(&mut sc.sb_b)
                };
                if finish_tail_v7a(
                    data,
                    &blocks[sb.blk_idx],
                    &sc.tables_b,
                    &mut sc.chunk_b,
                    &mut sc.patches_b,
                    &mut sb,
                    &mut sink_b,
                )? {
                    end_bits[sb.blk_idx] = sb.r.bit_pos();
                    on_done(sb.blk_idx, &sc.sb_b, &sc.v_b);
                    sc.sb_b.clear_keep();
                    sc.v_b.clear();
                    if next_idx < n {
                        build_block_tables(&blocks[next_idx], &mut sc.tables_b);
                        sc.patches_b.clear();
                        sb.init(data, &blocks[next_idx], next_idx);
                        next_idx += 1;
                    } else {
                        sb.active = false;
                    }
                }
                continue;
            }

            // Shift-only safe batch count (zero hardware `div`!)
            // Keep `ck + iters * step_syms <= 1023` so `ka & 1023 == ka` throughout!
            let ka_lim = (1023usize.saturating_sub(sa.ck)) >> shift_syms;
            let kb_lim = (1023usize.saturating_sub(sb.ck)) >> shift_syms;
            let ra_lim = sa.rem_syms >> shift_syms;
            let rb_lim = sb.rem_syms >> shift_syms;
            let pa_lim = data_len.saturating_sub(sa.r.pos + 16) >> 3;
            let pb_lim = data_len.saturating_sub(sb.r.pos + 16) >> 3;
            let iters = ka_lim
                .min(kb_lim)
                .min(ra_lim)
                .min(rb_lim)
                .min(pa_lim)
                .min(pb_lim);
            if iters == 0 {
                // Flush if near chunk edge, or if rem_syms in [step_syms, 15] finish tail directly
                let mut flushed = false;
                if sa.ck > 990 {
                    let mut sink_a = if use_u16_out {
                        OutSink::U16(&mut sc.v_a)
                    } else {
                        OutSink::U8(&mut sc.sb_a)
                    };
                    sc.patches_a.flush(&sc.chunk_a[..sa.ck], &mut sink_a);
                    sa.ck = 0;
                    flushed = true;
                }
                if sb.ck > 990 {
                    let mut sink_b = if use_u16_out {
                        OutSink::U16(&mut sc.v_b)
                    } else {
                        OutSink::U8(&mut sc.sb_b)
                    };
                    sc.patches_b.flush(&sc.chunk_b[..sb.ck], &mut sink_b);
                    sb.ck = 0;
                    flushed = true;
                }
                if flushed {
                    continue;
                }
                // `rem_syms < 16` on A or B: finish that run's tail
                if ra_lim == 0 || pa_lim == 0 {
                    let mut sink_a = if use_u16_out {
                        OutSink::U16(&mut sc.v_a)
                    } else {
                        OutSink::U8(&mut sc.sb_a)
                    };
                    if finish_tail_v7a(
                        data,
                        &blocks[sa.blk_idx],
                        &sc.tables_a,
                        &mut sc.chunk_a,
                        &mut sc.patches_a,
                        &mut sa,
                        &mut sink_a,
                    )? {
                        end_bits[sa.blk_idx] = sa.r.bit_pos();
                        on_done(sa.blk_idx, &sc.sb_a, &sc.v_a);
                        sc.sb_a.clear_keep();
                        sc.v_a.clear();
                        if next_idx < n {
                            build_block_tables(&blocks[next_idx], &mut sc.tables_a);
                            sc.patches_a.clear();
                            sa.init(data, &blocks[next_idx], next_idx);
                            next_idx += 1;
                        } else {
                            sa.active = false;
                        }
                    }
                } else {
                    let mut sink_b = if use_u16_out {
                        OutSink::U16(&mut sc.v_b)
                    } else {
                        OutSink::U8(&mut sc.sb_b)
                    };
                    if finish_tail_v7a(
                        data,
                        &blocks[sb.blk_idx],
                        &sc.tables_b,
                        &mut sc.chunk_b,
                        &mut sc.patches_b,
                        &mut sb,
                        &mut sink_b,
                    )? {
                        end_bits[sb.blk_idx] = sb.r.bit_pos();
                        on_done(sb.blk_idx, &sc.sb_b, &sc.v_b);
                        sc.sb_b.clear_keep();
                        sc.v_b.clear();
                        if next_idx < n {
                            build_block_tables(&blocks[next_idx], &mut sc.tables_b);
                            sc.patches_b.clear();
                            sb.init(data, &blocks[next_idx], next_idx);
                            next_idx += 1;
                        } else {
                            sb.active = false;
                        }
                    }
                }
                continue;
            }

            sa.r.refill(data);
            sb.r.refill(data);
            let (wa, wb, slow) = if both_single {
                lockstep_u32_zbc_single(
                    data,
                    &sc.tables_a[ga].lut,
                    &sc.tables_b[gb].lut,
                    &mut sa.r,
                    &mut sb.r,
                    &mut sc.chunk_a,
                    &mut sc.chunk_b,
                    sa.ck,
                    sb.ck,
                    iters,
                )
            } else {
                lockstep_u32_zbc_multi(
                    data,
                    &sc.tables_a[ga].lut,
                    &sc.tables_b[gb].lut,
                    &mut sa.r,
                    &mut sb.r,
                    &mut sc.chunk_a,
                    &mut sc.chunk_b,
                    sa.ck,
                    sb.ck,
                    iters,
                )
            };
            sa.ck += wa;
            sb.ck += wb;
            sa.rem_syms -= wa;
            sb.rem_syms -= wb;

            if let Some((ea, eb)) = slow {
                let eoba = {
                    let mut sink_a = if use_u16_out {
                        OutSink::U16(&mut sc.v_a)
                    } else {
                        OutSink::U8(&mut sc.sb_a)
                    };
                    handle_slow_u32_inline(
                        data,
                        &sc.tables_a[ga],
                        blocks[sa.blk_idx].eob,
                        ea,
                        &mut sa.r,
                        &mut sa.ck,
                        &mut sa.rem_syms,
                        &mut sc.chunk_a,
                        &mut sc.patches_a,
                        &mut sink_a,
                    )?
                };
                let eobb = {
                    let mut sink_b = if use_u16_out {
                        OutSink::U16(&mut sc.v_b)
                    } else {
                        OutSink::U8(&mut sc.sb_b)
                    };
                    handle_slow_u32_inline(
                        data,
                        &sc.tables_b[gb],
                        blocks[sb.blk_idx].eob,
                        eb,
                        &mut sb.r,
                        &mut sb.ck,
                        &mut sb.rem_syms,
                        &mut sc.chunk_b,
                        &mut sc.patches_b,
                        &mut sink_b,
                    )?
                };
                if eoba {
                    end_bits[sa.blk_idx] = sa.r.bit_pos();
                    on_done(sa.blk_idx, &sc.sb_a, &sc.v_a);
                    sc.sb_a.clear_keep();
                    sc.v_a.clear();
                    if next_idx < n {
                        build_block_tables(&blocks[next_idx], &mut sc.tables_a);
                        sc.patches_a.clear();
                        sa.init(data, &blocks[next_idx], next_idx);
                        next_idx += 1;
                    } else {
                        sa.active = false;
                    }
                }
                if eobb {
                    end_bits[sb.blk_idx] = sb.r.bit_pos();
                    on_done(sb.blk_idx, &sc.sb_b, &sc.v_b);
                    sc.sb_b.clear_keep();
                    sc.v_b.clear();
                    if next_idx < n {
                        build_block_tables(&blocks[next_idx], &mut sc.tables_b);
                        sc.patches_b.clear();
                        sb.init(data, &blocks[next_idx], next_idx);
                        next_idx += 1;
                    } else {
                        sb.active = false;
                    }
                }
            }
        } else if sa.active {
            let blk = &blocks[sa.blk_idx];
            let mut sink_a = if use_u16_out {
                OutSink::U16(&mut sc.v_a)
            } else {
                OutSink::U8(&mut sc.sb_a)
            };
            if sa.ck > CHUNK_STOP {
                sc.patches_a.flush(&sc.chunk_a[..sa.ck], &mut sink_a);
                sa.ck = 0;
            }
            loop {
                let g = blk.runs[sa.run_idx].0 as usize;
                let hit = sc.tables_a[g].decode_run(
                    &mut sa.r,
                    data,
                    &mut sc.chunk_a,
                    &mut sc.patches_a,
                    &mut sa.ck,
                    &mut sink_a,
                    sa.rem_syms,
                )?;
                if hit {
                    end_bits[sa.blk_idx] = sa.r.bit_pos();
                    sa.active = false;
                    break;
                }
                sa.run_idx += 1;
                if sa.run_idx >= blk.runs.len() {
                    return Err(ErrorKind::SelectorOverrun);
                }
                sa.rem_syms = blk.runs[sa.run_idx].1 as usize * GROUP;
            }
            on_done(sa.blk_idx, &sc.sb_a, &sc.v_a);
            sc.sb_a.clear_keep();
            sc.v_a.clear();
        } else if sb.active {
            let blk = &blocks[sb.blk_idx];
            let mut sink_b = if use_u16_out {
                OutSink::U16(&mut sc.v_b)
            } else {
                OutSink::U8(&mut sc.sb_b)
            };
            if sb.ck > CHUNK_STOP {
                sc.patches_b.flush(&sc.chunk_b[..sb.ck], &mut sink_b);
                sb.ck = 0;
            }
            loop {
                let g = blk.runs[sb.run_idx].0 as usize;
                let hit = sc.tables_b[g].decode_run(
                    &mut sb.r,
                    data,
                    &mut sc.chunk_b,
                    &mut sc.patches_b,
                    &mut sb.ck,
                    &mut sink_b,
                    sb.rem_syms,
                )?;
                if hit {
                    end_bits[sb.blk_idx] = sb.r.bit_pos();
                    sb.active = false;
                    break;
                }
                sb.run_idx += 1;
                if sb.run_idx >= blk.runs.len() {
                    return Err(ErrorKind::SelectorOverrun);
                }
                sb.rem_syms = blk.runs[sb.run_idx].1 as usize * GROUP;
            }
            on_done(sb.blk_idx, &sc.sb_b, &sc.v_b);
            sc.sb_b.clear_keep();
            sc.v_b.clear();
        } else {
            break;
        }
    }
    Ok(end_bits)
}

// ============================================================================
// V7b: Zero-bounds-check, zero-div, 2-lane `HuffU16Unpack<10, 1024>` (`27 KiB`)
// ============================================================================

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn lockstep_u16_zbc_multi(
    data: &[u8],
    lut_a: &[u16; 1024],
    lut_b: &[u16; 1024],
    unpack_a: &[u32; 1024],
    unpack_b: &[u32; 1024],
    ra_out: &mut Reg,
    rb_out: &mut Reg,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    ka0: usize,
    kb0: usize,
    mut iters: usize,
) -> (usize, usize, Option<(u16, u16)>) {
    let mut ra = *ra_out;
    let mut rb = *rb_out;
    let mut ka = ka0;
    let mut kb = kb0;

    macro_rules! step {
        ($refill:expr) => {{
            let ea = lut_a[ra.peek_live(10) as usize];
            let eb = lut_b[rb.peek_live(10) as usize];
            if $refill {
                ra.refill(data);
                rb.refill(data);
            }
            let eau = ea as u32;
            let ebu = eb as u32;
            let ca = (eau >> CNT_SH16) as usize;
            let cb = (ebu >> CNT_SH16) as usize;
            if ca != 0 && cb != 0 {
                ra.skip_short_shl_low4(eau);
                rb.skip_short_shl_low4(ebu);
                let wa = unpack_a[(eau >> 6) as usize];
                let wb = unpack_b[(ebu >> 6) as usize];
                let ia = ka & CHUNK_MASK;
                let ib = kb & CHUNK_MASK;
                chunk_a[ia..ia + 4].copy_from_slice(&wa.to_le_bytes());
                chunk_b[ib..ib + 4].copy_from_slice(&wb.to_le_bytes());
                ka += ca;
                kb += cb;
            } else {
                cold();
                *ra_out = ra;
                *rb_out = rb;
                return (ka - ka0, kb - kb0, Some((ea, eb)));
            }
        }};
    }

    while iters > 0 {
        step!(false);
        step!(false);
        step!(false);
        step!(true);
        iters -= 1;
    }
    *ra_out = ra;
    *rb_out = rb;
    (ka - ka0, kb - kb0, None)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn lockstep_u16_zbc_single(
    data: &[u8],
    lut_a: &[u16; 1024],
    lut_b: &[u16; 1024],
    ra_out: &mut Reg,
    rb_out: &mut Reg,
    chunk_a: &mut [u8; CHUNK_LEN],
    chunk_b: &mut [u8; CHUNK_LEN],
    ka0: usize,
    kb0: usize,
    mut iters: usize,
) -> (usize, usize, Option<(u16, u16)>) {
    let mut ra = *ra_out;
    let mut rb = *rb_out;
    let mut ka = ka0;
    let mut kb = kb0;

    macro_rules! step1 {
        () => {{
            let ea = lut_a[ra.peek_live(10) as usize];
            let eb = lut_b[rb.peek_live(10) as usize];
            let eau = ea as u32;
            let ebu = eb as u32;
            let ca = (eau >> CNT_SH16) as usize;
            let cb = (ebu >> CNT_SH16) as usize;
            if ca != 0 && cb != 0 {
                ra.skip_short_shl_low4(eau);
                rb.skip_short_shl_low4(ebu);
                chunk_a[ka & CHUNK_MASK] = (eau >> 6) as u8;
                chunk_b[kb & CHUNK_MASK] = (ebu >> 6) as u8;
                ka += 1;
                kb += 1;
            } else {
                cold();
                *ra_out = ra;
                *rb_out = rb;
                return (ka - ka0, kb - kb0, Some((ea, eb)));
            }
        }};
    }

    while iters > 0 {
        step1!();
        step1!();
        step1!();
        step1!();
        step1!();
        ra.refill(data);
        rb.refill(data);
        iters -= 1;
    }
    *ra_out = ra;
    *rb_out = rb;
    (ka - ka0, kb - kb0, None)
}

pub struct ScratchV7b {
    tables_a: Box<[HuffU16Unpack<10, 1024>; MAX_GROUPS]>,
    tables_b: Box<[HuffU16Unpack<10, 1024>; MAX_GROUPS]>,
    chunk_a: Box<[u8; CHUNK_LEN]>,
    chunk_b: Box<[u8; CHUNK_LEN]>,
    patches_a: Box<Patches>,
    patches_b: Box<Patches>,
    sb_a: SymBuf,
    sb_b: SymBuf,
    v_a: Vec<u16>,
    v_b: Vec<u16>,
}

impl Default for ScratchV7b {
    fn default() -> Self {
        let mut sb_a = SymBuf::default();
        let mut sb_b = SymBuf::default();
        sb_a.reserve_block(900_100);
        sb_b.reserve_block(900_100);
        Self {
            tables_a: Box::new(std::array::from_fn(|_| HuffU16Unpack::default())),
            tables_b: Box::new(std::array::from_fn(|_| HuffU16Unpack::default())),
            chunk_a: Box::new([0u8; CHUNK_LEN]),
            chunk_b: Box::new([0u8; CHUNK_LEN]),
            patches_a: Box::new(Patches::default()),
            patches_b: Box::new(Patches::default()),
            sb_a,
            sb_b,
            v_a: Vec::with_capacity(900_100),
            v_b: Vec::with_capacity(900_100),
        }
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn handle_slow_u16_inline(
    data: &[u8],
    t: &HuffU16Unpack<10, 1024>,
    unpack: &[u32; 1024],
    eob: u16,
    e: u16,
    r: &mut Reg,
    ck: &mut usize,
    rem: &mut usize,
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    out: &mut OutSink<'_>,
) -> Result<bool, ErrorKind> {
    let eu = e as u32;
    let c = (eu >> CNT_SH16) as usize;
    if c != 0 {
        r.skip_short_shl_low4(eu);
        let idx = *ck & CHUNK_MASK;
        let w = unpack[(eu >> 6) as usize];
        chunk[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
        *ck += c;
        *rem -= c;
        Ok(false)
    } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
        r.skip_short((e & 63) as u32);
        patches.push(*ck);
        chunk[*ck & CHUNK_MASK] = 0;
        *ck += 1;
        *rem -= 1;
        Ok(false)
    } else {
        let (s, after) = t.decode_entry_slow(e, *r, data);
        *r = after;
        let s = s?;
        if s == eob {
            patches.flush(&chunk[..*ck], out);
            out.push_eob(s);
            *ck = 0;
            *rem = 0;
            return Ok(true);
        }
        if s > 255 {
            patches.push(*ck);
        }
        chunk[*ck & CHUNK_MASK] = s as u8;
        *ck += 1;
        *rem -= 1;
        Ok(false)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn finish_tail_v7b(
    data: &[u8],
    blk: &ParsedBlock,
    tables: &[HuffU16Unpack<10, 1024>; MAX_GROUPS],
    unpack: &[u32; 1024],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    st: &mut LaneState,
    out: &mut OutSink<'_>,
) -> Result<bool, ErrorKind> {
    let t = &tables[blk.runs[st.run_idx].0 as usize];
    let eob = blk.eob;
    let mut r = st.r;
    let mut ck = st.ck;
    let mut rem = st.rem_syms;
    while rem >= 3 {
        if r.live < 10 {
            r.refill(data);
        }
        let e = t.lut[r.peek_live(10) as usize];
        let eu = e as u32;
        let c = (eu >> CNT_SH16) as usize;
        if c != 0 {
            r.skip_short_shl_low4(eu);
            let idx = ck & CHUNK_MASK;
            let w = unpack[(eu >> 6) as usize];
            chunk[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
            ck += c;
            rem -= c;
        } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
            r.skip_short((e & 63) as u32);
            patches.push(ck);
            chunk[ck & CHUNK_MASK] = 0;
            ck += 1;
            rem -= 1;
        } else {
            let (s, after) = t.decode_entry_slow(e, r, data);
            r = after;
            let s = s?;
            if s == eob {
                patches.flush(&chunk[..ck], out);
                out.push_eob(s);
                st.ck = 0;
                st.r = r;
                st.rem_syms = 0;
                return Ok(true);
            }
            if s > 255 {
                patches.push(ck);
            }
            chunk[ck & CHUNK_MASK] = s as u8;
            ck += 1;
            rem -= 1;
        }
    }
    while rem > 0 {
        let e = t.lut[r.peek(data, 10) as usize];
        let eu = e as u32;
        if (eu >> CNT_SH16) != 0 {
            let s = (unpack[(eu >> 6) as usize] & 0xff) as u8;
            r.skip_short(t.sym_len[s as usize] as u32);
            chunk[ck & CHUNK_MASK] = s;
        } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
            r.skip_short((e & 63) as u32);
            patches.push(ck);
            chunk[ck & CHUNK_MASK] = 0;
        } else {
            let (s, after) = t.decode_entry_slow(e, r, data);
            r = after;
            let s = s?;
            if s == eob {
                patches.flush(&chunk[..ck], out);
                out.push_eob(s);
                st.ck = 0;
                st.r = r;
                st.rem_syms = 0;
                return Ok(true);
            }
            if s > 255 {
                patches.push(ck);
            }
            chunk[ck & CHUNK_MASK] = s as u8;
        }
        ck += 1;
        rem -= 1;
    }
    if ck > CHUNK_STOP {
        patches.flush(&chunk[..ck], out);
        ck = 0;
    }
    st.ck = ck;
    st.r = r;
    st.run_idx += 1;
    if st.run_idx >= blk.runs.len() {
        return Err(ErrorKind::SelectorOverrun);
    }
    st.rem_syms = blk.runs[st.run_idx].1 as usize * GROUP;
    Ok(false)
}

pub fn decode_corpus_v7b<F>(
    data: &[u8],
    blocks: &[ParsedBlock],
    sc: &mut ScratchV7b,
    use_u16_out: bool,
    mut on_done: F,
) -> Result<Vec<u64>, ErrorKind>
where
    F: FnMut(usize, &SymBuf, &Vec<u16>),
{
    let n = blocks.len();
    let mut end_bits = vec![0u64; n];
    if n == 0 {
        return Ok(end_bits);
    }
    if n == 1 {
        build_block_tables_u16_unpack(&blocks[0], &mut sc.tables_a);
        sc.sb_a.clear_keep();
        sc.v_a.clear();
        sc.patches_a.clear();
        let mut r = Reg::at(data, blocks[0].payload_bit);
        let mut ck = 0usize;
        let mut sink = if use_u16_out {
            OutSink::U16(&mut sc.v_a)
        } else {
            OutSink::U8(&mut sc.sb_a)
        };
        for &(g, cnt) in &blocks[0].runs {
            if sc.tables_a[g as usize].decode_run(
                &mut r,
                data,
                &mut sc.chunk_a,
                &mut sc.patches_a,
                &mut ck,
                &mut sink,
                cnt as usize * GROUP,
            )? {
                end_bits[0] = r.bit_pos();
                on_done(0, &sc.sb_a, &sc.v_a);
                return Ok(end_bits);
            }
        }
        return Err(ErrorKind::SelectorOverrun);
    }

    let mut sa = LaneState::empty();
    let mut sb = LaneState::empty();
    build_block_tables_u16_unpack(&blocks[0], &mut sc.tables_a);
    sc.patches_a.clear();
    sc.sb_a.clear_keep();
    sc.v_a.clear();
    sa.init(data, &blocks[0], 0);
    build_block_tables_u16_unpack(&blocks[1], &mut sc.tables_b);
    sc.patches_b.clear();
    sc.sb_b.clear_keep();
    sc.v_b.clear();
    sb.init(data, &blocks[1], 1);
    let mut next_idx = 2usize;
    let data_len = data.len();

    loop {
        if sa.active && sb.active {
            if sa.ck > CHUNK_STOP {
                let mut sink_a = if use_u16_out {
                    OutSink::U16(&mut sc.v_a)
                } else {
                    OutSink::U8(&mut sc.sb_a)
                };
                sc.patches_a.flush(&sc.chunk_a[..sa.ck], &mut sink_a);
                sa.ck = 0;
            }
            if sb.ck > CHUNK_STOP {
                let mut sink_b = if use_u16_out {
                    OutSink::U16(&mut sc.v_b)
                } else {
                    OutSink::U8(&mut sc.sb_b)
                };
                sc.patches_b.flush(&sc.chunk_b[..sb.ck], &mut sink_b);
                sb.ck = 0;
            }

            let ga = blocks[sa.blk_idx].runs[sa.run_idx].0 as usize;
            let gb = blocks[sb.blk_idx].runs[sb.run_idx].0 as usize;
            let both_single = !sc.tables_a[ga].multi && !sc.tables_b[gb].multi;
            let step_syms = if both_single {
                SINGLE_STEPS
            } else {
                BATCH_SYMS_K3
            };
            let shift_syms = if both_single { 3u32 } else { 4u32 };

            if sa.rem_syms < step_syms || sa.r.pos + 32 > data_len {
                let mut sink_a = if use_u16_out {
                    OutSink::U16(&mut sc.v_a)
                } else {
                    OutSink::U8(&mut sc.sb_a)
                };
                if finish_tail_v7b(
                    data,
                    &blocks[sa.blk_idx],
                    &sc.tables_a,
                    &UNPACK_U16,
                    &mut sc.chunk_a,
                    &mut sc.patches_a,
                    &mut sa,
                    &mut sink_a,
                )? {
                    end_bits[sa.blk_idx] = sa.r.bit_pos();
                    on_done(sa.blk_idx, &sc.sb_a, &sc.v_a);
                    sc.sb_a.clear_keep();
                    sc.v_a.clear();
                    if next_idx < n {
                        build_block_tables_u16_unpack(&blocks[next_idx], &mut sc.tables_a);
                        sc.patches_a.clear();
                        sa.init(data, &blocks[next_idx], next_idx);
                        next_idx += 1;
                    } else {
                        sa.active = false;
                    }
                }
                continue;
            }
            if sb.rem_syms < step_syms || sb.r.pos + 32 > data_len {
                let mut sink_b = if use_u16_out {
                    OutSink::U16(&mut sc.v_b)
                } else {
                    OutSink::U8(&mut sc.sb_b)
                };
                if finish_tail_v7b(
                    data,
                    &blocks[sb.blk_idx],
                    &sc.tables_b,
                    &UNPACK_U16,
                    &mut sc.chunk_b,
                    &mut sc.patches_b,
                    &mut sb,
                    &mut sink_b,
                )? {
                    end_bits[sb.blk_idx] = sb.r.bit_pos();
                    on_done(sb.blk_idx, &sc.sb_b, &sc.v_b);
                    sc.sb_b.clear_keep();
                    sc.v_b.clear();
                    if next_idx < n {
                        build_block_tables_u16_unpack(&blocks[next_idx], &mut sc.tables_b);
                        sc.patches_b.clear();
                        sb.init(data, &blocks[next_idx], next_idx);
                        next_idx += 1;
                    } else {
                        sb.active = false;
                    }
                }
                continue;
            }

            let ka_lim = (1023usize.saturating_sub(sa.ck)) >> shift_syms;
            let kb_lim = (1023usize.saturating_sub(sb.ck)) >> shift_syms;
            let ra_lim = sa.rem_syms >> shift_syms;
            let rb_lim = sb.rem_syms >> shift_syms;
            let pa_lim = data_len.saturating_sub(sa.r.pos + 16) >> 3;
            let pb_lim = data_len.saturating_sub(sb.r.pos + 16) >> 3;
            let iters = ka_lim
                .min(kb_lim)
                .min(ra_lim)
                .min(rb_lim)
                .min(pa_lim)
                .min(pb_lim);
            if iters == 0 {
                let mut flushed = false;
                if sa.ck > 990 {
                    let mut sink_a = if use_u16_out {
                        OutSink::U16(&mut sc.v_a)
                    } else {
                        OutSink::U8(&mut sc.sb_a)
                    };
                    sc.patches_a.flush(&sc.chunk_a[..sa.ck], &mut sink_a);
                    sa.ck = 0;
                    flushed = true;
                }
                if sb.ck > 990 {
                    let mut sink_b = if use_u16_out {
                        OutSink::U16(&mut sc.v_b)
                    } else {
                        OutSink::U8(&mut sc.sb_b)
                    };
                    sc.patches_b.flush(&sc.chunk_b[..sb.ck], &mut sink_b);
                    sb.ck = 0;
                    flushed = true;
                }
                if flushed {
                    continue;
                }
                if ra_lim == 0 || pa_lim == 0 {
                    let mut sink_a = if use_u16_out {
                        OutSink::U16(&mut sc.v_a)
                    } else {
                        OutSink::U8(&mut sc.sb_a)
                    };
                    if finish_tail_v7b(
                        data,
                        &blocks[sa.blk_idx],
                        &sc.tables_a,
                        &UNPACK_U16,
                        &mut sc.chunk_a,
                        &mut sc.patches_a,
                        &mut sa,
                        &mut sink_a,
                    )? {
                        end_bits[sa.blk_idx] = sa.r.bit_pos();
                        on_done(sa.blk_idx, &sc.sb_a, &sc.v_a);
                        sc.sb_a.clear_keep();
                        sc.v_a.clear();
                        if next_idx < n {
                            build_block_tables_u16_unpack(&blocks[next_idx], &mut sc.tables_a);
                            sc.patches_a.clear();
                            sa.init(data, &blocks[next_idx], next_idx);
                            next_idx += 1;
                        } else {
                            sa.active = false;
                        }
                    }
                } else {
                    let mut sink_b = if use_u16_out {
                        OutSink::U16(&mut sc.v_b)
                    } else {
                        OutSink::U8(&mut sc.sb_b)
                    };
                    if finish_tail_v7b(
                        data,
                        &blocks[sb.blk_idx],
                        &sc.tables_b,
                        &UNPACK_U16,
                        &mut sc.chunk_b,
                        &mut sc.patches_b,
                        &mut sb,
                        &mut sink_b,
                    )? {
                        end_bits[sb.blk_idx] = sb.r.bit_pos();
                        on_done(sb.blk_idx, &sc.sb_b, &sc.v_b);
                        sc.sb_b.clear_keep();
                        sc.v_b.clear();
                        if next_idx < n {
                            build_block_tables_u16_unpack(&blocks[next_idx], &mut sc.tables_b);
                            sc.patches_b.clear();
                            sb.init(data, &blocks[next_idx], next_idx);
                            next_idx += 1;
                        } else {
                            sb.active = false;
                        }
                    }
                }
                continue;
            }

            sa.r.refill(data);
            sb.r.refill(data);
            let (wa, wb, slow) = if both_single {
                lockstep_u16_zbc_single(
                    data,
                    &sc.tables_a[ga].lut,
                    &sc.tables_b[gb].lut,
                    &mut sa.r,
                    &mut sb.r,
                    &mut sc.chunk_a,
                    &mut sc.chunk_b,
                    sa.ck,
                    sb.ck,
                    iters,
                )
            } else {
                lockstep_u16_zbc_multi(
                    data,
                    &sc.tables_a[ga].lut,
                    &sc.tables_b[gb].lut,
                    &UNPACK_U16,
                    &UNPACK_U16,
                    &mut sa.r,
                    &mut sb.r,
                    &mut sc.chunk_a,
                    &mut sc.chunk_b,
                    sa.ck,
                    sb.ck,
                    iters,
                )
            };
            sa.ck += wa;
            sb.ck += wb;
            sa.rem_syms -= wa;
            sb.rem_syms -= wb;

            if let Some((ea, eb)) = slow {
                let eoba = {
                    let mut sink_a = if use_u16_out {
                        OutSink::U16(&mut sc.v_a)
                    } else {
                        OutSink::U8(&mut sc.sb_a)
                    };
                    handle_slow_u16_inline(
                        data,
                        &sc.tables_a[ga],
                        &UNPACK_U16,
                        blocks[sa.blk_idx].eob,
                        ea,
                        &mut sa.r,
                        &mut sa.ck,
                        &mut sa.rem_syms,
                        &mut sc.chunk_a,
                        &mut sc.patches_a,
                        &mut sink_a,
                    )?
                };
                let eobb = {
                    let mut sink_b = if use_u16_out {
                        OutSink::U16(&mut sc.v_b)
                    } else {
                        OutSink::U8(&mut sc.sb_b)
                    };
                    handle_slow_u16_inline(
                        data,
                        &sc.tables_b[gb],
                        &UNPACK_U16,
                        blocks[sb.blk_idx].eob,
                        eb,
                        &mut sb.r,
                        &mut sb.ck,
                        &mut sb.rem_syms,
                        &mut sc.chunk_b,
                        &mut sc.patches_b,
                        &mut sink_b,
                    )?
                };
                if eoba {
                    end_bits[sa.blk_idx] = sa.r.bit_pos();
                    on_done(sa.blk_idx, &sc.sb_a, &sc.v_a);
                    sc.sb_a.clear_keep();
                    sc.v_a.clear();
                    if next_idx < n {
                        build_block_tables_u16_unpack(&blocks[next_idx], &mut sc.tables_a);
                        sc.patches_a.clear();
                        sa.init(data, &blocks[next_idx], next_idx);
                        next_idx += 1;
                    } else {
                        sa.active = false;
                    }
                }
                if eobb {
                    end_bits[sb.blk_idx] = sb.r.bit_pos();
                    on_done(sb.blk_idx, &sc.sb_b, &sc.v_b);
                    sc.sb_b.clear_keep();
                    sc.v_b.clear();
                    if next_idx < n {
                        build_block_tables_u16_unpack(&blocks[next_idx], &mut sc.tables_b);
                        sc.patches_b.clear();
                        sb.init(data, &blocks[next_idx], next_idx);
                        next_idx += 1;
                    } else {
                        sb.active = false;
                    }
                }
            }
        } else if sa.active {
            let blk = &blocks[sa.blk_idx];
            let mut sink_a = if use_u16_out {
                OutSink::U16(&mut sc.v_a)
            } else {
                OutSink::U8(&mut sc.sb_a)
            };
            if sa.ck > CHUNK_STOP {
                sc.patches_a.flush(&sc.chunk_a[..sa.ck], &mut sink_a);
                sa.ck = 0;
            }
            loop {
                let g = blk.runs[sa.run_idx].0 as usize;
                let hit = sc.tables_a[g].decode_run(
                    &mut sa.r,
                    data,
                    &mut sc.chunk_a,
                    &mut sc.patches_a,
                    &mut sa.ck,
                    &mut sink_a,
                    sa.rem_syms,
                )?;
                if hit {
                    end_bits[sa.blk_idx] = sa.r.bit_pos();
                    sa.active = false;
                    break;
                }
                sa.run_idx += 1;
                if sa.run_idx >= blk.runs.len() {
                    return Err(ErrorKind::SelectorOverrun);
                }
                sa.rem_syms = blk.runs[sa.run_idx].1 as usize * GROUP;
            }
            on_done(sa.blk_idx, &sc.sb_a, &sc.v_a);
            sc.sb_a.clear_keep();
            sc.v_a.clear();
        } else if sb.active {
            let blk = &blocks[sb.blk_idx];
            let mut sink_b = if use_u16_out {
                OutSink::U16(&mut sc.v_b)
            } else {
                OutSink::U8(&mut sc.sb_b)
            };
            if sb.ck > CHUNK_STOP {
                sc.patches_b.flush(&sc.chunk_b[..sb.ck], &mut sink_b);
                sb.ck = 0;
            }
            loop {
                let g = blk.runs[sb.run_idx].0 as usize;
                let hit = sc.tables_b[g].decode_run(
                    &mut sb.r,
                    data,
                    &mut sc.chunk_b,
                    &mut sc.patches_b,
                    &mut sb.ck,
                    &mut sink_b,
                    sb.rem_syms,
                )?;
                if hit {
                    end_bits[sb.blk_idx] = sb.r.bit_pos();
                    sb.active = false;
                    break;
                }
                sb.run_idx += 1;
                if sb.run_idx >= blk.runs.len() {
                    return Err(ErrorKind::SelectorOverrun);
                }
                sb.rem_syms = blk.runs[sb.run_idx].1 as usize * GROUP;
            }
            on_done(sb.blk_idx, &sc.sb_b, &sc.v_b);
            sc.sb_b.clear_keep();
            sc.v_b.clear();
        } else {
            break;
        }
    }
    Ok(end_bits)
}

// ============================================================================
// V7c: Dynamic per-block short-code palette `u16` (`15 KiB/lane`, `30 KiB` 2L)
// ============================================================================

/// Dynamic per-block `u16` table: uses the 16 shortest-code symbols of the block
/// (scored by weight `1 << (10 - len)` across used tables) for `16x16` K=2 and
/// top 6 for `6x6x6` K=3, stored in a per-block `block_unpack: [u32; 1024]`.
pub struct DynBlock {
    pub tables: Box<[HuffU16Dyn; MAX_GROUPS]>,
    pub unpack: Box<[u32; 1024]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl Default for DynBlock {
    fn default() -> Self {
        let mut unpack = Box::new([0u32; 1024]);
        for s0 in 0..256usize {
            unpack[256 + s0] = s0 as u32;
        }
        Self {
            tables: Box::new(std::array::from_fn(|_| HuffU16Dyn::default())),
            unpack,
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::new(Patches::default()),
        }
    }
}

pub struct HuffU16Dyn {
    pub lut: [u16; 1024],
    sub_lut: [u16; SUB_CAP],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub perm: [u16; MAX_ALPHA],
    pub sym_len: [u8; 256],
    pub min_len: u32,
    pub multi: bool,
    alpha: i32,
    eob: u16,
}

impl Default for HuffU16Dyn {
    fn default() -> Self {
        Self {
            lut: [0; 1024],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 256],
            min_len: 1,
            multi: false,
            alpha: 0,
            eob: 0,
        }
    }
}

/// Build per-block top-16 short-code palette + `block_unpack[512..984]` and all used `HuffU16Dyn` tables.
pub fn build_dyn_block(blk: &ParsedBlock, db: &mut DynBlock) {
    let build_pairs = blk.n_sel >= PAIR_GATE_SEL;
    let build_triples = blk.n_sel >= TRIPLE_GATE_SEL;

    // Score each symbol < 256 (excluding eob) by sum of `1 << (10 - l)` across used tables
    let mut scores = [0u32; 256];
    let n_sym = blk.alpha.min(256);
    if build_pairs {
        for g in 0..blk.n_groups {
            if (blk.used_groups >> g) & 1 != 0 {
                let lens = &blk.lens[g];
                for s in 0..n_sym {
                    if s as u16 == blk.eob {
                        continue;
                    }
                    let l = lens[s];
                    if l <= 9 {
                        scores[s] += 1u32 << (10 - l);
                    }
                }
            }
        }
    }
    // Select top 16 symbols (simple O(16 * n_sym) selection, ~1 us)
    let mut pal = [0u8; 16];
    let mut rank_of = [255u8; 256];
    if build_pairs {
        for (r, slot) in pal.iter_mut().enumerate() {
            let mut best_s = 0usize;
            let mut best_w = 0u32;
            for s in 0..n_sym {
                if rank_of[s] == 255 && scores[s] > best_w {
                    best_w = scores[s];
                    best_s = s;
                }
            }
            if best_w == 0 {
                break;
            }
            *slot = best_s as u8;
            rank_of[best_s] = r as u8;
        }
        // Populate `db.unpack[512..768]` (16x16 K2) and `[768..984]` (6x6x6 K3)
        for (r1, &p1) in pal.iter().enumerate() {
            let b1 = (p1 as u32) << 8;
            for (r0, &p0) in pal.iter().enumerate() {
                db.unpack[512 + ((r1 << 4) | r0)] = b1 | (p0 as u32);
            }
        }
        if build_triples {
            for (r2, &p2) in pal.iter().enumerate().take(6) {
                let b2 = (p2 as u32) << 16;
                for (r1, &p1) in pal.iter().enumerate().take(6) {
                    let b12 = b2 | ((p1 as u32) << 8);
                    for (r0, &p0) in pal.iter().enumerate().take(6) {
                        db.unpack[768 + r2 * 36 + r1 * 6 + r0] = b12 | (p0 as u32);
                    }
                }
            }
        }
    }

    for g in 0..blk.n_groups {
        if (blk.used_groups >> g) & 1 != 0 {
            db.tables[g].build_into(&blk.lens[g], build_pairs, build_triples, &rank_of, &pal);
        }
    }
}

impl HuffU16Dyn {
    fn build_into(
        &mut self,
        lens: &[u8],
        build_pairs: bool,
        build_triples: bool,
        rank_of: &[u8; 256],
        pal: &[u8; 16],
    ) {
        const B: u32 = 10;
        const LEN: usize = 1024;
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let n = alpha.min(256);
        self.sym_len[..n].copy_from_slice(&lens[..n]);
        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            if lu < min_l {
                min_l = lu;
            }
            if lu > max_l {
                max_l = lu;
            }
        }
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0u16; MAX_CODE_LEN];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as u16;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            let idx = pos[lu] as usize;
            self.perm[idx] = j as u16;
            pos[lu] = (idx + 1) as u16;
        }
        let mut limit = [0i32; MAX_CODE_LEN];
        let mut vec = 0i32;
        for i in min_l..=max_l {
            vec += counts[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in min_l + 1..=max_l {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        self.limit = limit;
        self.base = base;
        self.min_len = min_l as u32;
        self.alpha = alpha as i32;
        self.eob = eob;
        self.multi = build_pairs && 2 * min_l <= B as usize;

        let max_pair_l1 = if build_pairs {
            B.saturating_sub(min_l as u32)
        } else {
            0
        };
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut end_at_len = [0usize; 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in (min_l as u32)..=B {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (B - zn)) as usize;
            }
            end_at_len[zn as usize] = filled_to;
            a = 2 * a.max(hi + 1);
        }
        let k1 = |s: Option<u16>, zn: u32| -> u16 {
            match s {
                Some(s) if s == eob => EOB_FAST16 | (zn as u16),
                Some(256) => SYM256_16 | (zn as u16),
                Some(s) => (1u16 << CNT_SH16) | ((s & 0xff) << 6) | (zn as u16),
                None => BAD16,
            }
        };
        for zn in (min_l as u32)..=B {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (B - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = B - zn;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..self.alpha)
                    .contains(&idx)
                    .then(|| self.perm[idx as usize]);
                let e = k1(s, zn);
                if !pairable || (e >> CNT_SH16) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = ((e >> 6) & 0xff) as usize;
                let r1 = rank_of[s1] as u16;
                if r1 >= 16 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let pair_base = (2u16 << CNT_SH16) | (r1 << 6);
                let mut sub_pos = 0usize;
                for l2 in (min_l as u32)..=max_l2 {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 {
                        continue;
                    }
                    let sh2 = (max_l2 - l2) as usize;
                    let base2 = self.base[l2 as usize];
                    for p2 in lo2..=hi2 {
                        let idx2 = (p2 as i32) - base2;
                        let e2 = k1(
                            (0..self.alpha)
                                .contains(&idx2)
                                .then(|| self.perm[idx2 as usize]),
                            l2,
                        );
                        let ep = if (e2 >> CNT_SH16) != 0 {
                            let r2 = rank_of[((e2 >> 6) & 0xff) as usize] as u16;
                            if r2 < 16 {
                                pair_base | (r2 << 10) | ((zn + l2) as u16)
                            } else {
                                e
                            }
                        } else {
                            e
                        };
                        let start = off_p + ((p2 as usize) << sh2);
                        self.lut[start..start + (1usize << sh2)].fill(ep);
                        sub_pos = ((p2 as usize) + 1) << sh2;
                    }
                }
                self.lut[off_p + sub_pos..off_p + span].fill(e);
            }
        }
        if filled_to < LEN {
            if max_l <= B as usize {
                self.lut[filled_to..].fill(BAD16);
            } else {
                self.lut[filled_to..].fill(0);
                let mut ranges = [(0u32, 0i64, -1i64); 10];
                let mut sub_used = 0usize;
                let mut pending: Option<(usize, u32)> = None;
                let mut assign = |lut: &mut [u16; LEN], w: usize, d_w: u32| {
                    if w >= filled_to && d_w <= 8 && sub_used + (1usize << d_w) <= SUB_CAP {
                        lut[w] = SUB_PTR16 | (((d_w - 1) as u16) << 10) | (sub_used as u16);
                        sub_used += 1usize << d_w;
                    }
                };
                let start_zn = (B + 1).max(min_l as u32);
                let mut a_hi = a;
                for zn in start_zn..=(max_l as u32) {
                    let top = (1i64 << zn) - 1;
                    let hi = (self.limit[zn as usize] as i64).min(top);
                    ranges[(zn - 11) as usize] = (zn, a_hi, hi);
                    if hi >= a_hi {
                        let sh = zn - B;
                        let w_lo = (a_hi >> sh) as usize;
                        let w_hi = ((hi >> sh) as usize).min(LEN - 1);
                        for w in w_lo..=w_hi {
                            match pending {
                                Some((pw, _)) if pw == w => {}
                                Some((pw, pd)) => assign(&mut self.lut, pw, pd),
                                None => {}
                            }
                            pending = Some((w, sh));
                        }
                    }
                    a_hi = 2 * a_hi.max(hi + 1);
                }
                if let Some((pw, pd)) = pending {
                    assign(&mut self.lut, pw, pd);
                }
                if sub_used > 0 {
                    self.sub_lut[..sub_used].fill(SUB_BAD_U16);
                    for &(zn, lo_c, hi_c) in &ranges {
                        if zn == 0 || lo_c > hi_c {
                            continue;
                        }
                        let sh = zn - B;
                        for p in lo_c..=hi_c {
                            let e_root = self.lut[(p >> sh) as usize];
                            if (e_root & SUB_PTR16) == 0 || (e_root >> CNT_SH16) != 0 {
                                continue;
                            }
                            let d_w = (((e_root >> 10) & 7) as u32) + 1;
                            let sub_off = (e_root & 0x3ff) as usize;
                            let idx_sym = (p as i32) - self.base[zn as usize];
                            let se = if (0..self.alpha).contains(&idx_sym) {
                                (self.perm[idx_sym as usize] << 6) | (zn as u16)
                            } else {
                                SUB_BAD_U16
                            };
                            let pad = d_w - sh;
                            let local = ((p as usize) & ((1usize << sh) - 1)) << pad;
                            self.sub_lut[sub_off + local..sub_off + local + (1usize << pad)]
                                .fill(se);
                        }
                    }
                }
            }
        }
        // K=3 pass using palette ranks `< 6`
        if build_pairs && build_triples && (min_l as u32) * 3 <= B {
            let mask = LEN - 1;
            for zn in (min_l as u32)..=B - 2 * (min_l as u32) {
                let (lo_p, hi_p) = zn_ranges[zn as usize];
                if lo_p > hi_p {
                    continue;
                }
                let sh = (B - zn) as usize;
                let max_l2 = (B - zn - (min_l as u32)) as usize;
                let u_lim = end_at_len[max_l2] >> zn;
                if u_lim == 0 {
                    continue;
                }
                let base_zn = self.base[zn as usize];
                for p in lo_p..=hi_p {
                    let off_p = (p as usize) << sh;
                    let idx = (p as i32) - base_zn;
                    if !(0..self.alpha).contains(&idx) {
                        continue;
                    }
                    let s1 = self.perm[idx as usize];
                    if s1 == eob || s1 >= 256 {
                        continue;
                    }
                    let r1 = rank_of[s1 as usize] as u16;
                    if r1 >= 6 {
                        continue;
                    }
                    let mut u = 0usize;
                    while u < u_lim {
                        let e23 = self.lut[(u << zn) & mask];
                        let c23 = (e23 >> CNT_SH16) as usize;
                        if c23 < 2 {
                            u += 1;
                            continue;
                        }
                        let (r2, r3, l23) = if c23 == 2 {
                            (((e23 >> 6) & 0xf), ((e23 >> 10) & 0xf), (e23 & 15) as u32)
                        } else {
                            let code = (e23 >> 6) & 0xff;
                            let r2 = code % 6;
                            let r3 = (code / 6) % 6;
                            let l = (self.sym_len[pal[r2 as usize] as usize]
                                + self.sym_len[pal[r3 as usize] as usize])
                                as u32;
                            (r2, r3, l)
                        };
                        if r2 >= 6 || r3 >= 6 {
                            u += 1;
                            continue;
                        }
                        let tot = zn + l23;
                        if tot > B {
                            u += 1;
                            continue;
                        }
                        let end_u = (u + (1usize << (B - tot))).min(u_lim);
                        let code = r3 * 36 + r2 * 6 + r1;
                        let entry = (3u16 << CNT_SH16) | (code << 6) | (tot as u16);
                        self.lut[off_p + u..off_p + end_u].fill(entry);
                        u = end_u;
                    }
                }
            }
        }
    }

    #[inline(always)]
    fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    #[cold]
    #[inline(never)]
    pub fn decode_entry_slow(
        &self,
        e: u16,
        mut r: Reg,
        data: &[u8],
    ) -> (Result<u16, ErrorKind>, Reg) {
        if (e & SUB_PTR16) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = (e & 0x3ff) as usize;
            let d_w = (((e >> 10) & 7) as u32) + 1;
            let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & EOB_FAST16) != 0 {
            r.skip_short((e & 63) as u32);
            return (Ok(self.eob), r);
        } else if (e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
            r.skip_short((e & 63) as u32);
            return (Ok(256), r);
        } else if (e & BAD16) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        let mut zn = self.min_len;
        let mut zvec = r.peek(data, zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return (Err(ErrorKind::BadHuffmanCode), r);
            }
            zvec = r.peek(data, zn) as i32;
        }
        r.skip(zn);
        r.refill(data);
        (self.symbol(zn, zvec).ok_or(ErrorKind::BadHuffmanCode), r)
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub fn decode_run(
        &self,
        unpack: &[u32; 1024],
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        out: &mut OutSink<'_>,
        target: usize,
    ) -> Result<bool, ErrorKind> {
        let mut r = *r_out;
        let mut ck = *ck_out;
        let eob = self.eob;
        let mut rem_syms = target;

        macro_rules! slow {
            ($e:expr, $at:expr, $place:expr) => {{
                if ($e & (SUB_PTR16 | SYM256_16)) == SYM256_16 {
                    r.skip_short(($e & 63) as u32);
                    patches.push($at);
                    $place = 0;
                } else {
                    let (s, after) = self.decode_entry_slow($e, r, data);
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
                        patches.flush(&chunk[..at], out);
                        out.push_eob(s);
                        *ck_out = 0;
                        *r_out = r;
                        return Ok(true);
                    }
                    if s > 255 {
                        patches.push(at);
                    }
                    $place = s as u8;
                }
            }};
        }

        macro_rules! step {
            ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
                let e = self.lut[r.peek_live(10) as usize];
                if $refill {
                    r.refill(data);
                }
                let eu = e as u32;
                let c = (eu >> CNT_SH16) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(eu);
                    let idx = $bk & 15;
                    if $wide {
                        let w = unpack[(eu >> 6) as usize];
                        $batch[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
                    } else {
                        $batch[idx] = (eu >> 6) as u8;
                    }
                    $bk += c;
                } else {
                    cold();
                    slow!(e, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                }
            }};
        }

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
                        patches.flush(&chunk[..ck], out);
                        ck = 0;
                    }
                }
            };
        }

        r.refill(data);
        if self.multi {
            batches!(BATCH_SYMS_K3, |batch, bk| {
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, false, true);
                step!(batch, bk, true, true);
            });
        } else {
            batches!(SINGLE_STEPS, |batch, bk| {
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                step!(batch, bk, false, false);
                r.refill(data);
            });
        }

        while rem_syms >= 3 {
            if r.live < 10 {
                r.refill(data);
            }
            let e = self.lut[r.peek_live(10) as usize];
            let eu = e as u32;
            let c = (eu >> CNT_SH16) as usize;
            if c != 0 {
                r.skip_short_shl_low4(eu);
                let idx = ck & CHUNK_MASK;
                let w = unpack[(eu >> 6) as usize];
                chunk[idx..idx + 4].copy_from_slice(&w.to_le_bytes());
                ck += c;
                rem_syms -= c;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
                ck += 1;
                rem_syms -= 1;
            }
        }
        while rem_syms > 0 {
            let e = self.lut[r.peek(data, 10) as usize];
            let eu = e as u32;
            if (eu >> CNT_SH16) != 0 {
                let s = (unpack[(eu >> 6) as usize] & 0xff) as u8;
                r.skip_short(self.sym_len[s as usize] as u32);
                chunk[ck & CHUNK_MASK] = s;
            } else {
                slow!(e, ck, chunk[ck & CHUNK_MASK]);
            }
            ck += 1;
            rem_syms -= 1;
        }
        if ck > CHUNK_STOP {
            patches.flush(&chunk[..ck], out);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = r;
        Ok(false)
    }
}

#[inline(never)]
pub fn decode_block_v7c(
    data: &[u8],
    blk: &ParsedBlock,
    db: &mut DynBlock,
    out: &mut OutSink<'_>,
) -> Result<u64, ErrorKind> {
    let data_len = data.len();
    let mut r = Reg::at(data, blk.payload_bit);
    let mut ck = 0usize;
    db.patches.clear();
    for &(g, n) in &blk.runs {
        let mut rem = n as usize;
        let t = &db.tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            match t.decode_run(
                &db.unpack,
                &mut r,
                data,
                &mut db.chunk,
                &mut db.patches,
                &mut ck,
                out,
                take * GROUP,
            ) {
                Ok(true) => return Ok(r.bit_pos()),
                Ok(false) => {}
                Err(err) => return Err(err),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return Err(ErrorKind::Truncated);
            }
            rem -= take;
        }
    }
    Err(ErrorKind::SelectorOverrun)
}
