#[derive(Default)]
pub(crate) struct Split {
    pub thin: Vec<u16>,
    pub strips: Vec<[u32;3]>,
    pub mark: u32,
    pub rows: u32,
    pub records: usize,
    pub runs: usize,
}

impl Split {
    #[inline(always)]
    fn strip(&mut self, pos: u32, prior: u32, w: u32, a: u8, p: u32) {
        self.records += ((w-1)/127) as usize;
        if p.wrapping_sub(pos) < w {
            let left = p-pos;
            if left>0 {self.strips.push([pos,prior,(left<<8)|u32::from(a)]);}
            self.mark -= left;
            self.thin.push((u16::from(a)<<8)|1);
            let right=w-left-1;
            if right>0 {self.strips.push([p+1,prior+left+1,(right<<8)|u32::from(a)]);}
            self.rows += w-1;
        } else {
            if pos<p {self.mark-=w;}
            self.strips.push([pos,prior,(w<<8)|u32::from(a)]);
            self.rows += w;
        }
    }
}

pub(crate) fn split_front(b: &crate::block::CompactSymbols, f:&mut Runs, k:Kernels)->Option<usize>{
    #[cfg(target_arch="x86_64")]
    if front_fast(k) && b.syms.pos256.is_empty() && b.max_len<=900_000 &&
        b.syms.bytes.len()<=900_000 && b.eob>=2 && b.eob<=257 &&
        u16::from(b.syms.bytes.iter().copied().max().unwrap_or(0))<b.eob {
        let mut seen=[false;256];
        for &v in &b.seq_to_unseq[..usize::from(b.eob-1)] {
            if std::mem::replace(&mut seen[v as usize],true){return None;}
        }
        // SAFETY: same dispatch and input as front_avx2_u8, bounded above.
        let n=unsafe { split_avx2(b,&b.syms.bytes,f) }?;
        let t=&f.split;
        let cap=crate::open::OpenCells::cap(t.records,n,b.orig_ptr)?;
        if n as u32-t.rows<=cap.m && t.strips.len()<=cap.strips {return Some(n);}
    }
    None
}
