// At seal time the flat tape has a readable 32-byte tail. One fixed copy
// handles almost all dictionary entries, including their final literal.
#[inline(always)]
pub(super) fn deposit(pool: &mut [u8], pos: &mut usize, tape: &[u8], from: usize,
                      n: usize, last: u8, ceiling: usize) -> Option<u32> {
    let p = *pos;
    let len = n + 1;
    let hdr = if len < 255 { 1 } else { 5 };
    let stop = (p + hdr + len).next_multiple_of(UNIT);
    if stop > ceiling { return None; }
    *pos = stop;
    if n <= 32 {
        pool[p+1..p+33].copy_from_slice(&tape[from..from+32]);
    } else {
        pool[p+hdr..p+hdr+n].copy_from_slice(&tape[from..from+n]);
        if hdr==5 {
            pool[p+1..p+5].copy_from_slice(&(len as u32).to_le_bytes());
        }
    }
    pool[p] = len.min(255) as u8;
    pool[p+hdr+n] = last;
    Some((p / UNIT) as u32)
}

const HEAD: usize = 32;

#[inline(always)]
fn transfer(code: usize, pool: &[u8], out: &mut [u8], d: usize, top: usize) -> Option<usize> {
    let p = code * UNIT;
    let rec = &pool[p..p+1+HEAD];
    let count = rec[0] as usize;
    if d + HEAD <= top {
        out[d..d+HEAD].copy_from_slice(&rec[1..]);
        if count <= HEAD { return Some(d + count); }
    }
    transfer_rest(code,pool,out,d,top)
}

#[inline(never)]
fn transfer_rest(code: usize, pool: &[u8], out: &mut [u8], d: usize, top: usize) -> Option<usize> {
    let (p,n) = range(pool,code);
    if d+n > top {return None;}
    if d+n+32 <= top {
        // Rec[0]==255 has a four-byte length extension. Replace the
        // speculative prefix in this case as well as for short heads.
        let mut i = if n >= 255 || HEAD != 32 {0} else {32};
        while i<n {
            out[d+i..d+i+32].copy_from_slice(&pool[p+i..p+i+32]);
            i+=32;
        }
    } else {
        out[d..d+n].copy_from_slice(&pool[p..p+n]);
    }
    Some(d+n)
}
