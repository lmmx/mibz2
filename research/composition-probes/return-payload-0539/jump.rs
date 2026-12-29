#![forbid(unsafe_code)]
use super::{Band, CHUNK, STRIDE};
use crate::runs::ranks::Ranks;
use std::time::Instant;

const N: usize = 96;
fn pins(m: usize, root: u32) -> [usize; N] {
    std::array::from_fn(|i| (root as usize + i * m / N) % m)
}
#[inline(always)]
fn join<const B: u32>(a: u32, b: u32) -> u32 {
    let c = a >> B;
    if (32..127).contains(&c) && b < (128 << B) {
        (c << (B + 7)) | b
    } else {
        a
    }
}
#[inline(never)]
fn compress<const B: u32, const COPY: bool>(v: &mut [u32], w: &mut [u32], m: usize, root: u32) {
    let mask = (1 << B) - 1;
    let anchors = pins(m, root);
    for a in anchors {
        v[a] |= 4096 << B;
    }
    let n = m / 8 * 8;
    let v = &mut v[..1 << B];
    for i in (0..n).step_by(8) {
        let mut tmp = [0; 8];
        let row: &[u32; 8] = v[i..i + 8].try_into().unwrap();
        for j in 0..8 {
            let a = row[j];
            tmp[j] = join::<B>(a, v[(a & mask) as usize]);
        }
        let dst = if COPY { &mut *w } else { &mut *v };
        dst[i..i + 8].copy_from_slice(&tmp);
    }
    for i in n..m {
        let a = v[i];
        let b = v[(a & mask) as usize];
        let dst = if COPY { &mut *w } else { &mut *v };
        dst[i] = join::<B>(a, b);
    }
    let dst = if COPY { w } else { v };
    for a in anchors {
        dst[a] &= !(4096 << B);
    }
}

fn check(orig: &[u32], v: &[u32], bits: u32, root: u32) -> (usize, usize) {
    let mask = (1 << bits) - 1;
    let mut pin = vec![false; v.len()];
    for a in pins(v.len(), root) {
        pin[a] = true;
    }
    let mut all = 0;
    for (&x, &y) in orig.iter().zip(v) {
        if x == y {
            continue;
        }
        let s = (x & mask) as usize;
        assert!(!pin[s]);
        let z = orig[s];
        assert!(z >> bits < 128 && (32..127).contains(&(x >> bits)));
        assert_eq!(y, ((x >> bits) << (bits + 7)) | z);
        all += 1;
    }
    let mut at = root;
    let (mut total, mut visits, mut anchors) = (0, 0, 0);
    loop {
        anchors += pin[at as usize] as usize;
        let e = v[at as usize];
        visits += 1;
        total += 1 + ((e >> bits) >= 4096) as usize;
        assert!(total <= v.len());
        at = e & mask;
        if at == root {
            break;
        }
    }
    assert_eq!(total, v.len());
    assert_eq!(anchors, N);
    (all, v.len() - visits)
}

pub(super) fn bench(
    r: &Ranks,
    out: &[u8],
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    orig: &[u32],
) {
    let m = r.m as usize;
    assert!(m >= N && (16..=18).contains(&bits));
    assert!(orig.iter().all(|&e| e >> bits < 4096));
    let mut v = vec![0u32; 1 << bits];
    let mut w = vec![0u32; m];
    for run in 0..11 {
        for arm in if run % 2 == 0 { [0, 1, 2] } else { [2, 1, 0] } {
            let t = Instant::now();
            super::wire_fwd_edges::<CHUNK, STRIDE>(
                out,
                &r.queues.spill,
                r.queues.heads.as_ref().unwrap(),
                bands,
                cursors,
                bits,
                false,
                &mut v,
                &mut [],
                &mut Default::default(),
            );
            let u = Instant::now();
            macro_rules! go {
                ($n:expr) => {
                    match arm {
                        1 => compress::<$n, false>(&mut v, &mut w, m, r.mark),
                        2 => compress::<$n, true>(&mut v, &mut w, m, r.mark),
                        _ => {}
                    }
                };
            }
            match bits {
                16 => go!(16),
                17 => go!(17),
                _ => go!(18),
            }
            let result = if arm == 2 { &w[..] } else { &v[..m] };
            std::hint::black_box(result);
            let ns = t.elapsed().as_nanos();
            let (all, cut) = check(orig, result, bits, r.mark);
            eprintln!(
                "{m},{},{bits},{run},{arm},{},{ns},{all},{cut}",
                r.mark,
                (u - t).as_nanos()
            );
        }
    }
}
