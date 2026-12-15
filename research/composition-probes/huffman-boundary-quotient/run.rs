        if self.use_jump {
            while rem_syms>=18 {
                let dst:&mut [u8;20]=(&mut chunk[ck..ck+20]).try_into().unwrap();
                let (used,count,ok)=self.boundary_batch(r.buf,dst);
                r.skip_short(used);
                ck+=count;
                rem_syms-=count;
                if !ok {
                    // Rejoin on a genuine symbol boundary. No overhang
                    // survives an escape, refill or selector switch.
                    let e=self.lut[r.peek_live(LUT_BITS) as usize];
                    let k=(e>>CNT_SH) as usize;
                    if k!=0 {
                        r.skip_short_shl_low4(e);
                        chunk[ck..ck+4].copy_from_slice(&(e>>SYM1).to_le_bytes());
                        rem_syms-=k;
                    }else{
                        slow!(e,ck,chunk[ck]);
                        rem_syms-=1;
                    }
                    ck+=k.max(1);
                }
                if ck>CHUNK_STOP{
                    patches.flush(&chunk[..ck],syms);
                    ck=0;
                }
                r.refill(data);
            }
        }
