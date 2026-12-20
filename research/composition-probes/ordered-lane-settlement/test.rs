#![forbid(unsafe_code)]
pub use mibz2::{crc, rle, Kernels};
mod settle;
use settle::{Phase, Shift, Summary};

fn compare(x: &[u8], cuts: &[usize], shift: &Shift, k: Kernels) {
    let mut prefix = 0;
    let mut phase = Phase::default();
    let mut out = Vec::new();
    let mut expanded = Vec::new();
    let mut reg = !0;
    for &end in cuts {
        let mut s = Summary::default();
        s.raw.extend_from_slice(&x[prefix..end]);
        s.len = s.raw.len();
        s.prepare(&mut expanded, k);
        s.join(&mut reg, &mut phase, &mut out, &expanded, shift);
        prefix = end;
        assert_eq!(reg, crc::update_bytewise(!0, &out));
        let mut reference = Vec::new();
        let success = rle::unrle_scalar(&x[..end], &mut reference, 0).is_ok();
        assert_eq!(phase.pending(), !success);
        if success {
            assert_eq!(out, reference);
        }
    }
    assert_eq!(prefix, x.len());
}

#[test]
fn zero_count_and_maximal_expansion() {
    let shift = Shift::new();
    let k = Kernels::detect();
    for c in 0..=255u8 {
        let x = [
            7, 7, 7, 7, c, 7, 7, 7, 7, 7, 6, 5, 4, 4, 4, 4, 0, 6, 5, 6, 6, 6, 6,
        ];
        for i in 0..=x.len() {
            compare(&x, &[i, x.len()], &shift, k);
        }
    }
}

#[test]
fn every_short_binary_word_and_cut() {
    let shift = Shift::new();
    let k = Kernels::detect();
    for n in 0..=11 {
        for b in 0..1u32 << n {
            let x: Vec<_> = (0..n).map(|i| ((b >> i) & 1) as u8).collect();
            for i in 0..=n {
                compare(&x, &[i, n], &shift, k);
            }
        }
    }
}

#[test]
fn every_incoming_phase_and_reuse() {
    let shift = Shift::new();
    let k = Kernels::detect();
    for c in 0..=255u8 {
        for i in 0..=4 {
            for middle in [
                vec![0; 319],
                (0..=255u8).collect(),
                vec![c, c, c, 1, 2, 3, 4, c, c, c, c],
            ] {
                let mut x = vec![c; i];
                x.extend(middle);
                let end = x.len();
                x.extend_from_slice(&[c, c, 1, 1, 1, 1, 255]);
                compare(&x, &[0, i, i, end, x.len()], &shift, k);
            }
        }
    }
}
