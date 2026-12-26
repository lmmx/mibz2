    let mut orig_a = vec![0xddeeffcc; a.len()];
    let mut orig_h = vec![0xcafebeef; hdr.len()];
    let mut context = meta.clone();
    let expected = independent_h81::project_gaps(
        ns,n,m,thin,thick,strips_raw,&mut orig_h,&mut orig_a,tape_limit,&mut context
    );
    let actual = project_gaps(ns,n,m,thin,thick,strips_raw,hdr,a,tape_limit,meta);
    assert_eq!(expected,actual,"width, node count, removed mass and refusal");
    if let Some(triple) = actual {
        let live = triple.0 as usize;
        let mut rename = (0..live).collect::<Vec<_>>();
        let raw = strips_raw.as_chunks::<3>().0;
        let base = crate::open::starts(*thin);
        let mut order = (0..ns).collect::<Vec<_>>();
        order.sort_by_key(|&j| raw[j][2] & 255);
        for (k,j) in order.into_iter().enumerate() {
            rename[j+1] = k+1;
            let [x,t,wb] = raw[j];
            let rank = base[(wb & 255) as usize] + t;
            let new_y = hdr[2*k];
            assert_eq!(hdr[2*k+1] as usize, j);
            assert_eq!(&orig_h[4*k..4*k+4], &[rank,new_y,x,wb>>8]);
        }
        for old in 0..live {
            let k = rename[old];
            for side in 0..2 {
                let word = orig_a[4*old+side];
                let low = rename[(word & 65535) as usize] as u32;
                let high = rename[(word >> 16) as usize] as u32;
                assert_eq!(a[4*k+side], low | (high << 16), "H81 half links at {old}:{k}:{side}");
            }
            assert_eq!(&a[4*k+2..4*k+4], &orig_a[4*old+2..4*old+4]);
        }
        assert_eq!(meta.ret_start,context.ret_start);
        assert_eq!(meta.positioned,context.positioned);
        assert_eq!(meta.hits,context.hits);
        return triple;
    }
