//! Finalise the split front without rematerialising absolute image positions.
//! The primary singleton is inserted before the queue pass. Only later
//! strips of the same byte need their local thin rank corrected.
use super::{RawStrip, SplitRuns, CAP};

#[inline]
pub(super) fn finish_rank(
    sr: &mut SplitRuns,
    mut thin_cnt: [u32; 256],
    n: usize,
    p: u32,
) -> Option<(usize, usize)> {
    let raw = &mut sr.raw_strips;
    sr.runs = sr.thin_runs.len() + raw.len();
    let mut equiv = sr.thin_runs.len();
    let mut thick = [0u32; 256];
    let (mut total, mut before) = (0u32, 0u32);
    for r in raw.iter() {
        let w = r.wb >> 8;
        equiv += (w as usize).div_ceil(CAP as usize);
        total += w;
        if r.from + w <= p {
            before += w;
        }
        thick[(r.wb & 255) as usize] += 1;
    }
    // Splitting is rare. Locate the possible crossing without a second
    // linear pass. If p is invalid, the caller still reports BadOrigPtr.
    let i = raw.partition_point(|r| r.from + (r.wb >> 8) <= p);
    sr.mark = p - before;
    sr.mark_byte = 0;
    if let Some(&r) = raw.get(i).filter(|r| r.from <= p) {
        let c = r.wb & 255;
        let left = p - r.from;
        let right = r.from + (r.wb >> 8) - p - 1;
        let rank = r.from - before;
        sr.mark = rank;
        sr.mark_byte = c as u8;
        let (mut m, mut j) = (0u32, 0);
        while m < rank {
            m += u32::from(sr.thin_runs[j] & 255);
            j += 1;
        }
        assert_eq!(m, rank);
        sr.thin_runs.insert(j, ((c as u16) << 8) | 1);
        thin_cnt[c as usize] += 1;
        total -= 1;
        for later in &mut raw[i + 1..] {
            later.thin_before += u32::from(later.wb & 255 == c);
        }
        // A raw strip is wider than LIMIT, so at least one side survives.
        // A fragment remains a strip even if it shrank below LIMIT.
        if left != 0 {
            raw[i].wb = (left << 8) | c;
        }
        if right != 0 {
            let split = RawStrip {
                from: p + 1,
                thin_before: r.thin_before + 1,
                wb: (right << 8) | c,
            };
            if left == 0 {
                raw[i] = split;
            } else {
                raw.insert(i + 1, split);
                thick[c as usize] += 1;
            }
        }
    }
    sr.thin_cnt = thin_cnt;
    sr.thick = thick;
    sr.ns = raw.len();
    sr.n = n;
    sr.m = n as u32 - total;
    Some((n, equiv))
}

// Test-only producer. Input widths describe maximal runs, before splitting.
#[cfg(all(test, feature = "retained-ranks"))]
impl SplitRuns {
    pub(crate) fn retained_test_runs(runs: &[(u8, u32)], p: u32) -> Self {
        let mut sr = Self {
            use_rank: true,
            ..Default::default()
        };
        let mut thin = [0u32; 256];
        let mut n = 0;
        let mut cap = 0;
        for &(b, w) in runs {
            assert!(w > 0);
            let c = b as usize;
            cap += w.div_ceil(CAP) as usize;
            if w > 16 {
                sr.raw_strips.push(RawStrip {
                    from: n,
                    thin_before: thin[c],
                    wb: (w << 8) | u32::from(b),
                });
            } else {
                sr.thin_runs.push((u16::from(b) << 8) | w as u16);
                thin[c] += w;
            }
            n += w;
        }
        assert!(p < n && n <= 900000);
        assert_eq!(
            finish_rank(&mut sr, thin, n as usize, p),
            Some((n as usize, cap))
        );
        sr
    }
}

#[cfg(all(test, feature = "retained-ranks"))]
mod tests {
    use super::*;

    fn check(runs: &[(u8, u32)], p: u32) {
        let sr = SplitRuns::retained_test_runs(runs, p);
        let mut thin = [0u32; 256];
        let mut total = [0u32; 256];
        let mut expected = Vec::new();
        let mut records = Vec::new();
        let mut raw = Vec::new();
        let (mut x, mut mark) = (0u32, 0);
        for &(byte, w) in runs {
            let c = byte as usize;
            total[c] += w;
            for i in (0..w).step_by(CAP as usize) {
                records.push((u16::from(byte) << 8) | (w - i).min(CAP) as u16);
            }
            let mut begin = x;
            for j in x..x + w {
                if w <= 16 || j == p {
                    if j > begin {
                        raw.push((begin, thin[c], ((j - begin) << 8) | u32::from(byte)));
                    }
                    begin = j + 1;
                    expected.push(byte);
                    thin[c] += 1;
                    mark += u32::from(j < p);
                }
            }
            if begin < x + w {
                raw.push((begin, thin[c], ((x + w - begin) << 8) | u32::from(byte)));
            }
            x += w;
        }
        let actual: Vec<_> = sr
            .raw_strips
            .iter()
            .map(|r| (r.from, r.thin_before, r.wb))
            .collect();
        assert_eq!(actual, raw);
        assert_eq!(sr.thin_cnt, thin);
        assert_eq!(
            (sr.m, sr.mark, sr.ns),
            (expected.len() as u32, mark, raw.len())
        );
        assert_eq!(sr.resolve_mark_byte(), expected[mark as usize]);
        let mut expanded = Vec::new();
        for &r in &sr.thin_runs {
            assert!((1..=16).contains(&(r & 255)));
            expanded.resize(expanded.len() + (r & 255) as usize, (r >> 8) as u8);
        }
        assert_eq!(expanded, expected);
        let (mut got, mut counts) = (Vec::new(), [0u32; 256]);
        sr.materialize_cap127(&mut got, &mut counts);
        assert_eq!(got, records);
        assert_eq!(counts, total);
    }

    #[test]
    fn miri_retained_primary_and_retry() {
        let runs = [(255, 3), (0, 17), (255, 18), (1, 2), (255, 27)];
        for p in [0, 3, 19, 20, 21, 37, 38, 40, 66] {
            check(&runs, p);
        }
    }

    #[cfg(not(miri))]
    #[test]
    fn retained_primary_boundaries() {
        for w in [
            1, 15, 16, 17, 18, 126, 127, 128, 254, 255, 256, 65535, 450000,
        ] {
            let runs = [(0, 17), (42, w), (255, 1), (42, 25), (0, 1), (42, 100)];
            for p in [
                0,
                8,
                16,
                17,
                17 + w / 2,
                16 + w,
                17 + w,
                18 + w,
                32 + w,
                143 + w,
            ] {
                check(&runs, p);
            }
        }
        for p in [0, 1, 450000, 899999] {
            check(&[(42, 900000)], p);
        }
    }
}
