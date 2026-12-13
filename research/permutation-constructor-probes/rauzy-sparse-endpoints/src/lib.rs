#![forbid(unsafe_code)]
#[cfg(test)]
#[allow(dead_code)]
mod baseline;
pub mod constructor;
pub mod index;

pub fn lf_output(col: &[u8], primary: usize) -> Vec<u8> {
    let mut order: Vec<usize> = (0..col.len()).collect();
    order.sort_by_key(|&i| col[i]);
    // Stable sorted row indexes are Psi = LF^-1. Follow forward from primary,
    // including for multicycles whose period need not divide the column length.
    let mut row = primary;
    let mut out = vec![0; col.len()];
    for x in &mut out {
        row = order[row];
        *x = col[row];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{constructor::*, index::*, *};
    #[test]
    fn exhaustive_trace_and_output_including_multicycle() {
        let mut cases = 0;
        for n in 1..=9 {
            for bits in 0..1usize << n {
                let col: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                for primary in 0..n {
                    for lanes in [1, 8] {
                        let (dense, dt) = traced::<Dense>(&col, primary, lanes);
                        let (sparse, st) = traced::<Sparse>(&col, primary, lanes);
                        assert_eq!(dt, st);
                        assert!(dense.same_grammar(&sparse));
                        let auto = construct_auto(&col, primary, lanes).unwrap();
                        assert!(dense.same_grammar(&auto));
                        assert_eq!(auto.emit(), dense.emit());
                        let expected = lf_output(&col, primary);
                        assert_eq!(dense.emit(), expected, "{col:?} marker {primary}");
                        assert_eq!(sparse.emit(), expected);
                        assert_eq!(
                            crate::baseline::construct(&col, primary, lanes)
                                .unwrap()
                                .emit(),
                            expected
                        );
                        cases += 1;
                    }
                }
            }
        }
        eprintln!("exhaustive exact cases={cases}");
    }
    #[test]
    fn deterministic_guards() {
        let mut seed = 17u32;
        for n in [1, 2, 3, 31, 255, 1024, 8192] {
            for mode in 0..4 {
                let col: Vec<u8> = (0..n)
                    .map(|i| {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        match mode {
                            0 => 0,
                            1 => (i % 3) as u8,
                            2 => ((i / 31) % 7) as u8,
                            _ => (seed >> 24) as u8,
                        }
                    })
                    .collect();
                for p in [0, n / 2, n - 1] {
                    let (dense, dt) = traced::<Dense>(&col, p, 8);
                    let (sparse, st) = traced::<Sparse>(&col, p, 8);
                    assert_eq!(dt, st);
                    assert!(dense.same_grammar(&sparse));
                    assert_eq!(dense.emit(), lf_output(&col, p));
                    assert_eq!(sparse.emit(), dense.emit());
                    let auto = construct_auto(&col, p, 8).unwrap();
                    assert!(dense.same_grammar(&auto));
                    assert_eq!(auto.emit(), dense.emit());
                }
            }
        }
    }
    #[test]
    fn invalid_arguments() {
        assert!(construct::<Sparse>(&[], 0, 8).is_err());
        assert!(construct_auto(&[], 0, 8).is_err());
        assert!(construct_auto(&[1], 1, 8).is_err());
        assert!(construct_auto(&[1], 0, 0).is_err());
        assert!(construct::<Sparse>(&[1], 1, 8).is_err());
        assert!(construct::<Sparse>(&[1], 0, 0).is_err());
    }
}
