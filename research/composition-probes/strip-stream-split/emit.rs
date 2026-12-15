    let t=&mut f.split;
    t.thin.clear();
    t.strips.clear();
    t.thin.reserve(m+1);
    t.mark=b.orig_ptr;
    t.rows=0;
    t.records=0;
    let mut pos=0u32;
    let mut cnt=[0u32;256];
    let litp=f.lit.as_ptr();
    let onep=f.one.as_ptr();
    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c,total):(u64,u64)=($c,$total);
            let prior=cnt[c as usize];
            if total>16 {
                if $span>22 || total+u64::from(pos)>b.max_len as u64 {return None;}
                t.strip(pos,prior,total as u32,c as u8,b.orig_ptr);
            } else {
                t.thin.push(((c<<8)|total) as u16);
            }
            cnt[c as usize]=prior+total as u32;
            pos+=total as u32;
        }}
    }
