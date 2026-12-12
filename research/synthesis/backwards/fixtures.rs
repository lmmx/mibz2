// In the confirm build, backward also audits the entire relation for
// tiny tables before declining admission to the segmented writer.
#[cfg(confirm)]
pub fn fixtures() {
    let mut trial = Kernel::default();
    let mut control = Kernel::default();
    let (mut out, mut gold) = (Vec::new(), Vec::new());
    let mut tests = 0;
    let mut used = 0;
    let mut check_column = |last: &[u8], p: usize| {
        let mut records = Vec::<u16>::new();
        for &c in last {
            if let Some(x) = records.last_mut() {
                if *x >> 8 == c as u16 && *x & 255 < 127 {
                    *x += 1;
                    continue;
                }
            }
            records.push((c as u16) << 8 | 1);
        }
        let n = last.len();
        let p = p as u32;
        tests += 1;
        if trial
            .backward(&records, n, p, Cap::NONE, &mut out)
            .is_some()
        {
            used += 1;
            // The original construction and writer on the same column
            // with QUEUE=false (no alternative construction in this arm).
            control
                .try_run_with::<true, false>(&records, true, n, p, LIMIT, Cap::NONE, &mut gold)
                .unwrap();
            assert_eq!(out, gold);
        }
    };
    for (k, bound) in [(2u32, 10), (3, 7)] {
        for n in 1..=bound {
            let mut last = vec![0; n];
            for mut code in 0..k.pow(n as u32) {
                for a in &mut last {
                    *a = (code % k) as u8;
                    code /= k;
                }
                for p in 0..n {
                    check_column(&last, p);
                }
            }
        }
    }
    let mut state = 1u32;
    let mut random = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for _ in 0..128 {
        let mut last = Vec::new();
        for j in 0..160 {
            let size = if j % 23 == 0 {
                [16, 17, 126, 127, 128, 254, 255, 509][random() as usize % 8]
            } else {
                (random() % 5 + 1) as usize
            };
            last.resize(last.len() + size, random() as u8);
        }
        for p in [0, 15, last.len() - 1, random() as usize % last.len()] {
            check_column(&last, p);
        }
        // A guaranteed primitive column with n-1 identical letters.
        last.fill(1);
        last[0] = 2;
        check_column(&last, 1);
        // A guaranteed primitive rotation with many slots.
        last.clear();
        for j in 1..=201 {
            last.push(j as u8);
        }
        last.push(0);
        check_column(&last, 0);
    }
    println!("{tests} columns and marks, {used} segmented admissions");
    assert!(used >= 128);
}
