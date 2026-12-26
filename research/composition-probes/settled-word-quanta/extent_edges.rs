assert_eq!(std::mem::size_of::<Front>(), 136);
    for &(code, a, n) in &specifications {
        let h = &p.sq_heads[usize::from(code) - SLOTS];
        assert_eq!(h.at as usize, a);
        assert_eq!(h.rounded as usize, (n + 63) & !63);
    }
    for &id in &holes {
        let h = &p.sq_heads[id];
        assert_eq!((h.n, h.at, h.rounded), (0, 0, 0));
    }
