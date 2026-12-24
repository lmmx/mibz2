//! B: cells of `NB` stream bytes between automaton states, `NL` lookups each.
use crate::a::bits::Reg;
use crate::a::huff::*;
use crate::a::ErrorKind;

/// a table the automaton does not take (single-symbol entries, or a short complete code)
#[target_feature(enable = "bmi2")]
#[inline(never)]
fn plain<S: SymSink>(
    t: &Huff, r_out: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches,
    ck_out: &mut usize, syms: &mut S, target: usize,
) -> Result<bool, ErrorKind> {
    t.decode_run(r_out, data, chunk, patches, ck_out, syms, target)
}

#[inline(always)]
pub fn kernel<S: SymSink, const NB: usize, const NL: usize, const ST: bool, const OPT: bool>(
    t: &Huff, r_out: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches,
    ck_out: &mut usize, syms: &mut S, target: usize,
) -> Result<bool, ErrorKind> {
    let au = &*t.au;
    if !au.ok {
        return unsafe { plain(t, r_out, data, chunk, patches, ck_out, syms, target) };
    }
    let mut r = *r_out;
    let mut ck = *ck_out;
    let eob = t.eob;
    let mut rem = target;

    macro_rules! slow {
        ($idx:expr, $at:expr, $place:expr) => {{
            let e = t.lut[$idx];
            let mut s = 0u16;
            if e >> CNT_SH != 0 {
                // index 1023, a no-op in the cells' table
                s = ((e >> SYM1) & 0xff) as u16;
                r.skip_short(t.sym_len[s as usize] as u32);
            } else if (e & SYM256) != 0 {
                r.skip_short(e & 63);
                patches.push($at);
            } else {
                let (g, after) = t.decode_entry_slow(e, r, data);
                r = after;
                s = match g { Ok(s) => s, Err(err) => { *r_out = r; return Err(err); } };
                let at = $at;
                if s == eob {
                    patches.flush(&chunk[..at], syms);
                    syms.push_end(s);
                    *ck_out = 0;
                    *r_out = r;
                    return Ok(true);
                }
                if s > 255 { patches.push(at); }
            }
            $place = s as u8;
        }};
    }

    let need = 3 * NL;
    while rem >= need {
        let p = r.bit_pos() as usize;
        let (mut b, r7) = (p >> 3, p & 7);
        if b > 0 && b + 16 <= data.len() {
            // the state after this byte's remaining bits
            let m = 8 - r7;
            let y = (1usize << m) | (data[b] as usize & ((1 << m) - 1));
            let mut x = (au.w[y & 511] as u64) << 2;
            for k in 1..NB { x = (au.f[data[b + k] as usize].wrapping_shr(x as u32)) << 2; }
            let mut s = 8 + r7 as u32; // the cell's first bit, from bit 8 * (b - 1)
            'cells: loop {
                let stop_ck = (ck + (rem - need)).min(CHUNK_STOP);
                let before = ck;
                let mut fail = false;
                if OPT {
                    // ceiling diagnostic: bounds proved by `last` and `stop_ck`, not checked
                    let last = data.len() - 16;
                    let ones = !0u64;
                    let c54 = std::hint::black_box(54u32);
                    let mut y = x >> 2;
                    while ck <= stop_ck {
                        if b > last { fail = true; break; }
                        unsafe {
                            let dp = data.as_ptr().add(b);
                            let se = *au.off.get_unchecked((y & 15) as usize) as u32;
                            let len = (se + 8 * NB as u32).wrapping_sub(s);
                            let mut w = u64::from_be(dp.sub(1).cast::<u64>().read_unaligned()).wrapping_shl(s)
                                | ones.wrapping_shr(len);
                            let out = chunk.as_mut_ptr().add(ck);
                            let mut sum = 0u32;
                            for i in 0..NL {
                                let e = *au.cell.get_unchecked(w.wrapping_shr(c54) as usize);
                                out.add((sum >> 6) as usize).cast::<u32>().write_unaligned(e);
                                let h = e >> 24;
                                if i + 1 < NL { w = w.wrapping_shl(h); }
                                sum += h;
                            }
                            if (sum & 63) != len { fail = true; break; }
                            ck += (sum >> 6) as usize;
                            s = se;
                            for k in 0..NB {
                                y = au.f.get_unchecked(*dp.add(NB + k) as usize).wrapping_shr((y as u32) << 2);
                            }
                            b += NB;
                        }
                    }
                    x = y << 2;
                } else {
                while ck <= stop_ck {
                    let Some(win) = data.get(b - 1..b - 1 + 16) else { fail = true; break };
                    let win: &[u8; 16] = win.try_into().unwrap();
                    let se = au.off[(x >> 2 & 15) as usize] as u32;
                    let len = (8 * NB as u32 + se).wrapping_sub(s);
                    let mut w = u64::from_be_bytes(win[..8].try_into().unwrap()).wrapping_shl(s)
                        | (!0u64).wrapping_shr(len);
                    let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut bk = 0usize;
                    let mut sum = 0u32;
                    for i in 0..NL {
                        let e = au.lut[(w >> 54) as usize];
                        if i + 1 < NL { w = w.wrapping_shl(e); }
                        let idx = bk & 15;
                        batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                        bk += (e >> CNT_SH) as usize;
                        sum = sum.wrapping_add(e);
                    }
                    if (sum ^ len) & 63 != 0 || len >= 64 { fail = true; if ST { CNT[1].fetch_add(1, std::sync::atomic::Ordering::Relaxed); if len >= 64 { CNT[2].fetch_add(1, std::sync::atomic::Ordering::Relaxed); } } break; }
                    if ST { CNT[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
                    ck += bk;
                    s = se;
                    for k in 0..NB { x = (au.f[win[1 + NB + k] as usize].wrapping_shr(x as u32)) << 2; }
                    b += NB;
                }
                }
                rem -= ck - before;
                if ck > CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
                if fail || rem < need { break 'cells; }
            }
            // the reader at the first undecoded bit
            let p = 8 * (b - 1) + s as usize;
            r = Reg { pos: p >> 3, buf: 0, live: 0 };
            r.refill(data);
            r.skip_short((p & 7) as u32);
        }
        // a cell the lookups could not finish: one batch codeword by entry, then seed again
        if rem >= need {
            r.refill(data);
            let before = ck;
            for _ in 0..NL.min(4) {
                if r.live < LUT_BITS { r.refill(data); }
                let i = r.peek_live(LUT_BITS) as usize;
                let e = au.lut[i];
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(e);
                    let idx = ck & CHUNK_MASK;
                    chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    ck += c;
                } else {
                    slow!(i, ck, chunk[ck & CHUNK_MASK]);
                    ck += 1;
                    break;
                }
            }
            rem -= ck - before;
            if ck > CHUNK_STOP {
                patches.flush(&chunk[..ck], syms);
                ck = 0;
            }
        }
    }
    while rem >= 3 {
        if r.live < LUT_BITS { r.refill(data); }
        let i = r.peek_live(LUT_BITS) as usize;
        let e = au.lut[i];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            let idx = ck & CHUNK_MASK;
            chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            ck += c;
            rem -= c;
        } else {
            slow!(i, ck, chunk[ck & CHUNK_MASK]);
            ck += 1;
            rem -= 1;
        }
    }
    while rem > 0 {
        let i = r.peek(data, LUT_BITS) as usize;
        let e = au.lut[i];
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(t.sym_len[s as usize] as u32);
            chunk[ck & CHUNK_MASK] = s;
        } else {
            slow!(i, ck, chunk[ck & CHUNK_MASK]);
        }
        ck += 1;
        rem -= 1;
    }
    if ck > CHUNK_STOP {
        patches.flush(&chunk[..ck], syms);
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    Ok(false)
}
macro_rules! arm { ($m:ident, $nb:literal, $nl:literal, $st:literal, $o:literal) => { pub mod $m {
    use super::*;
    #[inline(always)]
    pub fn kernel<S: SymSink>(t: &Huff, r: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck: &mut usize, syms: &mut S, target: usize) -> Result<bool, ErrorKind> {
        super::kernel::<S, $nb, $nl, $st, $o>(t, r, data, chunk, patches, ck, syms, target)
    }
} } }
arm!(b23, 2, 3, false, false);
arm!(b34, 3, 4, false, false);
arm!(b45, 4, 5, false, false);
arm!(b46, 4, 6, false, false);
arm!(s34, 3, 4, true, false);
pub static CNT: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];
arm!(o23, 2, 3, false, true);
arm!(o34, 3, 4, false, true);
arm!(o35, 3, 5, false, true);
arm!(o46, 4, 6, false, true);
arm!(o56, 5, 6, false, true);
