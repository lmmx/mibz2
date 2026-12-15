        let mut dec=crate::runs::Move::start(t.seq.as_ref().unwrap());
        let (before,after)=t.events.split_at(t.marked+1);
        for (j,section) in [before,after].into_iter().enumerate(){
            for batch in section.chunks(256) {
                let local=(m&65535)+16*(batch.len() as u32)<65536;
                (m,pos)=if local {
                    moved::<true>(batch,p,out,&mut slots,&mut meta,&mut st,m,pos,&mut dec)
                } else {
                    moved::<false>(batch,p,out,&mut slots,&mut meta,&mut st,m,pos,&mut dec)
                };
            }
            if j==0 {
                st.mark_byte=dec.first();
                if (before.last().unwrap()>>8)<=LIMIT {
                    st.mark=m-(pos-p);
                }
            }
        }
