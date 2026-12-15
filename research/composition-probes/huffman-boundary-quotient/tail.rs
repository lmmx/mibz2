        if self.use_jump {
            while rem_syms>=18 {
                let dst:&mut [u8;20]=(&mut chunk[ck..ck+20]).try_into().unwrap();
                let (used,count,e)=self.boundary_batch(r.buf,dst);
                ck+=count;
                rem_syms-=count;
                let k=(e>>CNT_SH) as usize;
                if k!=0 {
                    r.skip_short(used+(e&15));
                    ck+=k;
                    rem_syms-=k;
                }else{
                    r.skip_short(used);
                    slow!(e,ck,chunk[ck]);
                    ck+=1;
                    rem_syms-=1;
                }
                if ck>CHUNK_STOP{
                    patches.flush(&chunk[..ck],syms);
                    ck=0;
                }
                r.refill(data);
            }
        }
