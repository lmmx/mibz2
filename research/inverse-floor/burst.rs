// Same command/lane edit loop as lift, without a lookup tag in the offset.
pub fn expand(t: &crate::tape::Tape, edits: &[u32], dst: &mut Vec<u8>, base: usize) {
    let mut i = base;
    let mut next = 0;
    let mut growth = 0isize;
    dst.resize(base + t.n + 32, 0);
    let mut a = 0;
    while a < edits.len() {
        let j = (edits[a] >> 5) as usize;
        i = burst(&t.ops[next..j], &t.pool, dst, i);
        let op = t.ops[j];
        let src = &t.pool[(op >> 6) as usize..][..(op & 63) as usize];
        let mut lane = 0;
        while a < edits.len() && (edits[a] >> 5) as usize == j {
            let stop = (edits[a] & 31) as usize;
            dst[i..i + (stop - lane)].copy_from_slice(&src[lane..stop]);
            i += stop - lane;
            let cnt = src[stop] as usize;
            let val = dst[i - 1];
            growth += cnt as isize - 1;
            let need = base + (t.n as isize + growth) as usize + 32;
            if need > dst.len() {
                dst.resize(need, 0);
            }
            dst[i..i + cnt].fill(val);
            i += cnt;
            a += 1;
            lane = stop + 1;
        }
        dst[i..i + (src.len() - lane)].copy_from_slice(&src[lane..]);
        i += src.len() - lane;
        next = j + 1;
    }
    i = burst(&t.ops[next..], &t.pool, dst, i);
    assert_eq!(i, base + (t.n as isize + growth) as usize);
    dst.truncate(i);
}
#[inline]
fn burst(ops: &[u32], pool: &[u8], dst: &mut [u8], mut x: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}
