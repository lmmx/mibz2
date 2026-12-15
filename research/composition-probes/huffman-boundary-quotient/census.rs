thread_local!{
    static TOTAL:std::cell::RefCell<[[u64;14];9]>=const{std::cell::RefCell::new([[0;14];9])};
}
fn observe(lengths:&[[u8;258];6],alpha:usize,runs:&[(u8,u16)],mut pos:usize,data:&[u8],tables:&[Huff;6]){
    let mut freq=[[0usize;21];6];
    let mut q=[0;6];
    for (j,f) in freq.iter_mut().enumerate(){
        for &l in &lengths[j][..alpha]{f[l as usize]+=1;}
        if f[0]!=0{continue;}
        let mut shapes=std::collections::BTreeMap::new();
        let mut sub=Vec::new();
        for height in (1..=20).rev(){
            for _ in 0..f[height]{sub.insert(0,0usize);}
            assert!(sub.len()%2==0);
            sub=sub.chunks_exact(2).map(|z|{
                let k=shapes.len()+1;
                *shapes.entry((height,z[0],z[1])).or_insert(k)
            }).collect();
        }
        q[j]=shapes.len();
    }
    TOTAL.with(|cell|{
        let mut t=cell.borrow_mut();
        for &(g,r) in runs{
            let a=g as usize;
            let base=pos;
            let mut ends=Vec::new();
            let mut reader=Bits::at(data,base as u64);
            let mut ending=false;
            for _ in 0..r as usize*50{
                let mut rr=reader.parts().1;
                let sym=tables[a].decode(&mut rr,data).unwrap() as usize;
                reader.set(rr);
                pos+=lengths[a][sym] as usize;
                assert_eq!(reader.bit_pos() as usize,pos);
                if sym==alpha-1 {ending=true;break;}
                ends.push(pos-base);
            }
            let limit=ends.last().copied().unwrap_or(0);
            t[0][0]+=1;t[0][1]+=ends.len() as u64;t[0][2]+=limit as u64;
            t[0][3]+=u64::from(q[a]<=16)*ends.len() as u64;
            t[0][4]+=u64::from(q[a]<=32)*ends.len() as u64;
            for w in 4..=8 {
                let v=&mut t[w];
                let (mut left,mut at)=(0,0);
                for stop in (w..=limit).step_by(w){
                    let prev=at;
                    while at<ends.len()&&ends[at]<=stop{at+=1;}
                    let right=if at==0{0}else{ends[at-1]};
                    let count=at-prev;
                    let used=right-left;
                    let carry=stop-w-left;
                    v[0]+=1;
                    v[1]+=count as u64;
                    v[2]+=u64::from(count==0);
                    v[3]+=u64::from(count>3);
                    v[4]+=u64::from(used>10);
                    v[5]+=u64::from(count>3||used>10);
                    v[6]+=u64::from(carry+w>10);
                    v[7]+=u64::from(carry+w>12);
                    v[8]+=u64::from(carry+w>14);
                    v[9]+=u64::from(used>10||count>3||count==0);
                    v[10]+=u64::from(carry+w>15);
                    v[11]+=u64::from(carry+w>16);
                    v[12]+=u64::from(carry+w>17);
                    v[13]+=u64::from(carry+w>18);
                    left=right;
                }
            }
            if ending{break;}
        }
    });
}
pub(crate) fn report(){
    TOTAL.with(|cell|for (i,z) in cell.borrow().iter().enumerate(){if z[0]!=0{println!("{i} {z:?}");}});
}
