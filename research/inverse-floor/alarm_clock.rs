//! A count can be recognized by the last four ordinary writes in the destination.
//! The clock resets at a count, regardless of the number of bytes it adds.
use crate::{suspect::advance, tape::Tape};
#[inline(always)]
fn four(dst: &[u8], d: usize, reset: usize) -> bool {
    if d - reset < 4 {
        return false;
    }
    let x = u32::from_ne_bytes(dst[d - 4..d].try_into().unwrap());
    x == x.rotate_left(8)
}
#[inline(always)]
fn send(dst: &mut [u8], d: usize, pool: &[u8], p: usize) {
    dst[d..d + 32].copy_from_slice(&pool[p..p + 32]);
}
#[inline(always)]
fn ordinary(ops: &[u32], pool: &[u8], dst: &mut [u8], mut d: usize) -> usize {
    for &op in ops {
        send(dst, d, pool, (op >> 6) as usize);
        d += (op & 63) as usize;
    }
    d
}
pub fn diagnose(t: &Tape, starts: &[u32]) -> Vec<u32> {
    starts
        .iter()
        .map(|&q| advance(t, q, 4))
        .take_while(|&q| ((q >> 5) as usize) < t.ops.len())
        .collect()
}
#[inline(never)]
pub fn write<const START: bool, const FILTER: bool>(
    t: &Tape,
    alist: &[u32],
    dst: &mut Vec<u8>,
    base: usize,
) -> bool {
    let limit = base + t.n + 32;
    dst.resize(limit, 0);
    let mut d = base;
    let mut reset = base;
    let (mut i, mut from, mut a) = (0usize, 0usize, 0usize);
    let mut growth = 0isize;
    while a < alist.len() {
        let start = alist[a];
        let q = if START { advance(t, start, 4) } else { start };
        a += 1;
        let j = (q >> 5) as usize;
        if j == t.ops.len() {
            break;
        }
        if i < j {
            if from != 0 {
                let w = t.ops[i];
                send(dst, d, &t.pool, (w >> 6) as usize + from);
                d += (w & 63) as usize - from;
                i += 1;
                from = 0;
            }
            d = ordinary(&t.ops[i..j], &t.pool, dst, d);
            i = j;
        }
        let p = (t.ops[j] >> 6) as usize;
        let lane = (q & 31) as usize;
        send(dst, d, &t.pool, p + from);
        d += lane - from;
        if !FILTER || four(dst, d, reset) {
            let size = t.pool[p + lane] as usize;
            let value = dst[d - 1];
            growth += size as isize - 1;
            let need = limit.wrapping_add_signed(growth);
            if dst.len() < need {
                dst.resize(need, 0);
            }
            dst[d..d + size].fill(value);
            d += size;
            reset = d;
            from = lane + 1;
        } else {
            from = lane;
        }
    }
    if from != 0 {
        let w = t.ops[i];
        send(dst, d, &t.pool, (w >> 6) as usize + from);
        d += (w & 63) as usize - from;
        i += 1;
    }
    d = ordinary(&t.ops[i..], &t.pool, dst, d);
    assert_eq!(d, (base + t.n).wrapping_add_signed(growth));
    dst.truncate(d);
    !FILTER || !four(dst, d, reset)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn check(t: &Tape, truth: &[u8]) {
        let mut dst = vec![55; 6];
        let all: Vec<_> = t
            .ops
            .iter()
            .enumerate()
            .flat_map(|(j, &op)| (0..op & 63).map(move |q| j as u32 * 32 + q))
            .collect();
        let mut out = vec![55; 6];
        let result = mibz2::rle::unrle_scalar(truth, &mut out, 0);
        assert_eq!(write::<true, true>(t, &all, &mut dst, 6), result.is_ok());
        if result.is_ok() {
            assert_eq!(dst, out);
        }
        let guesses = diagnose(t, &all);
        assert_eq!(
            write::<false, true>(t, &guesses, &mut dst, 6),
            result.is_ok()
        );
        if result.is_ok() {
            assert_eq!(dst, out);
        }
        let some: Vec<_> = truth
            .windows(4)
            .enumerate()
            .filter(|(_, a)| a.windows(2).all(|x| x[0] == x[1]))
            .map(|(i, _)| all[i])
            .collect();
        assert_eq!(write::<true, true>(t, &some, &mut dst, 6), result.is_ok());
        if result.is_ok() {
            assert_eq!(dst, out);
        }
    }
    #[test]
    fn cuts() {
        for n in 1..=10 {
            for code in 0..1usize << n {
                let x: Vec<_> = (0..n).map(|i| ((code >> i) & 1) as u8).collect();
                for mask in 0..1usize << (n - 1) {
                    let mut t = Tape {
                        n,
                        pool: x.clone(),
                        ..Tape::default()
                    };
                    t.pool.resize(n + 32, 0);
                    let mut i = 0;
                    for end in 1..=n {
                        if end == n || mask & (1 << (end - 1)) != 0 {
                            t.ops.push(((i << 6) | (end - i)) as u32);
                            i = end;
                        }
                    }
                    check(&t, &x);
                }
            }
        }
    }
    #[test]
    fn collision() {
        for a in 0u8..=255 {
            let mut v = vec![];
            for _ in 0..7 {
                v.extend([
                    a,
                    a,
                    a,
                    a,
                    a,
                    a,
                    a,
                    a,
                    a,
                    255 - a,
                    a,
                    a,
                    a,
                    49,
                    49,
                    49,
                    49,
                    a,
                    49,
                    49,
                    49,
                    49,
                    0,
                    0,
                    0,
                    0,
                    a,
                ]);
            }
            for n in 1..=32 {
                let mut t = Tape {
                    pool: v.clone(),
                    n: v.len(),
                    ..Tape::default()
                };
                t.pool.resize(t.n + 32, 0);
                for i in (0..v.len()).step_by(n) {
                    t.ops.push(((i << 6) | (v.len() - i).min(n)) as u32);
                }
                check(&t, &v);
            }
        }
    }
}
