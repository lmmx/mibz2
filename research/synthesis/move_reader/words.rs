//! Worker-local ingress of moves. Included under huff.
#![forbid(unsafe_code)]
use super::*;
use crate::runs::words::Tape;
#[cfg(slim)]
type Key = u32;
#[cfg(not(slim))]
type Key = u64;
pub(crate) struct Banks {
    payload: Box<[[Key; LUT_LEN]; 6]>,
}
impl Banks {
    pub(crate) fn new() -> Self {
        Self {
            payload: Box::new([[0; LUT_LEN]; 6]),
        }
    }
}
const P: u32 = 7;
const FIRST: u32 = 1 << P;
#[inline(always)]
fn append(v: u32, delta: u32) -> u32 {
    // Include oversized values in the sticky overflow test. The first
    // failure still fits in u32 since even three digits add <16 times
    // a power <= 2^26. Subsequent shifts and adds may wrap on a refusal.
    v.wrapping_add(delta.wrapping_shl(31 ^ v.leading_zeros()))
}
#[inline(always)]
fn move_word(s: u32) -> u32 {
    FIRST + s - 1
}

impl Banks {
    pub(crate) fn prepare(&mut self, g: usize, t: &Huff) {
        for (u, slot) in t.lut.iter().zip(&mut self.payload[g]) {
            let n = u >> CNT_SH;
            if n == 0 {
                *slot = 0;
                continue;
            }
            let mut z = *u >> SYM1;
            let mut d = [FIRST, 0, 0, 0];
            let mut h = 0usize;
            let mut c = n;
            let mut b = *u & 15;
            for _ in 0..n {
                let s = z & 255;
                z >>= 8;
                if s < 2 {
                    d[h] = append(d[h], s + 1);
                } else if cfg!(slim) && h == 2 {
                    c = 2;
                    b -= t.sym_len[s as usize] as u32;
                    break;
                } else {
                    h += 1;
                    d[h] = move_word(s);
                }
            }
            let x = (d[0] >> P) - 1;
            let last = if h == 0 { 0 } else { d[h] };
            debug_assert!(d[1] < 1024 && last < 1024 && x < 16);
            #[cfg(slim)]
            {
                *slot = b | (c << 4) | ((h as u32) << 6) | (x << 8) | (d[1] << 12) | (last << 22);
            }
            #[cfg(not(slim))]
            {
                *slot = (b | (c << 6) | ((h as u32) << 8) | (x << 10)) as u64
                    | ((d[1] as u64) << 16)
                    | ((d[2] as u64) << 32)
                    | ((last as u64) << 48);
            }
        }
    }
}
struct Position {
    count: usize,
    v: u32,
    bad: u32,
}
impl Position {
    // The two low layout variants differ only in their encoding and cap.
    #[inline(always)]
    fn put(&mut self, e: Key, buf: &mut [u32], local: &mut usize) {
        #[cfg(slim)]
        let (h, delta, inner, last) = (
            ((e >> 6) & 3) as usize,
            (e >> 8) & 15,
            (e >> 12) & 1023,
            e >> 22,
        );
        #[cfg(not(slim))]
        let (h, delta, inner, last) = (
            ((e >> 8) & 3) as usize,
            (e >> 10) as u32 & 15,
            (e >> 16) as u32 & 65535,
            (e >> 48) as u32,
        );
        let z = append(self.v, delta);
        self.bad |= z;
        let k = *local & 15;
        #[cfg(slim)]
        buf[k..k + 2].copy_from_slice(&[z, inner]);
        #[cfg(not(slim))]
        buf[k..k + 3].copy_from_slice(&[z, inner, (e >> 32) as u32 & 65535]);
        *local += h;
        self.v = if h == 0 { z } else { last };
    }
    #[inline(always)]
    fn one(&mut self, s: u32, t: &Huff, buf: &mut [u32], local: &mut usize) -> bool {
        if s == t.eob as u32 {
            return true;
        }
        if s < 2 {
            self.v = append(self.v, s + 1);
            self.bad |= self.v;
        } else {
            buf[*local & 15] = self.v;
            *local += 1;
            self.v = move_word(s);
        }
        false
    }
}
fn scan_run(
    r_in: &mut Reg,
    data: &[u8],
    pos: &mut Position,
    t: &Huff,
    table: &[Key; LUT_LEN],
    mut rem: usize,
    dest: &mut [u32],
) -> Result<bool, ErrorKind> {
    let mut r = *r_in;
    macro_rules! stop {
        ($loc:expr) => {{
            pos.count += $loc;
            *r_in = r;
            return Ok(true);
        }};
    }
    macro_rules! apply {
        ($buf:ident,$loc:ident,$refill:expr) => {{
            let key = r.peek_live(LUT_BITS) as usize;
            let e = table[key];
            if $refill {
                r.refill(data);
            }
            if e != 0 {
                #[cfg(slim)]
                {
                    rem -= ((e >> 4) & 3) as usize;
                    r.skip_short(e & 15);
                }
                #[cfg(not(slim))]
                {
                    rem -= ((e >> 6) & 3) as usize;
                    r.skip_short_shl_low4(e as u32);
                }
                pos.put(e, $buf, &mut $loc);
            } else {
                let (s, after) = t.decode_entry_slow(t.lut[key], r, data);
                r = after;
                rem -= 1;
                if pos.one(s? as u32, t, $buf, &mut $loc) {
                    stop!($loc);
                }
            }
        }};
    }
    r.refill(data);
    while rem >= 12 {
        let buf = &mut dest[pos.count..pos.count + 18];
        let mut local = 0;
        apply!(buf, local, false);
        apply!(buf, local, false);
        apply!(buf, local, false);
        apply!(buf, local, true);
        pos.count += local;
    }
    let mut local = 0;
    let buf = &mut dest[pos.count..pos.count + 18];
    while rem >= 3 {
        if r.live < LUT_BITS {
            r.refill(data);
        }
        apply!(buf, local, false);
    }
    while rem > 0 {
        let e = t.lut[r.peek(data, LUT_BITS) as usize];
        let s = if e >> CNT_SH != 0 {
            let v = (e >> SYM1) & 255;
            r.skip_short(t.sym_len[v as usize] as u32);
            v
        } else {
            let (s, after) = t.decode_entry_slow(e, r, data);
            r = after;
            s? as u32
        };
        if pos.one(s, t, buf, &mut local) {
            stop!(local);
        }
        rem -= 1;
    }
    pos.count += local;
    *r_in = r;
    Ok(false)
}
impl Banks {
    pub(crate) fn read(
        &self,
        tables: &[Huff; 6],
        runs: &[(u8, u16)],
        r: &mut Reg,
        data: &[u8],
        max: usize,
        tape: &mut Tape,
    ) -> Result<(), ErrorKind> {
        let mut pos = Position {
            count: 0,
            v: FIRST,
            bad: 0,
        };
        if tape.w.len() < max + 20 {
            tape.w.resize(max + 20, 0);
        }
        for &(g, n) in runs {
            let k = g as usize;
            if scan_run(
                r,
                data,
                &mut pos,
                &tables[k],
                &self.payload[k],
                n as usize * 50,
                &mut tape.w,
            )? {
                if pos.bad >> 27 != 0 || r.overran(data) {
                    return Err(ErrorKind::Truncated);
                }
                tape.w[pos.count] = pos.v;
                tape.w[0] -= FIRST;
                tape.begin = usize::from(tape.w[0] == 0);
                tape.end = pos.count + 1;
                return Ok(());
            }
        }
        Err(ErrorKind::SelectorOverrun)
    }
}
