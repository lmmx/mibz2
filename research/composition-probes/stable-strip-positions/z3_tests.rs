impl Example {
    fn compare_nodes(&self) {
        let n = self.strips.len() / 3;
        let mut img = vec![u32::MAX; 2 * n];
        let mut trial = vec![0xcccc_cccc; 2 * n];
        let first = crate::open::starts(self.rows);
        let (mut a, mut b) = (vec![u32::MAX; 12 * n + 12], vec![0xaaaa_aaaa; 12 * n + 12]);
        let (mut start, mut actual) = ([0u32; 257], [u32::MAX; 257]);
        let expected = retained::rank_nodes_from_edges(
            n,
            self.n,
            self.m,
            &self.thin,
            &self.thick,
            &self.strips,
            &mut img,
            &mut a,
            4096,
            Some(retained::Starts::new(&first, &mut start)),
        );
        let got = retained::provisional_nodes(
            n,
            self.n,
            self.m,
            &self.thin,
            &self.thick,
            &self.strips,
            &mut trial,
            &mut b,
            4096,
            Some(retained::Starts::new(&first, &mut actual)),
        );
        assert_eq!(expected, got);
        assert_eq!(start, actual);
        assert_eq!(img, trial);
        let end = 4 * got.0 as usize;
        assert!(a[..end] == b[..end]);
        for node in b[..end].chunks_exact(4) {
            assert!((node[3] & FLAT_MASK) <= 4096);
            for link in &node[..2] {
                assert!(link >> 16 < got.0 && (link & 65535) < got.0);
            }
        }
    }
}

#[test]
fn maximum_and_empty() {
    let mut ex = Example::new();
    ex.push(0, true, 1);
    ex.compare_nodes();
    for _ in 0..21844 {
        ex.push(0, false, 17);
        ex.push(0, true, 1);
    }
    // 2s+1 domain nodes and s+1 image terminals.
    assert_eq!(ex.strips.len(), 3 * 21844);
    ex.compare_nodes();
    let mut k = Kernel::default();
    k.edges.resize(17 * 21844 + 12, u32::MAX);
    let saved = ex.strips.clone();
    assert!(k
        .induced_borrowed(
            &ex.strips,
            ex.n,
            ex.m,
            &ex.thin,
            &ex.thick,
            &mut Counts::default(),
            &mut []
        )
        .is_none());
    assert_eq!(ex.strips, saved);
    ex.push(7, false, 17);
    assert!(k
        .induced_borrowed(
            &ex.strips,
            ex.n,
            ex.m,
            &ex.thin,
            &ex.thick,
            &mut Counts::default(),
            &mut [0; 8192]
        )
        .is_none());
}

#[test]
#[should_panic(expected = "s <= domain_end")]
fn invalid_stale_id() {
    let mut ex = Example::new();
    ex.push(1, true, 2);
    ex.push(3, false, 20);
    ex.push(9, false, 20);
    ex.push(1, true, 2);
    ex.thick[3] = 0;
    let mut image = [0, u32::MAX, ex.m, u32::MAX];
    retained::provisional_nodes(
        2,
        ex.n,
        ex.m,
        &ex.thin,
        &ex.thick,
        &ex.strips,
        &mut image,
        &mut [0; 36],
        4096,
        None,
    );
}
