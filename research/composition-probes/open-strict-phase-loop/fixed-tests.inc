
#[cfg(test)]
#[test]
fn strict_fixed_join_boundaries() {
    fn direction<const SIDE: usize>() {
        let mut arena = vec![0; 65536];
        let mut e = Elim::<Narrow> { a: &mut arena, base: 0, top: 0, nodes: 0, _links: std::marker::PhantomData };
        let mut handles = vec![0, literal(0), literal(255)];
        let mut h = 0;
        for n in 1..=1024 {
            h = e.join(h, literal((n % 256) as u8));
            if [14,15,16,1022,1023,1024].contains(&n) { handles.push(h); }
        }
        let top = e.top;
        for &fixed in &handles {
            let mut a = arena.clone();
            let mut b = arena.clone();
            let mut scalar = Elim::<Narrow> { a: &mut a, base: 0, top, nodes: 0, _links: std::marker::PhantomData };
            let mut prepared = Elim::<Narrow> { a: &mut b, base: 0, top, nodes: 0, _links: std::marker::PhantomData };
            let id = fixed & ID_MASK;
            let tag = fixed >> ID_BITS;
            let len = if tag < SATURATED { tag } else { prepared.len(id) };
            let mut payload = None;
            for &v in handles.iter().cycle().take(3*handles.len()) {
                let expected = if SIDE == 1 { scalar.join(fixed,v) } else { scalar.join(v,fixed) };
                let actual = prepared.join_fixed::<SIDE>(fixed,id,len,&mut payload,v);
                assert_eq!(actual,expected);
                assert_eq!(scalar.top,prepared.top);
                assert_eq!(scalar.a,prepared.a);
            }
        }
    }
    direction::<0>();
    direction::<1>();
}
