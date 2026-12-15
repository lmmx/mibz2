pub(crate) fn exercise() {
    let mut k = Kernel::default();
    let mut state = 64_891_452u64;
    let mut rnd = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as usize
    };
    let mut bytes = 0;
    let mut counts = [0; 4];
    for case in 0..312 {
        let alphabet = [2, 3, 17, 128, 256][case % 5];
        let strips = if case >= 240 {
            640
        } else {
            match case % 12 {
                0 => 27000,
                1 => 30,
                2 => 4500,
                3 => 500,
                4 => 3500,
                _ => 300 + rnd() % 3300,
            }
        };
        let mut col = Vec::new();
        let mut push = |b: usize, w: usize| {
            let mut byte = (b % alphabet) as u8;
            if col.last() == Some(&byte) {
                byte = ((byte as usize + 1) % alphabet) as u8;
            }
            col.extend(std::iter::repeat_n(byte, w.min(900000 - col.len())));
        };
        for i in 0..strips {
            let long = if case >= 240 {
                730 + rnd() % 96
            } else {
                match case % 12 {
                    0 => 17,
                    2 => 80,
                    3 if i == 51 => 34000,
                    4 => 127,
                    _ => 18 + rnd() % 210,
                }
            };
            push(rnd(), long);
            let thin = if case >= 240 {
                [7, 14, 20, 24][case % 4]
            } else {
                match case % 12 {
                    0 => 1,
                    1 => 4,
                    2 => 20,
                    4 => 9,
                    _ => rnd() % 7,
                }
            };
            for _ in 0..thin {
                let w = if case >= 240 {
                    16
                } else {
                    match case % 12 {
                        0 => 1,
                        2 => 4,
                        _ => 1 + rnd() % 9,
                    }
                };
                push(rnd(), w);
            }
        }
        let n = col.len();
        let p = match case % 6 {
            0 => 0,
            1 => 1,
            2 => n - 1,
            3 => n / 2,
            _ => rnd() % n,
        };
        let before = crate::VISITS.load(std::sync::atomic::Ordering::Relaxed);
        independent(&mut k, &col, p);
        let applied = crate::VISITS.load(std::sync::atomic::Ordering::Relaxed) > before;
        counts[applied as usize] += 1;
        if applied {
            counts[2] += n;
        }
        if applied && k.spill.cuts.len() >= 1 {
            counts[3] += 1;
        }
        bytes += n;
    }
    println!("columns rows={bytes} fallback,accepted,accepted-rows,epoch {counts:?}");
    assert!(counts[0] >= 10 && counts[1] >= 60 && counts[3] > 0);
}
