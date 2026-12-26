//! Count enabled dword stores at each of the three sites, in source order.
#![forbid(unsafe_code)]
pub fn masks(span: usize, source_bytes: usize, available: usize) -> [usize; 3] {
    assert!(span > 0 && source_bytes >= 2 * span && available >= span);
    if span <= 16 && source_bytes >= 32 && available >= 16 {
        [span.min(8), span.saturating_sub(8), 0]
    } else if span < 8 && source_bytes >= 16 && available >= 8 {
        [0, 0, span]
    } else {
        [0; 3]
    }
}

#[test]
fn independent_partition() {
    let mut cases = 0;
    for span in 1..=40 {
        for src in 2 * span..=128 {
            for space in span..=64 {
                let lanes = masks(span, src, space);
                let room = (src / 2).min(space);
                let mut want = [0usize; 3];
                for i in 0..span {
                    match room {
                        16.. if span <= 16 => want[i / 8] += 1,
                        8..=15 if span < 8 => want[2] += 1,
                        _ => (),
                    }
                }
                assert_eq!(lanes, want);
                cases += 1;
            }
        }
    }
    println!("cases {cases}");
}
