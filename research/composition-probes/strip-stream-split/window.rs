    // The first 22 positions either contain a literal/end or no valid opening run.
    // Adding an implicit end lets every width (including the last) use one formula.
    f.lit[m / 64] |= 1u64 << (m%64);
    let litp=f.lit.as_ptr();
    let onep=f.one.as_ptr();
    let mut q=(*litp).trailing_zeros() as usize;
    if q>21 {return None;}
    let open_len=_bzhi_u64(*onep,q as u32+1)-1;
    if open_len!=0 {emit!(*s2u.as_ptr() as u64,open_len,q);}
    while q<m {
        let base=q&!7;
        let mut tz=q-base;
        // SAFETY: base/8 <= m/8, both bitmaps padded through m/64+3 words.
        let mut w=((litp as *const u8).add(base/8) as *const u64).read_unaligned();
        let after=((onep as *const u8).add(base/8) as *const u64).read_unaligned()>>1;
        w &= (!1u64)<<tz;
        let spw=sp.add(base);
        loop {
            // Each visited bit before the unique end is a real literal in syms.
MTF_STEP
            let next=w.trailing_zeros() as usize;
            if next==64{return None;}
            w&=w-1;
            emit!(c,_bzhi_u64(after,next as u32)>>tz,next-tz);
            tz=next;
            if tz>=42 || base+tz==m {q=base+tz;break;}
        }
    }
