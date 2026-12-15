    #[inline(always)]
    fn packed_at<const D:usize>(&self,key:usize,limit:usize)->u64 {
        let bits=STEP+D;
        let raw=(key|!(ROWS-1))&((1<<bits)-1);
        let e=self.lut[(raw<<10)>>bits];
        let cnt=(e>>30) as usize;
        let full=(e&15) as usize;
        let (count,used)=if cnt==0{(0usize,0usize)}
        else if bits<10 && full>bits {
            let a=self.sym_len[((e>>6)&255) as usize]as usize;
            let b=self.sym_len[((e>>14)&255) as usize]as usize;
            if bits<a{(0,0)}
            else if cnt==3 && bits>=a+b{(2,a+b)}
            else {(1,a)}
        } else {(cnt,full)};
        let rest=bits-used;
        if rest>limit{return 0;}
        let code=(count<<6)|(rest<<3);
        (code as u64)<<(8*D)
    }
    #[inline(never)]
    pub(crate) fn plan_boundaries(&mut self,active:bool) {
        self.use_jump=active&&self.multi;
        if !self.use_jump{return;}
        for key in 0..ROWS {
            let limit=7.min(PRIOR+((!(key>>PRIOR)).trailing_zeros() as usize));
            self.jumps[key]=self.packed_at::<0>(key,limit)|self.packed_at::<1>(key,limit)
                |self.packed_at::<2>(key,limit)|self.packed_at::<3>(key,limit)
                |self.packed_at::<4>(key,limit)|self.packed_at::<5>(key,limit)
                |self.packed_at::<6>(key,limit)|self.packed_at::<7>(key,limit);
        }
    }
