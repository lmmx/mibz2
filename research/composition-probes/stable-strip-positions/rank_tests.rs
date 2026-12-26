// Test the exact old and new edit on real stable last-column constructions.
// The direct front is not called here. Only its private products are needed.
#[cfg(all(test, feature = "front-ranks", target_arch = "x86_64"))]
mod rank_prefix_tests {
    #![forbid(unsafe_code)]
    use super::*;
    use crate::runs::ranks::Ranks;

    fn compare(
        kernel: &mut Kernel,
        work: &mut [u8],
        col: &[u8],
        p: usize,
        limit: u32,
    ) -> Option<(Option<usize>, usize, usize, u32)> {
        let mut r = Ranks::default();
        r.n = col.len();
        let mut q = outq::Queues::new(work, &mut r.queues.spill, 900_000);
        let mut i = 0;
        while i < col.len() {
            let c = col[i];
            let mut j = i + 1;
            while j < col.len() && col[j] == c {
                j += 1;
            }
            r.runs += 1;
            split(
                c,
                i as u32,
                (j - i) as u32,
                p as u32,
                limit,
                |c, x, w, keep| {
                    let a = c as usize;
                    r.rows.0[a] += w;
                    if keep {
                        q.push(a, r.m, w, &r.thin.0);
                        if (p as u32).wrapping_sub(x) < w {
                            r.mark = r.m + p as u32 - x;
                        }
                        r.thin.0[a] += w;
                        r.m += w;
                    } else {
                        r.strips.extend([x, r.thin.0[a], w << 8 | u32::from(c)]);
                        r.thick.0[a] += 1;
                    }
                },
            );
            i = j;
        }
        assert!(!q.over() && q.chunks() as usize <= 1152);
        r.queues.heads = Some(q.heads());
        assert_eq!(r.queues.spill.overflow(), 0);
        kernel.rle_meta.enabled = true;
        let result = kernel.construct_ranks(&r, work, crate::Kernels::detect().avx2);
        kernel.rle_meta.enabled = false;
        let (counts, root, bits) = result?;
        assert_eq!(counts.retained, r.m as usize);
        assert_eq!(root, r.mark);
        Some(kernel.audit_prefix(&r, work, bits))
    }

    fn work() -> Vec<u8> {
        vec![0x6d; (1152 * STRIDE * 2) + 600_000]
    }

    #[test]
    fn cap_and_disjoint_epochs() {
        let mut k = Kernel::default();
        let mut w = work();
        for a in [0, 129, 255] {
            for n in [
                1007, 1008, 1009, 4094, 4095, 4096, 4097, 65535, 65536, 65537, 262144, 899999,
            ] {
                let x = vec![a; n];
                let (end, hits, _, _) = compare(&mut k, &mut w, &x, n / 2, 900_000).unwrap();
                assert_eq!(hits, n.min(4096));
                if n >= 4096 {
                    assert!(end.is_none());
                }
            }
        }
        // Long gaps of empty epochs, cuts immediately before, on and
        // after chunk boundaries and a jump past the first queue chunk.
        let mut cases = 0;
        for n in [65535, 65536, 65537, 131072, 262145, 900000] {
            for d in [1007, 1008, 1009, 3023, 3024, 3025] {
                let mut x = vec![127; n];
                x[..d].fill(255);
                x[n - d..].fill(255);
                x[d..2 * d].fill(0);
                for c in (65536..n).step_by(65536) {
                    x[c - 1] = 1;
                }
                compare(&mut k, &mut w, &x, n - 1, 900_000).unwrap();
                cases += 1;
            }
        }
        eprintln!("boundary cases {} all hit caps checked", 36 + cases);
    }

    #[test]
    fn stable_columns() {
        let mut k = Kernel::default();
        let mut w = work();
        let mut built = 0;
        let mut accepted = 0;
        let mut changed = 0;
        let mut total_hits = 0usize;
        let mut widths = 0;
        let mut run = |col: &[u8], p, limit| {
            if let Some((end, hits, _, mask)) = compare(&mut k, &mut w, col, p, limit) {
                built += 1;
                accepted += usize::from(end.is_some());
                changed += usize::from(end.is_some_and(|v| v != col.len()));
                total_hits += hits;
                widths |= mask;
            }
        };
        for (alpha, period) in [(2usize, 10usize), (3, 7)] {
            for mut seed in 0..alpha.pow(period as u32) {
                let mut x = [0u8; 10];
                let mark = seed % 277;
                for b in &mut x[..period] {
                    *b = ((seed % alpha) * (255 / (alpha - 1))) as u8;
                    seed /= alpha;
                }
                let col: Vec<_> = (0..277 + mark)
                    .map(|i| if i % 51 == 0 { 128 } else { x[i % period] })
                    .collect();
                run(&col, mark, 900_000);
            }
        }
        // Construct both ordinary and thick paths. A fixed input stream,
        // independent of block output and any cost measurements.
        let mut seed = 0x5863_0112_03c1_feb9u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        for i in 0..2200 {
            let size = 1000 + next() % 7200;
            let mut col = Vec::with_capacity(size + 256);
            let letters = [2, 3, 5, 8, 16, 256][i % 6];
            while col.len() < size {
                let a = (next() % letters) as u8;
                let wlen = if next() % 5 < 3 {
                    1 + next() % 4
                } else {
                    17 + next() % 92
                };
                col.resize(col.len() + wlen, a);
            }
            let mark = next() % size;
            run(&col, mark, [4, 8, 16, 32][i % 4]);
        }
        eprintln!("stable columns 5411 built {built} accepted {accepted} changed {changed} hits {total_hits} widths {widths}");
        assert!(built >= 3211 && accepted > 0 && accepted < built && changed > 0 && total_hits > 0);
        assert_eq!(widths, 0x3f);
    }
}
