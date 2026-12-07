// Included inside the pinned open module in a temporary copy only.
fn check_routing(
    kernel: &Kernel, records: &[u16], n: usize, p: u32, limit: u32, m: usize, bits: u32,
) {
    let mut last = Vec::with_capacity(n);
    let mut kept = vec![false; n];
    each_run(records, p, limit, |byte, x, width, retain| {
        assert_eq!(last.len(), x as usize);
        last.resize(last.len() + width as usize, byte);
        if retain { kept[x as usize..(x + width) as usize].fill(true); }
    });
    assert_eq!(last.len(), n);
    let mut counts = [0u32; 256];
    for &c in &last { counts[c as usize] += 1; }
    let mut write = starts(counts);
    let mut next = vec![0; n];
    for (i, &c) in last.iter().enumerate() {
        next[write[c as usize] as usize] = i;
        write[c as usize] += 1;
    }
    let mut ranks = vec![usize::MAX; n];
    let mut index = 0;
    for (x, &retain) in kept.iter().enumerate() {
        if retain { ranks[x] = index; index += 1; }
    }
    assert_eq!(index, m);
    let mut visits = 0;
    for (x, &rank) in ranks.iter().enumerate() {
        if rank == usize::MAX { continue; }
        let edge = kernel.edges[rank];
        let code = (edge >> bits) as usize;
        let size = kernel.lens[code];
        let word: &[u8] = if size == LONG {
            long_word(&kernel.inline16[code], &kernel.spelling)
        } else {
            &kernel.inline16[code][..size as usize]
        };
        assert!(!word.is_empty());
        let mut y = x;
        for (i, &c) in word.iter().enumerate() {
            y = next[y];
            assert_eq!(last[y], c);
            assert_eq!(kept[y], i + 1 == word.len());
        }
        assert_eq!((edge & ((1 << bits) - 1)) as usize, ranks[y]);
        visits += word.len();
    }
    assert_eq!(visits, n);
}
