//! Compile-time exact MTF permutation tables for single (`STEP16`, `STEPS32`),
//! compound pair (`PAIR16`: 2 moves in 1 `vpshufb`), and compound triple
//! (`TRIPLE8`: 3 moves in 1 `vpshufb`) collective actions.

/// `src/runs.rs`'s 32-entry two-register (`f0`, `f1`) single-move table (2 KiB).
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct Step32 {
    pub a: [u8; 16],
    pub b: [u8; 16],
    pub c: [u8; 16],
    pub d: [u8; 16],
}

/// 16-byte aligned `vpshufb` mask acting solely on `f0` (`0..16`), leaving `f1` invariant.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct Mask16(pub [u8; 16]);

const fn apply_mtf16(mut p: [u8; 16], k: usize) -> [u8; 16] {
    let v = p[k];
    let mut i = k;
    while i > 0 {
        p[i] = p[i - 1];
        i -= 1;
    }
    p[0] = v;
    p
}

const fn identity16() -> [u8; 16] {
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]
}

const fn build_steps32() -> [Step32; 32] {
    const Z: u8 = 0x80;
    let mut t = [Step32 {
        a: [0; 16],
        b: [Z; 16],
        c: [0; 16],
        d: [Z; 16],
    }; 32];
    let mut nn = 0;
    while nn < 32 {
        let mut i = 0;
        while i < 16 {
            if nn < 16 {
                t[nn].a[i] = if i == 0 {
                    nn as u8
                } else if i <= nn {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                t[nn].c[i] = i as u8;
            } else {
                t[nn].a[i] = if i == 0 { Z } else { (i - 1) as u8 };
                t[nn].c[i] = if i == 0 {
                    Z
                } else if i <= nn - 16 {
                    (i - 1) as u8
                } else {
                    i as u8
                };
                if i == 0 {
                    t[nn].b[i] = (nn - 16) as u8;
                    t[nn].d[i] = 15;
                }
            }
            i += 1;
        }
        nn += 1;
    }
    t
}

/// Single-move `f0`-only masks for `nn in 0..16` (256 B = 4 L1d cache lines).
const fn build_step16() -> [Mask16; 16] {
    let mut out = [Mask16(identity16()); 16];
    let mut k = 0;
    while k < 16 {
        out[k] = Mask16(apply_mtf16(identity16(), k));
        k += 1;
    }
    out
}

/// Compound 2-move `f0`-only masks indexed by `(k1 << 4) | k2` (`k1, k2 in 0..16`, 4 KiB).
/// For all `k1, k2 in 1..=15`: `f0'' = vpshufb(f0, PAIR16[(k1 << 4) | k2])` satisfies
/// `f0''[0] == c2` and `f0''[1] == c1` unconditionally.
const fn build_pair16() -> [Mask16; 256] {
    let mut out = [Mask16(identity16()); 256];
    let mut k1 = 0;
    while k1 < 16 {
        let p1 = apply_mtf16(identity16(), k1);
        let mut k2 = 0;
        while k2 < 16 {
            out[(k1 << 4) | k2] = Mask16(apply_mtf16(p1, k2));
            k2 += 1;
        }
        k1 += 1;
    }
    out
}

/// Compound 3-move `f0`-only masks indexed by `(k1 << 6) | (k2 << 3) | k3`
/// (`k1, k2, k3 in 0..8`, 8 KiB). Bytes `8..15` stay identity `[8..15]`.
/// For all `k1, k2, k3 in 1..=7`: `f0''' = vpshufb(f0, TRIPLE8[idx])` satisfies
/// `f0'''[0] == c3`, `f0'''[1] == c2`, and `c1 == if k3 == 1 { c3 } else { f0'''[2] }`.
const fn build_triple8() -> [Mask16; 512] {
    let mut out = [Mask16(identity16()); 512];
    let mut k1 = 0;
    while k1 < 8 {
        let p1 = apply_mtf16(identity16(), k1);
        let mut k2 = 0;
        while k2 < 8 {
            let p2 = apply_mtf16(p1, k2);
            let mut k3 = 0;
            while k3 < 8 {
                out[(k1 << 6) | (k2 << 3) | k3] = Mask16(apply_mtf16(p2, k3));
                k3 += 1;
            }
            k2 += 1;
        }
        k1 += 1;
    }
    out
}

/// Single-move table for `16..32` (`nn - 16` indexed, 1 KiB) for compact `STEPS_HI` layout.
const fn build_steps_hi16() -> [Step32; 16] {
    let full = build_steps32();
    let mut out = [full[16]; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = full[16 + i];
        i += 1;
    }
    out
}

pub static STEPS32: [Step32; 32] = build_steps32();
pub static STEPS_HI16: [Step32; 16] = build_steps_hi16();
pub static STEP16: [Mask16; 16] = build_step16();
pub static PAIR16: [Mask16; 256] = build_pair16();
pub static TRIPLE8: [Mask16; 512] = build_triple8();

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar_step(list: &mut [u8; 32], k: usize) -> u8 {
        let v = list[k];
        list.copy_within(0..k, 1);
        list[0] = v;
        v
    }

    fn apply_mask(f0: [u8; 16], m: [u8; 16]) -> [u8; 16] {
        let mut out = [0u8; 16];
        for i in 0..16 {
            out[i] = if m[i] & 0x80 != 0 {
                0
            } else {
                f0[(m[i] & 15) as usize]
            };
        }
        out
    }

    #[test]
    fn exhaustive_step16() {
        let init: [u8; 32] = std::array::from_fn(|i| (i * 7 + 3) as u8);
        for k in 1..16 {
            let mut list = init;
            let c = scalar_step(&mut list, k);
            let f0: [u8; 16] = init[..16].try_into().unwrap();
            let nf0 = apply_mask(f0, STEP16[k].0);
            assert_eq!(nf0, list[..16]);
            assert_eq!(nf0[0], c);
            assert_eq!(list[16..], init[16..]);
        }
    }

    #[test]
    fn exhaustive_pair16_225() {
        let init: [u8; 32] = std::array::from_fn(|i| (i * 11 + 5) as u8);
        for k1 in 1..16 {
            for k2 in 1..16 {
                let mut list = init;
                let c1 = scalar_step(&mut list, k1);
                let c2 = scalar_step(&mut list, k2);
                let f0: [u8; 16] = init[..16].try_into().unwrap();
                let nf0 = apply_mask(f0, PAIR16[(k1 << 4) | k2].0);
                assert_eq!(nf0, list[..16], "mismatch at k1={k1}, k2={k2}");
                assert_eq!(nf0[0], c2, "c2 mismatch at k1={k1}, k2={k2}");
                assert_eq!(nf0[1], c1, "c1 mismatch at k1={k1}, k2={k2}");
                assert_eq!(list[16..], init[16..]);
            }
        }
    }

    #[test]
    fn exhaustive_triple8_343() {
        let init: [u8; 32] = std::array::from_fn(|i| (i * 13 + 7) as u8);
        for k1 in 1..8 {
            for k2 in 1..8 {
                for k3 in 1..8 {
                    let mut list = init;
                    let c1 = scalar_step(&mut list, k1);
                    let c2 = scalar_step(&mut list, k2);
                    let c3 = scalar_step(&mut list, k3);
                    let f0: [u8; 16] = init[..16].try_into().unwrap();
                    let nf0 = apply_mask(f0, TRIPLE8[(k1 << 6) | (k2 << 3) | k3].0);
                    assert_eq!(nf0, list[..16], "mismatch at ({k1},{k2},{k3})");
                    assert_eq!(nf0[0], c3);
                    assert_eq!(nf0[1], c2);
                    let got_c1 = if k3 == 1 { nf0[0] } else { nf0[2] };
                    assert_eq!(got_c1, c1, "c1 mismatch at ({k1},{k2},{k3})");
                    assert_eq!(nf0[8..], init[8..16]);
                }
            }
        }
    }
}
