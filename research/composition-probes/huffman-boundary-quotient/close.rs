    #[inline(always)]
    fn boundary_batch(&self,word:u64,dst:&mut [u8;20])->(u32,usize,u32){
        let mut state=0u32;
        let mut count=0usize;
        macro_rules! tile{
            ($i:expr,$last:expr)=>{{
                const BASE:usize=$i*STEP;
                let before=(state>>3)&7;
                let live=(word>>(64-BASE-10)) as u32;
                let entry=self.lut[((live>>before)&1023) as usize];
                let at=count&15;
                dst[at..at+4].copy_from_slice(&(entry>>6).to_le_bytes());
                if $last{return (BASE as u32-before,count,entry);}
                let key=((word>>(64-BASE-STEP)) as usize)&(ROWS-1);
                let next=self.jumps[key].wrapping_shr(state) as u32;
                if next as u8==0{return (BASE as u32-before,count,entry);}
                count+=((next>>6)&3) as usize;
                state=next;
            }};
        }
        tile!(0,false);tile!(1,false);tile!(2,false);tile!(3,false);tile!(4,false);
        let before=(state>>3)&7;
        let live=(word>>(64-5*STEP-10)) as u32;
        let entry=self.lut[((live>>before)&1023) as usize];
        let at=count&15;
        dst[at..at+4].copy_from_slice(&(entry>>6).to_le_bytes());
        ((5*STEP) as u32-before,count,entry)
    }
}
