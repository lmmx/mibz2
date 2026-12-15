impl Kernel {
    fn split_decode(&mut self,t:&crate::runs::Split,n:usize,p:u32,out:&mut Vec<u8>){
        out.resize(n+INLINE,0);
        let mut slots = [outq::Slot8::default();256];
        let mut meta=outq::OutQMeta::<{outq::CHUNK},{outq::STRIDE}>::new(out.len(),&mut self.spill,u32::MAX);
        let mut f=First {mark:t.mark,runs:t.runs,..First::default()};
        let ns=t.strips.len();
        if self.edges.len()<3*ns {self.edges.resize(3*ns,0);}
        for (e,s) in self.edges.chunks_exact_mut(3).zip(&t.strips){
            e.copy_from_slice(s);
            let a=s[2] as u8 as usize;
            f.thick[a]+=1;
            f.thick_rows[a]+=s[2]>>8;
        }
        let mut m=0u32;
        for batch in t.thin.chunks(256){
            let no_epoch=(m & 65535)+16*(batch.len() as u32) < 65536;
            if t.mark.wrapping_sub(m)<16*batch.len() as u32{
                let mut k=m;
                for &r in batch{
                    k+=u32::from(r as u8);
                    if k>t.mark {f.mark_byte=(r>>8) as u8;break;}
                }
            }
            m=if no_epoch {scatter::<true>(batch,out,&mut slots,&mut meta,m)}
                else {scatter::<false>(batch,out,&mut slots,&mut meta,m)};
        }
        assert_eq!(m+t.rows,n as u32);
        f.m=m;
        f.thin=meta.all_thin(&slots);
        let heads=meta.heads();
        let (stats,mark,bits)=self.finish::<true,true>(&f,ns,&[],n as u32,p,LIMIT,out,&heads);
        self.walk(n,stats.retained,mark,bits,out);
    }
}

#[inline(never)]
fn scatter<const LOCAL:bool>(batch:&[u16], out:&mut [u8],slots:&mut [outq::Slot8;256],
    meta:&mut outq::OutQMeta<'_,{outq::CHUNK},{outq::STRIDE}>,mut m:u32)->u32 {
    for &r in batch {
        let a=(r>>8) as usize;
        let w=u32::from(r as u8);
        let s=slots[a];
        let next=s.cur+2*w;
        if next<=s.end && (LOCAL || (m&65535)+w<65536){
            let i=s.cur as usize;
            outq::write_iota16(&mut out[i..i+32],m as u16);
            slots[a].cur=next;
        }else{meta.push_slow(out,slots,a,m,w);}
        m+=w;
    }
    m
}
