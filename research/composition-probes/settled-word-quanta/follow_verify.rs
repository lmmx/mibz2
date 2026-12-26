// Stock observer only. Establish the connection between the sample
// prior to spelling and the actual ordered post-edit page visits.
            let links=&o.edges[..m];
            let mut owner=vec![u32::MAX;m];
            let mask=(1u32<<bits)-1;
            let next=|x:usize| (links[x]&mask) as usize;
            let id=|x:usize| links[x]>>bits;
            let mut visited=vec![false;m];
            let mut x=root as usize;
            for &(h,t,used) in &self.segments {
                let mut cur=h;
                loop {
                    let words=if cur==t {used as usize} else {PAGE_CODES};
                    let pos=page_start(scratch.len(),cur,U16_PAGE_BYTES);
                    for pair in scratch[pos..pos+2*words].chunks_exact(2) {
                        assert!(!std::mem::replace(&mut visited[x],true));
                        assert_eq!(id(x),u16::from_le_bytes([pair[0],pair[1]]) as u32);
                        x=next(x);
                    }
                    if cur==t { break; }
                    cur=self.arena.next_page[usize::from(cur)];
                }
            }
            assert_eq!(x,root as usize);
            assert!(visited.into_iter().all(|q|q));
            let mut prev=0;
            let mut sample=|c:u32,at:usize,len:usize| {
                v.extend([c,at as u32,len as u32]);
                for src in [at,at+len/2,at+len-1] {
                    let y=next(src);
                    v.extend([y as u32,id(y),id(next(y))]);
                }
            };
            for b in &o.bands {
                let span=(b.end()-prev)as usize;
                let c=b.code();
                let dst=b.dst()as usize;
                sample(c,dst,span);
                for i in dst..dst+span {
                    assert_eq!(std::mem::replace(&mut owner[i],c),u32::MAX);
                    if i>dst { assert!(next(i-1)<next(i)); }
                }
                prev=b.end();
            }
            for (j,&(r,e)) in o.rle_meta.revert.iter().enumerate() {
                assert_eq!(owner[r],e>>bits);
                let code=(codes+j)as u32;
                owner[r]=code;
                sample(code,r,1);
            }
            for (r,c) in owner.into_iter().enumerate(){
                assert!(c!=u32::MAX && id(r)==c);
            }
            crate::sq::keep(v);
