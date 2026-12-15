    if m==0 {return None;}
    f.lit[m>>6] |= 1 << (m&63);
    let first=f.lit[0].trailing_zeros();
    if first>21 { return None; }
    let mut at=usize::from(first!=0);
    let events=&mut f.split.events;
    events.clear();
    events.reserve(m+9);
    let out=events.as_mut_ptr();
    if first!=0 {
        let w=(_bzhi_u64(f.one[0],first+1)-1) as u32;
        // SAFETY: the opening slot was included in reserve.
        *out=(w<<8)|1;
    }
    let lit=f.lit.as_ptr().cast::<u8>();
    let one=f.one.as_ptr().cast::<u8>();
    for i in 0..m/8 {
        // SAFETY: up to three extra bytes come from the initialized
        // tail or the two spare words. 32 bits cover 8+22 symbols.
        let window=lit.add(i).cast::<u32>().read_unaligned();
        let bits=one.add(i).cast::<u32>().read_unaligned();
        let g=AHEAD[window as u8 as usize];
        let end=9+(window>>8).trailing_zeros();
        if end>g.last as u32+22 {return None;}
        let clipped=_bzhi_u32(bits,end);
        // SAFETY: complete eight-symbol input chunk.
        let src=sp.add(i*8).cast::<u64>().read_unaligned();
        let ranks=_pext_u64(src,g.ranks);
        let widths=_pdep_u64((clipped>>g.first) as u64,g.sizes);
        let pairs=_mm_unpacklo_epi8(_mm_cvtsi64_si128(ranks as i64),_mm_cvtsi64_si128(widths as i64));
        let lanes=_mm256_cvtepu16_epi32(pairs);
        // SAFETY: at <= 1+8*i, out has at least m+9 slots. Patch
        // bytes 2,3 in the group's last live lane, or 0,1 of a
        // speculative slot when pop=0. No previously live byte changes.
        let dst=out.add(at);
        _mm256_storeu_si256(dst.cast(),lanes);
        dst.cast::<u8>().add(g.patch as usize).cast::<u16>().write_unaligned((clipped>>(g.last+8)) as u16);
        at+=g.pop as usize;
    }
    // Less than eight symbols remain, and one explicit EOB bit.
    let offset=m&!7;
    // SAFETY: these bytes lie in initialized word m/64.
    let mut mask=*lit.add(m/8) as u32;
    let bits=*one.add(m/8) as u32;
    while mask.count_ones()>1 {
        let i=mask.trailing_zeros() as usize;
        mask&=mask-1;
        let end=1+mask.trailing_zeros();
        let w=_bzhi_u32(bits,end)>>(i+1);
        // SAFETY: i precedes the sentinel. One slot per literal.
        *out.add(at)=(w<<8)|syms[offset+i] as u32;
        at+=1;
    }
    // SAFETY: only a consecutive initialized prefix is published.
    events.set_len(at);
    Some(())
}
