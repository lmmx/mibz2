    let mut y=0usize;
    let (mut label,mut epoch)=(0usize,0usize);
    let (mut rank,mut end,mut used,mut key)=(0u32,0u32,0u32,0u32);
    pos=0;
    // The common case has no cut. Resolve an entire gap with one
    // subtraction and one tag addition. A key spans gaps and strips.
    macro_rules! gap {
        ($to:expr) => {{
            let stop=$to;
            if pos<stop {
                let target=rank+stop-pos;
                while target>end {
                    if rank<end {
                        let w=end-rank;
                        widest=widest.max(w);
                        next+=1;
                        *at.get_mut(next)?=[key+rank,y as u32,w,0];
                        at[y][1]|=(next as u32)<<16;
                        y=next;
                        rank=end;
                    }
                    loop {
                        if label==256{return None;}
                        let last=cuts.get(epoch).map_or(thin[label],|c|c[label]);
                        let here=used;
                        let a=label;
                        let e=epoch;
                        end=rank+last-here;
                        if last==thin[a]{label+=1; epoch=0; used=0;}
                        else {epoch+=1; used=last;}
                        if end!=rank {
                            key=(SOLVED|((e as u32)<<27)|((a as u32)<<19)|((starts[a]>>1)+here))-rank;
                            break;
                        }
                    }
                }
                let w=target-rank;
                next+=1;
                *at.get_mut(next)?=[key+rank,y as u32,w,0];
                at[y][1]|=(next as u32)<<16;
                y=next;
                widest=widest.max(w);
                rank=target;
            }
        }}
    }
    for &i in order {
        let k=i as usize;
        let sw=&raw[3*k..3*k+3];
        let to=sw[1];
        gap!(to);
        at[k+1][1]=y as u32;
        at[y][1]|=(i+1)<<16;
        y=k+1;
        pos=to+(sw[2]>>8);
    }
    gap!(n);
