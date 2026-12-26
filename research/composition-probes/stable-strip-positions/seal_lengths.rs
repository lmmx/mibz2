// In the diagnostic, compare four constructions. The normal old
// and new start from the same initialized edges. The two extra
// calls start with no retained edge length at all.
        old.edges.clone_from(&self.edges);
        let mut cold = Self::default();
        cold.rle_meta.enabled = self.rle_meta.enabled;
        let mut cold_new = Self::default();
        cold_new.rle_meta.enabled = self.rle_meta.enabled;
        let mut a = out.to_vec();
        let mut b = out.to_vec();
        let before = cold.seal_trial::<false>(r, &mut a, avx2);
        let cold_table = TABLE_ROOM.get();
        SEAL_VISITS.set([0; 4]);
        let after = cold_new.seal_trial::<true>(r, &mut b, avx2);
        assert_eq!(cold_table, TABLE_ROOM.get());
        assert_eq!(a,b);
        assert_eq!(format!("{before:?}"),format!("{after:?}"));
        if before.is_some() {
            let n = r.m as usize;
            assert_eq!(cold.edges[..n], cold_new.edges[..n]);
            assert!(cold.bands.iter().map(|v| v.0).eq(cold_new.bands.iter().map(|v| v.0)));
            assert_eq!(cold.spelling, cold_new.spelling);
            assert_eq!(cold.lens, cold_new.lens);
            assert_eq!(cold.inline16, cold_new.inline16);
            let (l,r) = (&cold.rle_meta,&cold_new.rle_meta);
            assert_eq!(l.enabled,r.enabled);
            assert_eq!(l.valid,r.valid);
            assert_eq!(l.raw_mass,r.raw_mass);
            assert_eq!(l.first,r.first);
            assert_eq!(l.ret_start,r.ret_start);
            assert_eq!(l.aa_band_starts,r.aa_band_starts);
            assert!(l.aa_bands.is_empty() && r.aa_bands.is_empty());
            assert_eq!(l.suffix_bands,r.suffix_bands);
            assert_eq!(l.interior_bands,r.interior_bands);
        }
// SECOND
        let warm_table = TABLE_ROOM.get();
        if let (Some((_,_,bits)), Some((_,_,old_bits))) = (before, expected) {
            assert_eq!(bits, old_bits);
            let n = r.m as usize;
            let (p,q) = (&cold.edges[..n], &old.edges[..n]);
            if p!=q {
                let (header,small)=cold_table;
                let (head,large)=warm_table;
                assert!(header==head && header<1024 && small<1024 && large>=1024);
                let mask=(1u32<<bits)-1;
                fn spelled(k:&Kernel, code:u32)->&[u8] {
                    let i=code as usize;
                    match k.lens[i] {
                        LONG => long_word(&k.inline16[i], &k.spelling),
                        len => &k.inline16[i][..len as usize],
                    }
                }
                let mut diff=0;
                for (&x,&y) in p.iter().zip(q) {
                    assert_eq!(x&mask,y&mask);
                    assert_eq!(spelled(&cold,x>>bits),spelled(&old,y>>bits));
                    diff+=usize::from(x!=y);
                }
                eprintln!("warm_seal {} {} {} {} {} {}",r.n,n,header,small,large,diff);
                if !PRINTED.replace(true) {
                    eprintln!("initial_old_cold {p:?}");
                    eprintln!("initial_old_warm {q:?}");
                }
            }
        } else {
            assert_eq!(before.is_none(),expected.is_none());
        }
// THIRD
thread_local! {
    static TABLE_ROOM: std::cell::Cell<(usize,usize)> = const { std::cell::Cell::new((0,0)) };
    static PRINTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
