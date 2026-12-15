impl Huff {
    pub(crate) fn prove_boundaries(&self){
        if !self.use_jump {return;}
        let (mut tested,mut taken,mut zero)=(0u64,0u64,0u64);
        for d in 0usize..8 {
            let n=STEP+d;
            let span=10.max(n);
            let size=1usize<<span;
            for x in 0..size{
                let raw=x>>(span-n);
                let needed=if n>STEP+PRIOR{((1<<n)-1)&!(ROWS-1)}else{0};
                if raw&needed!=needed{continue;}
                let slot=(self.jumps[raw&(ROWS-1)]>>(d*8)) as u8;
                tested+=1;
                if slot==0 {continue;}
                taken+=1;
                let k=(slot>>6) as usize;
                let remain=((slot>>3)&7)as usize;
                let e=self.lut[x>>(span-10)];
                assert!(k<=(e>>30) as usize);
                let mut bits=0;
                for i in 0..k{
                    let sym=(e>>(6+i*8))&255;
                    bits+=self.sym_len[sym as usize] as usize;
                }
                assert_eq!(bits+remain,n);
                assert!(slot&7==0);
                let high=((1<<remain)-1)&!((1<<PRIOR)-1);
                assert_eq!(raw&high,high);
                zero+=u64::from(k==0);
            }
        }
        crate::add_counts([1,tested,taken,zero]);
    }
}
