impl Example {
    fn compare_nodes(&self) {
        let n = self.strips.len() / 3;
        let mut img = vec![u32::MAX; 2 * n];
        let first = crate::open::starts(self.rows);
        let mut a = vec![u32::MAX; 12 * n + 12];
        let mut b = vec![0xaaaa_aaaa; 12 * n + 12];
        let (mut start, mut actual) = ([0u32; 257], [u32::MAX; 257]);
        let old = retained::rank_nodes_from_edges(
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
        let got = retained::local_nodes(
            n,
            self.n,
            self.m,
            &self.thin,
            &self.thick,
            &self.strips,
            &mut b,
            4096,
            Some(retained::Starts::new(&first, &mut actual)),
        );
        assert_eq!(old, (got.0, got.1));
        assert_eq!(start, actual);
        local_check(&a, old.0, &b, got.2, 4096);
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
    assert!(
        k.induced_borrowed(
            &ex.strips,
            ex.n,
            ex.m,
            &ex.thin,
            &ex.thick,
            &mut Counts::default(),
            &mut []
        )
        .is_none()
    );
    assert_eq!(ex.strips, saved);
    ex.push(7, false, 17);
    assert!(
        k.induced_borrowed(
            &ex.strips,
            ex.n,
            ex.m,
            &ex.thin,
            &ex.thick,
            &mut Counts::default(),
            &mut [0; 8192]
        )
        .is_none()
    );
}

#[test]
fn awkward_seams() {
    for strips in [1, 2, 3, 196, 204, 205, 206, 4095, 21844] {
        for mode in 0..12 {
            let mut ex = Example::new();
            ex.push(0, true, if mode % 2 == 1 { 32768 } else { 1 });
            for k in 0..strips {
                let c = [255, 1, 129, 254, 3, 129, 244][k % 7];
                if k % 19 == 0 {
                    ex.push(2, true, 3);
                }
                if k % 4 == mode % 4 {
                    ex.push(c, true, 1);
                }
                ex.push(c, false, (k % 5 + 1) as u32);
                if mode >= 4 {
                    ex.push(c, true, 2);
                }
                if mode >= 8 {
                    ex.push(128, true, 5);
                }
            }
            if mode % 3 > 0 {
                ex.push(255, true, 16);
            }
            ex.compare_nodes();
        }
    }
}

#[test]
#[should_panic]
fn decreasing_cursor() {
    let mut ex = Example::new();
    ex.push(1, true, 2);
    ex.push(1, false, 20);
    ex.push(1, true, 7);
    ex.push(1, false, 20);
    ex.strips[4] = 0;
    retained::local_nodes(
        2,
        ex.n,
        ex.m,
        &ex.thin,
        &ex.thick,
        &ex.strips,
        &mut [0u32; 36],
        4096,
        None,
    );
}
