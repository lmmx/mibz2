
// Inject into joined/closed.rs in a disposable test tree only.
#[test]
fn continuation_capacity_and_last_partial_batch() {
    let k = on().expect("test requires the joined kernel");
    let mut rng = Rng(0x953fd751);
    let mut count = 0;
    for level in [1u32, 3, 4, 5, 9] {
        let mut x = Shut(closed(|| Pair::of(k, level)));
        // A literal and RUNB, RUNA, RUNA, RUNA give exactly 17 rows.
        // These are maximum-density strips. The leading digits give 32.
        let limit = (level as usize * 100_000 - 32) / 17;
        let narrow = (1 << 16) / 3 - 1;
        for n in [
            409,
            410,
            narrow - 2,
            narrow - 1,
            narrow,
            narrow + 4,
            narrow + 5,
            narrow + 513,
            limit - 1,
            limit,
        ] {
            if n > limit {
                continue;
            }
            let mut syms = vec![1, 0, 0, 0, 0];
            syms.extend([2u16, 1, 0, 0, 0].repeat(n));
            // Split at the very beginning, either side of boundaries,
            // within the last run and at the end. Check both vector paths,
            // forced scalar fallback and the shipped implementation.
            let end = 32 + 17 * n;
            for p in [0, 13, 32 + 17 * (n / 2) + 2, end - 2, end - 1] {
                let d = encoded(&mut rng, p, 3, &syms);
                let label = format!("level {level} n {n} p {p}");
                let [read, _, taken] = x.check(&label, &d);
                assert!(read, "{label}");
                if n > narrow + 4 {
                    assert!(!taken, "{label}");
                } else if n == narrow - 2 {
                    assert!(taken, "{label}");
                }
                x.0.bounded_strips(false);
                assert_eq!(x.check(&label, &d), [true, false, taken], "{label}");
                x.0.bounded_strips(true);
                count += 2;
            }
        }
    }
    assert_eq!(count, 380);
    println!("{count} edge cases including scalar fallbacks");
}
