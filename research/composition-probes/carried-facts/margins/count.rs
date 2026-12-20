//! Pure reference used by both the untimed overlay and the small check.
pub fn counts(tag: usize, x: &[usize]) -> Vec<usize> {
    match tag {
        20 => {
            let [base, lo, hi, clean] = *x else {
                panic!("visit header")
            };
            assert!(base <= lo && lo <= hi);
            if clean == 0 {
                return vec![0];
            }
            let groups = (lo - base) / 64..=(hi - base) / 64;
            vec![groups
                .filter(|b| base + b * 64 >= lo + 3 && base + (b + 1) * 64 + 3 <= hi)
                .count()]
        }
        21 => {
            let (marks, bytes) = x[1..].split_at(x[0]);
            let groups = bytes.len().saturating_sub(1) / 64;
            let mut seen = 0;
            let mut used = 0;
            // Enumerate all unmasked quartet starts. A group's first load
            // follows every quartet fully visible in the preceding prefix.
            let hit = bytes.windows(4).position(|w| w[1..] == w[..3]);
            for b in 1..groups {
                if hit.is_some_and(|i| i + 3 <= 64 * b) {
                    break;
                }
                seen += 1;
                used += usize::from(marks.get(b) == Some(&1));
            }
            vec![groups, seen, used]
        }
        _ => unreachable!(),
    }
}
