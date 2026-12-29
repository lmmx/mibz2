    // Two adjacent positive ends can supply the shared part without
    // generating an extra ordinal. The old B head knows its survivor.
    let mut taken=[0u64;342];
    let mut folded=0;
    let mut mass=0;
    for &pair in drops[spare..ns].iter().rev(){
        let right=pair&32768!=0;
        let x=pair as usize&32767;
        let y=(pair>>16) as usize;
        let alias=(a[y*4+2]>>16) as usize;
        let y=if alias==0 {y} else {alias};
        if x==y || (taken[x/64]>>(x%64))&1!=0 || (taken[y/64]>>(y%64))&1!=0 {
            continue;
        }
        taken[x/64]|=1<<(x%64);
        taken[y/64]|=1<<(y%64);
        let ax=4*x;
        let by=4*y;
        let aw=a[ax+2];
        let bw=a[by+2];
        assert!(aw>0 && bw>0 && aw!=bw && aw<=32768 && bw<=32768);
        let (small,big,side)=if aw<bw {(x,y,0)}else{(y,x,1)};
        let w=aw.min(bw);
        let src=4*small+side;
        let dst=4*big+side;
        // Detach first, even in the adjacent case.
        let orig=a[src];
        let u=4*(orig as u16 as usize)+side;
        let v=4*((orig>>16)as usize)+side;
        a[u]=(a[u]&65535)|(orig&0xffff0000);
        a[v]=(a[v]&0xffff0000)|(orig&65535);
        let anchor=a[dst];
        let (p,q)=if right {(big,(anchor>>16) as usize)}else{(anchor as u16 as usize,big)};
        a[src]=(p as u32)|((q as u32)<<16);
        a[4*p+side]=(a[4*p+side]&65535)|((small as u32)<<16);
        a[4*q+side]=(a[4*q+side]&0xffff0000)|small as u32;
        a[4*big+2]-=w;
        a[4*small+3]=tape.put(a[ax+3],a[by+3]);
        if tape.failed {return None;}
        mass+=w;
        folded+=1;
    }
    removed+=mass;
