    let t=&mut f.split;
    let nmax=(b.max_len/17+1).min(m+2);
    if t.thin.len()<m+1 {t.thin.resize(m+1,0);}
    if t.strips.len()<nmax {t.strips.resize(nmax,[0;3]);}
    let mut small=0;
    let mut large=0;
    let mut pos=0u64;
    let mut cnt=[0u32;256];
    let litp=f.lit.as_ptr();
    let onep=f.one.as_ptr();
    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c,total):(u64,u64)=($c,$total);
            if $span>22 || large>=nmax {return None;}
            let prior=cnt[c as usize];
            cnt[c as usize]=prior.wrapping_add(total as u32);
            let fat=total>16;
            t.thin[small]=((c<<8)|total) as u16;
            t.strips[large]=[pos as u32,prior,((total<<8)|c) as u32];
            small+=usize::from(!fat);
            large+=usize::from(fat);
            pos+=total;
        }}
    }
