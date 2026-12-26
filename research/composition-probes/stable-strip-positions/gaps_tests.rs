// Test-only stable strip permutations with independently chosen positive gaps.
#[cfg(test)]
mod rank_prefix_tests_gaps {
    #![forbid(unsafe_code)]
    use super::*;

    fn sample(g: &[u32], i: &[u32], w: &[u32], labels: &[usize], extra: usize) -> (bool, u32) {
        let s = w.len();
        assert_eq!((g.len(), i.len(), labels.len()), (s + 1, s + 1, s));
        let m = g.iter().sum::<u32>();
        assert_eq!(i.iter().sum::<u32>(), m);
        let n = m + w.iter().sum::<u32>();
        assert!(n <= 900000 && m > 0 && s * 3 + 3 <= 65536);
        let mut thin = [0; 256];
        let mut thick = [0; 256];
        let mut rows = [0; 256];
        let mut order = (0..s).collect::<Vec<_>>();
        order.sort_by_key(|&k| labels[k]);
        let mut words = vec![0; 3 * s];
        let mut from = 0;
        for t in 0..s {
            from += g[t];
            words[3 * t] = from;
            words[3 * t + 2] = (w[t] << 8) | labels[t] as u32;
            from += w[t];
            let k = order[t];
            let c = labels[k];
            thin[c] += i[t];
            thick[c] += 1;
            words[3 * k + 1] = thin[c];
            rows[c] += i[t] + w[k];
        }
        thin[255] += i[s];
        rows[255] += i[s];
        let mut meta = RleMeta::default();
        meta.first = crate::open::starts(rows);
        let size = 4 * (3 * s + 3);
        let mut a = vec![0x9bcd5555; size + extra];
        let mut old = vec![u32::MAX; size];
        let mut pairs = vec![u32::MAX; 2 * s];
        let mut hdr = vec![0x4accbada; 5 * s];
        let mut ret = [u32::MAX; 257];
        let (before, guard) = rank_nodes_from_edges(
            s,
            n,
            m,
            &thin,
            &thick,
            &words,
            &mut pairs,
            &mut old,
            65536,
            Some(Starts::new(&meta.first, &mut ret)),
        );
        let attempt = project_gaps(
            s, n, m, &thin, &thick, &words, &mut hdr, &mut a, 65536, &mut meta,
        );
        // Repeat over the dirty header and all partially installed cells.
        let (after, check, skip) = position_nodes(
            s, n, m, &thin, &thick, &words, &mut hdr, &mut a, 65536, &mut meta,
        );
        assert_eq!(guard, check);
        assert_eq!(ret, meta.ret_start);
        assert!(after <= before);
        let result = verify_projection(
            &a[..4 * after as usize],
            &old[..4 * before as usize],
            n,
            m,
            skip,
        );
        assert!(result.0 < after as usize && result.2 <= super::super::CERTIFIED_WIDTH);
        if let Some(expected) = attempt {
            assert_eq!((after, check, skip), expected);
        } else {
            assert_eq!((after, skip), (before, 0));
            assert_eq!(&a[..4 * after as usize], &old[..4 * before as usize]);
        }
        (attempt.is_some(), skip)
    }

    fn gaps(length: usize, total: u32) -> Vec<Vec<u32>> {
        if length == 1 {
            return vec![vec![total]];
        }
        let mut result = Vec::new();
        for x in 0..=total {
            for mut v in gaps(length - 1, total - x) {
                v.push(x);
                result.push(v);
            }
        }
        result
    }

    #[test]
    fn small_positive_orders_and_disconnected_cycles() {
        let mut cases = 0;
        let mut empty = 0;
        let mut hits = 0;
        for s in 1..=3 {
            let w = vec![16; s];
            for m in 1..=5 {
                let sets = gaps(s + 1, m);
                for g in &sets {
                    for i in &sets {
                        for labels in [
                            vec![0; s],
                            (0..s).rev().collect(),
                            (0..s).map(|k| k % 2 * 255).collect(),
                        ] {
                            let (ok, skip) = sample(g, i, &w, &labels, 2 * (s + 1));
                            cases += 1;
                            hits += usize::from(skip > 0);
                            empty += usize::from(!ok);
                        }
                    }
                }
            }
        }
        assert!(hits > 0 && cases > 10000);
        eprintln!("tiny orders {cases} hits {hits} recoveries {empty}");
    }

    #[test]
    fn tails_and_width_recovery() {
        let room = 1024;
        let caller = |g: &[u32], i: &[u32], w: &[u32]| sample(g, i, w, &vec![2; w.len()], room);
        let full = [1, 7, 3, 2];
        let (ok, h) = caller(&full, &full, &[16, 17, 18]);
        assert!(ok && h >= 10);
        // Last success closed by end, adjacent positive entries that
        // skip zero gaps, and a cursor that advances beyond the last G.
        for seq in [[1, 3, 0, 5, 10], [1, 3, 9, 5, 0], [1, 0, 20, 0, 3]] {
            let (ok, z) = caller(&seq, &seq, &[17; 4]);
            assert!(ok && z > 0);
            let mut rev = seq;
            rev.reverse();
            caller(&seq, &rev, &[16, 80, 200, 512]);
        }
        for (g, i, w) in [
            ([1, 20000, 20000, 1], [1, 20000, 20000, 1], [16; 3]),
            ([1, 40000, 5, 1], [1, 20000, 20005, 1], [16; 3]),
            ([1, 20000, 20005, 1], [1, 40000, 5, 1], [16; 3]),
            ([1, 2, 3, 4], [1, 2, 3, 4], [17, 65536, 71]),
        ] {
            assert_eq!(caller(&g, &i, &w), (false, 0));
        }
        assert_eq!(caller(&[11], &[11], &[]), (false, 0));
        for extra in 0..=8 {
            sample(&full, &full, &[16, 17, 18], &[0; 3], extra);
        }
    }

    #[test]
    fn final_narrow_id_and_dirty_room() {
        let s = 21844;
        let w = vec![16; s];
        let labels = (0..s).map(|i| i % 4).collect::<Vec<_>>();
        let mut g = vec![1; s + 1];
        g[0] = 2;
        let mut i = g.clone();
        i.reverse();
        for extra in [0, 2 * (s + 1)] {
            sample(&g, &i, &w, &labels, extra);
        }
    }
}
