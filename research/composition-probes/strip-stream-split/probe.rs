pub fn probe(){
    use crate::{block::{CompactItem,read_item_compact},bits::Bits,runs::{front_compact,split_front}};
    use std::{hint::black_box as bb,time::Instant};
    let args:Vec<_>=std::env::args().collect();
    let data=std::fs::read(&args[1]).unwrap();
    let mut at=0;
    let mut blocks=Vec::new();
    let k=Kernels::detect();
    let mut r=Runs::default();
    let mut t=Runs::default();
    let mut a=Kernel::default();
    let mut b=Kernel::default();
    let mut x=Vec::new();
    let mut y=Vec::new();
    let mut census=[0usize;7];
    while at<data.len(){
        assert_eq!(&data[at..at+3],b"BZh");
        let level=u32::from(data[at+3]-b'0');
        let mut br=Bits::at(&data,(at+4) as u64*8);
        while let CompactItem::Block(z)=read_item_compact(&mut br,level,Default::default()).unwrap().0{
            if !crate::runs::takes_runs_compact(&z){continue;}
            let n=front_compact(&z,&mut r,k).unwrap();
            if let Some(m)=split_front(&z,&mut t,k){
                assert_eq!(m,n);
                assert_eq!(r.records().len(),t.split.records);
                assert!(records_injective(r.records()));
                let cap=OpenCells::cap(r.records().len(),n,z.orig_ptr).unwrap();
                let c=a.try_run_with::<true,true>(r.records(),true,n,z.orig_ptr,LIMIT,cap,&mut x).unwrap();
                b.split_decode(&t.split,n,z.orig_ptr,&mut y);
                assert_eq!(c.runs,t.split.runs);
                assert_eq!(c.thick,t.split.strips.len());
                assert_eq!(c.retained,n-t.split.rows as usize);
                assert!(x==y);
                for (v,w) in census.iter_mut().zip([1,n,r.records().len(),c.runs,c.thick,c.retained,t.split.thin.len()]){*v+=w;}
                blocks.push(z);
            }
        }
        at=br.bit_pos().div_ceil(8) as usize;
    }
    eprintln!("accepted blocks rows records maximal strips retained events {census:?}");
    eprintln!("extra capacities thin {} strips {}",t.split.thin.capacity()*2,t.split.strips.capacity()*12);
    assert!(!blocks.is_empty());
    for j in 0..=args[2].parse::<usize>().unwrap(){
        for mode in [j%2,1-j%2]{
            let mut sum=[0u128;2];
            for z in &blocks{
                let now=Instant::now();
                if mode==0{
                    let n=front_compact(bb(z),&mut r,k).unwrap();
                    sum[0]+=now.elapsed().as_nanos();
                    let now=Instant::now();
                    let recs=r.records();
                    let cap=OpenCells::cap(recs.len(),n,z.orig_ptr).unwrap();
                    x.resize(n+INLINE,0);
                    assert!(records_injective(recs));
                    if cap.m!=u32::MAX && !crate::cells::lazy_counts_admit(recs.len(),n){assert!(within_cap(recs,z.orig_ptr,LIMIT,cap));}
                    bb(a.construct_first_slot8(recs,z.orig_ptr,cap,&mut x));
                    bb((&a,&x));
                    sum[1]+=now.elapsed().as_nanos();
                }else{
                    let n=split_front(bb(z),&mut t,k).unwrap();
                    sum[0]+=now.elapsed().as_nanos();
                    let now=Instant::now();
                    bb(b.split_only(&t.split,n,z.orig_ptr,&mut y));
                    bb((&b,&y));
                    sum[1]+=now.elapsed().as_nanos();
                }
            }
            if j!=0{println!("{j} {mode} {} {} {}",sum[0],sum[1],sum[0]+sum[1]);}
        }
    }
}
