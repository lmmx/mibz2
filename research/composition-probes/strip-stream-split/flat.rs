    let t=&mut f.split;
    t.thin.clear();
    t.strips.clear();
    t.thin.reserve(m+1);
    let mut pos=0u64;
    let mut cnt=[0u32;256];
    let litp=f.lit.as_ptr();
    let onep=f.one.as_ptr();
    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c,total):(u64,u64)=($c,$total);
            let prior=cnt[c as usize];
            cnt[c as usize]=prior.wrapping_add(total as u32);
            if total>16 {
                if $span>22 || total>b.max_len as u64 {return None;}
                t.strips.push([pos as u32,prior,((total<<8)|c) as u32]);
                if b.orig_ptr.wrapping_sub(pos as u32)<total as u32{
                    t.thin.push(((c<<8)|1) as u16);
                }
            } else {
                t.thin.push(((c<<8)|total) as u16);
            }
            pos+=total;
        }}
    }
