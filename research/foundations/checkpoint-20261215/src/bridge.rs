// Direct acquisition of B-to-A gap addresses, without the inverse map.
// J low = predecessor, J high = head of a bridge or zero.
// Dead marker 65535, high = redirected destination.
fn passive_form(raw:&[u32],order:&[u32],n:u32,a:&mut[GNode],ids:&mut[u32])->Option<(usize,usize,usize,usize)>{
    let(mut t,mut y,mut start,mut widest)=(0usize,0usize,0,0);
    let mut first=0;
    for(i,sw) in raw.chunks_exact(3).enumerate(){
        let s=Strip::unpack(sw);
        if start<s.from{
            let w=s.from-start;
            widest=widest.max(w);
            t+=1;
            if y==0 {first=t}
            a[t]=[(t-1) as u32,(y+1) as u32,w,0];
            y=t;
        }
        t+=1;
        a[t]=[(t-1) as u32,0,s.width,flat_atom(s.byte)];
        ids[i]=t as u32;
        widest=widest.max(s.width);
        start=s.from+s.width;
    }
    if start<n{
        let w=n-start;
        widest=widest.max(w);
        t+=1;
        if y==0{first=t}
        a[t]=[(t-1)as u32,(y+1)as u32,w,0];
        y=t;
    }
    let x=t;
    let mut after_t=0;
    let mut after_x=0;
    start=0;
    for &j in order{
        let i=j as usize;
        let s=Strip::unpack(&raw[3*i..3*i+3]);
        let b=ids[i] as usize;
        if start<s.to{
            let w=s.to-start;
            widest=widest.max(w);
            t+=1;
            if y==0 {first=t}
            if y==x {after_x=t}
            a[t]=[(t-1)as u32,(y+1)as u32,w,0];
            y=t;
            after_t=b;
        }
        if y==0 {first=b}
        if y==x {after_x=b}
        a[b][1]=(y+1) as u32;
        y=b;
        start=s.to+s.width;
    }
    if start<n{
        let w=n-start;
        widest=widest.max(w);
        t+=1;
        if y==0 {first=t}
        if y==x {after_x=t}
        a[t]=[(t-1) as u32,(y+1)as u32,w,0];
        y=t;
        after_t=0;
    }
    if widest>CERTIFIED_WIDTH{return None}
    if x<t {
        a[x+1][0]=0;
        a[1][0]=t as u32;
        a[first][1]=(x+1) as u32;
        if after_t!=0{a[after_t][1]=1}
    }
    let h=if y==x{0}else if y==t{1}else{y+1};
    if h!=0 {a[after_x][1]=h as u32;}
    Some((x,y,h,t))
}

#[inline(always)]
fn route<const M:u8>(a:&[GNode],y:usize)->usize{
    let mut v=a[y][1] as usize;
    if M==2 && a[v][0]&65535==65535 {
        v=(a[v][0]>>16)as usize;
    }else if M==1 {
        while a[v][0]&65535==65535{v=(a[v][0]>>16)as usize;}
    }
    v
}

#[inline(never)]
fn variant<const M:u8,const SKIP:bool>(a:&mut[GNode],mut x:usize,mut y:usize,mut h:usize,mut left:u32,tape:&mut FlatSlice,steps:&mut usize)->Option<(usize,usize,usize)>{
    let mut taken=0;
    // x,y are distinct unless there is no hole. Initial J[h] is y.
    let mut prev_a=false;
    while left!=0{
        let wx=a[x][2];let wy=a[y][2];
        let z=wx.min(wy);
        assert!(z>0&&z<=left);
        left-=z;
        taken+=1;
        let take_a=wx<wy;
        let c=if take_a{x}else{y};
        if !SKIP || take_a!=prev_a{
            if M==2 {a[h][0]=(a[h][0]&0xffff0000)|c as u32}
            else{a[h][0]=c as u32;}
        }
        prev_a=take_a;
        if x!=y{
            let w=tape.put(a[x][3],a[y][3]);
            if tape.failed{return None}
            a[c][3]=w;
        }
        if take_a{
            a[y][2]=wy-wx;
            h=x;
            x=(a[x][0]&65535)as usize;
        }else {
            let v=if M==0{(a[y][1]>>16)as usize}else{route::<M>(a,y)};
            let q=(a[v][0]&65535)as usize;
            h=v;
            if wx>wy{
                a[x][2]=wx-wy;
                if M!=0 && v!=a[y][1] as usize{
                    a[y][1]=v as u32;
                    if M==2 {a[v][0]=q as u32;}
                }
            }else{
                let p=(a[x][0]&65535)as usize;
                if M==0{
                    let u=(a[x][1]&65535)as usize;
                    pair(a,v,u);
                    if x!=y{
                        let b=(a[x][1]>>16)as usize;
                        pair(a,b,y)
                    }
                }else{
                    if x!=y {a[y][1]=a[x][1];}
                    if x!=v {
                        let old=(a[x][0]>>16)as usize;
                        let d=if M==1||old==0{x}else{old};
                        a[d][0]=((v as u32)<<16)|65535;
                        if M==2 {a[v][0]=((d as u32)<<16)|q as u32}
                    }
                }
                if x==v {h=0}
                x=p;
            }
            y=q;
        }
    }
    *steps=taken;
    Some((x,y,h))
}

fn passive_release<const M:u8>(a:&mut[GNode],x:usize,mut y:usize,h:usize,mut sum:u32)->usize{
    let mut next=h;
    while y!=0{
        let g=route::<M>(a,y);
        let w=a[y][2];
        assert!(w>0&&w<=sum);
        sum-=w;
        a[y][1]=sum;
        a[y][0]=(a[y][0]&65535)|((next as u32)<<16);
        if g==h {y=x;next=0;}else{y=(a[g][0]&65535) as usize;next=g;}
    }
    assert_eq!(sum,0);
    next
}

