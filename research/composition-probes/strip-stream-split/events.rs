    let t=&mut f.split;
    t.events.clear();
    t.events.reserve(m+1);
    let mut pos=0u64;
    let litp=f.lit.as_ptr();
    let onep=f.one.as_ptr();
    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c,total):(u64,u64)=($c,$total);
            if $span>22 {return None;}
            t.events.push(((total<<8)|c) as u32);
            pos+=total;
        }}
    }
