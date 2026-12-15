#[test]
fn pop_all_arrows_including_small_scratch() {
    use std::sync::atomic::Ordering;
    crate::ROOM.store(true, Ordering::Relaxed);
    let mut k = Kernel::default();
    let mut cases = 0usize;
    for (base, len) in [(2usize, 10usize), (3, 6)] {
        for n in 1..=len {
            for mut z in 0..base.pow(n as u32) {
                let l: Vec<_> = (0..n)
                    .map(|_| {
                        let c = z % base;
                        z /= base;
                        c as u8
                    })
                    .collect();
                for p in 0..n {
                    for t in [0, 1, 2, 4, 16] {
                        audit::<true, true>(&mut k, &l, p, t);
                        cases += 1;
                    }
                }
            }
        }
    }
    crate::ROOM.store(false, Ordering::Relaxed);
    assert_eq!(
        cases,
        5 * ((1..=10).map(|n| n * 2usize.pow(n as u32)).sum::<usize>()
            + (1..=6).map(|n| n * 3usize.pow(n as u32)).sum::<usize>())
    );
}
