impl Kernel {
    fn split_decode(&mut self,t:&crate::runs::Split,n:usize,p:u32,out:&mut Vec<u8>){
        out.resize(n+INLINE,0);
        let mut slots=[outq::Slot8::default();256];
        let mut meta=outq::OutQMeta::<{outq::CHUNK},{outq::STRIDE}>::new(out.len(),&mut self.spill,u32::MAX);
        let mut st=StripState {edges:&mut self.edges,ns:0,cap_strips:usize::MAX/4,thick:[0;256],thick_rows:[0;256],mark:0,mark_byte:0,merged:0};
        let (mut m,mut pos)=(0,0);
        for batch in t.events.chunks(256){
            let local=(m&65535)+16*(batch.len() as u32)<65536;
            (m,pos)=if local {events::<true>(batch,p,out,&mut slots,&mut meta,&mut st,m,pos)}
                else {events::<false>(batch,p,out,&mut slots,&mut meta,&mut st,m,pos)};
        }
        let ns=st.ns;
        let f=First{mark:st.mark,mark_byte:st.mark_byte,m,thin:meta.all_thin(&slots),thick:st.thick,thick_rows:st.thick_rows,runs:t.events.len()};
        let heads=meta.heads();
        let (stats,mark,bits)=self.finish::<true,true>(&f,ns,&[],n as u32,p,LIMIT,out,&heads);
        self.walk(n,stats.retained,mark,bits,out);
    }
}

#[inline(never)]
fn events<const LOCAL:bool>(batch:&[u32],p:u32,out:&mut[u8],slots:&mut[outq::Slot8;256],meta:&mut outq::OutQMeta<'_,{outq::CHUNK},{outq::STRIDE}>,st:&mut StripState<'_>,mut m:u32,mut pos:u32)->(u32,u32){
    for &r in batch{
        let a=r as u8 as usize;
        let w=r>>8;
        if p.wrapping_sub(pos)<w{
            st.mark_byte=a as u8;
            if w<=LIMIT {st.mark=m+(p-pos);}
            else{
                if p>pos {st.push_strip(a as u8,pos,p-pos,meta.thin_of(slots,a));}
                st.mark=m;
                meta.push_slow(out,slots,a,m,1);
                m+=1;
                if p+1<pos+w {st.push_strip(a as u8,p+1,pos+w-p-1,meta.thin_of(slots,a));}
                pos+=w;
                continue;
            }
        }
        if w<=LIMIT {
            let s=slots[a];
            let next=s.cur+2*w;
            if next<=s.end && (LOCAL || (m&65535)+w<65536){
                let i=s.cur as usize;
                outq::write_iota16(&mut out[i..i+32],m as u16);
                slots[a].cur=next;
            }else{meta.push_slow(out,slots,a,m,w);}
            m+=w;
        }else{
            st.push_strip(a as u8,pos,w,meta.thin_of(slots,a));
        }
        pos+=w;
    }
    (m,pos)
}
