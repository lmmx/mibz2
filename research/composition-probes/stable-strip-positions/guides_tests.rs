
    #[test]
    fn an_earlier_trim_stays_live() {
        let a = [1, 1, 1, 128];
        let b = [128, 1, 1, 1];
        for q in [0, 1, 5, 11] {
            for (g, i) in [(&a, &b), (&b, &a)] {
                let v = sample(g, i, &[16, 17 + q, 16], &[0, 1, 0], 0);
                assert!(v.0 && v.1 > 0);
            }
        }
        for (g, i) in [([1, 2], [2, 1]), ([2, 1], [1, 2])] {
            assert_eq!(sample(&g, &i, &[16], &[7], 0), (true, 2));
        }
    }

    #[test]
    fn many_starts_and_trailing_only() {
        for s in [1, 3, 8, 64, 256, 4095, 4096, 21844] {
            let mut front = vec![0; s + 1];
            front[0] = 7;
            let mut back = vec![0; s + 1];
            back[s] = 7;
            let w = vec![16; s];
            let labels = vec![0; s];
            for (g, i) in [(&front, &back), (&back, &front), (&back, &back)] {
                assert!(sample(g, i, &w, &labels, 0).0);
            }
            front[0] = 2;
            front[s] = 5;
            assert!(sample(&front, &back, &w, &labels, 0).0);
            if s >= 3 {
                back[s] = 0;
                back[s - 1] = 7;
                assert!(sample(&back, &front, &w, &labels, 0).0);
            }
        }
        for z in [32768, 32769, 65535, 65536] {
            assert_eq!(sample(&[z, 0], &[0, z], &[16], &[1], 0).0, z == 32768);
            assert_eq!(sample(&[1, 0], &[0, 1], &[z], &[1], 0).0, z == 32768);
        }
    }

    #[test]
    fn changed_widths_and_all_small_polarities() {
        let mut count = 0;
        for s in 1..=3 {
            let w = (16..16 + s as u32).collect::<Vec<_>>();
            let rev = w.iter().copied().rev().collect::<Vec<_>>();
            for m in 1..=5 {
                let sets = gaps(s + 1, m);
                for g in &sets {
                    for i in &sets {
                        for labels in [
                            vec![0; s],
                            (0..s).rev().collect(),
                            (0..s).map(|k| (1 - k % 2) * 255).collect(),
                        ] {
                            for widths in [&w, &rev, &vec![16; s]] {
                                assert!(sample(g, i, widths, &labels, 0).0);
                                count += 1;
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(count, 52002);
    }
