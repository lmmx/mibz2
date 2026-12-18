#[inline(never)]
fn trial<const MODE: usize>(
    blocks: &[Compact],
    truth: &[Vec<u8>],
    k: Kernels,
    reps: usize,
) -> usize {
    let mut size = 0;
    for _ in 0..reps {
        let mut out = Vec::new();
        let mut counts = [0; 256];
        for (b, t) in opaque(blocks).iter().zip(truth) {
            size += mtf::measure::<MODE>(b, t, &mut out, &mut counts, k).unwrap();
            opaque((&out, &counts));
        }
    }
    size
}
fn main() {
    let a = std::env::args().collect::<Vec<_>>();
    let train = a[2] == "train";
    assert!(train || a[2] == "hold");
    assert!(is_x86_feature_detected!("avx2") && is_x86_feature_detected!("bmi2"));
    let input = std::fs::read(&a[1]).unwrap();
    let blocks = load_dense(&input, if train { 4 } else { usize::MAX });
    let blocks = &blocks[if train { 0 } else { 4 }..];
    let k = Kernels::detect();
    let mut truth = Vec::new();
    let mut size = 0;
    for b in blocks {
        let mut ll = Vec::new();
        let mut out = Vec::new();
        let mut ct = [0; 256];
        let mut actual = [0; 256];
        let n = mtf::mtf_compact(b, &mut ll, &mut ct, k).unwrap();
        assert_eq!(mtf::measure::<1>(b, &ll, &mut out, &mut actual, k), Ok(n));
        assert!(out == ll && ct == actual);
        assert_eq!(mtf::measure::<2>(b, &ll, &mut out, &mut actual, k), Ok(n));
        assert!(out == ll && ct == actual);
        truth.push(ll);
        size += n;
    }
    assert!(size > 0);
    eprintln!("{} blocks {size} bytes all exact", blocks.len());
    let orders = [
        [0, 1, 2],
        [2, 1, 0],
        [1, 2, 0],
        [0, 2, 1],
        [2, 0, 1],
        [1, 0, 2],
    ];
    let (rounds, reps) = if train { (9, 3) } else { (15, 1) };
    let mut seed = 783954127u64;
    for r in 0..=rounds {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        for mode in orders[seed as usize % 6] {
            let c = ns_cpu();
            let w = std::time::Instant::now();
            let n = match mode {
                0 => trial::<0>(blocks, &truth, k, reps),
                1 => trial::<1>(blocks, &truth, k, reps),
                _ => trial::<2>(blocks, &truth, k, reps),
            };
            let wall = w.elapsed().as_nanos();
            let cpu = ns_cpu() - c;
            assert_eq!(n, size * reps);
            println!("{r} {mode} {cpu} {wall}");
        }
    }
}
