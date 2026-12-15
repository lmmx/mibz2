    // One unfinished run crosses a 64-symbol seam. Its low bits remain in
    // carry, and the one-bit at the next literal closes the same integer.
    let mut carry=0u64;
    let mut shift=0usize;
    let mut prev=u64::from(s2u[0]);
    let mut start=true;
    for (wi,group) in syms.chunks(64).chain((m%64==0).then_some(&[][..])).enumerate() {
        let spw=group.as_ptr();
        let (mut w,bits)=if group.len()==64 {
            let v0=_mm256_setzero_si256();
            let v1=_mm256_set1_epi8(1);
            // SAFETY: two consecutive complete 32-byte slices inside this 64-byte group.
            let x0=_mm256_loadu_si256(spw.cast());
            let x1=_mm256_loadu_si256(spw.add(32).cast());
            let r0=_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1,x0),v0)) as u32;
            let r1=_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1,x1),v0)) as u32;
            let z0=_mm256_movemask_epi8(_mm256_cmpeq_epi8(x0,v0)) as u32;
            let z1=_mm256_movemask_epi8(_mm256_cmpeq_epi8(x1,v0)) as u32;
            (!((r0 as u64)|((r1 as u64)<<32)), !((z0 as u64)|((z1 as u64)<<32)))
        } else {
            let mut x=1u64<<group.len();
            let mut y=x;
            for (i,&s) in group.iter().enumerate() {
                x|=u64::from(s>1)<<i;
                y|=u64::from(s!=0)<<i;
            }
            (x,y)
        };
        let mut tz=w.trailing_zeros() as usize;
        if tz+shift>21 {return None;}
        let length=(carry|(_bzhi_u64(bits,tz as u32+1)<<shift))-u64::from(start);
        start=false;
        if length!=0 {emit!(prev,length,0);}
        let after=bits>>1;
        w&=w-1;
        loop {
            if wi*64+tz==m {break;}
            // Only a real set bit precedes the implicit end. Its position
            // is in group, its symbol >=2, and the enclosing guard proves <256.
MTF_STEP
            if w==0 {
                prev=c;
                carry=after>>tz;
                shift=63-tz;
                break;
            }
            let next=w.trailing_zeros() as usize;
            w&=w-1;
            emit!(c,_bzhi_u64(after,next as u32)>>tz,next-tz);
            tz=next;
        }
    }
