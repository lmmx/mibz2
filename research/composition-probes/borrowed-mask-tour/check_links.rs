fn next_order(p: &mut [u32]) -> bool {
    let Some(i) = (1..p.len()).rev().find(|&i| p[i-1] < p[i]) else { return false; };
    let j = (i..p.len()).rev().find(|&j| p[i-1] < p[j]).unwrap();
    p.swap(i-1,j);
    p[i..].reverse();
    true
}
fn state<'a>(a: &'a mut [u32], v: &'a mut [u8], n: usize) -> FlatSliceElim<'a,'a,Narrow> {
    FlatSliceElim {
        a,
        tape: FlatSlice::create(v).unwrap(),
        nodes: n as u32 + 1,
        _links: std::marker::PhantomData,
    }
}
fn check<const M: bool>(s: &FlatSliceElim<Narrow>, init: &[u32], count: usize, rows: u32,
                         cap: usize, a: &mut [u32], v: &mut [u8]) {
    let n = s.nodes as usize - 1;
    a[..init.len()].copy_from_slice(init);
    let mut c = state(a,v,n);
    let steps = c.holes::<true,M>(rows,cap);
    assert_eq!(count,steps);
    assert_eq!(c.tape.failed,s.tape.failed);
    let top = s.tape.stop;
    assert_eq!(top,c.tape.stop);
    assert_eq!(&s.tape.v[..top],&c.tape.v[..top]);
    // Check all live widths, handles and four links in both directions,
    // including the restored sentinel and the first and last nodes.
    for d in 0..2 {
        let mut cur = 0;
        for _ in 0..=n {
            let j = 4*cur;
            assert_eq!(&s.a[j..j+4],&c.a[j..j+4]);
            cur = (s.a[j+d] >> 16) as usize;
            if cur == 0 {break;}
        }
        assert_eq!(cur,0);
    }
}
fn main() {
    let (mut a,mut v) = (vec![0;65536],vec![0;8192]);
    let (mut b,mut w) = (vec![0;65536],vec![0;8192]);
    let mut prefixes = 0usize;
    let mut cases = 0usize;
    let mut init=[0;24];
    for n in 1..=5 {
        let len = 4*(n+1);
        let mut p: Vec<u32> = (1..=n as u32).collect();
        loop {
            for mut code in 0..3usize.pow(n as u32) {
                let mut rows=0;
                for i in 1..=n {
                    let width = (code%3+1) as u32;
                    code/=3;
                    init[4*i+2]=width;
                    init[4*i+3]=if (width+i as u32)%3==0 {0} else { flat_atom(i as u8) };
                    rows+=width;
                }
                for (side,q) in [(0,(1..=n as u32).collect::<Vec<_>>()),(1,p.clone())] {
                    let mut cur=0;
                    for id in q.into_iter().chain([0]) {
                        Narrow::set_next(&mut init,cur,side,id);
                        Narrow::set_prev(&mut init,id,side,cur);
                        cur=id;
                    }
                }
                cases+=1;
                for cap in 1..=rows as usize {
                    a[..len].copy_from_slice(&init[..len]);
                    let mut s=state(&mut a,&mut v,n);
                    let (mut count,mut left)=(0,rows);
                    s.eliminate::<false>(cap,&mut left,&mut count);
                    check::<false>(&s,&init[..len],count,rows,cap,&mut b,&mut w);
                    check::<true>(&s,&init[..len],count,rows,cap,&mut b,&mut w);
                    prefixes+=1;
                    if left==0 {break;}
                }
            }
            if !next_order(&mut p) {break;}
        }
    }
    println!("{cases} order-width cases, {prefixes} prefixes x 2 splice schedules");
}
