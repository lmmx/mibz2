// Run inside the same module as the implementation in a temporary test build.
#[cfg(test)]
#[test]
fn order_every_cut(){
    fn init<'a,'b>(a:&'a mut[u32],v:&'b mut[u8],w:&[u32],b:&[u32],mask:u32)->FlatSliceElim<'a,'b,Narrow>{
        let mut e=FlatSliceElim::<Narrow>{
            a,tape:FlatSlice::create(v).unwrap(),nodes:0,_links:std::marker::PhantomData,
        };
        e.node(0,0);
        let mut aa=(0,0);
        let mut bb=(0,0);
        for (i,&width) in w.iter().enumerate(){
            let id=e.node(width,if (mask>>i)&1==0{flat_atom(i as u8)}else{0});
            e.append_to(&mut aa,id,0);
        }
        for &item in b {e.append_to(&mut bb,item,1);}
        e.close(0,(0,0),aa);
        e.close(1,(0,0),bb);
        e
    }
    fn compare(l:&FlatSliceElim<'_,'_,Narrow>,r:&FlatSliceElim<'_,'_,Narrow>){
        for side in 0..2{
            let mut id=0;
            let mut count=0;
            loop{
                assert_eq!(l.a[4*id as usize+side],r.a[4*id as usize+side]);
                if id!=0{
                    assert_eq!(l.width(id),r.width(id));
                    let (p,s)=l.tape.get(l.word(id));
                    let (q,t)=r.tape.get(r.word(id));
                    assert_eq!(l.tape.bytes(p,s),r.tape.bytes(q,t));
                }
                id=Narrow::next(l.a,id,side);
                if id==0{break}
                count+=1;
                assert!(count<l.nodes);
            }
        }
    }
    fn visit(b:&mut[u32],i:usize,c:&mut[usize;2]){
        let k=b.len();
        if i<k{
            for j in i..k{
                b.swap(i,j);
                visit(b,i+1,c);
                b.swap(i,j);
            }
            return
        }
        let d=if k<=5{3u32}else{2};
        let mut a=[0x5555aaaa;28];
        let mut u=[0u32;28];
        let mut buf=[0u8;4608];
        let mut v=[123u8;4608];
        for code in 0..d.pow(k as u32){
            let mut w=[0u32;6];
            let mut z=code;
            for x in &mut w[..k]{*x=1+z%d;z/=d;}
            let mut left=w.iter().sum::<u32>();
            let mut cut=0;
            // Recreate from the start for each reachable cut. This
            // exercises in-loop register dependencies and final flush.
            c[0]+=1;
            let mut l=init(&mut a,&mut buf,&w[..k],b,code);
            while left!=0{
                let x=Narrow::prev(l.a,0,0);
                let y=Narrow::prev(l.a,0,1);
                let mut part=l.width(x).min(l.width(y));
                cut+=part;
                left-=part;
                let mut steps=0;
                l.eliminate::<false>(&mut part,&mut steps);
                assert_eq!(steps,1);
                let mut r=init(&mut u,&mut v,&w[..k],b,code);
                let mut n=cut;
                let mut taken=0;
                r.ordered_reduce(&mut n,&mut taken);
                assert!(!r.tape.failed&&n==0);
                compare(&l,&r);
                c[1]+=1;
            }
        }
    }
    let mut c=[0;2];
    for n in 1..=6{
        let mut b=(1..=n).collect::<Vec<_>>();
        visit(&mut b,0,&mut c);
    }
    assert_eq!(c,[77367,610339]);
    eprintln!("Eager-list comparisons {c:?}");
}

