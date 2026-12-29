    assert!(removed<n);
    let mut sets=[vec![false;last as usize+1],vec![false;last as usize+1]];
    for side in 0..2 {
        let mut v=0;
        let mut sum=0;
        loop {
            let u=(a[4*v+side]>>16) as usize;
            assert_eq!(v,a[4*u+side] as u16 as usize);
            if u==0 {break;}
            assert!(!std::mem::replace(&mut sets[side][u],true));
            assert!((1..=32768).contains(&a[4*u+2]));
            let (p,k)=tape.get(a[4*u+3]);
            assert!(p+k<=tape.stop);
            sum+=a[4*u+2];
            v=u;
        }
        assert_eq!(sum,m+n-removed);
    }
    assert_eq!(sets[0],sets[1]);
    eprintln!("cut,{m},{ns},{},{folded},{mass}",ns-spare);
