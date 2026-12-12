#[cfg(confirm)]
fn check(records: &[u16], n: usize, p: u32, k: &Kernel, f: &First, bits: u32, mark: u32) {
    // Independent on the full permutation, checked from every retained
    // start (including those outside the marked cycle).
    let mut last = Vec::with_capacity(n);
    for &rec in records {
        last.resize(last.len() + usize::from(rec & 255), (rec >> 8) as u8);
    }
    assert_eq!(last.len(), n);
    let mut c = [0; 256];
    for &a in &last {
        c[a as usize] += 1;
    }
    let mut x = starts(c);
    let mut psi = vec![0; n];
    for (i, &a) in last.iter().enumerate() {
        psi[x[a as usize] as usize] = i;
        x[a as usize] += 1;
    }
    let mut selected = vec![false; n];
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && last[i] == last[j] {
            j += 1;
        }
        if j - i <= LIMIT as usize {
            selected[i..j].fill(true);
        }
        i = j;
    }
    selected[p as usize] = true;
    let q: Vec<_> = psi.iter().copied().filter(|&s| selected[s]).collect();
    assert_eq!(q.len(), f.m as usize);
    assert_eq!(q[mark as usize], p as usize);
    let mask = (1 << bits) - 1;
    for (t, &end) in q.iter().enumerate() {
        let e = k.edges[t];
        let a = (e >> bits) as usize;
        let len = k.lens[a];
        let w = if len == LONG {
            long_word(&k.inline16[a], &k.spelling)
        } else {
            &k.inline16[a][..len as usize]
        };
        assert!(!w.is_empty());
        let mut i = q[(e & mask) as usize];
        for (j, &b) in w.iter().enumerate() {
            assert_eq!(selected[i], j == 0);
            i = psi[i];
            assert_eq!(last[i], b);
        }
        assert_eq!(i, end);
    }
}
