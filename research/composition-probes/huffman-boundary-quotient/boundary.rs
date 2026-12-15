// A row is selected at an absolute tile offset in the word, independent
// of every decoded length. Low six bits of the previous byte directly
// select the new byte in the u64. The top two bits carry a symbol count.
const STEP:usize=5;
const PRIOR:usize=3;
const ROWS:usize=1<<(STEP+PRIOR);

impl Huff {
    #[inline(never)]
    pub(crate) fn plan_boundaries(&mut self,active:bool) {
        self.use_jump=active && self.multi;
        if !self.use_jump{return;}
        for key in 0..ROWS {
            let mut row=0u64;
            for depth in 0..8 {
                let len=STEP+depth;
                let mask=(1usize<<len)-1;
                // When depth exceeds PRIOR the missing high bits
                // have been explicitly certified to be ones.
                let trail=(key | !(ROWS-1))&mask;
                let entry=self.lut[(trail<<10)>>len];
                let mut k=(entry>>CNT_SH) as usize;
                let mut l=if k==0{0}else{(entry&15) as usize};
                // With absent lookahead, padding cannot affect a whole
                // prefix. Remove all symbols that used its extra zeros.
                while l>len && k!=0 {
                    k-=1;
                    l-=self.sym_len[((entry>>(6+8*k))&255) as usize] as usize;
                }
                let left=len-l;
                if left>=8{continue;}
                if left>PRIOR {
                    // The low PRIOR bits of this remainder will be
                    // in the next key, not STEP+PRIOR bits.
                    if (!trail)&((1<<left)-1)&!((1<<PRIOR)-1)!=0{continue;}
                }
                row|=(((k<<6)|(left<<3)) as u64)<<(8*depth);
            }
            self.jumps[key]=row;
        }
    }

    #[inline(always)]
    fn boundary_batch(&self, word:u64, dst:&mut [u8;20])->(u32,usize,bool){
        let mut state=0u32;
        let mut count=0usize;
        macro_rules! tile {
            ($i:expr) => {{
                const BASE:usize=$i*STEP;
                let key=((word>>(64-BASE-STEP)) as usize)&(ROWS-1);
                let next=self.jumps[key].wrapping_shr(state) as u32;
                let before=(state>>3)&7;
                if next as u8==0 {
                    return (BASE as u32-before,count,false);
                }
                let live=(word>>(64-BASE-10)) as u32;
                let index=(live>>before)&1023;
                let entry=self.lut[index as usize];
                let at=count&15;
                dst[at..at+4].copy_from_slice(&(entry>>6).to_le_bytes());
                count+=((next>>6)&3) as usize;
                state=next;
            }};
        }
        tile!(0); tile!(1); tile!(2); tile!(3); tile!(4); tile!(5);
        ((STEP*6) as u32-((state>>3)&7),count,true)
    }
}
