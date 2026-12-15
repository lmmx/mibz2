// Inline stock eager link acquisition, A consecutive and B one slot behind.
// Every non-sentinel link word is fully defined. X is the physical A tail.
fn ordered_form(raw:&[u32],order:&[u32],n:u32,a:&mut[u32],most:usize)->Option<usize>{
    let (z,ids)=a.split_at_mut(4*most);
    let (nodes,_)=z.as_chunks_mut::<4>();
    let (mut t,mut prev,mut y,mut start,mut widest)=(0usize,0u32,0usize,0,0);
    macro_rules! add {
        ($w:expr,$word:expr) => {{
            t+=1;
            let w=$w;
            widest=widest.max(w);
            nodes[t]=[((t as u32+1)<<16)|(t as u32-1),0,w,$word];
        }};
    }
    macro_rules! bottom {
        ($b:expr) => {{
            let b=$b;
            nodes[y][1]=((b as u32)<<16)|prev;
            prev=y as u32;
            y=b;
        }};
    }
    for(i,sw) in raw.chunks_exact(3).enumerate(){
        let s=Strip::unpack(sw);
        if start<s.from{
            add!(s.from-start,0);
            bottom!(t);
        }
        add!(s.width,flat_atom(s.byte));
        ids[i]=t as u32;
        start=s.from+s.width;
    }
    if start<n{
        add!(n-start,0);
        bottom!(t);
    }
    let x=t;
    start=0;
    for &j in order{
        let i=j as usize;
        let s=Strip::unpack(&raw[3*i..3*i+3]);
        if start<s.to{
            add!(s.to-start,0);
            bottom!(t);
        }
        bottom!(ids[i] as usize);
        start=s.to+s.width;
    }
    if start<n{
        add!(n-start,0);
        bottom!(t);
    }
    if widest>CERTIFIED_WIDTH{return None}
    nodes[y][1]=prev;
    nodes[0][1]|=y as u32;
    nodes[x][0]&=65535;
    let mut first=1;
    if x<t{
        nodes[x+1][0]&=0xffff0000;
        nodes[t][0]=(nodes[t][0]&65535)|(1<<16);
        nodes[1][0]|=t as u32;
        first=x+1;
    }
    nodes[0][0]=((first as u32)<<16)|x as u32;
    Some(t+1)
}

