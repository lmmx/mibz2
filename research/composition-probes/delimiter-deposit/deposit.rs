    if m==0 {return None;}
    f.lit[m>>6] |= 1 << (m&63);
    let opening=syms[0]<2;
    if !opening { f.lit[0] &= !1; }
    let mut start=usize::from(!opening);
    let mut at=0usize;
    let events=&mut f.split.events;
    events.clear();
    // There are no more than m+1 ending delimiters. An 8-lane
    // speculative write beginning at any prefix fits this allocation.
    events.reserve(m+9);
    let out=events.as_mut_ptr();
    let lit=f.lit.as_ptr().cast::<u8>();
    let one=f.one.as_ptr().cast::<u8>();
    for i in 0..=m/8 {
        // SAFETY: m/8 is in word m/64, including the EOB delimiter.
        let mask=*lit.add(i);
        if mask==0 {continue;}
        let g=GROUPS[mask as usize];
        let offset=i*8;
        let span=offset+g.first as usize-start;
        if span>22 {return None;}
        // SAFETY: this read starts at or before the last bitmap
        // byte. Two initialized zero words follow that word.
        let raw=one.add(start>>3).cast::<u32>().read_unaligned();
        let leading=_bzhi_u32(raw>>(start&7),span as u32);
        let rank=syms[start.saturating_sub(1)];
        start=offset+g.last as usize;
        let bytes=if offset+8<=m {
            // SAFETY: a complete input group.
            sp.add(offset).cast::<u64>().read_unaligned()
        } else {
            let mut pad=[0u8;8];
            pad[..m-offset].copy_from_slice(&syms[offset..]);
            u64::from_le_bytes(pad)
        };
        let ranks=_pext_u64(bytes,g.ranks);
        let sizes=_pdep_u64(*one.add(i) as u64,g.sizes);
        // The first width belongs to the previous literal. All the
        // others fit one byte and match the ranks without the last.
        let pairs=_mm_unpacklo_epi8(_mm_cvtsi64_si128((ranks<<8) as i64),_mm_cvtsi64_si128(sizes as i64));
        let lanes=_mm256_cvtepu16_epi32(pairs);
        // SAFETY: before i, at <= 8*i. The reserved trailing slots
        // cover every lane. Discard the speculative suffix on set_len.
        _mm256_storeu_si256(out.add(at).cast(),lanes);
        *out.add(at)=(leading<<8)|rank as u32;
        at+=g.pop as usize;
    }
    // SAFETY: every increment follows a write to at..at+8. No gaps.
    events.set_len(at);
    if opening {
        let w=(events[0]>>8)-1;
        events[0]=(w<<8)|1;
    }
    Some(())
}
